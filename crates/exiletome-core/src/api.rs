use crate::ai::{
    launch_cli_login, load_ai_config, run_ai_evaluate_drop, run_ai_vision_scan,
    run_strategist_chat, save_ai_config_atomic, test_ai_connection, AiConfig, AiConfigUpdate,
    AiProviderKind,
};
use crate::build_planner::{
    build_file_from_snapshot, export_build_planner_file, list_build_planner_files,
};
use crate::client_log::{apply_parsed_client_log, read_client_log_incremental, ClientLogCursor};
use crate::clipboard::{parse_poe2_clipboard_any, ParsedClipboardEntry};
use crate::ledger::{
    apply_ledger_patch, load_ledger_store, push_chat_turn, push_triage_drop,
    reconcile_ledger_with_snapshot, save_ledger_store_atomic, CharacterLedger, ChatTurn,
    EvaluatedDrop, LedgerStore,
};
use crate::models::{
    CaptureMode, CapturedGem, CapturedStashItem, DataSource, DiscoveredPaths, GearSlot,
    LiveCharacterSnapshot, OAuthConfigState, RuntimeStatus,
};
use crate::oauth::{
    apply_ggg_character_detail, build_pkce_authorization, exchange_authorization_code,
    fetch_poe2_character_detail, fetch_poe2_characters, ggg_registration_email_template,
    PkceAuthorization,
};
use crate::store::{save_snapshot_atomic, PrivateTempImage};
use axum::extract::{DefaultBodyLimit, Path as AxumPath, Query, Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::{broadcast, Mutex, RwLock};
use tower_http::cors::{AllowOrigin, CorsLayer};

pub const DEFAULT_API_PORT: u16 = 48721;
const MAX_API_BODY_BYTES: usize = 512 * 1024;
const MAX_VISION_BODY_BYTES: usize = 12 * 1024 * 1024; // allows up to 8 MiB base64 PNG vision uploads
const MAX_LEDGER_CHAT_MESSAGE_BYTES: usize = 16 * 1024;

const TRUSTED_ORIGINS: &[&str] = &[
    "tauri://localhost",
    "https://tauri.localhost",
    "http://tauri.localhost",
    "http://localhost:1420",
    "http://127.0.0.1:1420",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelUpAlertPayload {
    pub level: Option<u32>,
    pub quest_passives: u32,
    pub next_passive_pt: Option<String>,
    pub next_passive_en: Option<String>,
    pub reason: Option<String>,
}

/// Broadcast events emitted by `CoreState` whenever HTTP or watcher mutations change
/// live character state, Ledger memory, evaluations, or runtime status.
#[derive(Debug, Clone)]
pub enum CoreEvent {
    SnapshotUpdated(LiveCharacterSnapshot),
    StatusUpdated(RuntimeStatus),
    LedgerUpdated(CharacterLedger),
    DropEvaluated(EvaluatedDrop),
    LevelUpAlert(LevelUpAlertPayload),
}

#[derive(Debug, thiserror::Error)]
pub enum ClientLogSyncError {
    #[error("Client.txt path not discovered. Set EXILETOME_CLIENT_LOG or launch Path of Exile 2.")]
    NotDiscovered,
    #[error("Failed reading Client.txt: {0}")]
    Io(#[from] std::io::Error),
    #[error("Background read task failed: {0}")]
    TaskJoin(String),
}

pub struct CoreState {
    pub snapshot: RwLock<LiveCharacterSnapshot>,
    pub ledger_store: RwLock<LedgerStore>,
    pub ai_config: RwLock<AiConfig>,
    pub paths: RwLock<DiscoveredPaths>,
    pub api_url: String,
    pub bind_mode: RwLock<String>,
    pub api_listening: RwLock<bool>,
    pub api_error: RwLock<Option<String>>,
    pub clipboard_watcher_enabled: RwLock<bool>,
    pub capture_mode: RwLock<CaptureMode>,
    pub log_watcher_active: RwLock<bool>,
    pub overlay_open: RwLock<bool>,
    pub overlay_mode: RwLock<String>,
    pub second_screen_open: RwLock<bool>,
    pub gamepad_connected: RwLock<bool>,
    pub oauth_client_id: RwLock<Option<String>>,
    pub oauth_contact_email: RwLock<String>,
    pub oauth_access_token: RwLock<Option<String>>,
    pub pending_pkce: RwLock<Option<PkceAuthorization>>,
    persist_lock: Mutex<()>,
    ledger_persist_lock: Mutex<()>,
    ai_config_persist_lock: Mutex<()>,
    client_log_cursor: Mutex<ClientLogCursor>,
    events: broadcast::Sender<CoreEvent>,
}

impl CoreState {
    pub fn new(
        initial_snapshot: LiveCharacterSnapshot,
        mut paths: DiscoveredPaths,
        api_url: String,
        bind_mode: String,
    ) -> Arc<Self> {
        let base_dir = PathBuf::from(&paths.snapshot_file_path)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        if paths.ledger_file_path.is_empty() {
            paths.ledger_file_path = base_dir.join("ledger.json").to_string_lossy().to_string();
        }
        if paths.ai_config_path.is_empty() {
            paths.ai_config_path = base_dir
                .join("ai-config.json")
                .to_string_lossy()
                .to_string();
        }

        let initial_ledger = load_ledger_store(Path::new(&paths.ledger_file_path));
        let initial_ai = load_ai_config(Path::new(&paths.ai_config_path));
        let (events, _) = broadcast::channel(128);

        Arc::new(Self {
            snapshot: RwLock::new(initial_snapshot),
            ledger_store: RwLock::new(initial_ledger),
            ai_config: RwLock::new(initial_ai),
            paths: RwLock::new(paths),
            api_url,
            bind_mode: RwLock::new(bind_mode),
            api_listening: RwLock::new(false),
            api_error: RwLock::new(None),
            clipboard_watcher_enabled: RwLock::new(false),
            capture_mode: RwLock::new(CaptureMode::Equip),
            log_watcher_active: RwLock::new(false),
            overlay_open: RwLock::new(false),
            overlay_mode: RwLock::new("overlay".to_string()),
            second_screen_open: RwLock::new(false),
            gamepad_connected: RwLock::new(false),
            oauth_client_id: RwLock::new(std::env::var("EXILETOME_GGG_CLIENT_ID").ok()),
            oauth_contact_email: RwLock::new(
                std::env::var("EXILETOME_CONTACT_EMAIL")
                    .unwrap_or_else(|_| "dev@exiletome.local".to_string()),
            ),
            oauth_access_token: RwLock::new(None),
            pending_pkce: RwLock::new(None),
            persist_lock: Mutex::new(()),
            ledger_persist_lock: Mutex::new(()),
            ai_config_persist_lock: Mutex::new(()),
            client_log_cursor: Mutex::new(ClientLogCursor::default()),
            events,
        })
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<CoreEvent> {
        self.events.subscribe()
    }

    pub fn emit_snapshot_updated(&self, snapshot: LiveCharacterSnapshot) {
        let _ = self.events.send(CoreEvent::SnapshotUpdated(snapshot));
    }

    pub fn emit_ledger_updated(&self, ledger: CharacterLedger) {
        let _ = self.events.send(CoreEvent::LedgerUpdated(ledger));
    }

    pub fn emit_drop_evaluated(&self, eval: EvaluatedDrop) {
        let _ = self.events.send(CoreEvent::DropEvaluated(eval));
    }

    pub fn emit_level_up_alert(&self, payload: LevelUpAlertPayload) {
        let _ = self.events.send(CoreEvent::LevelUpAlert(payload));
    }

    pub async fn emit_status_updated(&self) {
        let status = self.runtime_status().await;
        let _ = self.events.send(CoreEvent::StatusUpdated(status));
    }

    async fn persist_snapshot_locked(&self) -> LiveCharacterSnapshot {
        let snap = self.snapshot.read().await.clone();
        let snap_for_disk = snap.clone();
        let path = PathBuf::from(self.paths.read().await.snapshot_file_path.clone());
        let path_for_log = path.clone();

        match tokio::task::spawn_blocking(move || save_snapshot_atomic(&path, &snap_for_disk)).await
        {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                tracing::error!(
                    "Failed to persist snapshot to {}: {e}",
                    path_for_log.display()
                );
            }
            Err(e) => {
                tracing::error!(
                    "Snapshot persistence task failed for {}: {e}",
                    path_for_log.display()
                );
            }
        }

        snap
    }

    pub async fn persist_snapshot(&self) {
        let _persist_guard = self.persist_lock.lock().await;
        let _ = self.persist_snapshot_locked().await;
    }

    pub async fn persist_and_emit_snapshot(&self) -> LiveCharacterSnapshot {
        let _persist_guard = self.persist_lock.lock().await;
        let snap = self.persist_snapshot_locked().await;
        self.emit_snapshot_updated(snap.clone());
        snap
    }

    pub async fn persist_and_emit_active_ledger(&self) -> CharacterLedger {
        let _guard = self.ledger_persist_lock.lock().await;
        let snap = self.snapshot.read().await.clone();
        let key = LedgerStore::active_key_for_snapshot(&snap);
        let (store_clone, active) = {
            let store = self.ledger_store.read().await;
            (store.clone(), store.get_or_default(&key))
        };
        let path = PathBuf::from(self.paths.read().await.ledger_file_path.clone());
        let path_for_log = path.clone();
        match tokio::task::spawn_blocking(move || save_ledger_store_atomic(&path, &store_clone))
            .await
        {
            Ok(Ok(())) => {}
            Ok(Err(e)) => tracing::error!(
                "Failed to persist ledger to {}: {e}",
                path_for_log.display()
            ),
            Err(e) => tracing::error!(
                "Ledger persist task failed for {}: {e}",
                path_for_log.display()
            ),
        }
        self.emit_ledger_updated(active.clone());
        active
    }

    pub async fn persist_ai_config(&self) {
        let _guard = self.ai_config_persist_lock.lock().await;
        let cfg = self.ai_config.read().await.clone();
        let path = PathBuf::from(self.paths.read().await.ai_config_path.clone());
        let path_for_log = path.clone();
        match tokio::task::spawn_blocking(move || save_ai_config_atomic(&path, &cfg)).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => tracing::error!(
                "Failed to persist AI config to {}: {e}",
                path_for_log.display()
            ),
            Err(e) => tracing::error!(
                "AI config persist task failed for {}: {e}",
                path_for_log.display()
            ),
        }
    }

    pub async fn active_ledger(&self) -> CharacterLedger {
        let snap = self.snapshot.read().await.clone();
        let key = LedgerStore::active_key_for_snapshot(&snap);
        let mut store = self.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        let changed = reconcile_ledger_with_snapshot(ledger, &snap);
        let result = ledger.clone();
        drop(store);
        if changed > 0 {
            let _ = self.persist_and_emit_active_ledger().await;
        }
        result
    }

    /// Upserts a captured gem into `snapshot.captured_gems` (deduplicated by name + kind).
    pub fn upsert_captured_gem(snap: &mut LiveCharacterSnapshot, gem: CapturedGem) -> CapturedGem {
        let norm_name = gem.name.trim().to_lowercase();
        if let Some(existing) = snap
            .captured_gems
            .iter_mut()
            .find(|g| g.name.trim().to_lowercase() == norm_name && g.kind == gem.kind)
        {
            *existing = gem.clone();
        } else {
            snap.captured_gems.push(gem.clone());
        }
        snap.record_source(DataSource::Clipboard);
        snap.updated_at = Utc::now();
        gem
    }

    /// Evaluates a `CapturedStashItem` using the configured AI provider + Build Ledger,
    /// stores the verdict in `ledger.triage_items`, and broadcasts `DropEvaluated` + `LedgerUpdated`.
    pub async fn evaluate_stash_item(
        &self,
        item: CapturedStashItem,
    ) -> Result<(EvaluatedDrop, CharacterLedger), crate::ai::AiError> {
        let config = self.ai_config.read().await.clone();
        let snap = self.snapshot.read().await.clone();
        let ledger_snapshot = self.active_ledger().await;

        let (eval, patch) = run_ai_evaluate_drop(&config, &snap, &ledger_snapshot, &item).await?;

        let latest_snap = self.snapshot.read().await.clone();
        let key = LedgerStore::active_key_for_snapshot(&latest_snap);
        {
            let mut store = self.ledger_store.write().await;
            let ledger = store.get_or_create_mut(&key);
            if let Some(p) = patch {
                apply_ledger_patch(ledger, p, &latest_snap);
            }
            push_triage_drop(ledger, eval.clone());
        }
        let updated_ledger = self.persist_and_emit_active_ledger().await;
        self.emit_drop_evaluated(eval.clone());
        Ok((eval, updated_ledger))
    }

    /// Evaluates a passive screenshot image via multimodal AI Vision, saves the result
    /// in the Ledger's triage queue, and emits `DropEvaluated` + `LedgerUpdated`.
    pub async fn evaluate_screen_image(
        &self,
        image_path: &Path,
    ) -> Result<(EvaluatedDrop, CharacterLedger), crate::ai::AiError> {
        let config = self.ai_config.read().await.clone();
        let snap = self.snapshot.read().await.clone();
        let ledger_snapshot = self.active_ledger().await;

        let eval = run_ai_vision_scan(&config, &snap, &ledger_snapshot, image_path).await?;
        let latest_snap = self.snapshot.read().await.clone();
        let key = LedgerStore::active_key_for_snapshot(&latest_snap);
        {
            let mut store = self.ledger_store.write().await;
            let ledger = store.get_or_create_mut(&key);
            push_triage_drop(ledger, eval.clone());
        }
        let updated_ledger = self.persist_and_emit_active_ledger().await;
        self.emit_drop_evaluated(eval.clone());
        Ok((eval, updated_ledger))
    }

    /// Reads and parses the discovered `Client.txt` inside `spawn_blocking`, reconciles the
    /// Build Ledger's passive roadmap automatically, and emits a `LevelUpAlert` on live level-ups
    /// or quest passive rewards.
    pub async fn sync_client_log(
        &self,
        full_rescan: bool,
    ) -> Result<(usize, LiveCharacterSnapshot), ClientLogSyncError> {
        let Some(log_path) = self.paths.read().await.client_log_path.clone() else {
            return Err(ClientLogSyncError::NotDiscovered);
        };

        let mut cursor_guard = self.client_log_cursor.lock().await;
        let mut cursor = if full_rescan {
            ClientLogCursor::default()
        } else {
            cursor_guard.clone()
        };

        let read_path = PathBuf::from(log_path);
        let (parsed, next_cursor) = tokio::task::spawn_blocking(move || {
            let parsed = read_client_log_incremental(&read_path, &mut cursor)?;
            Ok::<_, std::io::Error>((parsed, cursor))
        })
        .await
        .map_err(|e| ClientLogSyncError::TaskJoin(e.to_string()))??;

        *cursor_guard = next_cursor;

        let is_incremental = !parsed.is_full_scan;
        let has_changes =
            parsed.matched_lines > 0 || (is_incremental && parsed.current_scene_name.is_some());

        if !has_changes {
            drop(cursor_guard);
            let current = self.snapshot.read().await.clone();
            return Ok((0, current));
        }

        let (
            prev_key,
            prev_level,
            prev_quest_passives,
            events_parsed,
            new_level,
            new_quest_passives,
        ) = {
            let mut snap = self.snapshot.write().await;
            let prev_key = LedgerStore::active_key_for_snapshot(&snap);
            let prev_lvl = snap.character.level;
            let prev_qp = snap.character.quest_passive_rewards;
            let count = apply_parsed_client_log(parsed, &mut snap);
            (
                prev_key,
                prev_lvl,
                prev_qp,
                count,
                snap.character.level,
                snap.character.quest_passive_rewards,
            )
        };
        drop(cursor_guard);

        let result = if events_parsed > 0 {
            self.persist_and_emit_snapshot().await
        } else {
            self.snapshot.read().await.clone()
        };

        // Reconcile AI passive roadmap against newly allocated passives
        let key = LedgerStore::active_key_for_snapshot(&result);
        let (migrated, reconciled_count, active_ledger, next_rec) = {
            let mut store = self.ledger_store.write().await;
            let mut migrated = false;
            if prev_key == "default"
                && key != "default"
                && !store.characters.contains_key(&key)
                && store
                    .characters
                    .get("default")
                    .is_some_and(CharacterLedger::has_user_data)
            {
                if let Some(mut default_ledger) = store.characters.remove("default") {
                    default_ledger.character_key = key.clone();
                    default_ledger.updated_at = Utc::now();
                    store.characters.insert(key.clone(), default_ledger);
                    migrated = true;
                }
            }
            let ledger = store.get_or_create_mut(&key);
            let changed = reconcile_ledger_with_snapshot(ledger, &result);
            let next = ledger
                .passive_roadmap
                .iter()
                .find(|r| !r.completed)
                .cloned();
            (migrated, changed, ledger.clone(), next)
        };
        if migrated || reconciled_count > 0 {
            let _ = self.persist_and_emit_active_ledger().await;
        } else if key != prev_key {
            self.emit_ledger_updated(active_ledger);
        }

        // Notify overlay automatically on live level-up or quest passive reward!
        let gained_level = is_incremental && new_level > prev_level;
        let gained_quest_pts = is_incremental && new_quest_passives > prev_quest_passives;
        if gained_level || gained_quest_pts {
            self.emit_level_up_alert(LevelUpAlertPayload {
                level: new_level,
                quest_passives: new_quest_passives.saturating_sub(prev_quest_passives),
                next_passive_pt: next_rec.as_ref().map(|r| r.name_pt.clone()),
                next_passive_en: next_rec.as_ref().map(|r| r.name_en.clone()),
                reason: next_rec.as_ref().map(|r| r.reason.clone()),
            });
        }

        Ok((events_parsed, result))
    }

    pub async fn runtime_status(&self) -> RuntimeStatus {
        let paths = self.paths.read().await.clone();
        let client_id = self.oauth_client_id.read().await.clone();
        let has_token = self.oauth_access_token.read().await.is_some();
        let ai_pub = self.ai_config.read().await.public_status();
        RuntimeStatus {
            api_url: self.api_url.clone(),
            bind_mode: self.bind_mode.read().await.clone(),
            anti_ban_compliant: true,
            api_listening: *self.api_listening.read().await,
            api_error: self.api_error.read().await.clone(),
            paths,
            clipboard_watcher_enabled: *self.clipboard_watcher_enabled.read().await,
            capture_mode: *self.capture_mode.read().await,
            log_watcher_active: *self.log_watcher_active.read().await,
            overlay_open: *self.overlay_open.read().await,
            overlay_mode: self.overlay_mode.read().await.clone(),
            second_screen_open: *self.second_screen_open.read().await,
            gamepad_connected: *self.gamepad_connected.read().await,
            ai_configured: ai_pub.configured,
            ai_provider_label: Some(ai_pub.provider_label),
            oauth: OAuthConfigState {
                client_id,
                redirect_uri: format!("{}/api/oauth/callback", self.api_url),
                has_access_token: has_token,
                scopes: vec!["account:characters".to_string()],
                registration_email: "oauth@grindinggear.com".to_string(),
            },
        }
    }
}

#[derive(Debug, Serialize)]
struct ApiErrorBody {
    error: String,
}

fn json_err(status: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<ApiErrorBody>) {
    (status, Json(ApiErrorBody { error: msg.into() }))
}

fn is_trusted_origin(origin: &str, api_url: &str) -> bool {
    let normalized = origin.trim_end_matches('/');
    if TRUSTED_ORIGINS.contains(&normalized) {
        return true;
    }
    let normalized_api = api_url.trim_end_matches('/');
    if normalized == normalized_api {
        return true;
    }
    if let Some(port) = normalized_api.strip_prefix("http://127.0.0.1:") {
        if normalized == format!("http://localhost:{port}") {
            return true;
        }
    }
    false
}

fn is_trusted_host(host: &str, api_url: &str) -> bool {
    let Ok(uri) = api_url.trim_end_matches('/').parse::<Uri>() else {
        return false;
    };
    let scheme = uri.scheme_str();
    match uri.port_u16() {
        Some(port) => {
            if host == format!("127.0.0.1:{port}")
                || host.eq_ignore_ascii_case(&format!("localhost:{port}"))
                || host == format!("[::1]:{port}")
            {
                return true;
            }
            if (port == 80 && scheme == Some("http")) || (port == 443 && scheme == Some("https")) {
                return host == "127.0.0.1"
                    || host.eq_ignore_ascii_case("localhost")
                    || host == "[::1]";
            }
            false
        }
        None => {
            let default_port = match scheme {
                Some("http") => 80u16,
                Some("https") => 443u16,
                _ => return false,
            };
            host == "127.0.0.1"
                || host.eq_ignore_ascii_case("localhost")
                || host == "[::1]"
                || host == format!("127.0.0.1:{default_port}")
                || host.eq_ignore_ascii_case(&format!("localhost:{default_port}"))
                || host == format!("[::1]:{default_port}")
        }
    }
}

fn extract_origin_from_referer(referer: &str) -> Option<&str> {
    let scheme_idx = referer.find("://")?;
    let after_scheme = &referer[scheme_idx + 3..];
    match after_scheme.find('/') {
        Some(slash_idx) => Some(&referer[..scheme_idx + 3 + slash_idx]),
        None => Some(referer),
    }
}

async fn origin_guard_middleware(
    State(state): State<Arc<CoreState>>,
    req: Request,
    next: Next,
) -> Response {
    let mut host_headers = req.headers().get_all(header::HOST).iter();
    let host_header = host_headers.next();
    if host_headers.next().is_some() {
        return json_err(StatusCode::FORBIDDEN, "Untrusted request host").into_response();
    }
    if let Some(authority) = req.uri().authority() {
        if !is_trusted_host(authority.as_str(), &state.api_url) {
            return json_err(StatusCode::FORBIDDEN, "Untrusted request host").into_response();
        }
    }
    let host_allowed = match host_header {
        Some(val) => val
            .to_str()
            .ok()
            .map(|h| is_trusted_host(h, &state.api_url))
            .unwrap_or(false),
        None => req.uri().authority().is_some(),
    };
    if !host_allowed {
        return json_err(StatusCode::FORBIDDEN, "Untrusted request host").into_response();
    }

    if req.method() == Method::OPTIONS {
        return next.run(req).await;
    }

    if req.method() == Method::GET && req.uri().path() == "/api/oauth/callback" {
        return next.run(req).await;
    }

    let headers = req.headers();
    if let Some(origin_val) = headers.get(header::ORIGIN) {
        match origin_val.to_str() {
            Ok(origin) if is_trusted_origin(origin, &state.api_url) => {}
            _ => {
                return json_err(StatusCode::FORBIDDEN, "Untrusted request origin").into_response();
            }
        }
    } else {
        if let Some(sfs_val) = headers.get("sec-fetch-site") {
            match sfs_val.to_str() {
                Ok("same-origin" | "none") => {}
                _ => {
                    return json_err(StatusCode::FORBIDDEN, "Cross-site browser request blocked")
                        .into_response();
                }
            }
        }
        if let Some(ref_val) = headers.get(header::REFERER) {
            let allowed_ref = ref_val
                .to_str()
                .ok()
                .and_then(extract_origin_from_referer)
                .map(|o| is_trusted_origin(o, &state.api_url))
                .unwrap_or(false);
            if !allowed_ref {
                return json_err(StatusCode::FORBIDDEN, "Untrusted request referer")
                    .into_response();
            }
        }
    }

    if req.method() == Method::POST {
        let is_json = headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .map(|mime| mime.trim().eq_ignore_ascii_case("application/json"))
            .unwrap_or(false);
        if !is_json {
            return json_err(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "POST requests require Content-Type: application/json",
            )
            .into_response();
        }
    }

    next.run(req).await
}

fn escape_html(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Builds the Axum router for ExileTome's embedded Local API.
pub fn build_router(state: Arc<CoreState>) -> Router {
    let allowed_origins: Vec<HeaderValue> = TRUSTED_ORIGINS
        .iter()
        .map(|o| HeaderValue::from_static(o))
        .collect();

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([Method::GET, Method::POST, Method::DELETE, Method::OPTIONS])
        .allow_headers([header::CONTENT_TYPE, header::ACCEPT, header::AUTHORIZATION]);

    Router::new()
        .route("/health", get(health_handler))
        .route("/api/status", get(status_handler))
        .route("/api/snapshot", get(get_snapshot_handler))
        .route("/api/sync/client-log", post(sync_client_log_handler))
        .route("/api/capture/clipboard", post(capture_clipboard_handler))
        .route("/api/capture/mode", post(set_capture_mode_handler))
        .route("/api/loadout/item/{slot}", delete(delete_item_handler))
        .route("/api/loadout/gem/{id}", delete(delete_gem_handler))
        .route("/api/build-planner", get(list_build_planner_handler))
        .route(
            "/api/build-planner/export",
            post(export_build_planner_handler),
        )
        // AI Provider & Persistent Build Ledger endpoints
        .route("/api/ai/status", get(ai_status_handler))
        .route("/api/ai/config", post(ai_config_handler))
        .route("/api/ai/cli-login", post(ai_cli_login_handler))
        .route("/api/ai/test", post(ai_test_handler))
        .route(
            "/api/ai/evaluate-image",
            post(ai_evaluate_image_handler)
                .route_layer(DefaultBodyLimit::max(MAX_VISION_BODY_BYTES)),
        )
        .route("/api/ledger", get(get_ledger_handler))
        .route("/api/ledger/chat", post(ledger_chat_handler))
        .route("/api/ledger/reset", post(ledger_reset_handler))
        .route(
            "/api/ledger/passive/{id}/toggle",
            post(ledger_toggle_passive_handler),
        )
        .route(
            "/api/ledger/triage/{id}/equip",
            post(ledger_equip_triage_handler),
        )
        .route(
            "/api/ledger/triage/{id}",
            delete(ledger_delete_triage_handler),
        )
        // Retained backend OAuth endpoints (kept inactive in desktop UI until repo OAuth opens)
        .route("/api/oauth/template", get(oauth_template_handler))
        .route("/api/oauth/config", post(set_oauth_config_handler))
        .route(
            "/api/oauth/authorize-url",
            post(oauth_authorize_url_handler),
        )
        .route("/api/oauth/callback", get(oauth_callback_handler))
        .route("/api/oauth/characters", get(oauth_characters_handler))
        .route("/api/oauth/sync", post(oauth_sync_character_handler))
        .layer(DefaultBodyLimit::max(MAX_API_BODY_BYTES))
        .layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            origin_guard_middleware,
        ))
        .layer(cors)
        .with_state(state)
}

pub async fn serve_local_api(bind_addr: &str, state: Arc<CoreState>) -> std::io::Result<()> {
    match tokio::net::TcpListener::bind(bind_addr).await {
        Ok(listener) => {
            *state.api_listening.write().await = true;
            *state.api_error.write().await = None;
            state.emit_status_updated().await;

            let router = build_router(Arc::clone(&state));
            let res = axum::serve(listener, router).await;

            *state.api_listening.write().await = false;
            if let Err(ref e) = res {
                *state.api_error.write().await = Some(format!("API server error: {e}"));
            }
            state.emit_status_updated().await;
            res
        }
        Err(e) => {
            *state.api_listening.write().await = false;
            *state.api_error.write().await = Some(format!("Failed to bind {bind_addr}: {e}"));
            state.emit_status_updated().await;
            Err(e)
        }
    }
}

async fn health_handler() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "service": "exiletome-local-api",
        "anti_ban_compliant": true,
    }))
}

async fn status_handler(State(state): State<Arc<CoreState>>) -> impl IntoResponse {
    Json(state.runtime_status().await)
}

async fn get_snapshot_handler(State(state): State<Arc<CoreState>>) -> impl IntoResponse {
    let snap = state.snapshot.read().await.clone();
    Json(snap)
}

#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct SyncLogRequest {}

async fn sync_client_log_handler(
    State(state): State<Arc<CoreState>>,
    _payload: Json<SyncLogRequest>,
) -> impl IntoResponse {
    match state.sync_client_log(true).await {
        Ok((events_parsed, result)) => Json(serde_json::json!({
            "events_parsed": events_parsed,
            "snapshot": result,
        }))
        .into_response(),
        Err(ClientLogSyncError::NotDiscovered) => json_err(
            StatusCode::NOT_FOUND,
            ClientLogSyncError::NotDiscovered.to_string(),
        )
        .into_response(),
        Err(ClientLogSyncError::Io(e)) => json_err(
            StatusCode::BAD_REQUEST,
            format!("Failed reading Client.txt: {e}"),
        )
        .into_response(),
        Err(ClientLogSyncError::TaskJoin(e)) => {
            json_err(StatusCode::INTERNAL_SERVER_ERROR, e).into_response()
        }
    }
}

#[derive(Debug, Deserialize)]
struct SetCaptureModeRequest {
    mode: CaptureMode,
}

async fn set_capture_mode_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<SetCaptureModeRequest>,
) -> impl IntoResponse {
    *state.capture_mode.write().await = req.mode;
    state.emit_status_updated().await;
    Json(serde_json::json!({ "mode": req.mode }))
}

#[derive(Debug, Deserialize)]
struct CaptureClipboardRequest {
    raw_text: String,
    slot_override: Option<String>,
    mode: Option<CaptureMode>,
}

async fn capture_clipboard_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<CaptureClipboardRequest>,
) -> impl IntoResponse {
    let slot_override = match req
        .slot_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw_slot) => {
            let parsed_slot = GearSlot::from_key(raw_slot);
            if parsed_slot == GearSlot::Unknown {
                return json_err(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    format!("Unknown equipment slot override: {raw_slot}"),
                )
                .into_response();
            }
            Some(parsed_slot)
        }
        None => None,
    };

    let effective_mode = match req.mode {
        Some(m) => m,
        None => *state.capture_mode.read().await,
    };

    let parsed = match parse_poe2_clipboard_any(&req.raw_text, slot_override.clone()) {
        Ok(p) => p,
        Err(e) => return json_err(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()).into_response(),
    };

    // Evaluate Mode: run AI Strategic Evaluator on ANY PoE 2 entity without overwriting equipped gear!
    if effective_mode == CaptureMode::Evaluate {
        let stash_item = match parsed {
            ParsedClipboardEntry::Equipment(eq) => {
                CapturedStashItem::from_equipped(format!("eq-{:08x}", rand::random::<u32>()), &eq)
            }
            ParsedClipboardEntry::Gem(gem) => CapturedStashItem {
                id: gem.id.clone(),
                category: "gem".to_string(),
                slot: GearSlot::Unknown,
                item_class: gem.item_class.clone(),
                rarity: crate::models::ItemRarity::Gem,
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

        return match state.evaluate_stash_item(stash_item).await {
            Ok((evaluation, ledger)) => Json(serde_json::json!({
                "kind": "evaluated",
                "evaluation": evaluation,
                "ledger": ledger,
            }))
            .into_response(),
            Err(e) => json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
        };
    }

    // Equip Mode: capture Equipment into Paperdoll, Gems into captured_gems, or evaluate Other
    match parsed {
        ParsedClipboardEntry::Equipment(mut item) => {
            let (key, saved_item) = {
                let mut snap = state.snapshot.write().await;
                if item.slot == GearSlot::Ring1 && slot_override.is_none() {
                    if let Some(existing) = snap.equipped_items.get("Ring1") {
                        if existing.name != item.name {
                            item.slot = GearSlot::Ring2;
                        }
                    }
                }
                let key = item.slot.as_key().to_string();
                snap.equipped_items.insert(key.clone(), item.clone());
                snap.record_source(DataSource::Clipboard);
                snap.updated_at = Utc::now();
                (key, item)
            };

            let _ = state.persist_and_emit_snapshot().await;
            Json(serde_json::json!({
                "kind": "equipment",
                "slot": key,
                "item": saved_item,
            }))
            .into_response()
        }
        ParsedClipboardEntry::Gem(gem) => {
            let saved_gem = {
                let mut snap = state.snapshot.write().await;
                CoreState::upsert_captured_gem(&mut snap, gem)
            };
            let _ = state.persist_and_emit_snapshot().await;
            Json(serde_json::json!({
                "kind": "gem",
                "slot": "Gem",
                "gem": saved_gem,
            }))
            .into_response()
        }
        ParsedClipboardEntry::Other(other) => match state.evaluate_stash_item(other.clone()).await {
            Ok((evaluation, ledger)) => Json(serde_json::json!({
                "kind": "evaluated",
                "evaluation": evaluation,
                "ledger": ledger,
            }))
            .into_response(),
            Err(_) => json_err(
                StatusCode::UNPROCESSABLE_ENTITY,
                format!(
                    "Captured {} ({}) — switch to Evaluate mode with AI configured to evaluate non-equippable items.",
                    other.name, other.category
                ),
            )
            .into_response(),
        },
    }
}

async fn delete_item_handler(
    State(state): State<Arc<CoreState>>,
    AxumPath(slot): AxumPath<String>,
) -> impl IntoResponse {
    let canonical = GearSlot::from_key(&slot).as_key().to_string();
    let removed = {
        let mut snap = state.snapshot.write().await;
        let removed = snap.equipped_items.remove(&canonical).is_some()
            || snap.equipped_items.remove(&slot).is_some();
        if removed {
            snap.updated_at = Utc::now();
        }
        removed
    };
    if removed {
        let _ = state.persist_and_emit_snapshot().await;
    }
    Json(serde_json::json!({ "removed": removed, "slot": canonical }))
}

async fn delete_gem_handler(
    State(state): State<Arc<CoreState>>,
    AxumPath(gem_id): AxumPath<String>,
) -> impl IntoResponse {
    let removed = {
        let mut snap = state.snapshot.write().await;
        let before = snap.captured_gems.len();
        snap.captured_gems.retain(|g| g.id != gem_id);
        let did_remove = snap.captured_gems.len() != before;
        if did_remove {
            snap.updated_at = Utc::now();
        }
        did_remove
    };
    if removed {
        let _ = state.persist_and_emit_snapshot().await;
    }
    Json(serde_json::json!({ "removed": removed, "id": gem_id }))
}

/* ==================== AI Provider & Ledger Handlers ==================== */

async fn ai_status_handler(State(state): State<Arc<CoreState>>) -> impl IntoResponse {
    let status = state.ai_config.read().await.public_status();
    Json(status)
}

async fn ai_config_handler(
    State(state): State<Arc<CoreState>>,
    Json(update): Json<AiConfigUpdate>,
) -> impl IntoResponse {
    let public = {
        let mut cfg = state.ai_config.write().await;
        if let Err(e) = cfg.apply_update(update) {
            return json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response();
        }
        cfg.public_status()
    };
    state.persist_ai_config().await;
    state.emit_status_updated().await;
    Json(public).into_response()
}

#[derive(Debug, Deserialize)]
struct CliLoginRequest {
    provider: AiProviderKind,
}

async fn ai_cli_login_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<CliLoginRequest>,
) -> impl IntoResponse {
    let cfg = state.ai_config.read().await.clone();
    match launch_cli_login(&cfg, req.provider) {
        Ok(msg) => Json(serde_json::json!({ "started": true, "message": msg })).into_response(),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    }
}

#[derive(Debug, Deserialize, Default)]
struct AiTestRequest {}

async fn ai_test_handler(
    State(state): State<Arc<CoreState>>,
    _payload: Json<AiTestRequest>,
) -> impl IntoResponse {
    let cfg = state.ai_config.read().await.clone();
    match test_ai_connection(&cfg).await {
        Ok(res) => Json(res).into_response(),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct EvaluateImageRequest {
    image_base64: String,
    mime_type: Option<String>,
}

async fn ai_evaluate_image_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<EvaluateImageRequest>,
) -> impl IntoResponse {
    let raw_b64 = req
        .image_base64
        .trim()
        .split_once(",")
        .map(|(_, rest)| rest)
        .unwrap_or(req.image_base64.trim());
    let bytes = match STANDARD.decode(raw_b64) {
        Ok(b) if !b.is_empty() && b.len() <= 8 * 1024 * 1024 => b,
        Ok(_) => {
            return json_err(
                StatusCode::BAD_REQUEST,
                "Image payload must be between 1 byte and 8 MB.",
            )
            .into_response()
        }
        Err(e) => {
            return json_err(
                StatusCode::BAD_REQUEST,
                format!("Invalid base64 image: {e}"),
            )
            .into_response()
        }
    };

    let ext = match req.mime_type.as_deref() {
        Some("image/jpeg") => "jpg",
        Some("image/webp") => "webp",
        _ => "png",
    };

    let tmp_img =
        match tokio::task::spawn_blocking(move || PrivateTempImage::create_with_bytes(ext, &bytes))
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r.map_err(|e| e.to_string()))
        {
            Ok(img) => img,
            Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
        };

    let eval_res = state.evaluate_screen_image(tmp_img.path()).await;
    drop(tmp_img);

    match eval_res {
        Ok((evaluation, ledger)) => Json(serde_json::json!({
            "evaluation": evaluation,
            "ledger": ledger,
        }))
        .into_response(),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    }
}

async fn get_ledger_handler(State(state): State<Arc<CoreState>>) -> impl IntoResponse {
    Json(state.active_ledger().await)
}

#[derive(Debug, Deserialize)]
struct LedgerChatRequest {
    message: String,
    #[serde(default)]
    is_initial_setup: bool,
}

async fn ledger_chat_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<LedgerChatRequest>,
) -> impl IntoResponse {
    let trimmed = req.message.trim().to_string();
    if trimmed.is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "Message cannot be empty.").into_response();
    }
    if trimmed.len() > MAX_LEDGER_CHAT_MESSAGE_BYTES {
        return json_err(
            StatusCode::BAD_REQUEST,
            "Message exceeds maximum allowed size (16 KB).",
        )
        .into_response();
    }

    let cfg = state.ai_config.read().await.clone();
    let snap = state.snapshot.read().await.clone();
    let current_ledger = state.active_ledger().await;

    let reply =
        match run_strategist_chat(&cfg, &snap, &current_ledger, &trimmed, req.is_initial_setup)
            .await
        {
            Ok(r) => r,
            Err(e) => return json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
        };

    let latest_snap = state.snapshot.read().await.clone();
    let key = LedgerStore::active_key_for_snapshot(&latest_snap);
    {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        if !req.is_initial_setup {
            push_chat_turn(
                ledger,
                ChatTurn {
                    id: format!("u-{:08x}", rand::random::<u32>()),
                    role: "user".to_string(),
                    content: trimmed,
                    timestamp: Utc::now(),
                    suggested_paths: Vec::new(),
                },
            );
        }
        push_chat_turn(
            ledger,
            ChatTurn {
                id: format!("a-{:08x}", rand::random::<u32>()),
                role: "assistant".to_string(),
                content: reply.reply.clone(),
                timestamp: Utc::now(),
                suggested_paths: reply.suggested_paths.clone(),
            },
        );
        if let Some(patch) = reply.ledger_patch.clone() {
            apply_ledger_patch(ledger, patch, &latest_snap);
        }
    }

    let updated_ledger = state.persist_and_emit_active_ledger().await;
    Json(serde_json::json!({
        "reply": reply.reply,
        "suggested_paths": reply.suggested_paths,
        "ready_to_lock": reply.ready_to_lock,
        "ledger": updated_ledger,
    }))
    .into_response()
}

#[derive(Debug, Deserialize, Default)]
struct LedgerResetRequest {}

async fn ledger_reset_handler(
    State(state): State<Arc<CoreState>>,
    _payload: Json<LedgerResetRequest>,
) -> impl IntoResponse {
    let snap = state.snapshot.read().await.clone();
    let key = LedgerStore::active_key_for_snapshot(&snap);
    {
        let mut store = state.ledger_store.write().await;
        store
            .characters
            .insert(key.clone(), CharacterLedger::new(key));
    }
    let updated = state.persist_and_emit_active_ledger().await;
    Json(updated)
}

#[derive(Debug, Deserialize, Default)]
struct TogglePassiveRequest {}

async fn ledger_toggle_passive_handler(
    State(state): State<Arc<CoreState>>,
    AxumPath(passive_id): AxumPath<String>,
    _payload: Json<TogglePassiveRequest>,
) -> impl IntoResponse {
    let snap = state.snapshot.read().await.clone();
    let key = LedgerStore::active_key_for_snapshot(&snap);
    {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        if let Some(rec) = ledger
            .passive_roadmap
            .iter_mut()
            .find(|r| r.id == passive_id)
        {
            rec.completed = !rec.completed;
            ledger.updated_at = Utc::now();
        }
    }
    let updated = state.persist_and_emit_active_ledger().await;
    Json(updated)
}

#[derive(Debug, Deserialize, Default)]
struct EquipTriageRequest {
    slot_override: Option<String>,
}

async fn ledger_equip_triage_handler(
    State(state): State<Arc<CoreState>>,
    AxumPath(eval_id): AxumPath<String>,
    Json(req): Json<EquipTriageRequest>,
) -> impl IntoResponse {
    let snap_read = state.snapshot.read().await.clone();
    let key = LedgerStore::active_key_for_snapshot(&snap_read);

    let found_drop = {
        let store = state.ledger_store.read().await;
        store
            .characters
            .get(&key)
            .and_then(|l| l.triage_items.iter().find(|t| t.id == eval_id).cloned())
    };
    let Some(drop_entry) = found_drop else {
        return json_err(StatusCode::NOT_FOUND, "Triage item not found.").into_response();
    };

    let slot_override = req
        .slot_override
        .as_deref()
        .map(GearSlot::from_key)
        .filter(|s| *s != GearSlot::Unknown);

    if drop_entry.item.category == "gem" {
        let gem = CapturedGem {
            id: drop_entry.item.id.clone(),
            name: drop_entry.item.name.clone(),
            kind: drop_entry.item.base_type.clone(),
            item_class: drop_entry.item.item_class.clone(),
            level: drop_entry.item.item_level,
            quality: drop_entry.item.quality,
            tags: drop_entry.item.implicits.clone(),
            cost: None,
            cast_time: None,
            requirements: drop_entry.item.requirements.clone(),
            mods: drop_entry.item.explicits.clone(),
            raw_text: drop_entry.item.raw_text.clone(),
            source: drop_entry.item.source.clone(),
            captured_at: Utc::now(),
        };
        {
            let mut snap = state.snapshot.write().await;
            CoreState::upsert_captured_gem(&mut snap, gem);
        }
    } else if let Some(mut eq) = drop_entry.item.to_equipped(slot_override.clone()) {
        let mut snap = state.snapshot.write().await;
        if eq.slot == GearSlot::Ring1 && slot_override.is_none() {
            if let Some(existing) = snap.equipped_items.get("Ring1") {
                if existing.name != eq.name {
                    eq.slot = GearSlot::Ring2;
                }
            }
        }
        let slot_key = eq.slot.as_key().to_string();
        snap.equipped_items.insert(slot_key, eq);
        snap.updated_at = Utc::now();
    } else {
        return json_err(
            StatusCode::UNPROCESSABLE_ENTITY,
            "This item is not equippable into a gear slot.",
        )
        .into_response();
    }

    let snapshot = state.persist_and_emit_snapshot().await;
    {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        ledger.triage_items.retain(|t| t.id != eval_id);
        ledger.updated_at = Utc::now();
    }
    let ledger = state.persist_and_emit_active_ledger().await;
    Json(serde_json::json!({ "snapshot": snapshot, "ledger": ledger })).into_response()
}

async fn ledger_delete_triage_handler(
    State(state): State<Arc<CoreState>>,
    AxumPath(eval_id): AxumPath<String>,
) -> impl IntoResponse {
    let snap = state.snapshot.read().await.clone();
    let key = LedgerStore::active_key_for_snapshot(&snap);
    {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        ledger.triage_items.retain(|t| t.id != eval_id);
        ledger.updated_at = Utc::now();
    }
    let updated = state.persist_and_emit_active_ledger().await;
    Json(updated)
}

/* ==================== BuildPlanner Handlers ==================== */

async fn list_build_planner_handler(State(state): State<Arc<CoreState>>) -> impl IntoResponse {
    let dir = state.paths.read().await.build_planner_dir.clone();
    match dir {
        Some(d) => {
            let dir_path = PathBuf::from(&d);
            match tokio::task::spawn_blocking(move || list_build_planner_files(&dir_path)).await {
                Ok(Ok(files)) => {
                    Json(serde_json::json!({ "directory": d, "files": files })).into_response()
                }
                Ok(Err(e)) => {
                    json_err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
                }
                Err(e) => json_err(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("BuildPlanner listing task failed: {e}"),
                )
                .into_response(),
            }
        }
        None => Json(serde_json::json!({ "directory": null, "files": [] })).into_response(),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExportBuildPlannerRequest {
    build_name: Option<String>,
}

async fn export_build_planner_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<ExportBuildPlannerRequest>,
) -> impl IntoResponse {
    let target_dir = match state.paths.read().await.build_planner_dir.clone() {
        Some(d) => PathBuf::from(d),
        None => {
            return json_err(
                StatusCode::NOT_FOUND,
                "PoE 2 BuildPlanner directory not found. Launch Path of Exile 2 once or configure EXILETOME_BUILD_PLANNER_DIR.",
            )
            .into_response();
        }
    };

    let snap = state.snapshot.read().await.clone();
    let build_file = build_file_from_snapshot(&snap, req.build_name.as_deref());
    let build_name = build_file.name.clone();
    let passives_count = build_file.passives.len();
    let skills_count = build_file.skills.len();

    match tokio::task::spawn_blocking(move || export_build_planner_file(&target_dir, &build_file))
        .await
    {
        Ok(Ok(written_path)) => Json(serde_json::json!({
            "exported_path": written_path.to_string_lossy(),
            "build_name": build_name,
            "passives_count": passives_count,
            "skills_count": skills_count,
        }))
        .into_response(),
        Ok(Err(e)) => json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
        Err(e) => json_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("BuildPlanner export task failed: {e}"),
        )
        .into_response(),
    }
}

/* ==================== Retained OAuth Handlers ==================== */

async fn oauth_template_handler() -> impl IntoResponse {
    Json(serde_json::json!({
        "email": "oauth@grindinggear.com",
        "template": ggg_registration_email_template(),
    }))
}

#[derive(Debug, Deserialize)]
struct SetOAuthConfigRequest {
    client_id: Option<String>,
    contact_email: Option<String>,
}

async fn set_oauth_config_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<SetOAuthConfigRequest>,
) -> impl IntoResponse {
    if let Some(cid) = req.client_id {
        let trimmed = cid.trim().to_string();
        *state.oauth_client_id.write().await = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
    }
    if let Some(email) = req.contact_email {
        let trimmed = email.trim().to_string();
        if !trimmed.is_empty() {
            *state.oauth_contact_email.write().await = trimmed;
        }
    }
    state.emit_status_updated().await;
    Json(state.runtime_status().await.oauth)
}

async fn oauth_authorize_url_handler(State(state): State<Arc<CoreState>>) -> impl IntoResponse {
    let client_id = state
        .oauth_client_id
        .read()
        .await
        .clone()
        .unwrap_or_default();
    let redirect_uri = format!("{}/api/oauth/callback", state.api_url);
    let scopes = vec!["account:characters".to_string()];

    match build_pkce_authorization(&client_id, &redirect_uri, &scopes) {
        Ok(pkce) => {
            let url = pkce.authorize_url.clone();
            *state.pending_pkce.write().await = Some(pkce);
            Json(serde_json::json!({ "authorize_url": url })).into_response()
        }
        Err(e) => json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    }
}

async fn oauth_callback_handler(
    State(state): State<Arc<CoreState>>,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    if let Some(err_code) = params.get("error") {
        let now = Utc::now();
        {
            let mut pending_guard = state.pending_pkce.write().await;
            let should_clear = match (pending_guard.as_ref(), params.get("state")) {
                (Some(pkce), _) if pkce.is_expired(now) => true,
                (Some(pkce), Some(returned_state)) => {
                    constant_time_eq(pkce.state.as_bytes(), returned_state.as_bytes())
                }
                _ => false,
            };
            if should_clear {
                pending_guard.take();
            }
        }
        let escaped_code = escape_html(err_code);
        let desc_html = params
            .get("error_description")
            .filter(|d| !d.trim().is_empty())
            .map(|d| format!(": {}", escape_html(d)))
            .unwrap_or_default();
        return (
            StatusCode::BAD_REQUEST,
            Html(format!(
                "<h2>ExileTome OAuth Denied</h2><p>{escaped_code}{desc_html}</p>"
            )),
        )
            .into_response();
    }

    let Some(code) = params.get("code").filter(|c| !c.trim().is_empty()) else {
        return (
            StatusCode::BAD_REQUEST,
            Html("<h2>ExileTome OAuth</h2><p>Missing authorization code.</p>"),
        )
            .into_response();
    };
    let Some(returned_state) = params.get("state").filter(|s| !s.trim().is_empty()) else {
        return (
            StatusCode::BAD_REQUEST,
            Html("<h2>ExileTome OAuth</h2><p>Missing state parameter.</p>"),
        )
            .into_response();
    };

    let pkce = {
        let mut pending_guard = state.pending_pkce.write().await;
        let Some(pending_ref) = pending_guard.as_ref() else {
            return (
                StatusCode::BAD_REQUEST,
                Html("<h2>ExileTome OAuth</h2><p>No active OAuth session found.</p>"),
            )
                .into_response();
        };

        if pending_ref.is_expired(Utc::now()) {
            pending_guard.take();
            return (
                StatusCode::BAD_REQUEST,
                Html("<h2>ExileTome OAuth</h2><p>OAuth session expired. Please restart authorization from ExileTome.</p>"),
            )
                .into_response();
        }

        if !constant_time_eq(pending_ref.state.as_bytes(), returned_state.as_bytes()) {
            return (
                StatusCode::FORBIDDEN,
                Html("<h2>ExileTome OAuth</h2><p>State mismatch — aborted for safety.</p>"),
            )
                .into_response();
        }

        pending_guard.take().expect("verified pending PKCE exists")
    };

    let email = state.oauth_contact_email.read().await.clone();
    let redirect_uri = format!("{}/api/oauth/callback", state.api_url);

    match exchange_authorization_code(
        &pkce.client_id,
        &redirect_uri,
        code,
        &pkce.code_verifier,
        &email,
    )
    .await
    {
        Ok(tok) => {
            *state.oauth_access_token.write().await = Some(tok.access_token);
            state.emit_status_updated().await;
            (
                StatusCode::OK,
                Html(
                    "<h2>ExileTome Authorized</h2><p>GGG OAuth 2.1 connected! You can return to ExileTome Desktop.</p>",
                ),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Html(format!(
                "<h2>ExileTome OAuth Error</h2><p>{}</p>",
                escape_html(&e.to_string())
            )),
        )
            .into_response(),
    }
}

async fn oauth_characters_handler(State(state): State<Arc<CoreState>>) -> impl IntoResponse {
    let client_id = state
        .oauth_client_id
        .read()
        .await
        .clone()
        .unwrap_or_default();
    let token = state
        .oauth_access_token
        .read()
        .await
        .clone()
        .unwrap_or_default();
    let email = state.oauth_contact_email.read().await.clone();
    match fetch_poe2_characters(&client_id, &token, &email).await {
        Ok(chars) => Json(serde_json::json!({ "characters": chars })).into_response(),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct OAuthSyncRequest {
    character_name: String,
}

async fn oauth_sync_character_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<OAuthSyncRequest>,
) -> impl IntoResponse {
    let client_id = state
        .oauth_client_id
        .read()
        .await
        .clone()
        .unwrap_or_default();
    let token = state
        .oauth_access_token
        .read()
        .await
        .clone()
        .unwrap_or_default();
    let email = state.oauth_contact_email.read().await.clone();

    let detail =
        match fetch_poe2_character_detail(&client_id, &token, &req.character_name, &email).await {
            Ok(detail) => detail,
            Err(e) => return json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
        };

    let items_synced = {
        let mut snap = state.snapshot.write().await;
        apply_ggg_character_detail(detail, &mut snap)
    };

    let result = state.persist_and_emit_snapshot().await;

    Json(serde_json::json!({
        "items_synced": items_synced,
        "snapshot": result,
    }))
    .into_response()
}
