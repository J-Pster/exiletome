use chrono::Utc;
use exiletome_core::api::{serve_local_api, CoreEvent, CoreState, DEFAULT_API_PORT};
use exiletome_core::clipboard::{
    is_equippable_item, is_poe_clipboard_item, parse_poe2_clipboard_item,
};
use exiletome_core::discovery::discover_poe2_paths;
use exiletome_core::models::{DataSource, GearSlot, LiveCharacterSnapshot, RuntimeStatus};
use exiletome_core::store::load_snapshot;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::PathBuf;
use std::sync::{mpsc as std_mpsc, Arc};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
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
    // Display connection may have reset; recreate persistent handle once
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

#[tauri::command]
async fn get_runtime_status(state: State<'_, DesktopState>) -> Result<RuntimeStatus, String> {
    Ok(state.core.runtime_status().await)
}

#[tauri::command]
async fn get_snapshot(state: State<'_, DesktopState>) -> Result<LiveCharacterSnapshot, String> {
    Ok(state.core.snapshot.read().await.clone())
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

/// Forwards `CoreState` broadcast events (from HTTP endpoints, OAuth callback, and watchers)
/// to the Tauri webview so UI status and snapshot stay synchronized in real time.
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
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    let snap = core.snapshot.read().await.clone();
                    let status = core.runtime_status().await;
                    let _ = app.emit("exiletome://snapshot-updated", &snap);
                    let _ = app.emit("exiletome://status-updated", &status);
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

/// Starts the embedded Axum Local API server (`127.0.0.1:48721` by default).
fn spawn_local_api_server(core: Arc<CoreState>) {
    tauri::async_runtime::spawn(async move {
        let bind_addr = format!("127.0.0.1:{DEFAULT_API_PORT}");
        tracing::info!("Starting ExileTome embedded Rust API on http://{bind_addr}");
        if let Err(e) = serve_local_api(&bind_addr, core).await {
            tracing::error!("Embedded API server error on {bind_addr}: {e}");
        }
    });
}

/// Starts a real-time filesystem watcher on Path of Exile 2's `Client.txt` (strictly read-only),
/// using incremental tailing off the Tokio executor.
fn spawn_client_log_watcher(core: Arc<CoreState>) {
    tauri::async_runtime::spawn(async move {
        let Some(log_path_str) = core.paths.read().await.client_log_path.clone() else {
            tracing::warn!("Client.txt not found; real-time log watcher inactive");
            return;
        };
        let log_path = PathBuf::from(&log_path_str);

        // Perform initial full scan on boot (in spawn_blocking, off-lock)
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

        // Debounce rapid log bursts and incrementally tail only newly appended bytes
        while rx.recv().await.is_some() {
            tokio::time::sleep(Duration::from_millis(450)).await;
            while rx.try_recv().is_ok() {}

            if let Err(e) = core.sync_client_log(false).await {
                tracing::warn!("Incremental Client.txt sync failed: {e}");
            }
        }
        // Keep watcher alive until loop terminates
        drop(watcher);
    });
}

/// Optional opt-in passive Clipboard Watcher: detects user-initiated Ctrl+C PoE 2 equippable items.
/// Never sends any synthetic keys or automates gameplay (100% GGG ToS compliant).
fn spawn_clipboard_watcher(
    app: AppHandle,
    core: Arc<CoreState>,
    clipboard_tx: std_mpsc::Sender<ClipboardCommand>,
) {
    tauri::async_runtime::spawn(async move {
        let mut last_seen = String::new();
        loop {
            tokio::time::sleep(Duration::from_millis(750)).await;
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

            if let Ok(mut item) = parse_poe2_clipboard_item(&text, None) {
                // Ignore non-equippable items (Currency, Gems, Waystones, Unknown slots)
                if !is_equippable_item(&item) {
                    continue;
                }

                let (slot_key, item_name) = {
                    let mut snap = core.snapshot.write().await;
                    if item.slot == GearSlot::Ring1 {
                        if let Some(existing) = snap.equipped_items.get("Ring1") {
                            if existing.name != item.name {
                                item.slot = GearSlot::Ring2;
                            }
                        }
                    }
                    let slot_key = item.slot.as_key().to_string();
                    let item_name = item.name.clone();
                    snap.equipped_items.insert(slot_key.clone(), item);
                    snap.record_source(DataSource::Clipboard);
                    snap.updated_at = Utc::now();
                    (slot_key, item_name)
                };

                let _ = core.persist_and_emit_snapshot().await;
                let _ = app.emit(
                    "exiletome://clipboard-captured",
                    serde_json::json!({ "slot": slot_key, "name": item_name }),
                );
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt::init();

    let paths = discover_poe2_paths();
    let initial_snapshot = load_snapshot(std::path::Path::new(&paths.snapshot_file_path));
    let api_url = format!("http://127.0.0.1:{DEFAULT_API_PORT}");
    let core = CoreState::new(initial_snapshot, paths, api_url, "loopback".to_string());
    let clipboard_tx = spawn_clipboard_worker();

    let core_for_setup = Arc::clone(&core);
    let clipboard_tx_for_setup = clipboard_tx.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(DesktopState { core, clipboard_tx })
        .setup(move |app| {
            let handle = app.handle().clone();
            spawn_core_event_bridge(handle.clone(), Arc::clone(&core_for_setup));
            spawn_local_api_server(Arc::clone(&core_for_setup));
            spawn_client_log_watcher(Arc::clone(&core_for_setup));
            spawn_clipboard_watcher(handle, Arc::clone(&core_for_setup), clipboard_tx_for_setup);

            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("ExileTome — Path of Exile 2 Companion");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_runtime_status,
            get_snapshot,
            set_clipboard_watcher,
            sync_client_log_now,
            copy_text_to_clipboard,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ExileTome desktop application");
}
