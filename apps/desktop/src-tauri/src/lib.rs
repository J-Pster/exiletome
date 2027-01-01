use exiletome_core::ai::AiPublicStatus;
use exiletome_core::api::{serve_local_api, CoreEvent, CoreState, DEFAULT_API_PORT};
use exiletome_core::clipboard::{
    is_poe_clipboard_item, parse_poe2_clipboard_any, ParsedClipboardEntry,
};
use exiletome_core::discovery::discover_poe2_paths;
use exiletome_core::english_names::{
    canonicalize_equipped_item_to_english, canonicalize_gem_to_english,
    canonicalize_stash_item_to_english,
};
use exiletome_core::gnome_bridge::detect_gnome_bridge_status;
use exiletome_core::ledger::{CharacterLedger, EvaluatedDrop};
use exiletome_core::models::{
    CaptureMode, CapturedStashItem, DataSource, GearSlot, ItemRarity, LiveCharacterSnapshot,
    RuntimeStatus,
};
use exiletome_core::store::{load_snapshot, PrivateTempImage};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc as std_mpsc, Arc};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::{broadcast, mpsc, oneshot};

enum ClipboardCommand {
    SetText {
        text: String,
        reply: oneshot::Sender<Result<(), String>>,
    },
    GetText {
        reply: oneshot::Sender<Option<String>>,
    },
}

struct DesktopState {
    core: Arc<CoreState>,
    clipboard_tx: std_mpsc::Sender<ClipboardCommand>,
    scan_in_flight: Arc<AtomicBool>,
}

struct ScanInFlightGuard(Arc<AtomicBool>);

impl Drop for ScanInFlightGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Dedicated OS thread holding a single persistent `arboard::Clipboard` instance so that:
/// 1. Linux X11/Wayland clipboard selection ownership survives after `copy_text_to_clipboard`.
/// 2. Background clipboard polling reuses one connection instead of opening a new X11 client every 750ms.
fn spawn_clipboard_worker() -> std_mpsc::Sender<ClipboardCommand> {
    let (tx, rx) = std_mpsc::channel::<ClipboardCommand>();
    let _ = std::thread::Builder::new()
        .name("exiletome-clipboard".to_string())
        .spawn(move || {
            let mut clipboard: Option<arboard::Clipboard> = arboard::Clipboard::new().ok();

            while let Ok(cmd) = rx.recv() {
                match cmd {
                    ClipboardCommand::SetText { text, reply } => {
                        let res = set_clipboard_persistent(&mut clipboard, text);
                        let _ = reply.send(res);
                    }
                    ClipboardCommand::GetText { reply } => {
                        let text = get_clipboard_persistent(&mut clipboard);
                        let _ = reply.send(text);
                    }
                }
            }
        });
    tx
}

fn set_clipboard_persistent(
    clipboard: &mut Option<arboard::Clipboard>,
    text: String,
) -> Result<(), String> {
    if clipboard.is_none() {
        *clipboard = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
    }
    if let Some(cb) = clipboard.as_mut() {
        if cb.set_text(text.clone()).is_ok() {
            return Ok(());
        }
    }
    let mut fresh = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    fresh.set_text(text).map_err(|e| e.to_string())?;
    *clipboard = Some(fresh);
    Ok(())
}

fn get_clipboard_persistent(clipboard: &mut Option<arboard::Clipboard>) -> Option<String> {
    if clipboard.is_none() {
        *clipboard = arboard::Clipboard::new().ok();
    }
    match clipboard.as_mut()?.get_text() {
        Ok(text) => Some(text),
        Err(arboard::Error::ContentNotAvailable) => None,
        Err(_) => {
            *clipboard = arboard::Clipboard::new().ok();
            clipboard.as_mut().and_then(|cb| cb.get_text().ok())
        }
    }
}

async fn run_capture_command(bin: &str, args: &[String]) -> bool {
    let mut cmd = tokio::process::Command::new(bin);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    matches!(
        tokio::time::timeout(Duration::from_secs(10), cmd.status()).await,
        Ok(Ok(status)) if status.success()
    )
}

/// Captures a single passive screenshot to a private RAII temporary PNG file under
/// `~/.exiletome/tmp/` (`0700` dir, `0600` file on Unix; 100% read-only, zero game hooks).
async fn capture_passive_screen_png() -> Result<PrivateTempImage, String> {
    let tmp_guard = PrivateTempImage::allocate_path("png")
        .map_err(|e| format!("Failed creating private temp screenshot directory: {e}"))?;
    let tmp = tmp_guard.path();

    #[cfg(target_os = "linux")]
    {
        // 1. Try Wayland/XDG native tools in order: grim -> spectacle -> gnome-screenshot -> scrot -> ImageMagick import
        let attempts: Vec<(&str, Vec<String>)> = vec![
            ("grim", vec![tmp.to_string_lossy().to_string()]),
            (
                "spectacle",
                vec![
                    "-b".into(),
                    "-n".into(),
                    "-o".into(),
                    tmp.to_string_lossy().to_string(),
                ],
            ),
            (
                "gnome-screenshot",
                vec!["-f".into(), tmp.to_string_lossy().to_string()],
            ),
            ("scrot", vec![tmp.to_string_lossy().to_string()]),
            (
                "import",
                vec![
                    "-window".into(),
                    "root".into(),
                    tmp.to_string_lossy().to_string(),
                ],
            ),
        ];

        for (bin, args) in attempts {
            let ok = run_capture_command(bin, &args).await;
            if ok
                && tmp.is_file()
                && std::fs::metadata(tmp)
                    .map(|m| m.len() > 256)
                    .unwrap_or(false)
            {
                tmp_guard.enforce_file_permissions();
                return Ok(tmp_guard);
            }
            let _ = std::fs::remove_file(tmp);
        }

        // 2. Fallback: GNOME Shell D-Bus Screenshot API (works on GNOME Wayland when enabled)
        let dbus_args: Vec<String> = vec![
            "call".into(),
            "--session".into(),
            "--dest".into(),
            "org.gnome.Shell.Screenshot".into(),
            "--object-path".into(),
            "/org/gnome/Shell/Screenshot".into(),
            "--method".into(),
            "org.gnome.Shell.Screenshot.Screenshot".into(),
            "false".into(),
            "false".into(),
            tmp.to_string_lossy().to_string(),
        ];
        let dbus_ok = run_capture_command("gdbus", &dbus_args).await;
        if dbus_ok
            && tmp.is_file()
            && std::fs::metadata(tmp)
                .map(|m| m.len() > 256)
                .unwrap_or(false)
        {
            tmp_guard.enforce_file_permissions();
            return Ok(tmp_guard);
        }
        let _ = std::fs::remove_file(tmp);

        Err(
            "Passive screen capture is unavailable in this Wayland session (install gnome-screenshot/grim or paste a screenshot with Ctrl+V)."
                .to_string(),
        )
    }

    #[cfg(target_os = "macos")]
    {
        let args = vec!["-x".into(), tmp.to_string_lossy().to_string()];
        let ok = run_capture_command("screencapture", &args).await;
        if ok && tmp.is_file() {
            tmp_guard.enforce_file_permissions();
            return Ok(tmp_guard);
        }
        let _ = std::fs::remove_file(tmp);
        Err("macOS screencapture failed (grant Screen Recording permission to ExileTome).".into())
    }

    #[cfg(target_os = "windows")]
    {
        const PS_CAPTURE_SCRIPT: &str =
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
             $b = [System.Windows.Forms.SystemInformation]::VirtualScreen; \
             $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height; \
             $g = [System.Drawing.Graphics]::FromImage($bmp); \
             $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size); \
             $bmp.Save($env:EXILETOME_CAPTURE_PATH, [System.Drawing.Imaging.ImageFormat]::Png); \
             $g.Dispose(); $bmp.Dispose();";
        let mut cmd = tokio::process::Command::new("powershell");
        cmd.args(["-NoProfile", "-Command", PS_CAPTURE_SCRIPT])
            .env("EXILETOME_CAPTURE_PATH", tmp)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true);
        let ok = matches!(
            tokio::time::timeout(Duration::from_secs(10), cmd.status()).await,
            Ok(Ok(status)) if status.success()
        );
        if ok && tmp.is_file() {
            return Ok(tmp_guard);
        }
        let _ = std::fs::remove_file(tmp);
        Err("Windows passive screen capture failed.".into())
    }
}

/// Optional subtle OS desktop notification (never steals game focus; reaps child asynchronously).
fn send_os_notification(summary: &str, body: &str) {
    #[cfg(target_os = "linux")]
    {
        let summary = summary.to_string();
        let body = body.to_string();
        tauri::async_runtime::spawn(async move {
            let mut cmd = tokio::process::Command::new("notify-send");
            cmd.args(["-a", "ExileTome", "-t", "5000", "--", &summary, &body])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .kill_on_drop(true);
            let _ = tokio::time::timeout(Duration::from_secs(10), cmd.status()).await;
        });
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (summary, body);
    }
}

/// Opens or focuses the compact, semi-transparent, borderless always-on-top Overlay HUD.
/// On Linux GNOME Wayland when the `exiletome-overlay@exiletome` Shell extension is ACTIVE,
/// activates the native `Main.uiGroup` compositor HUD (floats above both Fullscreen & Borderless
/// PoE 2 without stealing focus). Everywhere else (Windows, macOS, X11, KDE, Hyprland, or GNOME
/// before initial relogin), opens Tauri's native RGBA transparent always-on-top window.
async fn open_or_configure_overlay(
    app: &AppHandle,
    core: &Arc<CoreState>,
    mode: &str,
) -> Result<(), String> {
    if mode == "dock" || mode == "second-screen" {
        return open_second_screen_internal(app, core).await;
    }

    *core.overlay_mode.write().await = "overlay".to_string();

    let bridge = tokio::task::spawn_blocking(detect_gnome_bridge_status)
        .await
        .unwrap_or_default();
    *core.gnome_bridge.write().await = bridge.clone();

    if bridge.active {
        // Close any stale fallback Tauri overlay window; GNOME Shell Main.uiGroup renders it directly!
        if let Some(existing) = app.get_webview_window("overlay") {
            let _ = existing.close();
        }
        *core.overlay_open.write().await = true;
        core.emit_status_updated().await;
        return Ok(());
    }

    if let Some(existing) = app.get_webview_window("overlay") {
        let _ = existing.set_always_on_top(true);
        let _ = existing.set_decorations(false);
        let _ = existing.show();
        *core.overlay_open.write().await = true;
        core.emit_status_updated().await;
        return Ok(());
    }

    let builder = WebviewWindowBuilder::new(
        app,
        "overlay",
        WebviewUrl::App("index.html?view=overlay".into()),
    )
    .title("ExileTome Overlay")
    .inner_size(340.0, 250.0)
    .min_inner_size(270.0, 180.0)
    .resizable(true)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .focused(false);

    let win = builder.build().map_err(|e| e.to_string())?;
    let app_on_close = app.clone();
    let core_on_close = Arc::clone(core);
    win.on_window_event(move |ev| {
        if let tauri::WindowEvent::Destroyed = ev {
            let app_inner = app_on_close.clone();
            let core_inner = Arc::clone(&core_on_close);
            tauri::async_runtime::spawn(async move {
                if app_inner.get_webview_window("overlay").is_none()
                    && !core_inner.gnome_bridge.read().await.active
                {
                    *core_inner.overlay_open.write().await = false;
                    core_inner.emit_status_updated().await;
                }
            });
        }
    });

    *core.overlay_open.write().await = true;
    core.emit_status_updated().await;
    Ok(())
}

async fn close_overlay_internal(app: &AppHandle, core: &Arc<CoreState>) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("overlay") {
        existing.close().map_err(|e| e.to_string())?;
    }
    *core.overlay_open.write().await = false;
    core.emit_status_updated().await;
    Ok(())
}

/// Opens or focuses the dedicated, resizable 2nd-Screen Monitor Companion Dashboard window.
/// Unlike the semi-transparent overlay, this is a larger, movable window designed specifically
/// to sit on a second monitor with rich zero-scroll RPG telemetry.
async fn open_second_screen_internal(app: &AppHandle, core: &Arc<CoreState>) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("second-screen") {
        let _ = existing.show();
        let _ = existing.set_focus();
        *core.second_screen_open.write().await = true;
        core.emit_status_updated().await;
        return Ok(());
    }

    let builder = WebviewWindowBuilder::new(
        app,
        "second-screen",
        WebviewUrl::App("index.html?view=second-screen".into()),
    )
    .title("ExileTome — 2nd Screen Companion")
    .inner_size(1060.0, 700.0)
    .min_inner_size(840.0, 560.0)
    .resizable(true)
    .decorations(true)
    .always_on_top(false)
    .focused(true);

    let win = builder.build().map_err(|e| e.to_string())?;
    let app_on_close = app.clone();
    let core_on_close = Arc::clone(core);
    win.on_window_event(move |ev| {
        if let tauri::WindowEvent::Destroyed = ev {
            let app_inner = app_on_close.clone();
            let core_inner = Arc::clone(&core_on_close);
            tauri::async_runtime::spawn(async move {
                if app_inner.get_webview_window("second-screen").is_none() {
                    *core_inner.second_screen_open.write().await = false;
                    core_inner.emit_status_updated().await;
                }
            });
        }
    });

    *core.second_screen_open.write().await = true;
    core.emit_status_updated().await;
    Ok(())
}

async fn close_second_screen_internal(
    app: &AppHandle,
    core: &Arc<CoreState>,
) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("second-screen") {
        existing.close().map_err(|e| e.to_string())?;
    }
    *core.second_screen_open.write().await = false;
    core.emit_status_updated().await;
    Ok(())
}

#[tauri::command]
async fn get_runtime_status(state: State<'_, DesktopState>) -> Result<RuntimeStatus, String> {
    Ok(state.core.runtime_status().await)
}

#[tauri::command]
async fn get_snapshot(state: State<'_, DesktopState>) -> Result<LiveCharacterSnapshot, String> {
    Ok(state.core.snapshot.read().await.clone())
}

#[tauri::command]
async fn get_ledger(state: State<'_, DesktopState>) -> Result<CharacterLedger, String> {
    Ok(state.core.active_ledger().await)
}

#[tauri::command]
async fn get_ai_status(state: State<'_, DesktopState>) -> Result<AiPublicStatus, String> {
    Ok(state.core.ai_config.read().await.public_status())
}

#[tauri::command]
async fn set_clipboard_watcher(
    enabled: bool,
    state: State<'_, DesktopState>,
) -> Result<bool, String> {
    *state.core.clipboard_watcher_enabled.write().await = enabled;
    state.core.emit_status_updated().await;
    Ok(enabled)
}

#[tauri::command]
async fn set_capture_mode(
    mode: CaptureMode,
    state: State<'_, DesktopState>,
) -> Result<CaptureMode, String> {
    *state.core.capture_mode.write().await = mode;
    state.core.emit_status_updated().await;
    Ok(mode)
}

#[tauri::command]
async fn set_active_weapon_set(
    weapon_set: u8,
    state: State<'_, DesktopState>,
) -> Result<u8, String> {
    if weapon_set != 1 && weapon_set != 2 {
        return Err("weapon_set must be 1 or 2.".to_string());
    }
    *state.core.active_weapon_set.write().await = weapon_set;
    state.core.emit_status_updated().await;
    Ok(weapon_set)
}

#[tauri::command]
async fn open_overlay_window(
    mode: String,
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<(), String> {
    open_or_configure_overlay(&app, &state.core, &mode).await
}

#[tauri::command]
async fn close_overlay_window(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<(), String> {
    close_overlay_internal(&app, &state.core).await
}

#[tauri::command]
async fn open_second_screen_window(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<(), String> {
    open_second_screen_internal(&app, &state.core).await
}

#[tauri::command]
async fn close_second_screen_window(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<(), String> {
    close_second_screen_internal(&app, &state.core).await
}

#[tauri::command]
async fn scan_screen_now(state: State<'_, DesktopState>) -> Result<EvaluatedDrop, String> {
    if state
        .scan_in_flight
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("A screen scan is already in progress.".to_string());
    }
    let _scan_guard = ScanInFlightGuard(Arc::clone(&state.scan_in_flight));
    let png = capture_passive_screen_png().await?;
    let res = state.core.evaluate_screen_image(png.path()).await;
    drop(png);
    match res {
        Ok((eval, _)) => {
            if !*state.core.overlay_open.read().await {
                send_os_notification(
                    &format!("{:?}: {}", eval.verdict, eval.item.name),
                    &eval.headline,
                );
            }
            Ok(eval)
        }
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
async fn scan_stash_tab_now(
    drawer_hint: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<serde_json::Value, String> {
    if state
        .scan_in_flight
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("A screen scan is already in progress.".to_string());
    }
    let _scan_guard = ScanInFlightGuard(Arc::clone(&state.scan_in_flight));
    // Give the player a short beat only if invoked directly while window might be minimizing;
    // capture_passive_screen_png is 100% read-only.
    let png = capture_passive_screen_png().await?;
    let res = state
        .core
        .scan_stash_tab_image(png.path(), drawer_hint.as_deref())
        .await;
    drop(png);
    match res {
        Ok((detected_tab, items_count, summary, ledger)) => Ok(serde_json::json!({
            "detected_tab": detected_tab,
            "items_count": items_count,
            "summary": summary,
            "ledger": ledger,
        })),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
async fn scan_skills_screen_now(
    state: State<'_, DesktopState>,
) -> Result<serde_json::Value, String> {
    if state
        .scan_in_flight
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("A screen scan is already in progress.".to_string());
    }
    let _scan_guard = ScanInFlightGuard(Arc::clone(&state.scan_in_flight));
    let png = capture_passive_screen_png().await?;
    let res = state.core.scan_skills_screen_image(png.path()).await;
    drop(png);
    match res {
        Ok((skills_count, summary, snapshot)) => Ok(serde_json::json!({
            "skills_count": skills_count,
            "summary": summary,
            "snapshot": snapshot,
        })),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
async fn sync_client_log_now(
    state: State<'_, DesktopState>,
) -> Result<LiveCharacterSnapshot, String> {
    let (_, snapshot) = state
        .core
        .sync_client_log(true)
        .await
        .map_err(|e| e.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
async fn copy_text_to_clipboard(
    text: String,
    state: State<'_, DesktopState>,
) -> Result<(), String> {
    let (reply_tx, reply_rx) = oneshot::channel();
    state
        .clipboard_tx
        .send(ClipboardCommand::SetText {
            text,
            reply: reply_tx,
        })
        .map_err(|_| "Clipboard worker thread is unavailable".to_string())?;
    reply_rx
        .await
        .map_err(|_| "Clipboard worker dropped reply channel".to_string())?
}

/// Forwards `CoreState` broadcast events to ALL Tauri webview windows (main + overlay HUD).
fn spawn_core_event_bridge(app: AppHandle, core: Arc<CoreState>) {
    let mut rx = core.subscribe_events();
    tauri::async_runtime::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(CoreEvent::SnapshotUpdated(snap)) => {
                    let _ = app.emit("exiletome://snapshot-updated", &snap);
                }
                Ok(CoreEvent::StatusUpdated(status)) => {
                    let _ = app.emit("exiletome://status-updated", &status);
                }
                Ok(CoreEvent::LedgerUpdated(ledger)) => {
                    let _ = app.emit("exiletome://ledger-updated", &ledger);
                }
                Ok(CoreEvent::DropEvaluated(eval)) => {
                    let _ = app.emit("exiletome://drop-evaluated", &eval);
                }
                Ok(CoreEvent::LevelUpAlert(alert)) => {
                    let en_names = core.ai_config.read().await.english_game_names;
                    let next_passive = if en_names {
                        alert
                            .next_passive_en
                            .as_deref()
                            .filter(|s| !s.trim().is_empty())
                            .or(alert.next_passive_pt.as_deref())
                    } else {
                        alert
                            .next_passive_pt
                            .as_deref()
                            .filter(|s| !s.trim().is_empty())
                            .or(alert.next_passive_en.as_deref())
                    };
                    let has_passive = next_passive.is_some();
                    let has_stash_unlocks = !alert.unlocked_stash_items.is_empty();
                    if has_passive || has_stash_unlocks {
                        let title = match alert.level {
                            Some(lvl) if has_stash_unlocks => {
                                format!("Level {lvl} — Stash Unlocked!")
                            }
                            Some(lvl) => format!("Level {lvl} — Next Passive"),
                            None => "New Passive Point!".to_string(),
                        };
                        let mut parts: Vec<String> = Vec::new();
                        if has_stash_unlocks {
                            parts.push(format!("Baú: {}", alert.unlocked_stash_items.join(", ")));
                        }
                        if let Some(next_name) = next_passive {
                            match alert.reason {
                                Some(ref r) => parts.push(format!("{next_name} — {r}")),
                                None => parts.push(next_name.to_string()),
                            }
                        }
                        send_os_notification(&title, &parts.join(" · "));
                    }
                    let _ = app.emit("exiletome://level-up-alert", &alert);
                }
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    let snap = core.snapshot.read().await.clone();
                    let status = core.runtime_status().await;
                    let ledger = core.active_ledger().await;
                    let _ = app.emit("exiletome://snapshot-updated", &snap);
                    let _ = app.emit("exiletome://status-updated", &status);
                    let _ = app.emit("exiletome://ledger-updated", &ledger);
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

fn spawn_local_api_server(core: Arc<CoreState>) {
    tauri::async_runtime::spawn(async move {
        let bind_addr = format!("127.0.0.1:{DEFAULT_API_PORT}");
        tracing::info!("Starting ExileTome embedded Rust API on http://{bind_addr}");
        if let Err(e) = serve_local_api(&bind_addr, core).await {
            tracing::error!("Embedded API server error on {bind_addr}: {e}");
        }
    });
}

fn spawn_client_log_watcher(core: Arc<CoreState>) {
    tauri::async_runtime::spawn(async move {
        let Some(log_path_str) = core.paths.read().await.client_log_path.clone() else {
            tracing::warn!("Client.txt not found; real-time log watcher inactive");
            return;
        };
        let log_path = PathBuf::from(&log_path_str);

        if let Err(e) = core.sync_client_log(true).await {
            tracing::warn!("Initial Client.txt sync failed: {e}");
        }

        let (tx, mut rx) = mpsc::channel::<()>(16);
        let watched_dir = log_path
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| log_path.clone());
        let watched_name = log_path.file_name().map(|s| s.to_os_string());

        let watcher_res: notify::Result<RecommendedWatcher> =
            notify::recommended_watcher(move |res: notify::Result<Event>| {
                if let Ok(event) = res {
                    let touches_client = event
                        .paths
                        .iter()
                        .any(|p| p.file_name().map(|n| n.to_os_string()) == watched_name);
                    if touches_client {
                        let _ = tx.try_send(());
                    }
                }
            });

        let Ok(mut watcher) = watcher_res else {
            tracing::error!("Could not initialize filesystem watcher");
            return;
        };

        if watcher
            .watch(&watched_dir, RecursiveMode::NonRecursive)
            .is_err()
        {
            tracing::error!("Failed watching {}", watched_dir.display());
            return;
        }

        *core.log_watcher_active.write().await = true;
        core.emit_status_updated().await;

        while rx.recv().await.is_some() {
            tokio::time::sleep(Duration::from_millis(450)).await;
            while rx.try_recv().is_ok() {}

            if let Err(e) = core.sync_client_log(false).await {
                tracing::warn!("Incremental Client.txt sync failed: {e}");
            }
        }
        drop(watcher);
    });
}

/// Native always-on passive Clipboard Watcher: detects user-initiated Ctrl+C PoE 2 Equipment,
/// Gems, Jewels, Charms, and all other items at 350ms cadence and dispatches rapid consecutive
/// copies (`Ctrl+C, Ctrl+C, Ctrl+C`) into the parallel Triage worker pool without blocking.
/// Never sends any synthetic keys or automates gameplay (100% GGG ToS compliant).
fn spawn_clipboard_watcher(
    app: AppHandle,
    core: Arc<CoreState>,
    clipboard_tx: std_mpsc::Sender<ClipboardCommand>,
) {
    tauri::async_runtime::spawn(async move {
        // Seed `last_seen` with whatever is already in the clipboard at startup so a stale PoE 2
        // item present on launch never triggers an unsolicited AI triage evaluation.
        let mut last_seen = {
            let (reply_tx, reply_rx) = oneshot::channel();
            if clipboard_tx
                .send(ClipboardCommand::GetText { reply: reply_tx })
                .is_err()
            {
                return;
            }
            reply_rx.await.ok().flatten().unwrap_or_default()
        };
        loop {
            tokio::time::sleep(Duration::from_millis(350)).await;
            let enabled = *core.clipboard_watcher_enabled.read().await;
            if !enabled {
                continue;
            }

            let (reply_tx, reply_rx) = oneshot::channel();
            if clipboard_tx
                .send(ClipboardCommand::GetText { reply: reply_tx })
                .is_err()
            {
                break;
            }
            let clip_text = reply_rx.await.ok().flatten();

            let Some(text) = clip_text else {
                continue;
            };
            if text == last_seen || !is_poe_clipboard_item(&text) {
                continue;
            }
            last_seen = text.clone();

            let Ok(parsed) = parse_poe2_clipboard_any(&text, None) else {
                continue;
            };
            let mode = *core.capture_mode.read().await;

            if mode == CaptureMode::Stash {
                let (kind, name, _ledger) = core.capture_parsed_into_stash(parsed, None).await;
                let _ = app.emit(
                    "exiletome://clipboard-captured",
                    serde_json::json!({ "slot": "Stash", "kind": kind, "name": name }),
                );
                continue;
            }

            if mode == CaptureMode::Evaluate {
                let en_names = core.ai_config.read().await.english_game_names;
                let mut stash_item = match parsed {
                    ParsedClipboardEntry::Equipment(eq) => CapturedStashItem::from_equipped(
                        format!("eq-{:08x}", rand::random::<u32>()),
                        &eq,
                    ),
                    ParsedClipboardEntry::Gem(gem) => CapturedStashItem {
                        id: gem.id.clone(),
                        category: "gem".to_string(),
                        slot: GearSlot::Unknown,
                        item_class: gem.item_class.clone(),
                        rarity: ItemRarity::Gem,
                        name: gem.name.clone(),
                        base_type: gem.kind.clone(),
                        item_level: gem.level,
                        quality: gem.quality,
                        sockets: None,
                        requirements: gem.requirements.clone(),
                        implicits: gem.tags.clone(),
                        explicits: gem.mods.clone(),
                        runes_and_enchants: Vec::new(),
                        raw_text: gem.raw_text.clone(),
                        source: DataSource::Clipboard,
                        captured_at: gem.captured_at,
                    },
                    ParsedClipboardEntry::Other(other) => other,
                };
                if en_names {
                    canonicalize_stash_item_to_english(&mut stash_item);
                }

                let item_name = stash_item.name.clone();
                let _ = app.emit(
                    "exiletome://evaluating-drop",
                    serde_json::json!({ "name": item_name, "category": stash_item.category }),
                );

                let core_eval = Arc::clone(&core);
                let app_eval = app.clone();
                tauri::async_runtime::spawn(async move {
                    match core_eval.evaluate_stash_item(stash_item).await {
                        Ok((eval, _)) => {
                            if !*core_eval.overlay_open.read().await {
                                send_os_notification(
                                    &format!("{:?}: {}", eval.verdict, eval.item.name),
                                    &eval.headline,
                                );
                            }
                        }
                        Err(e) => {
                            let _ = app_eval.emit(
                                "exiletome://ai-error",
                                serde_json::json!({ "error": e.to_string() }),
                            );
                        }
                    }
                });
                continue;
            }

            // Update Equipment Mode: capture Equipment (incl. multi-Charms & Jewels) + Gems cleanly
            let en_names = core.ai_config.read().await.english_game_names;
            let active_ws = *core.active_weapon_set.read().await;
            match parsed {
                ParsedClipboardEntry::Equipment(mut item) => {
                    if en_names {
                        canonicalize_equipped_item_to_english(&mut item);
                    }
                    let item_name = item.name.clone();
                    let slot_key = {
                        let mut snap = core.snapshot.write().await;
                        CoreState::place_equipped_item_with_set(&mut snap, item, None, active_ws)
                    };

                    let _ = core.persist_and_emit_snapshot().await;
                    let _ = core.refresh_stash_alerts().await;
                    let _ = app.emit(
                        "exiletome://clipboard-captured",
                        serde_json::json!({
                            "slot": slot_key,
                            "name": item_name,
                            "weapon_set": active_ws,
                        }),
                    );
                }
                ParsedClipboardEntry::Gem(mut gem) => {
                    if en_names {
                        canonicalize_gem_to_english(&mut gem);
                    }
                    let gem_name = gem.name.clone();
                    let link_slot = {
                        let mut snap = core.snapshot.write().await;
                        let mut active_skill = core.active_skill_group.write().await;
                        CoreState::upsert_skill_gem_with_linking(
                            &mut snap,
                            gem,
                            &mut active_skill,
                            None,
                        )
                    };
                    let _ = core.persist_and_emit_snapshot().await;
                    let _ = core.refresh_stash_alerts().await;
                    core.emit_status_updated().await;
                    let _ = app.emit(
                        "exiletome://clipboard-captured",
                        serde_json::json!({ "slot": link_slot, "name": gem_name }),
                    );
                }
                ParsedClipboardEntry::Other(other) => {
                    let ai_ready = core.ai_config.read().await.public_status().configured;
                    if ai_ready {
                        let core_eval = Arc::clone(&core);
                        let app_eval = app.clone();
                        let _ = app.emit(
                            "exiletome://evaluating-drop",
                            serde_json::json!({ "name": other.name, "category": other.category }),
                        );
                        tauri::async_runtime::spawn(async move {
                            if let Err(e) = core_eval.evaluate_stash_item(other).await {
                                let _ = app_eval.emit(
                                    "exiletome://ai-error",
                                    serde_json::json!({ "error": e.to_string() }),
                                );
                            }
                        });
                    }
                }
            }
        }
    });
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct GamepadButtonState {
    buttons: [bool; 32],
    prev_scan_chord: bool,
    prev_overlay_chord: bool,
    prev_second_screen_chord: bool,
}

#[cfg(target_os = "linux")]
impl GamepadButtonState {
    /// Parses an 8-byte Linux `js_event` (`u32 time, i16 value, u8 type, u8 number`) and
    /// returns `(scan_chord_rising, overlay_chord_rising, second_screen_chord_rising)` for this device.
    fn process_event(&mut self, buf: &[u8; 8]) -> (bool, bool, bool) {
        let value = i16::from_le_bytes([buf[4], buf[5]]);
        let is_init = (buf[6] & 0x80) != 0;
        let ev_type = buf[6] & !0x80;
        let number = buf[7] as usize;
        if ev_type != 1 || number >= self.buttons.len() {
            return (false, false, false);
        }

        self.buttons[number] = value != 0;
        let scan_chord_held = self.buttons[4] && self.buttons[5] && self.buttons[3];
        let overlay_chord_held = self.buttons[4] && self.buttons[5] && self.buttons[2];
        let second_screen_chord_held = self.buttons[4] && self.buttons[5] && self.buttons[1];

        if is_init {
            self.prev_scan_chord = scan_chord_held;
            self.prev_overlay_chord = overlay_chord_held;
            self.prev_second_screen_chord = second_screen_chord_held;
            return (false, false, false);
        }

        let scan_rising = scan_chord_held && !self.prev_scan_chord;
        let overlay_rising = overlay_chord_held && !self.prev_overlay_chord;
        let second_rising = second_screen_chord_held && !self.prev_second_screen_chord;
        self.prev_scan_chord = scan_chord_held;
        self.prev_overlay_chord = overlay_chord_held;
        self.prev_second_screen_chord = second_screen_chord_held;
        (scan_rising, overlay_rising, second_rising)
    }
}

#[cfg(target_os = "linux")]
struct LinuxGamepadSlot {
    file: std::fs::File,
    state: GamepadButtonState,
}

#[cfg(target_os = "linux")]
fn open_gamepad_nonblocking(idx: usize) -> Option<LinuxGamepadSlot> {
    use std::os::unix::fs::OpenOptionsExt;

    #[cfg(any(target_arch = "mips", target_arch = "mips64"))]
    const O_NONBLOCK: i32 = 0x0080;
    #[cfg(any(target_arch = "sparc", target_arch = "sparc64"))]
    const O_NONBLOCK: i32 = 0x4000;
    #[cfg(not(any(
        target_arch = "mips",
        target_arch = "mips64",
        target_arch = "sparc",
        target_arch = "sparc64"
    )))]
    const O_NONBLOCK: i32 = 0o4000;

    let path = format!("/dev/input/js{idx}");
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NONBLOCK)
        .open(&path)
        .ok()?;
    Some(LinuxGamepadSlot {
        file,
        state: GamepadButtonState::default(),
    })
}

/// Strictly read-only background Gamepad Chord Listener (Linux `/dev/input/js0..js3`, zero C deps,
/// zero game input injection). Supports couch/Sunshine controller play:
/// - `LB + RB + Y/Triangle` (buttons 4 + 5 + 3): Passive Screen Scan via AI Vision
/// - `LB + RB + X/Square` (buttons 4 + 5 + 2): Toggle Overlay HUD window
fn spawn_gamepad_chord_listener(
    app: AppHandle,
    core: Arc<CoreState>,
    scan_in_flight: Arc<AtomicBool>,
) {
    #[cfg(target_os = "linux")]
    {
        let _ = std::thread::Builder::new()
            .name("exiletome-gamepad".to_string())
            .spawn(move || {
                use std::io::{ErrorKind, Read};
                use std::time::Instant;

                const MAX_GAMEPAD_SLOTS: usize = 4;
                const MAX_EVENTS_PER_TICK: usize = 128;

                let mut slots: [Option<LinuxGamepadSlot>; MAX_GAMEPAD_SLOTS] =
                    std::array::from_fn(|_| None);
                let mut was_connected = false;
                let mut last_scan: Option<Instant> = None;
                let mut last_toggle: Option<Instant> = None;
                let mut last_second_toggle: Option<Instant> = None;
                let mut last_rescan: Option<Instant> = None;

                loop {
                    if last_rescan.is_none_or(|t| t.elapsed() >= Duration::from_secs(2)) {
                        last_rescan = Some(Instant::now());
                        for (idx, slot) in slots.iter_mut().enumerate() {
                            if slot.is_none() {
                                *slot = open_gamepad_nonblocking(idx);
                            }
                        }
                    }

                    for slot in &mut slots {
                        let Some(dev) = slot.as_mut() else {
                            continue;
                        };

                        let mut disconnected = false;
                        let mut buf = [0u8; 8];
                        for _ in 0..MAX_EVENTS_PER_TICK {
                            match dev.file.read(&mut buf) {
                                Ok(8) => {
                                    let (scan_rising, toggle_rising, second_rising) =
                                        dev.state.process_event(&buf);

                                    // LB (4) + RB (5) + Y/Triangle (3) => Passive Screen Scan
                                    if scan_rising
                                        && last_scan.is_none_or(|t| {
                                            t.elapsed() >= Duration::from_millis(2500)
                                        })
                                        && scan_in_flight
                                            .compare_exchange(
                                                false,
                                                true,
                                                Ordering::AcqRel,
                                                Ordering::Acquire,
                                            )
                                            .is_ok()
                                    {
                                        last_scan = Some(Instant::now());
                                        let app_scan = app.clone();
                                        let core_scan = Arc::clone(&core);
                                        let scan_guard =
                                            ScanInFlightGuard(Arc::clone(&scan_in_flight));
                                        tauri::async_runtime::spawn(async move {
                                            let _scan_guard = scan_guard;
                                            let _ = app_scan.emit(
                                                "exiletome://evaluating-drop",
                                                serde_json::json!({ "name": "Screen Scan", "category": "vision" }),
                                            );
                                            match capture_passive_screen_png().await {
                                                Ok(png) => {
                                                    let res = core_scan
                                                        .evaluate_screen_image(png.path())
                                                        .await;
                                                    drop(png);
                                                    match res {
                                                        Ok((eval, _)) => {
                                                            if !*core_scan
                                                                .overlay_open
                                                                .read()
                                                                .await
                                                            {
                                                                send_os_notification(
                                                                    &format!(
                                                                        "{:?}: {}",
                                                                        eval.verdict,
                                                                        eval.item.name
                                                                    ),
                                                                    &eval.headline,
                                                                );
                                                            }
                                                        }
                                                        Err(e) => {
                                                            let _ = app_scan.emit(
                                                                "exiletome://ai-error",
                                                                serde_json::json!({ "error": e.to_string() }),
                                                            );
                                                        }
                                                    }
                                                }
                                                Err(e) => {
                                                    let _ = app_scan.emit(
                                                        "exiletome://ai-error",
                                                        serde_json::json!({ "error": e }),
                                                    );
                                                }
                                            }
                                        });
                                    }

                                    // LB (4) + RB (5) + X/Square (2) => Toggle Semi-Transparent Overlay HUD
                                    if toggle_rising
                                        && last_toggle.is_none_or(|t| {
                                            t.elapsed() >= Duration::from_millis(900)
                                        })
                                    {
                                        last_toggle = Some(Instant::now());
                                        let app_ov = app.clone();
                                        let core_ov = Arc::clone(&core);
                                        tauri::async_runtime::spawn(async move {
                                            let is_open = *core_ov.overlay_open.read().await;
                                            if is_open {
                                                let _ =
                                                    close_overlay_internal(&app_ov, &core_ov).await;
                                            } else {
                                                let _ = open_or_configure_overlay(
                                                    &app_ov, &core_ov, "overlay",
                                                )
                                                .await;
                                            }
                                        });
                                    }

                                    // LB (4) + RB (5) + B/Circle (1) => Toggle 2nd-Screen Monitor Window
                                    if second_rising
                                        && last_second_toggle.is_none_or(|t| {
                                            t.elapsed() >= Duration::from_millis(900)
                                        })
                                    {
                                        last_second_toggle = Some(Instant::now());
                                        let app_ss = app.clone();
                                        let core_ss = Arc::clone(&core);
                                        tauri::async_runtime::spawn(async move {
                                            let is_open = *core_ss.second_screen_open.read().await;
                                            if is_open {
                                                let _ =
                                                    close_second_screen_internal(&app_ss, &core_ss)
                                                        .await;
                                            } else {
                                                let _ =
                                                    open_second_screen_internal(&app_ss, &core_ss)
                                                        .await;
                                            }
                                        });
                                    }
                                }
                                Ok(0) => {
                                    disconnected = true;
                                    break;
                                }
                                Ok(_) => break,
                                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                                Err(_) => {
                                    disconnected = true;
                                    break;
                                }
                            }
                        }

                        if disconnected {
                            *slot = None;
                        }
                    }

                    let any_connected = slots.iter().any(Option::is_some);
                    if any_connected != was_connected {
                        was_connected = any_connected;
                        let core_c = Arc::clone(&core);
                        tauri::async_runtime::spawn(async move {
                            *core_c.gamepad_connected.write().await = any_connected;
                            core_c.emit_status_updated().await;
                        });
                    }

                    if any_connected {
                        std::thread::sleep(Duration::from_millis(25));
                    } else {
                        std::thread::sleep(Duration::from_secs(2));
                        last_rescan = None;
                    }
                }
            });
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, core, scan_in_flight);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt::init();

    let paths = discover_poe2_paths();
    let initial_snapshot = load_snapshot(std::path::Path::new(&paths.snapshot_file_path));
    let api_url = format!("http://127.0.0.1:{DEFAULT_API_PORT}");
    let core = CoreState::new(initial_snapshot, paths, api_url, "loopback".to_string());
    let clipboard_tx = spawn_clipboard_worker();
    let scan_in_flight = Arc::new(AtomicBool::new(false));

    let core_for_setup = Arc::clone(&core);
    let clipboard_tx_for_setup = clipboard_tx.clone();
    let scan_in_flight_for_setup = Arc::clone(&scan_in_flight);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(DesktopState {
            core,
            clipboard_tx,
            scan_in_flight,
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            spawn_core_event_bridge(handle.clone(), Arc::clone(&core_for_setup));
            spawn_local_api_server(Arc::clone(&core_for_setup));
            spawn_client_log_watcher(Arc::clone(&core_for_setup));
            spawn_clipboard_watcher(
                handle.clone(),
                Arc::clone(&core_for_setup),
                clipboard_tx_for_setup,
            );
            spawn_gamepad_chord_listener(
                handle.clone(),
                Arc::clone(&core_for_setup),
                scan_in_flight_for_setup,
            );
            // Periodic 45s sweeper so untouched Triage drops auto-hide cleanly after 5 minutes
            let core_sweeper = Arc::clone(&core_for_setup);
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(45)).await;
                    let _ = core_sweeper.active_ledger().await;
                }
            });

            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("ExileTome — PoE 2 AI Build Strategist");
                let app_on_main_close = handle;
                window.on_window_event(move |ev| {
                    if matches!(
                        ev,
                        tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed
                    ) {
                        if let Some(overlay) = app_on_main_close.get_webview_window("overlay") {
                            let _ = overlay.close();
                        }
                        if let Some(second) = app_on_main_close.get_webview_window("second-screen")
                        {
                            let _ = second.close();
                        }
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_runtime_status,
            get_snapshot,
            get_ledger,
            get_ai_status,
            set_clipboard_watcher,
            set_capture_mode,
            set_active_weapon_set,
            open_overlay_window,
            close_overlay_window,
            open_second_screen_window,
            close_second_screen_window,
            scan_screen_now,
            scan_stash_tab_now,
            scan_skills_screen_now,
            sync_client_log_now,
            copy_text_to_clipboard,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ExileTome desktop application");
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::GamepadButtonState;

    fn js_button_event(number: u8, pressed: bool, is_init: bool) -> [u8; 8] {
        let value: i16 = if pressed { 1 } else { 0 };
        let value_bytes = value.to_le_bytes();
        let ev_type = if is_init { 0x81 } else { 0x01 };
        [0, 0, 0, 0, value_bytes[0], value_bytes[1], ev_type, number]
    }

    #[test]
    fn gamepad_button_state_isolates_devices_and_detects_rising_chords() {
        let mut dev0 = GamepadButtonState::default();
        let mut dev1 = GamepadButtonState::default();

        // Init events holding LB+RB+Y must NOT fire a chord
        assert_eq!(
            dev0.process_event(&js_button_event(4, true, true)),
            (false, false, false)
        );
        assert_eq!(
            dev0.process_event(&js_button_event(5, true, true)),
            (false, false, false)
        );
        assert_eq!(
            dev0.process_event(&js_button_event(3, true, true)),
            (false, false, false)
        );

        // dev0 holding LB+RB must NOT cause dev1 pressing Y to trigger scan
        assert_eq!(
            dev1.process_event(&js_button_event(3, true, false)),
            (false, false, false)
        );
        assert_eq!(
            dev1.process_event(&js_button_event(3, false, false)),
            (false, false, false)
        );

        // dev1 pressing LB + RB + Y triggers scan once on rising edge
        assert_eq!(
            dev1.process_event(&js_button_event(4, true, false)),
            (false, false, false)
        );
        assert_eq!(
            dev1.process_event(&js_button_event(5, true, false)),
            (false, false, false)
        );
        assert_eq!(
            dev1.process_event(&js_button_event(3, true, false)),
            (true, false, false)
        );
        // Unrelated button while chord held must not re-fire
        assert_eq!(
            dev1.process_event(&js_button_event(0, true, false)),
            (false, false, false)
        );
        // Pressing X while LB+RB held triggers overlay toggle chord once on rising edge
        assert_eq!(
            dev1.process_event(&js_button_event(2, true, false)),
            (false, true, false)
        );
        assert_eq!(
            dev1.process_event(&js_button_event(2, false, false)),
            (false, false, false)
        );
        // Pressing B while LB+RB held triggers 2nd-screen toggle chord once on rising edge
        assert_eq!(
            dev1.process_event(&js_button_event(1, true, false)),
            (false, false, true)
        );
        assert_eq!(
            dev1.process_event(&js_button_event(1, false, false)),
            (false, false, false)
        );
    }
}
