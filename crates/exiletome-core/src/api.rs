use crate::build_planner::{
    build_file_from_snapshot, export_build_planner_file, list_build_planner_files,
};
use crate::client_log::{apply_parsed_client_log, read_client_log_incremental, ClientLogCursor};
use crate::clipboard::{is_equippable_item, parse_poe2_clipboard_item};
use crate::models::{
    DataSource, DiscoveredPaths, GearSlot, LiveCharacterSnapshot, OAuthConfigState, RuntimeStatus,
};
use crate::oauth::{
    apply_ggg_character_detail, build_pkce_authorization, exchange_authorization_code,
    fetch_poe2_character_detail, fetch_poe2_characters, ggg_registration_email_template,
    PkceAuthorization,
};
use crate::pob2::{apply_parsed_pob2, parse_pob2_xml, resolve_pob2_xml};
use crate::store::save_snapshot_atomic;
use axum::extract::{Path as AxumPath, Query, Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{broadcast, Mutex, RwLock};
use tower_http::cors::{AllowOrigin, CorsLayer};

pub const DEFAULT_API_PORT: u16 = 48721;

const TRUSTED_ORIGINS: &[&str] = &[
    "tauri://localhost",
    "https://tauri.localhost",
    "http://tauri.localhost",
    "http://localhost:1420",
    "http://127.0.0.1:1420",
];

/// Broadcast events emitted by `CoreState` whenever HTTP or watcher mutations change
/// live character state or runtime/OAuth status.
#[derive(Debug, Clone)]
pub enum CoreEvent {
    SnapshotUpdated(LiveCharacterSnapshot),
    StatusUpdated(RuntimeStatus),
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
    pub paths: RwLock<DiscoveredPaths>,
    pub api_url: String,
    pub bind_mode: RwLock<String>,
    pub api_listening: RwLock<bool>,
    pub api_error: RwLock<Option<String>>,
    pub clipboard_watcher_enabled: RwLock<bool>,
    pub log_watcher_active: RwLock<bool>,
    pub oauth_client_id: RwLock<Option<String>>,
    pub oauth_contact_email: RwLock<String>,
    pub oauth_access_token: RwLock<Option<String>>,
    pub pending_pkce: RwLock<Option<PkceAuthorization>>,
    persist_lock: Mutex<()>,
    client_log_cursor: Mutex<ClientLogCursor>,
    events: broadcast::Sender<CoreEvent>,
}

impl CoreState {
    pub fn new(
        initial_snapshot: LiveCharacterSnapshot,
        paths: DiscoveredPaths,
        api_url: String,
        bind_mode: String,
    ) -> Arc<Self> {
        let (events, _) = broadcast::channel(64);
        Arc::new(Self {
            snapshot: RwLock::new(initial_snapshot),
            paths: RwLock::new(paths),
            api_url,
            bind_mode: RwLock::new(bind_mode),
            api_listening: RwLock::new(false),
            api_error: RwLock::new(None),
            clipboard_watcher_enabled: RwLock::new(false),
            log_watcher_active: RwLock::new(false),
            oauth_client_id: RwLock::new(std::env::var("EXILETOME_GGG_CLIENT_ID").ok()),
            oauth_contact_email: RwLock::new(
                std::env::var("EXILETOME_CONTACT_EMAIL")
                    .unwrap_or_else(|_| "dev@exiletome.local".to_string()),
            ),
            oauth_access_token: RwLock::new(None),
            pending_pkce: RwLock::new(None),
            persist_lock: Mutex::new(()),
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

    /// Serializes atomic snapshot writes off the Tokio executor, cloning the latest snapshot
    /// inside `persist_lock` so concurrent updates can never collide or write out of order.
    pub async fn persist_snapshot(&self) {
        let _persist_guard = self.persist_lock.lock().await;
        let _ = self.persist_snapshot_locked().await;
    }

    /// Serializes atomic snapshot writes and `CoreEvent::SnapshotUpdated` broadcasts under
    /// `persist_lock` using the fresh snapshot cloned inside the lock so concurrent updates
    /// cannot emit stale state after a newer snapshot.
    pub async fn persist_and_emit_snapshot(&self) -> LiveCharacterSnapshot {
        let _persist_guard = self.persist_lock.lock().await;
        let snap = self.persist_snapshot_locked().await;
        self.emit_snapshot_updated(snap.clone());
        snap
    }

    /// Reads and parses the discovered `Client.txt` inside `spawn_blocking` (incremental tailing
    /// by default, or full rescan when requested), then acquires `snapshot.write()` only for the
    /// brief in-memory merge before persisting and broadcasting updates.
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

        let has_changes = parsed.matched_lines > 0
            || (!parsed.is_full_scan && parsed.current_scene_name.is_some());

        if !has_changes {
            drop(cursor_guard);
            let current = self.snapshot.read().await.clone();
            return Ok((0, current));
        }

        let events_parsed = {
            let mut snap = self.snapshot.write().await;
            apply_parsed_client_log(parsed, &mut snap)
        };
        drop(cursor_guard);

        let result = if events_parsed > 0 {
            self.persist_and_emit_snapshot().await
        } else {
            self.snapshot.read().await.clone()
        };

        Ok((events_parsed, result))
    }

    pub async fn runtime_status(&self) -> RuntimeStatus {
        let paths = self.paths.read().await.clone();
        let client_id = self.oauth_client_id.read().await.clone();
        let has_token = self.oauth_access_token.read().await.is_some();
        RuntimeStatus {
            api_url: self.api_url.clone(),
            bind_mode: self.bind_mode.read().await.clone(),
            anti_ban_compliant: true,
            api_listening: *self.api_listening.read().await,
            api_error: self.api_error.read().await.clone(),
            paths,
            clipboard_watcher_enabled: *self.clipboard_watcher_enabled.read().await,
            log_watcher_active: *self.log_watcher_active.read().await,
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

/// Blocks DNS-rebinding Host headers, untrusted browser origins, cross-site browser requests,
/// and non-JSON simple POSTs (which browsers could otherwise dispatch without CORS preflight).
async fn origin_guard_middleware(
    State(state): State<Arc<CoreState>>,
    req: Request,
    next: Next,
) -> Response {
    // Validate HTTP Host header (and URI authority if present) before any route/method bypasses
    // to prevent DNS rebinding attacks against loopback endpoints.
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

    // GGG OAuth 2.1 browser redirects arrive via top-level cross-site GET navigation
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
        .route("/api/loadout/item/{slot}", delete(delete_item_handler))
        .route("/api/import/pob2", post(import_pob2_handler))
        .route("/api/build-planner", get(list_build_planner_handler))
        .route(
            "/api/build-planner/export",
            post(export_build_planner_handler),
        )
        .route("/api/oauth/template", get(oauth_template_handler))
        .route("/api/oauth/config", post(set_oauth_config_handler))
        .route(
            "/api/oauth/authorize-url",
            post(oauth_authorize_url_handler),
        )
        .route("/api/oauth/callback", get(oauth_callback_handler))
        .route("/api/oauth/characters", get(oauth_characters_handler))
        .route("/api/oauth/sync", post(oauth_sync_character_handler))
        .layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            origin_guard_middleware,
        ))
        .layer(cors)
        .with_state(state)
}

/// Binds and serves ExileTome's embedded Local API on `bind_addr` (e.g., `127.0.0.1:48721`),
/// publishing bind state changes onto `CoreState` so the desktop UI never reports a false online status.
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
struct CaptureClipboardRequest {
    raw_text: String,
    slot_override: Option<String>,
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

    match parse_poe2_clipboard_item(&req.raw_text, slot_override.clone()) {
        Ok(mut item) => {
            if slot_override.is_none() && !is_equippable_item(&item) {
                return json_err(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "Item is not equippable (Currency, Gem, or unknown slot). Select a slot override if intended.",
                )
                .into_response();
            }

            let (key, saved_item) = {
                let mut snap = state.snapshot.write().await;
                // Smart ring slot assignment: if Ring1 is already taken by a different item, use Ring2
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
                "slot": key,
                "item": saved_item,
            }))
            .into_response()
        }
        Err(e) => json_err(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()).into_response(),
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

#[derive(Debug, Deserialize)]
struct ImportPob2Request {
    input: String,
}

async fn import_pob2_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<ImportPob2Request>,
) -> impl IntoResponse {
    // Perform network fetch, decompression, and XML parsing with NO snapshot lock held
    let xml = match resolve_pob2_xml(&req.input).await {
        Ok(xml) => xml,
        Err(e) => return json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    };

    let parsed = match tokio::task::spawn_blocking(move || parse_pob2_xml(&xml)).await {
        Ok(Ok(parsed)) => parsed,
        Ok(Err(e)) => return json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
        Err(e) => {
            return json_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("PoB2 parse task failed: {e}"),
            )
            .into_response();
        }
    };

    let summary = {
        let mut snap = state.snapshot.write().await;
        apply_parsed_pob2(parsed, &mut snap)
    };

    let snapshot = state.persist_and_emit_snapshot().await;

    Json(serde_json::json!({
        "class_name": summary.class_name,
        "ascendancy": summary.ascendancy,
        "level": summary.level,
        "items_imported": summary.items_imported,
        "skill_groups_imported": summary.skill_groups_imported,
        "snapshot": snapshot,
    }))
    .into_response()
}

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
    // Handle explicit OAuth provider error responses (e.g., ?error=access_denied)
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

    // Inspect and verify pending_pkce BEFORE calling .take() so stray/forged callbacks
    // with an invalid state cannot destroy an in-progress login.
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

    // Perform external GGG API HTTP request with NO snapshot lock held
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
