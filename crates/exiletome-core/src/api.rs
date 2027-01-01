use crate::ai::{
    launch_cli_login, load_ai_config, run_ai_evaluate_drop, run_ai_skills_screen_scan,
    run_ai_stash_audit, run_ai_stash_tab_scan, run_ai_vision_scan, run_passive_options_reanalysis,
    run_strategist_chat, save_ai_config_atomic, test_ai_connection, AiConfig, AiConfigUpdate,
    AiProviderKind,
};
use crate::build_planner::{
    build_file_from_snapshot, export_build_planner_file, list_build_planner_files,
};
use crate::client_log::{apply_parsed_client_log, read_client_log_incremental, ClientLogCursor};
use crate::clipboard::{infer_gem_kind, parse_poe2_clipboard_any, ParsedClipboardEntry};
use crate::english_names::{
    canonicalize_equipped_item_to_english, canonicalize_gem_to_english,
    canonicalize_stash_item_to_english, display_name_for_english,
};
use crate::eval_cache::{
    compute_eval_fingerprint, find_matching_equipped_slot, load_eval_cache, save_eval_cache_atomic,
    EvalLruCache,
};
use crate::gnome_bridge::{detect_gnome_bridge_status, install_gnome_overlay_bridge_extension};
use crate::ledger::{
    apply_ledger_patch, hold_triage_drop, load_ledger_store, prune_expired_triage_items,
    push_chat_turn, push_held_gear_drop, push_triage_drop, reconcile_ledger_and_stash,
    reconcile_ledger_with_snapshot, save_ledger_store_atomic, CharacterLedger, ChatTurn,
    DropVerdict, EvaluatedDrop, LedgerDecision, LedgerStore, MAX_DECISIONS,
};
use crate::models::{
    CaptureMode, CapturedGem, CapturedStashItem, DataSource, DiscoveredPaths, EquippedItem,
    GearSlot, GemLinkGroup, GnomeBridgeStatus, LiveCharacterSnapshot, OAuthConfigState,
    PendingTriageItem, RuntimeStatus,
};
use crate::oauth::{
    apply_ggg_character_detail, build_pkce_authorization, exchange_authorization_code,
    fetch_poe2_character_detail, fetch_poe2_characters, ggg_registration_email_template,
    PkceAuthorization,
};
use crate::skilltree::{refresh_skilltree_from_ggg, SkillTreeGraph};
use crate::stash::{
    adjust_stash_stack_quantity, canonicalize_stash_stack_fields,
    classify_clipboard_entry_to_stash, merge_vision_stash_scan, parse_required_level,
    reconcile_stash_with_snapshot, sanitize_stash_tag, upsert_stash_stack, StashCaptureOutcome,
    StashDrawer, StashStackItem, UpsertQuantityMode,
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
use tokio::sync::{broadcast, Mutex, RwLock, Semaphore};
use tower_http::cors::{AllowOrigin, CorsLayer};

pub const DEFAULT_API_PORT: u16 = 48721;
const MAX_API_BODY_BYTES: usize = 512 * 1024;
const MAX_VISION_BODY_BYTES: usize = 12 * 1024 * 1024; // allows up to 8 MiB base64 PNG vision uploads
const MAX_LEDGER_CHAT_MESSAGE_BYTES: usize = 16 * 1024;
const MAX_CONCURRENT_TRIAGE_JOBS: usize = 3;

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
    #[serde(default)]
    pub unlocked_stash_items: Vec<String>,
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

struct PendingTriageGuard {
    pending: Arc<RwLock<Vec<PendingTriageItem>>>,
    id: String,
    armed: bool,
}

impl PendingTriageGuard {
    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for PendingTriageGuard {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        if let Ok(mut guard) = self.pending.try_write() {
            guard.retain(|p| p.id != self.id);
            return;
        }
        let pending = Arc::clone(&self.pending);
        let id = std::mem::take(&mut self.id);
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let mut guard = pending.write().await;
                guard.retain(|p| p.id != id);
            });
        }
    }
}

pub struct CoreState {
    pub snapshot: RwLock<LiveCharacterSnapshot>,
    pub ledger_store: RwLock<LedgerStore>,
    pub ai_config: RwLock<AiConfig>,
    pub skilltree: RwLock<Arc<SkillTreeGraph>>,
    pub eval_cache: RwLock<EvalLruCache>,
    pub pending_triage: Arc<RwLock<Vec<PendingTriageItem>>>,
    pub gnome_bridge: RwLock<GnomeBridgeStatus>,
    pub paths: RwLock<DiscoveredPaths>,
    pub api_url: String,
    pub bind_mode: RwLock<String>,
    pub api_listening: RwLock<bool>,
    pub api_error: RwLock<Option<String>>,
    pub clipboard_watcher_enabled: RwLock<bool>,
    pub capture_mode: RwLock<CaptureMode>,
    pub active_weapon_set: RwLock<u8>,
    pub active_skill_group: RwLock<Option<String>>,
    pub log_watcher_active: RwLock<bool>,
    pub overlay_open: RwLock<bool>,
    pub overlay_mode: RwLock<String>,
    pub second_screen_open: RwLock<bool>,
    pub gamepad_connected: RwLock<bool>,
    pub oauth_client_id: RwLock<Option<String>>,
    pub oauth_contact_email: RwLock<String>,
    pub oauth_access_token: RwLock<Option<String>>,
    pub pending_pkce: RwLock<Option<PkceAuthorization>>,
    triage_semaphore: Arc<Semaphore>,
    persist_lock: Mutex<()>,
    ledger_persist_lock: Mutex<()>,
    ai_config_persist_lock: Mutex<()>,
    eval_cache_persist_lock: Mutex<()>,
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
        if paths.eval_cache_path.is_empty() {
            paths.eval_cache_path = base_dir
                .join("eval-cache.json")
                .to_string_lossy()
                .to_string();
        }
        if paths.skilltree_cache_path.is_empty() {
            paths.skilltree_cache_path = base_dir
                .join("cache")
                .join("poe2-skilltree.json")
                .to_string_lossy()
                .to_string();
        }

        let initial_ledger = load_ledger_store(Path::new(&paths.ledger_file_path));
        let initial_ai = load_ai_config(Path::new(&paths.ai_config_path));
        let initial_tree = SkillTreeGraph::load_with_cache(Path::new(&paths.skilltree_cache_path));
        let initial_cache = load_eval_cache(Path::new(&paths.eval_cache_path));
        let initial_bridge = detect_gnome_bridge_status();
        let (events, _) = broadcast::channel(128);

        Arc::new(Self {
            snapshot: RwLock::new(initial_snapshot),
            ledger_store: RwLock::new(initial_ledger),
            ai_config: RwLock::new(initial_ai),
            skilltree: RwLock::new(initial_tree),
            eval_cache: RwLock::new(initial_cache),
            pending_triage: Arc::new(RwLock::new(Vec::new())),
            gnome_bridge: RwLock::new(initial_bridge),
            paths: RwLock::new(paths),
            api_url,
            bind_mode: RwLock::new(bind_mode),
            api_listening: RwLock::new(false),
            api_error: RwLock::new(None),
            // Native always-on Ctrl+C passive listening in Evaluate (Triage) mode by default!
            clipboard_watcher_enabled: RwLock::new(true),
            capture_mode: RwLock::new(CaptureMode::Evaluate),
            active_weapon_set: RwLock::new(1),
            active_skill_group: RwLock::new(None),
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
            triage_semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_TRIAGE_JOBS)),
            persist_lock: Mutex::new(()),
            ledger_persist_lock: Mutex::new(()),
            ai_config_persist_lock: Mutex::new(()),
            eval_cache_persist_lock: Mutex::new(()),
            client_log_cursor: Mutex::new(ClientLogCursor::default()),
            events,
        })
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<CoreEvent> {
        self.events.subscribe()
    }

    #[cfg(test)]
    pub(crate) fn triage_semaphore(&self) -> &Arc<Semaphore> {
        &self.triage_semaphore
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

    pub async fn persist_eval_cache(&self) {
        let _guard = self.eval_cache_persist_lock.lock().await;
        let cache = self.eval_cache.read().await.clone();
        let path = PathBuf::from(self.paths.read().await.eval_cache_path.clone());
        let path_for_log = path.clone();
        match tokio::task::spawn_blocking(move || save_eval_cache_atomic(&path, &cache)).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => tracing::error!(
                "Failed to persist eval cache to {}: {e}",
                path_for_log.display()
            ),
            Err(e) => tracing::error!(
                "Eval cache persist task failed for {}: {e}",
                path_for_log.display()
            ),
        }
    }

    pub async fn active_ledger(&self) -> CharacterLedger {
        let snap = self.snapshot.read().await.clone();
        let tree = self.skilltree.read().await.clone();
        let (lang, en_names) = {
            let cfg = self.ai_config.read().await;
            (cfg.response_language.clone(), cfg.english_game_names)
        };
        let key = LedgerStore::active_key_for_snapshot(&snap);
        let (changed, result) = {
            let mut store = self.ledger_store.write().await;
            let ledger = store.get_or_create_mut(&key);
            let (mut changed, _) = reconcile_ledger_and_stash(ledger, &snap, &lang, en_names, None);
            changed += prune_expired_triage_items(ledger, Utc::now());

            // Auto-clean legacy hallucinated/already-allocated passive roadmap entries once the official GGG tree is loaded
            if !ledger.passive_roadmap.is_empty()
                && (!snap.allocated_passives.is_empty() || !snap.oauth_passive_hashes.is_empty())
                && tree.roadmap_needs_cleanup(
                    &ledger.passive_roadmap,
                    &snap,
                    &ledger.planned_passive_ids,
                )
            {
                let prev = ledger.passive_roadmap.clone();
                let cleaned =
                    tree.validate_recommendations(prev, &snap, &ledger.planned_passive_ids, 5);
                if cleaned != ledger.passive_roadmap {
                    ledger.passive_roadmap = cleaned;
                    ledger.updated_at = Utc::now();
                    changed += 1;
                }
            }
            (changed, ledger.clone())
        };
        if changed > 0 {
            let _ = self.persist_and_emit_active_ledger().await;
        }
        result
    }

    /// Reconciles Smart Stash alerts against the latest snapshot (empty sockets, level unlocks,
    /// ready upgrades, uncut gems) and persists + emits `LedgerUpdated` when alerts changed.
    pub async fn refresh_stash_alerts(&self) -> CharacterLedger {
        let snap = self.snapshot.read().await.clone();
        let (lang, en_names) = {
            let cfg = self.ai_config.read().await;
            (cfg.response_language.clone(), cfg.english_game_names)
        };
        let key = LedgerStore::active_key_for_snapshot(&snap);
        let changed = {
            let mut store = self.ledger_store.write().await;
            let ledger = store.get_or_create_mut(&key);
            let (c, _) = reconcile_ledger_and_stash(ledger, &snap, &lang, en_names, None);
            c
        };
        if changed > 0 {
            self.persist_and_emit_active_ledger().await
        } else {
            let store = self.ledger_store.read().await;
            store.get_or_default(&key)
        }
    }

    /// Captures a parsed PoE 2 `Ctrl+C` entry directly into Smart Stash (Gear/Bases → `held_items`,
    /// Gems / Runes & Socketables / Currency → `smart_stash.items`) and reconciles live alerts.
    pub async fn capture_parsed_into_stash(
        &self,
        parsed: ParsedClipboardEntry,
        stash_tag: Option<String>,
    ) -> (String, String, CharacterLedger) {
        let snap = self.snapshot.read().await.clone();
        let (lang, en_names) = {
            let cfg = self.ai_config.read().await;
            (cfg.response_language.clone(), cfg.english_game_names)
        };
        let key = LedgerStore::active_key_for_snapshot(&snap);
        let outcome = classify_clipboard_entry_to_stash(parsed, stash_tag, &lang, en_names);
        let (kind, item_name) = {
            let mut store = self.ledger_store.write().await;
            let ledger = store.get_or_create_mut(&key);
            let res = match outcome {
                StashCaptureOutcome::HeldGear(drop) => {
                    let name = drop.item.name.clone();
                    push_held_gear_drop(ledger, *drop);
                    ("stash_gear".to_string(), name)
                }
                StashCaptureOutcome::Stack(stack_item, mode) => {
                    let name = format!("{} (×{})", stack_item.name, stack_item.quantity);
                    upsert_stash_stack(&mut ledger.smart_stash, stack_item, mode);
                    ("stash_stack".to_string(), name)
                }
            };
            reconcile_stash_with_snapshot(ledger, &snap, &lang, en_names, None);
            ledger.updated_at = Utc::now();
            res
        };
        let ledger = self.persist_and_emit_active_ledger().await;
        (kind, item_name, ledger)
    }

    /// Scans an open PoE 2 Stash Tab screenshot via multimodal Vision AI, merges all visible
    /// non-zero currency/rune/gem stacks into Smart Stash, reconciles alerts, and emits updates.
    pub async fn scan_stash_tab_image(
        &self,
        image_path: &Path,
        drawer_hint: Option<&str>,
    ) -> Result<(String, usize, String, CharacterLedger), crate::ai::AiError> {
        let config = self.ai_config.read().await.clone();
        let scan_res = run_ai_stash_tab_scan(&config, image_path, drawer_hint).await?;
        let snap = self.snapshot.read().await.clone();
        let key = LedgerStore::active_key_for_snapshot(&snap);
        let count = {
            let mut store = self.ledger_store.write().await;
            let ledger = store.get_or_create_mut(&key);
            let n = merge_vision_stash_scan(
                &mut ledger.smart_stash,
                scan_res.items,
                scan_res.replace_drawer,
            );
            reconcile_stash_with_snapshot(
                ledger,
                &snap,
                &config.response_language,
                config.english_game_names,
                None,
            );
            ledger.updated_at = Utc::now();
            n
        };
        let updated = self.persist_and_emit_active_ledger().await;
        Ok((scan_res.detected_tab, count, scan_res.summary, updated))
    }

    /// Places an `EquippedItem` into the appropriate gear slot using Weapon Set 1 defaults.
    pub fn place_equipped_item(
        snap: &mut LiveCharacterSnapshot,
        item: EquippedItem,
        explicit_key: Option<&str>,
    ) -> String {
        Self::place_equipped_item_with_set(snap, item, explicit_key, 1)
    }

    /// Places an `EquippedItem` into the appropriate gear slot (`Weapon1/Weapon2`,
    /// `Offhand1/Offhand2`, LRU `Ring1/Ring2`, LRU multi-`Charm`/`Charm2`/`Charm3`,
    /// or `socketed_jewels` for passive tree Jewel Sockets). Automatically clears stale
    /// Offhand items when equipping a two-handed weapon that locks the offhand.
    pub fn place_equipped_item_with_set(
        snap: &mut LiveCharacterSnapshot,
        mut item: EquippedItem,
        explicit_key: Option<&str>,
        active_weapon_set: u8,
    ) -> String {
        // Ensure strictly monotonic captured_at so back-to-back LRU ordering is deterministic
        let now = Utc::now();
        let max_ts = snap
            .equipped_items
            .values()
            .chain(snap.socketed_jewels.values())
            .map(|e| e.captured_at)
            .max();
        item.captured_at = match max_ts {
            Some(prev) if prev >= now => prev + chrono::Duration::milliseconds(1),
            _ => now,
        };

        // Explicit jewel socket assignment (e.g. "jewel_slot2013")
        if let Some(ek) = explicit_key {
            let trimmed = ek.trim();
            if trimmed.starts_with("jewel_slot") || trimmed.starts_with("Jewel:") {
                let sock_id = trimmed
                    .strip_prefix("Jewel:")
                    .unwrap_or(trimmed)
                    .to_string();
                item.slot = GearSlot::Jewel;
                snap.socketed_jewels.insert(sock_id.clone(), item);
                snap.record_source(DataSource::Clipboard);
                snap.updated_at = Utc::now();
                return format!("Jewel:{sock_id}");
            }
        }

        let slot_override = explicit_key
            .map(GearSlot::from_key)
            .filter(|s| *s != GearSlot::Unknown);
        if let Some(ref ov) = slot_override {
            item.slot = ov.clone();
        }

        // Socketed Jewel auto-placement into allocated passive Jewel Sockets (with LRU fallback)
        if item.slot == GearSlot::Jewel {
            let mut allocated_sockets: Vec<String> = snap
                .allocated_passives
                .keys()
                .filter(|k| k.to_lowercase().contains("jewel"))
                .cloned()
                .collect();
            allocated_sockets.sort();

            let target_socket = allocated_sockets
                .iter()
                .find(|sid| {
                    snap.socketed_jewels
                        .get(*sid)
                        .is_some_and(|j| same_equipped_identity(j, &item))
                })
                .or_else(|| {
                    allocated_sockets
                        .iter()
                        .find(|sid| !snap.socketed_jewels.contains_key(*sid))
                })
                .or_else(|| {
                    allocated_sockets.iter().min_by_key(|sid| {
                        snap.socketed_jewels
                            .get(*sid)
                            .map(|j| j.captured_at)
                            .unwrap_or(item.captured_at)
                    })
                })
                .cloned()
                .unwrap_or_else(|| "jewel_slot_1".to_string());

            snap.socketed_jewels.insert(target_socket.clone(), item);
            snap.record_source(DataSource::Clipboard);
            snap.updated_at = Utc::now();
            return format!("Jewel:{target_socket}");
        }

        // Weapon Set I / II routing when no explicit slot override was given
        if slot_override.is_none() {
            let is_talisman = is_talisman_item(&item);
            if active_weapon_set == 2 {
                match item.slot {
                    GearSlot::Weapon1 | GearSlot::Weapon2 => item.slot = GearSlot::Weapon2,
                    GearSlot::Offhand1 | GearSlot::Offhand2 => item.slot = GearSlot::Offhand2,
                    _ => {}
                }
            } else if item.slot == GearSlot::Weapon2 && is_talisman {
                let w1_has_non_talisman = snap
                    .equipped_items
                    .get("Weapon1")
                    .is_some_and(|w1| !is_talisman_item(w1));
                if !w1_has_non_talisman {
                    item.slot = GearSlot::Weapon1;
                }
            }
        }

        // Multi-Ring LRU auto-placement (Ring1 / Ring2 never clobber the ring just copied)
        if matches!(item.slot, GearSlot::Ring1 | GearSlot::Ring2) && slot_override.is_none() {
            let ring_slots = [GearSlot::Ring1, GearSlot::Ring2];
            if let Some(matched) = ring_slots.iter().find(|s| {
                snap.equipped_items
                    .get(s.as_key())
                    .is_some_and(|eq| same_equipped_identity(eq, &item))
            }) {
                item.slot = matched.clone();
            } else if let Some(empty) = ring_slots
                .iter()
                .find(|s| !snap.equipped_items.contains_key(s.as_key()))
            {
                item.slot = empty.clone();
            } else {
                let oldest = ring_slots
                    .iter()
                    .min_by_key(|s| {
                        snap.equipped_items
                            .get(s.as_key())
                            .map(|e| e.captured_at)
                            .unwrap_or(item.captured_at)
                    })
                    .cloned()
                    .unwrap_or(GearSlot::Ring1);
                item.slot = oldest;
            }
        }

        // Multi-Charm (`Patuá`) LRU auto-placement with rapid-session expansion up to 3 slots
        if item.slot.is_charm() && slot_override.is_none() {
            let charm_slots = [GearSlot::Charm, GearSlot::Charm2, GearSlot::Charm3];
            // 1. Exact same charm already equipped in any charm slot -> refresh in-place
            if let Some(matched) = charm_slots.iter().find(|s| {
                snap.equipped_items
                    .get(s.as_key())
                    .is_some_and(|eq| same_equipped_identity(eq, &item))
            }) {
                item.slot = matched.clone();
            } else {
                let base_cap = snap.charm_slot_capacity().clamp(1, 3);
                let all_allowed_occupied_and_recent = (0..base_cap).all(|i| {
                    snap.equipped_items
                        .get(charm_slots[i].as_key())
                        .is_some_and(|eq| (item.captured_at - eq.captured_at).num_seconds() <= 180)
                });
                let effective_cap = if all_allowed_occupied_and_recent && base_cap < 3 {
                    base_cap + 1
                } else {
                    base_cap
                };
                let allowed_slots = &charm_slots[..effective_cap];

                // 2. First empty slot within effective capacity
                if let Some(empty) = allowed_slots
                    .iter()
                    .find(|s| !snap.equipped_items.contains_key(s.as_key()))
                {
                    item.slot = empty.clone();
                } else {
                    // 3. All allowed charm slots occupied -> replace OLDEST captured charm (LRU)
                    let oldest = allowed_slots
                        .iter()
                        .min_by_key(|s| {
                            snap.equipped_items
                                .get(s.as_key())
                                .map(|e| e.captured_at)
                                .unwrap_or(item.captured_at)
                        })
                        .cloned()
                        .unwrap_or(GearSlot::Charm);
                    item.slot = oldest;
                }
            }
        }

        // Enforce 2H weapon / Bow+Quiver / Offhand compatibility within the same weapon set:
        // (1) 2H weapons locking offhand clear Offhand1/Offhand2 unconditionally;
        //     Bows (2H that don't lock offhand) clear Offhand1/Offhand2 unless it is a Quiver.
        // (2) Equipping an offhand clears Weapon1/Weapon2 if it holds an incompatible 2H weapon
        //     (locks_offhand(), or any 2H weapon when the new offhand is not a Quiver).
        match item.slot {
            GearSlot::Weapon1 | GearSlot::Weapon2 => {
                let offhand_key = if item.slot == GearSlot::Weapon1 {
                    "Offhand1"
                } else {
                    "Offhand2"
                };
                if item.locks_offhand() {
                    snap.equipped_items.remove(offhand_key);
                } else if item.is_two_handed() {
                    let keep_quiver = snap
                        .equipped_items
                        .get(offhand_key)
                        .is_some_and(EquippedItem::is_quiver);
                    if !keep_quiver {
                        snap.equipped_items.remove(offhand_key);
                    }
                }
            }
            GearSlot::Offhand1 | GearSlot::Offhand2 => {
                let weapon_key = if item.slot == GearSlot::Offhand1 {
                    "Weapon1"
                } else {
                    "Weapon2"
                };
                let offhand_is_quiver = item.is_quiver();
                let weapon_incompatible = snap.equipped_items.get(weapon_key).is_some_and(|w| {
                    w.locks_offhand() || (w.is_two_handed() && !offhand_is_quiver)
                });
                if weapon_incompatible {
                    snap.equipped_items.remove(weapon_key);
                }
            }
            _ => {}
        }

        let key = item.slot.as_key().to_string();
        snap.equipped_items.insert(key.clone(), item);
        snap.record_source(DataSource::Clipboard);
        snap.updated_at = Utc::now();
        key
    }

    /// Upserts a captured gem into `snapshot.captured_gems` (deduplicated by canonical name + kind).
    pub fn upsert_captured_gem(snap: &mut LiveCharacterSnapshot, gem: CapturedGem) -> CapturedGem {
        if let Some(existing) = snap
            .captured_gems
            .iter_mut()
            .find(|g| same_canonical_skill_name(&g.name, &gem.name) && g.kind == gem.kind)
        {
            *existing = gem.clone();
        } else {
            snap.captured_gems.push(gem.clone());
        }
        snap.record_source(DataSource::Clipboard);
        snap.updated_at = Utc::now();
        gem
    }

    /// Upserts a captured gem AND automatically builds/links `snapshot.skill_groups`:
    /// - Active or Spirit Skill Gem -> creates/updates its `GemLinkGroup` (preserving existing supports)
    ///   and selects it as `active_skill_group` so subsequent Support Gem Ctrl+C copies auto-link to it!
    /// - Support Gem -> auto-attaches to `explicit_skill_target`, `active_skill_group`, or the latest
    ///   skill group (up to 5 unique supports per skill).
    ///
    /// Returns a capture slot label (`"Skill:<name>"`, `"Support:<skill>"`, or `"Gem"`).
    pub fn upsert_skill_gem_with_linking(
        snap: &mut LiveCharacterSnapshot,
        gem: CapturedGem,
        active_skill_name: &mut Option<String>,
        explicit_skill_target: Option<&str>,
    ) -> String {
        let saved = Self::upsert_captured_gem(snap, gem);
        match saved.kind.as_str() {
            "active" | "spirit" => {
                if let Some(group) = snap
                    .skill_groups
                    .iter_mut()
                    .find(|g| same_canonical_skill_name(&g.active_gem, &saved.name))
                {
                    group.active_gem = saved.name.clone();
                    if saved.level.is_some() {
                        group.level = saved.level;
                    }
                    if saved.quality.is_some() {
                        group.quality = saved.quality;
                    }
                    group.slot = saved.kind.clone();
                    group.enabled = true;
                    group.source = saved.source.clone();
                } else {
                    snap.skill_groups.push(GemLinkGroup {
                        slot: saved.kind.clone(),
                        active_gem: saved.name.clone(),
                        level: saved.level,
                        quality: saved.quality,
                        enabled: true,
                        supports: Vec::new(),
                        source: saved.source.clone(),
                    });
                }
                *active_skill_name = Some(saved.name.clone());
                format!("Skill:{}", saved.name)
            }
            "support" => {
                let target_name = explicit_skill_target
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .or_else(|| active_skill_name.clone())
                    .or_else(|| snap.skill_groups.last().map(|g| g.active_gem.clone()));
                if let Some(target) = target_name {
                    if let Some(group) = snap
                        .skill_groups
                        .iter_mut()
                        .find(|g| same_canonical_skill_name(&g.active_gem, &target))
                    {
                        if !group
                            .supports
                            .iter()
                            .any(|s| same_canonical_skill_name(s, &saved.name))
                            && group.supports.len() < 5
                        {
                            group.supports.push(saved.name.clone());
                        }
                        let linked_to = group.active_gem.clone();
                        return format!("Support:{linked_to}");
                    }
                }
                "Gem".to_string()
            }
            _ => "Gem".to_string(),
        }
    }

    /// Scans an open PoE 2 Skills panel (`G`) screenshot via Vision AI and merges all detected
    /// skills, levels, and supports into `snapshot.skill_groups` (preserving existing Ctrl+C supports!).
    pub async fn scan_skills_screen_image(
        &self,
        image_path: &Path,
    ) -> Result<(usize, String, LiveCharacterSnapshot), crate::ai::AiError> {
        let config = self.ai_config.read().await.clone();
        let scan_res = run_ai_skills_screen_scan(&config, image_path).await?;
        let count = scan_res.groups.len();
        {
            let mut snap = self.snapshot.write().await;
            for incoming in scan_res.groups {
                let incoming_name = incoming.active_gem.clone();
                let incoming_level = incoming.level;
                let incoming_quality = incoming.quality;
                let incoming_slot = incoming.slot.clone();
                if let Some(existing) = snap
                    .skill_groups
                    .iter_mut()
                    .find(|g| same_canonical_skill_name(&g.active_gem, &incoming.active_gem))
                {
                    existing.active_gem = incoming.active_gem.clone();
                    if incoming.level.is_some() {
                        existing.level = incoming.level;
                    }
                    if incoming.quality.is_some() {
                        existing.quality = incoming.quality;
                    }
                    if !incoming.slot.is_empty() {
                        existing.slot = incoming.slot;
                    }
                    for sup in incoming.supports {
                        if !existing
                            .supports
                            .iter()
                            .any(|s| same_canonical_skill_name(s, &sup))
                            && existing.supports.len() < 5
                        {
                            existing.supports.push(sup);
                        }
                    }
                } else {
                    snap.skill_groups.push(incoming);
                }
                for g in snap.captured_gems.iter_mut() {
                    if (g.kind == "active" || g.kind == "spirit")
                        && same_canonical_skill_name(&g.name, &incoming_name)
                    {
                        g.name = incoming_name.clone();
                        if incoming_level.is_some() {
                            g.level = incoming_level;
                        }
                        if incoming_quality.is_some() {
                            g.quality = incoming_quality;
                        }
                        if incoming_slot.eq_ignore_ascii_case("active")
                            || incoming_slot.eq_ignore_ascii_case("spirit")
                        {
                            g.kind = incoming_slot.to_lowercase();
                        }
                    }
                }
            }
            snap.record_source(DataSource::ScreenVision);
            snap.updated_at = Utc::now();
        }
        let updated_snap = self.persist_and_emit_snapshot().await;
        let _ = self.refresh_stash_alerts().await;
        Ok((count, scan_res.summary, updated_snap))
    }

    /// Evaluates a `CapturedStashItem` using:
    /// 1. Instant equipped-item check (<1ms)
    /// 2. Persistent 500-item disk LRU cache (<5ms)
    /// 3. Parallel worker pool (up to 3 concurrent <30s AI evaluations) with live `pending_triage` tracking.
    pub async fn evaluate_stash_item(
        &self,
        mut item: CapturedStashItem,
    ) -> Result<(EvaluatedDrop, CharacterLedger), crate::ai::AiError> {
        let config = self.ai_config.read().await.clone();
        if config.english_game_names {
            canonicalize_stash_item_to_english(&mut item);
        }
        let snap = self.snapshot.read().await.clone();
        let ledger_snapshot = self.active_ledger().await;

        // 1. Instant short-circuit if the item is already equipped verbatim
        if let Some(eq_slot) = find_matching_equipped_slot(&item, &snap) {
            let is_pt = config.response_language == "pt-BR";
            let eval = EvaluatedDrop {
                id: format!("eval-{:08x}", rand::random::<u32>()),
                item: item.clone(),
                verdict: DropVerdict::Keep,
                score: 100,
                headline: if is_pt {
                    format!("Já equipado em {eq_slot}")
                } else {
                    format!("Already equipped in {eq_slot}")
                },
                comparison: vec![if is_pt {
                    "Idêntico ao item equipado".to_string()
                } else {
                    "Matches currently equipped item".to_string()
                }],
                reasoning: if is_pt {
                    "Este item é idêntico ao que você já está usando — nenhuma chamada de IA foi necessária."
                        .to_string()
                } else {
                    "This item matches what you already have equipped — skipped redundant AI evaluation."
                        .to_string()
                },
                equipped_item_name: Some(item.name.clone()),
                evaluated_by: "Local Match".to_string(),
                evaluated_at: Utc::now(),
                from_cache: true,
                stash_tag: None,
                required_level: parse_required_level(&item.requirements, item.raw_text.as_deref()),
                audit_action: None,
                audit_note: None,
            };
            let key = LedgerStore::active_key_for_snapshot(&snap);
            {
                let mut store = self.ledger_store.write().await;
                let ledger = store.get_or_create_mut(&key);
                push_triage_drop(ledger, eval.clone());
            }
            let updated_ledger = self.persist_and_emit_active_ledger().await;
            self.emit_drop_evaluated(eval.clone());
            return Ok((eval, updated_ledger));
        }

        // 2. Persistent 500-item Disk LRU Cache lookup (<5ms!)
        let fingerprint = compute_eval_fingerprint(
            &item,
            &snap,
            &ledger_snapshot,
            &config.response_language,
            config.english_game_names,
        );
        let cache_hit = {
            let mut cache = self.eval_cache.write().await;
            cache.get(&fingerprint, &item)
        };
        if let Some(cached_eval) = cache_hit {
            self.persist_eval_cache().await;
            let key = LedgerStore::active_key_for_snapshot(&snap);
            {
                let mut store = self.ledger_store.write().await;
                let ledger = store.get_or_create_mut(&key);
                push_triage_drop(ledger, cached_eval.clone());
            }
            let updated_ledger = self.persist_and_emit_active_ledger().await;
            self.emit_drop_evaluated(cached_eval.clone());
            self.emit_status_updated().await;
            return Ok((cached_eval, updated_ledger));
        }

        // 3. Enqueue into parallel Triage worker pool with live pending card
        let pending_id = format!("pend-{:08x}", rand::random::<u32>());
        {
            let mut pending = self.pending_triage.write().await;
            pending.insert(
                0,
                PendingTriageItem {
                    id: pending_id.clone(),
                    name: item.name.clone(),
                    category: item.category.clone(),
                    slot: item.slot.as_key().to_string(),
                    started_at: Utc::now(),
                },
            );
            if pending.len() > 24 {
                pending.truncate(24);
            }
        }
        let mut pending_guard = PendingTriageGuard {
            pending: Arc::clone(&self.pending_triage),
            id: pending_id.clone(),
            armed: true,
        };
        self.emit_status_updated().await;

        let eval_res = match self.triage_semaphore.acquire().await {
            Ok(_permit) => run_ai_evaluate_drop(&config, &snap, &ledger_snapshot, &item).await,
            Err(_) => Err(crate::ai::AiError::InvalidResponse(
                "Triage worker pool closed".to_string(),
            )),
        };

        // Always clear pending card explicitly even if AI fails, times out, or semaphore closes
        {
            let mut pending = self.pending_triage.write().await;
            pending.retain(|p| p.id != pending_id);
        }
        pending_guard.disarm();

        let (eval, patch) = match eval_res {
            Ok(pair) => pair,
            Err(e) => {
                self.emit_status_updated().await;
                return Err(e);
            }
        };

        // Save to 500-item Disk LRU cache
        {
            let mut cache = self.eval_cache.write().await;
            cache.put(fingerprint, &eval);
        }
        self.persist_eval_cache().await;

        let latest_snap = self.snapshot.read().await.clone();
        let key = LedgerStore::active_key_for_snapshot(&latest_snap);
        {
            let mut store = self.ledger_store.write().await;
            let ledger = store.get_or_create_mut(&key);
            if let Some(p) = patch {
                apply_drop_eval_patch(ledger, p, &latest_snap);
            }
            push_triage_drop(ledger, eval.clone());
        }
        let updated_ledger = self.persist_and_emit_active_ledger().await;
        self.emit_drop_evaluated(eval.clone());
        self.emit_status_updated().await;
        Ok((eval, updated_ledger))
    }

    /// Re-analyzes the player's next reachable passive options against the official GGG graph
    /// (called when clicking a passive choice or allocating passives in-game).
    pub async fn reanalyze_passive_options(
        &self,
        chosen_node_ids: &[String],
        note: Option<&str>,
    ) -> Result<CharacterLedger, crate::ai::AiError> {
        let config = self.ai_config.read().await.clone();
        let snap = self.snapshot.read().await.clone();
        let tree = self.skilltree.read().await.clone();
        let ledger_snapshot = self.active_ledger().await;
        let effective_chosen =
            merge_planned_passive_ids(&ledger_snapshot.planned_passive_ids, chosen_node_ids);

        let (options, decision_note) = run_passive_options_reanalysis(
            &config,
            &snap,
            &ledger_snapshot,
            &tree,
            &effective_chosen,
            note,
        )
        .await?;

        let latest_snap = self.snapshot.read().await.clone();
        let key = LedgerStore::active_key_for_snapshot(&latest_snap);
        {
            let mut store = self.ledger_store.write().await;
            let ledger = store.get_or_create_mut(&key);
            ledger.passive_roadmap = options;
            reconcile_ledger_with_snapshot(ledger, &latest_snap);
            if let Some(dn) = decision_note.filter(|s| !s.trim().is_empty()) {
                ledger.decisions.push(LedgerDecision {
                    timestamp: Utc::now(),
                    summary: dn.trim().to_string(),
                });
                if ledger.decisions.len() > MAX_DECISIONS {
                    let drain = ledger.decisions.len() - MAX_DECISIONS;
                    ledger.decisions.drain(0..drain);
                }
            }
            ledger.updated_at = Utc::now();
        }
        Ok(self.persist_and_emit_active_ledger().await)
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
        let had_passive_ops = !parsed.passive_ops.is_empty();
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

        // Reconcile AI passive roadmap + Smart Stash level-unlock/rune alerts
        let key = LedgerStore::active_key_for_snapshot(&result);
        let tree = self.skilltree.read().await.clone();
        let (lang, en_names) = {
            let cfg = self.ai_config.read().await;
            (cfg.response_language.clone(), cfg.english_game_names)
        };
        let (migrated, reconciled_count, active_ledger, next_rec, unlocked_stash_items) = {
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
            let level_transition_prev = if is_incremental && new_level > prev_level {
                prev_level
            } else {
                None
            };
            let (mut changed, unlocked_items) =
                reconcile_ledger_and_stash(ledger, &result, &lang, en_names, level_transition_prev);
            if (had_passive_ops || changed > 0) && !ledger.passive_roadmap.is_empty() {
                let prev = ledger.passive_roadmap.clone();
                let validated =
                    tree.validate_recommendations(prev, &result, &ledger.planned_passive_ids, 5);
                if validated != ledger.passive_roadmap {
                    ledger.passive_roadmap = validated;
                    ledger.updated_at = Utc::now();
                    changed += 1;
                }
            }
            let next = ledger
                .passive_roadmap
                .iter()
                .find(|r| !r.completed && r.kind != "ascendancy")
                .or_else(|| ledger.passive_roadmap.iter().find(|r| !r.completed))
                .cloned();
            (migrated, changed, ledger.clone(), next, unlocked_items)
        };
        if migrated || reconciled_count > 0 {
            let _ = self.persist_and_emit_active_ledger().await;
        } else if key != prev_key {
            self.emit_ledger_updated(active_ledger);
        }

        // Notify overlay automatically on live level-up or quest passive reward (including unlocked Stash items!)
        let gained_level = is_incremental && new_level > prev_level;
        let gained_quest_pts = is_incremental && new_quest_passives > prev_quest_passives;
        if gained_level || gained_quest_pts {
            let format_next_step = |base_name: &str, rec: &crate::ledger::PassiveRecommendation| {
                if rec.path_steps.len() > 1 {
                    format!("{} → {base_name}", rec.path_steps[0])
                } else {
                    base_name.to_string()
                }
            };
            self.emit_level_up_alert(LevelUpAlertPayload {
                level: new_level,
                quest_passives: new_quest_passives.saturating_sub(prev_quest_passives),
                next_passive_pt: next_rec.as_ref().map(|r| format_next_step(&r.name_pt, r)),
                next_passive_en: next_rec.as_ref().map(|r| format_next_step(&r.name_en, r)),
                reason: next_rec.as_ref().map(|r| r.reason.clone()),
                unlocked_stash_items: if gained_level {
                    unlocked_stash_items
                } else {
                    Vec::new()
                },
            });
        }

        Ok((events_parsed, result))
    }

    pub async fn runtime_status(&self) -> RuntimeStatus {
        let paths = self.paths.read().await.clone();
        let client_id = self.oauth_client_id.read().await.clone();
        let has_token = self.oauth_access_token.read().await.is_some();
        let ai_pub = self.ai_config.read().await.public_status();
        let cache_stats = self.eval_cache.read().await.stats();
        let tree_stats = self.skilltree.read().await.status();
        let pending_triage = self.pending_triage.read().await.clone();
        let gnome_bridge = self.gnome_bridge.read().await.clone();
        RuntimeStatus {
            api_url: self.api_url.clone(),
            bind_mode: self.bind_mode.read().await.clone(),
            anti_ban_compliant: true,
            api_listening: *self.api_listening.read().await,
            api_error: self.api_error.read().await.clone(),
            paths,
            clipboard_watcher_enabled: *self.clipboard_watcher_enabled.read().await,
            capture_mode: *self.capture_mode.read().await,
            active_weapon_set: *self.active_weapon_set.read().await,
            active_skill_group: self.active_skill_group.read().await.clone(),
            english_game_names: ai_pub.english_game_names,
            log_watcher_active: *self.log_watcher_active.read().await,
            overlay_open: *self.overlay_open.read().await,
            overlay_mode: self.overlay_mode.read().await.clone(),
            second_screen_open: *self.second_screen_open.read().await,
            gamepad_connected: *self.gamepad_connected.read().await,
            ai_configured: ai_pub.configured,
            ai_provider_label: Some(ai_pub.provider_label),
            eval_cache_entries: cache_stats.entries,
            eval_cache_hits: cache_stats.total_hits,
            skilltree_nodes: tree_stats.total_nodes,
            pending_triage,
            gnome_bridge,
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
        .route(
            "/api/capture/weapon-set",
            post(set_active_weapon_set_handler),
        )
        .route("/api/loadout/item/{slot}", delete(delete_item_handler))
        .route(
            "/api/loadout/jewel/{socket_id}",
            delete(delete_jewel_handler),
        )
        .route("/api/loadout/gem/{id}", delete(delete_gem_handler))
        .route("/api/skills/active", post(set_active_skill_group_handler))
        .route("/api/skills/group", post(upsert_skill_group_handler))
        .route(
            "/api/skills/group/{name}",
            delete(delete_skill_group_handler),
        )
        .route(
            "/api/skills/scan-image",
            post(skills_scan_image_handler)
                .route_layer(DefaultBodyLimit::max(MAX_VISION_BODY_BYTES)),
        )
        .route("/api/passives/frontier", get(passives_frontier_handler))
        .route(
            "/api/passives/refresh-tree",
            post(passives_refresh_tree_handler),
        )
        .route("/api/cache/stats", get(cache_stats_handler))
        .route("/api/cache/clear", post(cache_clear_handler))
        .route("/api/overlay/toggle", post(overlay_toggle_handler))
        .route(
            "/api/overlay/gnome-bridge/install",
            post(gnome_bridge_install_handler),
        )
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
            "/api/ledger/passive/{id}/choose",
            post(ledger_choose_passive_handler),
        )
        .route(
            "/api/ledger/passives/reanalyze",
            post(ledger_reanalyze_passives_handler),
        )
        .route(
            "/api/ledger/triage/{id}/equip",
            post(ledger_equip_triage_handler),
        )
        .route(
            "/api/ledger/triage/{id}/hold",
            post(ledger_hold_triage_handler),
        )
        .route(
            "/api/ledger/triage/{id}",
            delete(ledger_delete_triage_handler),
        )
        .route(
            "/api/ledger/held/{id}/equip",
            post(ledger_equip_held_handler),
        )
        .route("/api/ledger/held/{id}/tag", post(ledger_tag_held_handler))
        .route("/api/ledger/held/{id}", delete(ledger_delete_held_handler))
        // Hybrid Smart Stash endpoints
        .route(
            "/api/stash/scan-image",
            post(stash_scan_image_handler)
                .route_layer(DefaultBodyLimit::max(MAX_VISION_BODY_BYTES)),
        )
        .route("/api/stash/item", post(stash_upsert_item_handler))
        .route(
            "/api/stash/item/{id}/quantity",
            post(stash_adjust_quantity_handler),
        )
        .route("/api/stash/item/{id}", delete(stash_delete_item_handler))
        .route("/api/stash/audit", post(stash_audit_handler))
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

fn is_talisman_item(item: &EquippedItem) -> bool {
    let cls = item.item_class.to_lowercase();
    let base = item.base_type.to_lowercase();
    cls.contains("talisman")
        || cls.contains("talismã")
        || cls.contains("talisma")
        || base.contains("talisman")
        || base.contains("talismã")
        || base.contains("talisma")
}

fn same_equipped_identity(a: &EquippedItem, b: &EquippedItem) -> bool {
    let na = display_name_for_english(&a.name, true)
        .trim()
        .to_lowercase();
    let nb = display_name_for_english(&b.name, true)
        .trim()
        .to_lowercase();
    let ba = display_name_for_english(&a.base_type, true)
        .trim()
        .to_lowercase();
    let bb = display_name_for_english(&b.base_type, true)
        .trim()
        .to_lowercase();
    na == nb
        && ba == bb
        && a.item_level == b.item_level
        && a.quality == b.quality
        && a.implicits == b.implicits
        && a.explicits == b.explicits
}

fn same_canonical_skill_name(a: &str, b: &str) -> bool {
    let a_trim = a.trim();
    let b_trim = b.trim();
    if a_trim.eq_ignore_ascii_case(b_trim) || a_trim.to_lowercase() == b_trim.to_lowercase() {
        return true;
    }
    let a_en = display_name_for_english(a_trim, true);
    let b_en = display_name_for_english(b_trim, true);
    a_en.eq_ignore_ascii_case(&b_en) || a_en.to_lowercase() == b_en.to_lowercase()
}

#[derive(Debug, Deserialize)]
struct SetCaptureModeRequest {
    mode: CaptureMode,
    #[serde(default)]
    weapon_set: Option<u8>,
}

async fn set_capture_mode_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<SetCaptureModeRequest>,
) -> impl IntoResponse {
    *state.capture_mode.write().await = req.mode;
    if let Some(ws) = req.weapon_set.filter(|&w| w == 1 || w == 2) {
        *state.active_weapon_set.write().await = ws;
    }
    state.emit_status_updated().await;
    Json(serde_json::json!({
        "mode": req.mode,
        "weapon_set": *state.active_weapon_set.read().await,
    }))
}

#[derive(Debug, Deserialize)]
struct SetActiveWeaponSetRequest {
    weapon_set: u8,
}

async fn set_active_weapon_set_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<SetActiveWeaponSetRequest>,
) -> impl IntoResponse {
    if req.weapon_set != 1 && req.weapon_set != 2 {
        return json_err(StatusCode::BAD_REQUEST, "weapon_set must be 1 or 2.").into_response();
    }
    *state.active_weapon_set.write().await = req.weapon_set;
    state.emit_status_updated().await;
    Json(serde_json::json!({ "weapon_set": req.weapon_set })).into_response()
}

#[derive(Debug, Deserialize)]
struct CaptureClipboardRequest {
    raw_text: String,
    slot_override: Option<String>,
    mode: Option<CaptureMode>,
    stash_tag: Option<String>,
    #[serde(default)]
    weapon_set: Option<u8>,
}

async fn capture_clipboard_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<CaptureClipboardRequest>,
) -> impl IntoResponse {
    let raw_slot_override = req
        .slot_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let is_jewel_socket_override =
        raw_slot_override.is_some_and(|s| s.starts_with("jewel_slot") || s.starts_with("Jewel:"));
    let is_skill_override = raw_slot_override.is_some_and(|s| s.starts_with("Skill:"));
    let explicit_skill_target = raw_slot_override
        .and_then(|s| s.strip_prefix("Skill:"))
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let slot_override = match raw_slot_override {
        Some(_) if is_jewel_socket_override => Some(GearSlot::Jewel),
        Some(_) if is_skill_override => {
            if explicit_skill_target.is_none() {
                return json_err(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "Skill slot override requires a skill name after 'Skill:'",
                )
                .into_response();
            }
            None
        }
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

    // Explicit slot override defaults to Equip unless Evaluate was explicitly requested
    let effective_mode = match req.mode {
        Some(m) => m,
        None if raw_slot_override.is_some() => CaptureMode::Equip,
        None => *state.capture_mode.read().await,
    };

    let parsed = match parse_poe2_clipboard_any(&req.raw_text, slot_override.clone()) {
        Ok(p) => p,
        Err(e) => return json_err(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()).into_response(),
    };

    // Stash Mode: auto-organize any copied PoE 2 item straight into Smart Stash (Gear/Gems/Socketables/Currency)
    if effective_mode == CaptureMode::Stash {
        let (kind, item_name, ledger) =
            state.capture_parsed_into_stash(parsed, req.stash_tag).await;
        return Json(serde_json::json!({
            "kind": kind,
            "name": item_name,
            "ledger": ledger,
        }))
        .into_response();
    }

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

    // Equip Mode: capture Equipment (incl. multi-Charm & socketed Jewels) + Gems cleanly
    let en_names = state.ai_config.read().await.english_game_names;
    let active_ws = req
        .weapon_set
        .filter(|&w| w == 1 || w == 2)
        .unwrap_or(*state.active_weapon_set.read().await);
    match parsed {
        ParsedClipboardEntry::Equipment(mut item) => {
            if en_names {
                canonicalize_equipped_item_to_english(&mut item);
            }
            let key = {
                let mut snap = state.snapshot.write().await;
                let equip_override = if is_skill_override {
                    None
                } else {
                    raw_slot_override
                };
                CoreState::place_equipped_item_with_set(&mut snap, item, equip_override, active_ws)
            };
            let saved_item = {
                let snap = state.snapshot.read().await;
                if let Some(sock_id) = key.strip_prefix("Jewel:") {
                    snap.socketed_jewels.get(sock_id).cloned()
                } else {
                    snap.equipped_items.get(&key).cloned()
                }
            };

            let _ = state.persist_and_emit_snapshot().await;
            let _ = state.refresh_stash_alerts().await;
            Json(serde_json::json!({
                "kind": "equipment",
                "slot": key,
                "weapon_set": active_ws,
                "item": saved_item,
            }))
            .into_response()
        }
        ParsedClipboardEntry::Gem(mut gem) => {
            if en_names {
                canonicalize_gem_to_english(&mut gem);
            }
            let gem_for_resp = gem.clone();
            let link_slot = {
                let mut snap = state.snapshot.write().await;
                let mut active_skill = state.active_skill_group.write().await;
                CoreState::upsert_skill_gem_with_linking(
                    &mut snap,
                    gem,
                    &mut active_skill,
                    explicit_skill_target,
                )
            };
            let _ = state.persist_and_emit_snapshot().await;
            let _ = state.refresh_stash_alerts().await;
            state.emit_status_updated().await;
            Json(serde_json::json!({
                "kind": "gem",
                "slot": link_slot,
                "gem": gem_for_resp,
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
        let _ = state.refresh_stash_alerts().await;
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
        let _ = state.refresh_stash_alerts().await;
    }
    Json(serde_json::json!({ "removed": removed, "id": gem_id }))
}

#[derive(Debug, Deserialize)]
struct SetActiveSkillGroupRequest {
    active_gem: Option<String>,
}

async fn set_active_skill_group_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<SetActiveSkillGroupRequest>,
) -> impl IntoResponse {
    let next = req
        .active_gem
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    *state.active_skill_group.write().await = next.clone();
    state.emit_status_updated().await;
    Json(serde_json::json!({ "active_skill_group": next }))
}

#[derive(Debug, Deserialize)]
struct UpsertSkillGroupRequest {
    active_gem: String,
    level: Option<u32>,
    quality: Option<u32>,
    slot: Option<String>,
    supports: Option<Vec<String>>,
    enabled: Option<bool>,
}

async fn upsert_skill_group_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<UpsertSkillGroupRequest>,
) -> impl IntoResponse {
    let trimmed = req.active_gem.trim();
    if trimmed.is_empty() || trimmed.len() > 80 {
        return json_err(StatusCode::BAD_REQUEST, "Invalid active_gem name.").into_response();
    }
    let en_names = state.ai_config.read().await.english_game_names;
    let resolved_name = display_name_for_english(trimmed, en_names);

    let normalized_supports: Option<Vec<String>> = req.supports.map(|list| {
        let mut out = Vec::new();
        for s in list {
            let t = s.trim();
            if t.is_empty() {
                continue;
            }
            let sup = display_name_for_english(t, en_names);
            if !out
                .iter()
                .any(|x: &String| same_canonical_skill_name(x, &sup))
                && out.len() < 5
            {
                out.push(sup);
            }
        }
        out
    });

    {
        let mut snap = state.snapshot.write().await;
        if let Some(existing) = snap
            .skill_groups
            .iter_mut()
            .find(|g| same_canonical_skill_name(&g.active_gem, &resolved_name))
        {
            existing.active_gem = resolved_name.clone();
            if let Some(lvl) = req.level {
                existing.level = Some(lvl.clamp(1, 40));
            }
            if let Some(q) = req.quality {
                existing.quality = Some(q.min(30));
            }
            if let Some(slot) = req.slot.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                existing.slot = slot.to_string();
            }
            if let Some(sups) = normalized_supports {
                existing.supports = sups;
            }
            if let Some(en) = req.enabled {
                existing.enabled = en;
            }
        } else {
            snap.skill_groups.push(GemLinkGroup {
                slot: req
                    .slot
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("active")
                    .to_string(),
                active_gem: resolved_name.clone(),
                level: req.level.map(|l| l.clamp(1, 40)),
                quality: req.quality.map(|q| q.min(30)),
                enabled: req.enabled.unwrap_or(true),
                supports: normalized_supports.unwrap_or_default(),
                source: DataSource::Clipboard,
            });
        }
        for g in snap.captured_gems.iter_mut() {
            if (g.kind == "active" || g.kind == "spirit")
                && same_canonical_skill_name(&g.name, &resolved_name)
            {
                g.name = resolved_name.clone();
                if let Some(lvl) = req.level {
                    g.level = Some(lvl.clamp(1, 40));
                }
                if let Some(q) = req.quality {
                    g.quality = Some(q.min(30));
                }
                if let Some(slot) = req.slot.as_deref().map(str::trim) {
                    if slot.eq_ignore_ascii_case("active") || slot.eq_ignore_ascii_case("spirit") {
                        g.kind = slot.to_lowercase();
                    }
                }
            }
        }
        snap.updated_at = Utc::now();
    }
    *state.active_skill_group.write().await = Some(resolved_name);
    let snapshot = state.persist_and_emit_snapshot().await;
    let _ = state.refresh_stash_alerts().await;
    state.emit_status_updated().await;
    Json(snapshot).into_response()
}

async fn delete_skill_group_handler(
    State(state): State<Arc<CoreState>>,
    AxumPath(name): AxumPath<String>,
) -> impl IntoResponse {
    let target = name.trim();
    let removed = {
        let mut snap = state.snapshot.write().await;
        let before = snap.skill_groups.len();
        snap.skill_groups
            .retain(|g| !same_canonical_skill_name(&g.active_gem, target));
        let did_remove = snap.skill_groups.len() != before;
        if did_remove {
            snap.captured_gems.retain(|g| {
                !((g.kind == "active" || g.kind == "spirit")
                    && same_canonical_skill_name(&g.name, target))
            });
            snap.updated_at = Utc::now();
        }
        did_remove
    };
    if removed {
        let mut active = state.active_skill_group.write().await;
        if active
            .as_deref()
            .is_some_and(|a| same_canonical_skill_name(a, target))
        {
            *active = None;
        }
        drop(active);
        let _ = state.persist_and_emit_snapshot().await;
        let _ = state.refresh_stash_alerts().await;
        state.emit_status_updated().await;
    }
    Json(serde_json::json!({ "removed": removed, "active_gem": name }))
}

#[derive(Debug, Deserialize)]
struct SkillsScanImageRequest {
    image_base64: String,
    mime_type: Option<String>,
}

async fn skills_scan_image_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<SkillsScanImageRequest>,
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

    let res = state.scan_skills_screen_image(tmp_img.path()).await;
    drop(tmp_img);
    match res {
        Ok((skills_count, summary, snapshot)) => Json(serde_json::json!({
            "skills_count": skills_count,
            "summary": summary,
            "snapshot": snapshot,
        }))
        .into_response(),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    }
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
    let (display_changed, public) = {
        let mut cfg = state.ai_config.write().await;
        let prev_lang = cfg.response_language.clone();
        let prev_en_names = cfg.english_game_names;
        if let Err(e) = cfg.apply_update(update) {
            return json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response();
        }
        (
            cfg.response_language != prev_lang || cfg.english_game_names != prev_en_names,
            cfg.public_status(),
        )
    };
    state.persist_ai_config().await;
    state.emit_status_updated().await;
    if display_changed {
        let _ = state.refresh_stash_alerts().await;
    }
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
    let tree = state.skilltree.read().await.clone();
    let current_ledger = state.active_ledger().await;

    let reply = match run_strategist_chat(
        &cfg,
        &snap,
        &current_ledger,
        &tree,
        &trimmed,
        req.is_initial_setup,
    )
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
            if !rec.completed {
                ledger
                    .planned_passive_ids
                    .retain(|pid| !pid.eq_ignore_ascii_case(&passive_id));
            }
            ledger.updated_at = Utc::now();
        }
    }
    let updated = state.persist_and_emit_active_ledger().await;
    Json(updated)
}

#[derive(Debug, Deserialize, Default)]
struct ChoosePassiveRequest {
    #[serde(default = "default_true")]
    reanalyze: bool,
}

fn default_true() -> bool {
    true
}

pub(crate) fn apply_drop_eval_patch(
    ledger: &mut CharacterLedger,
    mut patch: crate::ledger::LedgerPatch,
    snapshot: &LiveCharacterSnapshot,
) {
    // Drop evaluation only sees the compact rubric (no PoE 2 passive graph),
    // so never allow it to bypass graph validation and overwrite the passive roadmap.
    patch.passive_roadmap = None;
    apply_ledger_patch(ledger, patch, snapshot);
}

fn merge_planned_passive_ids(persisted: &[String], extra: &[String]) -> Vec<String> {
    let mut merged = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for id in persisted.iter().chain(extra.iter()) {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(trimmed.to_lowercase()) {
            merged.push(trimmed.to_string());
        }
    }
    merged
}

/// Marks a recommended passive option as chosen by the player and immediately re-analyzes
/// the next best reachable passive options on the updated GGG skill tree graph.
async fn ledger_choose_passive_handler(
    State(state): State<Arc<CoreState>>,
    AxumPath(passive_id): AxumPath<String>,
    Json(req): Json<ChoosePassiveRequest>,
) -> impl IntoResponse {
    let snap = state.snapshot.read().await.clone();
    let tree = state.skilltree.read().await.clone();
    let key = LedgerStore::active_key_for_snapshot(&snap);

    let resolved_node = tree
        .get_by_id(&passive_id)
        .or_else(|| tree.get_by_hash(&passive_id));
    let canonical_id = resolved_node
        .map(|n| n.id.clone())
        .unwrap_or_else(|| passive_id.trim().to_string());

    let already_allocated = snap
        .allocated_passives
        .keys()
        .any(|k| k.eq_ignore_ascii_case(&canonical_id) || k.eq_ignore_ascii_case(&passive_id))
        || resolved_node.is_some_and(|n| {
            snap.oauth_passive_hashes
                .iter()
                .any(|h| h.to_string() == n.h)
        });

    let (chosen_label, planned_ids) = {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        reconcile_ledger_with_snapshot(ledger, &snap);

        let mut label = canonical_id.clone();
        let mut chosen_path_ids: Vec<String> = Vec::new();
        if let Some(rec) = ledger.passive_roadmap.iter_mut().find(|r| {
            r.id.eq_ignore_ascii_case(&passive_id) || r.id.eq_ignore_ascii_case(&canonical_id)
        }) {
            rec.completed = true;
            chosen_path_ids = rec.path_ids.clone();
            label = if !rec.name_en.is_empty() {
                rec.name_en.clone()
            } else {
                rec.name_pt.clone()
            };
        } else if let Some(node) = resolved_node {
            label = node.n.clone();
        }

        // Record full connected path_ids (so multi-hop choices advance along real connected edges)
        if !canonical_id.is_empty()
            && !chosen_path_ids
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&canonical_id))
        {
            chosen_path_ids.push(canonical_id.clone());
        }

        for pid_step in chosen_path_ids {
            let step_allocated = snap
                .allocated_passives
                .keys()
                .any(|k| k.eq_ignore_ascii_case(&pid_step))
                || (pid_step.eq_ignore_ascii_case(&canonical_id) && already_allocated);
            if !pid_step.is_empty()
                && !step_allocated
                && !ledger
                    .planned_passive_ids
                    .iter()
                    .any(|pid| pid.eq_ignore_ascii_case(&pid_step))
            {
                ledger.planned_passive_ids.push(pid_step);
            }
        }

        ledger.decisions.push(LedgerDecision {
            timestamp: Utc::now(),
            summary: format!("Chosen next passive target: {label} ({canonical_id})"),
        });
        if ledger.decisions.len() > MAX_DECISIONS {
            let drain = ledger.decisions.len() - MAX_DECISIONS;
            ledger.decisions.drain(0..drain);
        }
        ledger.updated_at = Utc::now();
        let planned = ledger.planned_passive_ids.clone();
        (label, planned)
    };
    let mut updated = state.persist_and_emit_active_ledger().await;

    let mut reanalyzed = false;
    let mut ai_note: Option<String> = None;
    if req.reanalyze {
        if state.ai_config.read().await.public_status().configured {
            match state
                .reanalyze_passive_options(
                    &planned_ids,
                    Some(&format!("Player chose passive: {chosen_label}")),
                )
                .await
            {
                Ok(refreshed) => {
                    updated = refreshed;
                    reanalyzed = true;
                }
                Err(e) => {
                    ai_note = Some(e.to_string());
                    // Even if AI times out, compute immediate deterministic graph next-options
                    let frontier_opts =
                        tree.validate_recommendations(Vec::new(), &snap, &planned_ids, 5);
                    if !frontier_opts.is_empty() {
                        let mut store = state.ledger_store.write().await;
                        let ledger = store.get_or_create_mut(&key);
                        ledger.passive_roadmap = frontier_opts;
                        ledger.updated_at = Utc::now();
                        drop(store);
                        updated = state.persist_and_emit_active_ledger().await;
                    }
                }
            }
        } else {
            // Offline / AI unconfigured: refresh directly from official GGG connected graph frontier!
            let next_frontier = tree.compute_frontier(
                &snap,
                &planned_ids,
                crate::skilltree::MAX_NEXT_MAIN_HOPS,
                crate::skilltree::MAX_NEXT_ASC_HOPS,
            );
            let candidates: Vec<_> = next_frontier
                .reachable_main
                .into_iter()
                .take(5)
                .chain(next_frontier.reachable_ascendancy.into_iter().take(1))
                .enumerate()
                .map(|(i, c)| crate::ledger::PassiveRecommendation {
                    id: c.node_id,
                    name_pt: c.name_en.clone(),
                    name_en: c.name_en,
                    kind: c.kind,
                    reason: c
                        .stats
                        .iter()
                        .take(2)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" · "),
                    priority: (i + 1) as u32,
                    completed: false,
                    hop_cost: Some(c.hop_cost),
                    path_steps: c.path_names,
                    path_ids: c.path_ids,
                    stats: c.stats,
                })
                .collect();
            if !candidates.is_empty() {
                let mut store = state.ledger_store.write().await;
                let ledger = store.get_or_create_mut(&key);
                ledger.passive_roadmap = candidates;
                ledger.updated_at = Utc::now();
                drop(store);
                updated = state.persist_and_emit_active_ledger().await;
            }
        }
    }

    Json(serde_json::json!({
        "chosen_id": passive_id,
        "reanalyzed": reanalyzed,
        "ai_note": ai_note,
        "ledger": updated,
    }))
    .into_response()
}

#[derive(Debug, Deserialize, Default)]
struct ReanalyzePassivesRequest {
    note: Option<String>,
}

async fn ledger_reanalyze_passives_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<ReanalyzePassivesRequest>,
) -> impl IntoResponse {
    match state
        .reanalyze_passive_options(&[], req.note.as_deref())
        .await
    {
        Ok(ledger) => {
            Json(serde_json::json!({ "reanalyzed": true, "ledger": ledger })).into_response()
        }
        Err(e) => json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    }
}

async fn delete_jewel_handler(
    State(state): State<Arc<CoreState>>,
    AxumPath(socket_id): AxumPath<String>,
) -> impl IntoResponse {
    let removed = {
        let mut snap = state.snapshot.write().await;
        let removed = snap.socketed_jewels.remove(&socket_id).is_some();
        if removed {
            snap.updated_at = Utc::now();
        }
        removed
    };
    if removed {
        let _ = state.persist_and_emit_snapshot().await;
        let _ = state.refresh_stash_alerts().await;
    }
    Json(serde_json::json!({ "removed": removed, "socket_id": socket_id }))
}

async fn passives_frontier_handler(State(state): State<Arc<CoreState>>) -> impl IntoResponse {
    let snap = state.snapshot.read().await.clone();
    let tree = state.skilltree.read().await.clone();
    let frontier = tree.compute_frontier(
        &snap,
        &[],
        crate::skilltree::MAX_NEXT_MAIN_HOPS,
        crate::skilltree::MAX_NEXT_ASC_HOPS,
    );
    let tree_status = tree.status();
    Json(serde_json::json!({
        "tree": tree_status,
        "frontier": frontier,
    }))
}

#[derive(Debug, Deserialize, Default)]
struct EmptyPost {}

async fn passives_refresh_tree_handler(
    State(state): State<Arc<CoreState>>,
    _payload: Json<EmptyPost>,
) -> impl IntoResponse {
    let cache_path = PathBuf::from(state.paths.read().await.skilltree_cache_path.clone());
    match refresh_skilltree_from_ggg(&cache_path).await {
        Ok(new_tree) => {
            let status = new_tree.status();
            *state.skilltree.write().await = new_tree;
            state.emit_status_updated().await;
            Json(serde_json::json!({ "refreshed": true, "tree": status })).into_response()
        }
        Err(e) => json_err(StatusCode::BAD_GATEWAY, e).into_response(),
    }
}

async fn cache_stats_handler(State(state): State<Arc<CoreState>>) -> impl IntoResponse {
    let stats = state.eval_cache.read().await.stats();
    Json(stats)
}

async fn cache_clear_handler(
    State(state): State<Arc<CoreState>>,
    _payload: Json<EmptyPost>,
) -> impl IntoResponse {
    {
        let mut cache = state.eval_cache.write().await;
        cache.clear();
    }
    state.persist_eval_cache().await;
    state.emit_status_updated().await;
    Json(serde_json::json!({ "cleared": true }))
}

#[derive(Debug, Deserialize)]
struct OverlayToggleRequest {
    open: Option<bool>,
}

async fn overlay_toggle_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<OverlayToggleRequest>,
) -> impl IntoResponse {
    let next = {
        let mut guard = state.overlay_open.write().await;
        *guard = req.open.unwrap_or(!*guard);
        *guard
    };
    state.emit_status_updated().await;
    Json(serde_json::json!({ "overlay_open": next }))
}

async fn gnome_bridge_install_handler(
    State(state): State<Arc<CoreState>>,
    _payload: Json<EmptyPost>,
) -> impl IntoResponse {
    match tokio::task::spawn_blocking(install_gnome_overlay_bridge_extension).await {
        Ok(Ok(status)) => {
            *state.gnome_bridge.write().await = status.clone();
            state.emit_status_updated().await;
            Json(status).into_response()
        }
        Ok(Err(e)) => json_err(StatusCode::BAD_REQUEST, e).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[derive(Debug, Deserialize, Default)]
struct EquipTriageRequest {
    slot_override: Option<String>,
}

async fn equip_evaluated_drop_into_snapshot(
    state: &Arc<CoreState>,
    drop_entry: &EvaluatedDrop,
    explicit_slot: Option<&str>,
) -> Result<LiveCharacterSnapshot, String> {
    let slot_override = explicit_slot
        .filter(|s| !s.starts_with("jewel_slot") && !s.starts_with("Jewel:"))
        .map(GearSlot::from_key)
        .filter(|s| *s != GearSlot::Unknown);

    let en_names = state.ai_config.read().await.english_game_names;
    let active_ws = *state.active_weapon_set.read().await;
    let is_gem = drop_entry.item.category == "gem";
    if is_gem {
        let raw_kind = drop_entry.item.base_type.trim().to_lowercase();
        let kind = match raw_kind.as_str() {
            "active" | "support" | "spirit" | "uncut" => raw_kind,
            _ => infer_gem_kind(&drop_entry.item.item_class, &drop_entry.item.name).to_string(),
        };
        let mut gem = CapturedGem {
            id: drop_entry.item.id.clone(),
            name: drop_entry.item.name.clone(),
            kind,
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
        if en_names {
            canonicalize_gem_to_english(&mut gem);
        }
        {
            let mut snap = state.snapshot.write().await;
            let mut active_skill = state.active_skill_group.write().await;
            CoreState::upsert_skill_gem_with_linking(&mut snap, gem, &mut active_skill, None);
        }
    } else if let Some(mut eq) = drop_entry.item.to_equipped(slot_override) {
        if en_names {
            canonicalize_equipped_item_to_english(&mut eq);
        }
        let mut snap = state.snapshot.write().await;
        CoreState::place_equipped_item_with_set(&mut snap, eq, explicit_slot, active_ws);
    } else {
        return Err("This item is not equippable into a gear slot.".to_string());
    }
    let snapshot = state.persist_and_emit_snapshot().await;
    if is_gem {
        state.emit_status_updated().await;
    }
    Ok(snapshot)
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

    let snapshot =
        match equip_evaluated_drop_into_snapshot(&state, &drop_entry, req.slot_override.as_deref())
            .await
        {
            Ok(s) => s,
            Err(e) => return json_err(StatusCode::UNPROCESSABLE_ENTITY, e).into_response(),
        };

    let (lang, en_names) = {
        let cfg = state.ai_config.read().await;
        (cfg.response_language.clone(), cfg.english_game_names)
    };
    {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        ledger.triage_items.retain(|t| t.id != eval_id);
        reconcile_stash_with_snapshot(ledger, &snapshot, &lang, en_names, None);
        ledger.updated_at = Utc::now();
    }
    let ledger = state.persist_and_emit_active_ledger().await;
    Json(serde_json::json!({ "snapshot": snapshot, "ledger": ledger })).into_response()
}

async fn ledger_hold_triage_handler(
    State(state): State<Arc<CoreState>>,
    AxumPath(eval_id): AxumPath<String>,
    _payload: Json<EmptyPost>,
) -> impl IntoResponse {
    let snap = state.snapshot.read().await.clone();
    let key = LedgerStore::active_key_for_snapshot(&snap);
    let (lang, en_names) = {
        let cfg = state.ai_config.read().await;
        (cfg.response_language.clone(), cfg.english_game_names)
    };
    let stashed = {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        let pos = ledger.triage_items.iter().position(|t| t.id == eval_id);
        match pos {
            None => false,
            Some(idx) => {
                let is_gear = ledger.triage_items[idx].item.slot != GearSlot::Unknown
                    || ledger.triage_items[idx].item.category == "equipment";
                if is_gear {
                    let _ = hold_triage_drop(ledger, &eval_id);
                } else {
                    let drop = ledger.triage_items.remove(idx);
                    let entry = drop
                        .item
                        .raw_text
                        .as_deref()
                        .and_then(|raw| parse_poe2_clipboard_any(raw, None).ok())
                        .unwrap_or_else(|| {
                            if drop.item.category == "gem" {
                                ParsedClipboardEntry::Gem(CapturedGem {
                                    id: drop.item.id.clone(),
                                    name: drop.item.name.clone(),
                                    kind: drop.item.base_type.clone(),
                                    item_class: drop.item.item_class.clone(),
                                    level: drop.item.item_level,
                                    quality: drop.item.quality,
                                    tags: drop.item.implicits.clone(),
                                    cost: None,
                                    cast_time: None,
                                    requirements: drop.item.requirements.clone(),
                                    mods: drop.item.explicits.clone(),
                                    raw_text: drop.item.raw_text.clone(),
                                    source: drop.item.source.clone(),
                                    captured_at: drop.item.captured_at,
                                })
                            } else {
                                ParsedClipboardEntry::Other(drop.item.clone())
                            }
                        });
                    match classify_clipboard_entry_to_stash(entry, None, &lang, en_names) {
                        StashCaptureOutcome::HeldGear(_) => {
                            push_held_gear_drop(ledger, drop);
                        }
                        StashCaptureOutcome::Stack(stack_item, mode) => {
                            upsert_stash_stack(&mut ledger.smart_stash, stack_item, mode);
                        }
                    }
                    ledger.updated_at = Utc::now();
                }
                reconcile_stash_with_snapshot(ledger, &snap, &lang, en_names, None);
                true
            }
        }
    };
    if !stashed {
        return json_err(StatusCode::NOT_FOUND, "Triage item not found.").into_response();
    }
    let updated = state.persist_and_emit_active_ledger().await;
    Json(updated).into_response()
}

async fn ledger_equip_held_handler(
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
            .and_then(|l| l.held_items.iter().find(|t| t.id == eval_id).cloned())
    };
    let Some(drop_entry) = found_drop else {
        return json_err(StatusCode::NOT_FOUND, "Held item not found.").into_response();
    };

    let snapshot =
        match equip_evaluated_drop_into_snapshot(&state, &drop_entry, req.slot_override.as_deref())
            .await
        {
            Ok(s) => s,
            Err(e) => return json_err(StatusCode::UNPROCESSABLE_ENTITY, e).into_response(),
        };

    let (lang, en_names) = {
        let cfg = state.ai_config.read().await;
        (cfg.response_language.clone(), cfg.english_game_names)
    };
    {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        ledger.held_items.retain(|t| t.id != eval_id);
        reconcile_stash_with_snapshot(ledger, &snapshot, &lang, en_names, None);
        ledger.updated_at = Utc::now();
    }
    let ledger = state.persist_and_emit_active_ledger().await;
    Json(serde_json::json!({ "snapshot": snapshot, "ledger": ledger })).into_response()
}

#[derive(Debug, Deserialize)]
struct TagHeldItemRequest {
    stash_tag: Option<String>,
}

async fn ledger_tag_held_handler(
    State(state): State<Arc<CoreState>>,
    AxumPath(eval_id): AxumPath<String>,
    Json(req): Json<TagHeldItemRequest>,
) -> impl IntoResponse {
    let snap = state.snapshot.read().await.clone();
    let key = LedgerStore::active_key_for_snapshot(&snap);
    let cleaned = sanitize_stash_tag(req.stash_tag.as_deref());
    let updated_found = {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        if let Some(entry) = ledger.held_items.iter_mut().find(|h| h.id == eval_id) {
            entry.stash_tag = cleaned;
            ledger.updated_at = Utc::now();
            true
        } else {
            false
        }
    };
    if !updated_found {
        return json_err(StatusCode::NOT_FOUND, "Stored gear item not found.").into_response();
    }
    let updated = state.persist_and_emit_active_ledger().await;
    Json(updated).into_response()
}

async fn ledger_delete_held_handler(
    State(state): State<Arc<CoreState>>,
    AxumPath(eval_id): AxumPath<String>,
) -> impl IntoResponse {
    let snap = state.snapshot.read().await.clone();
    let (lang, en_names) = {
        let cfg = state.ai_config.read().await;
        (cfg.response_language.clone(), cfg.english_game_names)
    };
    let key = LedgerStore::active_key_for_snapshot(&snap);
    {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        ledger.held_items.retain(|t| t.id != eval_id);
        reconcile_stash_with_snapshot(ledger, &snap, &lang, en_names, None);
        ledger.updated_at = Utc::now();
    }
    let updated = state.persist_and_emit_active_ledger().await;
    Json(updated)
}

/* ==================== Hybrid Smart Stash Handlers ==================== */

#[derive(Debug, Deserialize)]
struct StashScanImageRequest {
    image_base64: String,
    mime_type: Option<String>,
    drawer_hint: Option<String>,
}

async fn stash_scan_image_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<StashScanImageRequest>,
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

    let res = state
        .scan_stash_tab_image(tmp_img.path(), req.drawer_hint.as_deref())
        .await;
    drop(tmp_img);

    match res {
        Ok((detected_tab, items_count, summary, ledger)) => Json(serde_json::json!({
            "detected_tab": detected_tab,
            "items_count": items_count,
            "summary": summary,
            "ledger": ledger,
        }))
        .into_response(),
        Err(e) => json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct UpsertStashItemRequest {
    drawer: StashDrawer,
    name: String,
    canonical_en: Option<String>,
    kind: Option<String>,
    quantity: u32,
    level: Option<u32>,
    effect: Option<String>,
    stash_tag: Option<String>,
}

async fn stash_upsert_item_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<UpsertStashItemRequest>,
) -> impl IntoResponse {
    if req.drawer == StashDrawer::Gear {
        return json_err(
            StatusCode::BAD_REQUEST,
            "Use Ctrl+C capture or Hold for equipment items.",
        )
        .into_response();
    }
    let name = req.name.trim().to_string();
    if name.is_empty() || name.len() > 120 {
        return json_err(StatusCode::BAD_REQUEST, "Invalid stash item name.").into_response();
    }
    if req.quantity == 0 {
        return json_err(StatusCode::BAD_REQUEST, "Quantity must be at least 1.").into_response();
    }

    let snap = state.snapshot.read().await.clone();
    let (lang, en_names) = {
        let cfg = state.ai_config.read().await;
        (cfg.response_language.clone(), cfg.english_game_names)
    };
    let key = LedgerStore::active_key_for_snapshot(&snap);

    let spec = canonicalize_stash_stack_fields(
        req.drawer,
        &name,
        req.canonical_en.as_deref(),
        req.kind.as_deref(),
        req.level,
        req.effect.as_deref(),
        &lang,
    );

    let stored_name = if en_names && !spec.canonical_en.is_empty() {
        spec.canonical_en.clone()
    } else {
        spec.name
    };

    let item = StashStackItem {
        id: spec.id,
        drawer: spec.drawer,
        name: stored_name,
        canonical_en: spec.canonical_en,
        kind: spec.kind,
        quantity: req.quantity.clamp(1, 999_999),
        level: spec.level,
        effect: spec.effect,
        mods: Vec::new(),
        stash_tag: sanitize_stash_tag(req.stash_tag.as_deref()),
        source: DataSource::Clipboard,
        updated_at: Utc::now(),
    };

    {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        upsert_stash_stack(&mut ledger.smart_stash, item, UpsertQuantityMode::Set);
        reconcile_stash_with_snapshot(ledger, &snap, &lang, en_names, None);
        ledger.updated_at = Utc::now();
    }
    let updated = state.persist_and_emit_active_ledger().await;
    Json(updated).into_response()
}

#[derive(Debug, Deserialize)]
struct AdjustStashQuantityRequest {
    delta: Option<i32>,
    quantity: Option<u32>,
}

async fn stash_adjust_quantity_handler(
    State(state): State<Arc<CoreState>>,
    AxumPath(item_id): AxumPath<String>,
    Json(req): Json<AdjustStashQuantityRequest>,
) -> impl IntoResponse {
    let snap = state.snapshot.read().await.clone();
    let (lang, en_names) = {
        let cfg = state.ai_config.read().await;
        (cfg.response_language.clone(), cfg.english_game_names)
    };
    let key = LedgerStore::active_key_for_snapshot(&snap);
    let result = {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        let res = if let Some(abs_qty) = req.quantity {
            if abs_qty == 0 {
                let before = ledger.smart_stash.items.len();
                ledger.smart_stash.items.retain(|i| i.id != item_id);
                if ledger.smart_stash.items.len() != before {
                    Some(0)
                } else {
                    None
                }
            } else if let Some(it) = ledger
                .smart_stash
                .items
                .iter_mut()
                .find(|i| i.id == item_id)
            {
                it.quantity = abs_qty.min(999_999);
                it.updated_at = Utc::now();
                Some(it.quantity)
            } else {
                None
            }
        } else {
            adjust_stash_stack_quantity(&mut ledger.smart_stash, &item_id, req.delta.unwrap_or(-1))
        };
        if res.is_some() {
            reconcile_stash_with_snapshot(ledger, &snap, &lang, en_names, None);
            ledger.updated_at = Utc::now();
        }
        res
    };

    if result.is_none() {
        return json_err(StatusCode::NOT_FOUND, "Stash item not found.").into_response();
    }
    let updated = state.persist_and_emit_active_ledger().await;
    Json(serde_json::json!({ "quantity": result.unwrap_or(0), "ledger": updated })).into_response()
}

async fn stash_delete_item_handler(
    State(state): State<Arc<CoreState>>,
    AxumPath(item_id): AxumPath<String>,
) -> impl IntoResponse {
    let snap = state.snapshot.read().await.clone();
    let (lang, en_names) = {
        let cfg = state.ai_config.read().await;
        (cfg.response_language.clone(), cfg.english_game_names)
    };
    let key = LedgerStore::active_key_for_snapshot(&snap);
    {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        ledger.smart_stash.items.retain(|i| i.id != item_id);
        reconcile_stash_with_snapshot(ledger, &snap, &lang, en_names, None);
        ledger.updated_at = Utc::now();
    }
    let updated = state.persist_and_emit_active_ledger().await;
    Json(updated)
}

#[derive(Debug, Deserialize, Default)]
struct StashAuditRequest {
    focus: Option<String>,
}

async fn stash_audit_handler(
    State(state): State<Arc<CoreState>>,
    Json(req): Json<StashAuditRequest>,
) -> impl IntoResponse {
    let cfg = state.ai_config.read().await.clone();
    let snap = state.snapshot.read().await.clone();
    let tree = self_or_state_tree(&state).await;
    let current_ledger = state.active_ledger().await;

    let audit =
        match run_ai_stash_audit(&cfg, &snap, &current_ledger, &tree, req.focus.as_deref()).await {
            Ok(res) => res,
            Err(e) => return json_err(StatusCode::BAD_REQUEST, e.to_string()).into_response(),
        };

    let latest_snap = state.snapshot.read().await.clone();
    let key = LedgerStore::active_key_for_snapshot(&latest_snap);
    let mut updated_gear = 0usize;
    {
        let mut store = state.ledger_store.write().await;
        let ledger = store.get_or_create_mut(&key);
        for v in &audit.gear_verdicts {
            if let Some(held) = ledger.held_items.iter_mut().find(|h| h.id == v.id) {
                held.audit_action = Some(v.action);
                if !v.note.trim().is_empty() {
                    held.audit_note = Some(v.note.trim().to_string());
                }
                updated_gear += 1;
            }
        }
        ledger.smart_stash.last_audit_summary = Some(audit.summary.clone());
        ledger.smart_stash.last_audit_at = Some(Utc::now());
        reconcile_stash_with_snapshot(
            ledger,
            &latest_snap,
            &cfg.response_language,
            cfg.english_game_names,
            None,
        );
        ledger.updated_at = Utc::now();
    }
    let updated_ledger = state.persist_and_emit_active_ledger().await;
    Json(serde_json::json!({
        "summary": audit.summary,
        "updated_gear": updated_gear,
        "ledger": updated_ledger,
    }))
    .into_response()
}

async fn self_or_state_tree(state: &Arc<CoreState>) -> Arc<SkillTreeGraph> {
    state.skilltree.read().await.clone()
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
