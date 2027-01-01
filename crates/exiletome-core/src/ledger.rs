use crate::models::{CapturedStashItem, LiveCharacterSnapshot};
use crate::stash::{
    build_compact_stash_budget_line, build_smart_stash_ai_summary, parse_required_level,
    reconcile_stash_with_snapshot, SmartStash, StashAuditAction,
};
use crate::store::{load_json_or_default, save_json_atomic};
use chrono::{DateTime, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::OnceLock;

const MAX_TRIAGE_ITEMS: usize = 40;
const MAX_HELD_ITEMS: usize = 60;
const MAX_CHAT_TURNS: usize = 40;
pub const MAX_DECISIONS: usize = 30;
/// Untouched items in Triage automatically hide after 5 minutes (300s);
/// items moved to Held (`Segurados`) persist indefinitely.
pub const TRIAGE_AUTO_HIDE_SECS: i64 = 300;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum DropVerdict {
    Upgrade,
    Craft,
    Keep,
    Sell,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassiveRecommendation {
    pub id: String,
    pub name_pt: String,
    pub name_en: String,
    /// `"passive"` | `"notable"` | `"keystone"` | `"jewel"` | `"ascendancy"`
    #[serde(default = "default_passive_kind")]
    pub kind: String,
    pub reason: String,
    #[serde(default)]
    pub priority: u32,
    #[serde(default)]
    pub completed: bool,
    /// Shortest graph distance in passive points from the player's current tree.
    #[serde(default)]
    pub hop_cost: Option<u32>,
    /// Intermediate node names along the shortest path in the PoE 2 tree (index 0 = exact 1-hop click next).
    #[serde(default)]
    pub path_steps: Vec<String>,
    /// Intermediate node IDs along the shortest path in the PoE 2 tree (index 0 = exact 1-hop click next).
    #[serde(default)]
    pub path_ids: Vec<String>,
    /// Canonical in-game stat lines for this node from the official PoE 2 skill tree.
    #[serde(default)]
    pub stats: Vec<String>,
}

fn default_passive_kind() -> String {
    "passive".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotUpgradeTarget {
    pub slot: String,
    #[serde(default)]
    pub target_mods: Vec<String>,
    /// `"high"` | `"medium"` | `"low"`
    #[serde(default = "default_urgency")]
    pub urgency: String,
    #[serde(default)]
    pub notes: String,
}

fn default_urgency() -> String {
    "medium".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemPlanEntry {
    pub active_gem: String,
    #[serde(default)]
    pub supports: Vec<String>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerDecision {
    pub timestamp: DateTime<Utc>,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildPathOption {
    pub id: String,
    pub title: String,
    pub summary: String,
    #[serde(default)]
    pub pros: Vec<String>,
    #[serde(default)]
    pub cons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatTurn {
    pub id: String,
    /// `"user"` | `"assistant"`
    pub role: String,
    pub content: String,
    pub timestamp: DateTime<Utc>,
    #[serde(default)]
    pub suggested_paths: Vec<BuildPathOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvaluatedDrop {
    pub id: String,
    pub item: CapturedStashItem,
    pub verdict: DropVerdict,
    pub score: u8,
    pub headline: String,
    #[serde(default)]
    pub comparison: Vec<String>,
    pub reasoning: String,
    pub equipped_item_name: Option<String>,
    pub evaluated_by: String,
    pub evaluated_at: DateTime<Utc>,
    #[serde(default)]
    pub from_cache: bool,
    /// Optional short user location tag when stored in Smart Stash (e.g. `"Aba 3"`, `"Boss"`, `"Venda"`).
    #[serde(default)]
    pub stash_tag: Option<String>,
    /// Deterministically parsed required character level (`Requires Level N` / `Requer Nível N`).
    #[serde(default)]
    pub required_level: Option<u32>,
    /// Optional AI Stash Audit verdict (`equip_now` | `keep_later` | `craft_base` | `sell_disenchant`).
    #[serde(default)]
    pub audit_action: Option<StashAuditAction>,
    #[serde(default)]
    pub audit_note: Option<String>,
}

/// Persistent AI long-term strategic memory for one Path of Exile 2 character.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterLedger {
    pub character_key: String,
    #[serde(default)]
    pub setup_completed: bool,
    #[serde(default)]
    pub archetype: String,
    #[serde(default)]
    pub goal: String,
    #[serde(default)]
    pub strategy_summary: String,
    #[serde(default)]
    pub passive_roadmap: Vec<PassiveRecommendation>,
    /// Unallocated passive node IDs explicitly chosen/planned by the player before allocating
    /// them in-game; pruned automatically in `reconcile_ledger_with_snapshot` once allocated.
    #[serde(default)]
    pub planned_passive_ids: Vec<String>,
    #[serde(default)]
    pub slot_priorities: Vec<SlotUpgradeTarget>,
    #[serde(default)]
    pub gem_plan: Vec<GemPlanEntry>,
    #[serde(default)]
    pub decisions: Vec<LedgerDecision>,
    #[serde(default)]
    pub triage_items: Vec<EvaluatedDrop>,
    /// Items the player explicitly chose to hold (`Segurar`) — unified with Smart Stash Equipment drawer.
    #[serde(default)]
    pub held_items: Vec<EvaluatedDrop>,
    /// Auto-organized Hybrid Smart Stash (Gems, Runes/Socketables, Currency/Craft + Live Alerts).
    #[serde(default)]
    pub smart_stash: SmartStash,
    #[serde(default)]
    pub chat_history: Vec<ChatTurn>,
    pub updated_at: DateTime<Utc>,
}

impl CharacterLedger {
    pub fn new(character_key: impl Into<String>) -> Self {
        Self {
            character_key: character_key.into(),
            setup_completed: false,
            archetype: String::new(),
            goal: String::new(),
            strategy_summary: String::new(),
            passive_roadmap: Vec::new(),
            planned_passive_ids: Vec::new(),
            slot_priorities: Vec::new(),
            gem_plan: Vec::new(),
            decisions: Vec::new(),
            triage_items: Vec::new(),
            held_items: Vec::new(),
            smart_stash: SmartStash::default(),
            chat_history: Vec::new(),
            updated_at: Utc::now(),
        }
    }

    pub fn has_user_data(&self) -> bool {
        self.setup_completed
            || !self.archetype.is_empty()
            || !self.goal.is_empty()
            || !self.strategy_summary.is_empty()
            || !self.passive_roadmap.is_empty()
            || !self.planned_passive_ids.is_empty()
            || !self.slot_priorities.is_empty()
            || !self.gem_plan.is_empty()
            || !self.decisions.is_empty()
            || !self.triage_items.is_empty()
            || !self.held_items.is_empty()
            || self.smart_stash.has_data()
            || !self.chat_history.is_empty()
    }
}

/// Root document stored at `~/.exiletome/ledger.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerStore {
    pub schema_version: u32,
    #[serde(default)]
    pub characters: BTreeMap<String, CharacterLedger>,
}

impl Default for LedgerStore {
    fn default() -> Self {
        Self {
            schema_version: 1,
            characters: BTreeMap::new(),
        }
    }
}

impl LedgerStore {
    pub fn active_key_for_snapshot(snapshot: &LiveCharacterSnapshot) -> String {
        snapshot
            .character
            .character_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("default")
            .to_string()
    }

    pub fn get_or_create_mut(&mut self, key: &str) -> &mut CharacterLedger {
        self.characters
            .entry(key.to_string())
            .or_insert_with(|| CharacterLedger::new(key))
    }

    pub fn get_or_default(&self, key: &str) -> CharacterLedger {
        self.characters
            .get(key)
            .cloned()
            .unwrap_or_else(|| CharacterLedger::new(key))
    }
}

/// Incremental structured memory update emitted by the AI Strategist.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LedgerPatch {
    pub setup_completed: Option<bool>,
    pub archetype: Option<String>,
    pub goal: Option<String>,
    pub strategy_summary: Option<String>,
    pub passive_roadmap: Option<Vec<PassiveRecommendation>>,
    pub slot_priorities: Option<Vec<SlotUpgradeTarget>>,
    pub gem_plan: Option<Vec<GemPlanEntry>>,
    pub new_decision: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GearStatsSummary {
    pub fire_res_gear_total: i32,
    pub cold_res_gear_total: i32,
    pub lightning_res_gear_total: i32,
    pub chaos_res_gear_total: i32,
    pub flat_life_gear_total: i32,
    pub equipped_slots_count: usize,
    pub empty_core_slots: Vec<String>,
}

pub fn load_ledger_store(path: &Path) -> LedgerStore {
    load_json_or_default(path)
}

pub fn save_ledger_store_atomic(path: &Path, store: &LedgerStore) -> std::io::Result<()> {
    save_json_atomic(path, store, false)
}

fn normalize_name(input: &str) -> String {
    input
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Reconciles the character's AI Passive Roadmap and planned passive targets against live
/// `Client.txt` / OAuth allocations, auto-checking any recommended passive node and pruning
/// planned passive IDs the player has already allocated in-game.
pub fn reconcile_ledger_with_snapshot(
    ledger: &mut CharacterLedger,
    snapshot: &LiveCharacterSnapshot,
) -> usize {
    if (ledger.passive_roadmap.is_empty() && ledger.planned_passive_ids.is_empty())
        || (snapshot.allocated_passives.is_empty() && snapshot.oauth_passive_hashes.is_empty())
    {
        return 0;
    }

    let allocated_ids: HashSet<String> = snapshot
        .allocated_passives
        .keys()
        .map(|k| k.trim().to_lowercase())
        .collect();
    let allocated_hashes: HashSet<String> = snapshot
        .oauth_passive_hashes
        .iter()
        .map(|h| h.to_string())
        .collect();
    let allocated_names: HashSet<String> = snapshot
        .allocated_passives
        .values()
        .map(|v| normalize_name(&v.name))
        .filter(|s| !s.is_empty())
        .collect();

    let mut newly_completed = 0usize;
    for rec in &mut ledger.passive_roadmap {
        if rec.completed {
            continue;
        }
        let id_match =
            !rec.id.trim().is_empty() && allocated_ids.contains(&rec.id.trim().to_lowercase());
        let pt_match = !rec.name_pt.trim().is_empty()
            && allocated_names.contains(&normalize_name(&rec.name_pt));
        let en_match = !rec.name_en.trim().is_empty()
            && allocated_names.contains(&normalize_name(&rec.name_en));

        if id_match || pt_match || en_match {
            rec.completed = true;
            newly_completed += 1;
        }
    }

    let before_planned = ledger.planned_passive_ids.len();
    ledger.planned_passive_ids.retain(|pid| {
        let key = pid.trim().to_lowercase();
        !key.is_empty() && !allocated_ids.contains(&key) && !allocated_hashes.contains(&key)
    });
    let pruned_planned = before_planned.saturating_sub(ledger.planned_passive_ids.len());

    if newly_completed > 0 || pruned_planned > 0 {
        ledger.updated_at = Utc::now();
    }
    newly_completed + pruned_planned
}

pub(crate) fn is_archetype_switch(
    current_archetype: &str,
    patched_archetype: Option<&str>,
) -> bool {
    let prev = normalize_name(current_archetype);
    if prev.is_empty() {
        return false;
    }
    let Some(next_raw) = patched_archetype else {
        return false;
    };
    let next = normalize_name(next_raw);
    !next.is_empty() && next != prev
}

/// Applies an AI-emitted `LedgerPatch` onto `ledger`, preserving existing completion state
/// and keeping history lists bounded.
pub fn apply_ledger_patch(
    ledger: &mut CharacterLedger,
    patch: LedgerPatch,
    snapshot: &LiveCharacterSnapshot,
) {
    let archetype_switched = is_archetype_switch(&ledger.archetype, patch.archetype.as_deref());
    if let Some(done) = patch.setup_completed {
        ledger.setup_completed = done;
    }
    if let Some(archetype) = patch.archetype.filter(|s| !s.trim().is_empty()) {
        if archetype_switched {
            ledger.planned_passive_ids.clear();
        }
        ledger.archetype = archetype.trim().to_string();
    }
    if let Some(goal) = patch.goal.filter(|s| !s.trim().is_empty()) {
        ledger.goal = goal.trim().to_string();
    }
    if let Some(summary) = patch.strategy_summary.filter(|s| !s.trim().is_empty()) {
        ledger.strategy_summary = summary.trim().to_string();
    }
    if let Some(mut roadmap) = patch.passive_roadmap {
        if !roadmap.is_empty() {
            let mut prev_completed_ids: HashSet<String> = HashSet::new();
            let mut prev_completed_norm_ids: HashSet<String> = HashSet::new();
            let mut prev_completed_names: HashSet<String> = HashSet::new();

            if !archetype_switched {
                for prev in ledger.passive_roadmap.iter().filter(|r| r.completed) {
                    let raw_id = prev.id.trim().to_lowercase();
                    if !raw_id.is_empty() {
                        prev_completed_ids.insert(raw_id);
                    }
                    let norm_id = normalize_name(&prev.id);
                    if !norm_id.is_empty() {
                        prev_completed_norm_ids.insert(norm_id);
                    }
                    let pt = normalize_name(&prev.name_pt);
                    if !pt.is_empty() {
                        prev_completed_names.insert(pt);
                    }
                    let en = normalize_name(&prev.name_en);
                    if !en.is_empty() {
                        prev_completed_names.insert(en);
                    }
                }
            }

            let mut seen_ids: HashSet<String> = HashSet::new();
            for (idx, item) in roadmap.iter_mut().enumerate() {
                if item.priority == 0 {
                    item.priority = (idx + 1) as u32;
                }
                let trimmed_id = item.id.trim().to_string();
                let base_id = if trimmed_id.is_empty() {
                    format!("step-{}", idx + 1)
                } else {
                    trimmed_id
                };

                if !item.completed {
                    let id_key = base_id.to_lowercase();
                    let norm_id = normalize_name(&base_id);
                    let pt_norm = normalize_name(&item.name_pt);
                    let en_norm = normalize_name(&item.name_en);
                    if prev_completed_ids.contains(&id_key)
                        || (!norm_id.is_empty() && prev_completed_norm_ids.contains(&norm_id))
                        || (!pt_norm.is_empty() && prev_completed_names.contains(&pt_norm))
                        || (!en_norm.is_empty() && prev_completed_names.contains(&en_norm))
                    {
                        item.completed = true;
                    }
                }

                let mut unique_id = base_id.clone();
                let mut suffix = 2usize;
                while !seen_ids.insert(unique_id.to_lowercase()) {
                    unique_id = format!("{base_id}-{suffix}");
                    suffix += 1;
                }
                item.id = unique_id;
            }
            ledger.passive_roadmap = roadmap;
            reconcile_ledger_with_snapshot(ledger, snapshot);
        }
    }
    if let Some(priorities) = patch.slot_priorities {
        if !priorities.is_empty() {
            ledger.slot_priorities = priorities;
        }
    }
    if let Some(gems) = patch.gem_plan {
        if !gems.is_empty() {
            ledger.gem_plan = gems;
        }
    }
    if let Some(decision) = patch.new_decision.filter(|s| !s.trim().is_empty()) {
        let trimmed = decision.trim().to_string();
        if ledger
            .decisions
            .last()
            .map(|d| d.summary != trimmed)
            .unwrap_or(true)
        {
            ledger.decisions.push(LedgerDecision {
                timestamp: Utc::now(),
                summary: trimmed,
            });
            if ledger.decisions.len() > MAX_DECISIONS {
                let drain = ledger.decisions.len() - MAX_DECISIONS;
                ledger.decisions.drain(0..drain);
            }
        }
    }
    ledger.updated_at = Utc::now();
}

pub fn push_triage_drop(ledger: &mut CharacterLedger, drop: EvaluatedDrop) {
    let now = Utc::now();
    prune_expired_triage_items(ledger, now);
    // Replace any existing triage card for the exact same item name+slot+ilvl so re-copying moves it to the top cleanly
    ledger.triage_items.retain(|existing| {
        !(existing.item.name.eq_ignore_ascii_case(&drop.item.name)
            && existing.item.slot == drop.item.slot
            && existing.item.item_level == drop.item.item_level
            && existing.item.explicits == drop.item.explicits)
    });
    ledger.triage_items.insert(0, drop);
    if ledger.triage_items.len() > MAX_TRIAGE_ITEMS {
        ledger.triage_items.truncate(MAX_TRIAGE_ITEMS);
    }
    ledger.updated_at = now;
}

/// Removes untouched Triage entries older than 5 minutes (`TRIAGE_AUTO_HIDE_SECS`).
/// Never touches `held_items` (`Segurados`).
pub fn prune_expired_triage_items(ledger: &mut CharacterLedger, now: DateTime<Utc>) -> usize {
    let before = ledger.triage_items.len();
    ledger
        .triage_items
        .retain(|item| (now - item.evaluated_at).num_seconds() < TRIAGE_AUTO_HIDE_SECS);
    let removed = before.saturating_sub(ledger.triage_items.len());
    if removed > 0 {
        ledger.updated_at = now;
    }
    removed
}

/// Moves a drop from `triage_items` into `held_items` (`Baú → Equipamentos`), where it will never auto-expire.
pub fn hold_triage_drop(ledger: &mut CharacterLedger, eval_id: &str) -> Option<EvaluatedDrop> {
    let pos = ledger.triage_items.iter().position(|t| t.id == eval_id)?;
    let mut drop = ledger.triage_items.remove(pos);
    if drop.required_level.is_none() {
        drop.required_level =
            parse_required_level(&drop.item.requirements, drop.item.raw_text.as_deref());
    }
    ledger.held_items.retain(|h| h.id != drop.id);
    ledger.held_items.insert(0, drop.clone());
    if ledger.held_items.len() > MAX_HELD_ITEMS {
        ledger.held_items.truncate(MAX_HELD_ITEMS);
    }
    ledger.updated_at = Utc::now();
    Some(drop)
}

/// Inserts or updates a gear item directly inside `held_items` (`Baú → Equipamentos`).
/// Preserves existing user `stash_tag`, prior AI evaluation, and audit status when an already-held
/// item is re-copied via un-evaluated `Smart Stash (Ctrl+C)` capture.
pub fn push_held_gear_drop(ledger: &mut CharacterLedger, mut drop: EvaluatedDrop) {
    if drop.required_level.is_none() {
        drop.required_level =
            parse_required_level(&drop.item.requirements, drop.item.raw_text.as_deref());
    }
    if let Some(pos) = ledger.held_items.iter().position(|existing| {
        existing.item.name.eq_ignore_ascii_case(&drop.item.name)
            && existing.item.slot == drop.item.slot
            && existing.item.item_level == drop.item.item_level
            && existing.item.explicits == drop.item.explicits
    }) {
        let existing = ledger.held_items.remove(pos);
        if drop.stash_tag.is_none() {
            drop.stash_tag = existing.stash_tag;
        }
        let incoming_is_unevaluated_stash = drop.evaluated_by == "Smart Stash (Ctrl+C)";
        let existing_was_evaluated = existing.evaluated_by != "Smart Stash (Ctrl+C)";
        if incoming_is_unevaluated_stash {
            if existing_was_evaluated {
                drop.id = existing.id;
                drop.verdict = existing.verdict;
                drop.score = existing.score;
                drop.headline = existing.headline;
                drop.comparison = existing.comparison;
                drop.reasoning = existing.reasoning;
                drop.equipped_item_name = existing.equipped_item_name;
                drop.evaluated_by = existing.evaluated_by;
                drop.from_cache = existing.from_cache;
            }
            if drop.audit_action.is_none() {
                drop.audit_action = existing.audit_action;
                drop.audit_note = existing.audit_note;
            }
        }
    }
    ledger.held_items.insert(0, drop);
    if ledger.held_items.len() > MAX_HELD_ITEMS {
        ledger.held_items.truncate(MAX_HELD_ITEMS);
    }
    ledger.updated_at = Utc::now();
}

/// Reconciles Smart Stash alerts & required levels alongside passive roadmap reconciliation.
pub fn reconcile_ledger_and_stash(
    ledger: &mut CharacterLedger,
    snapshot: &LiveCharacterSnapshot,
    lang: &str,
    english_game_names: bool,
    prev_level: Option<u32>,
) -> (usize, Vec<String>) {
    let mut changes = reconcile_ledger_with_snapshot(ledger, snapshot);
    let prev_alerts = ledger.smart_stash.alerts.clone();
    let prev_jump = ledger.smart_stash.last_level_jump;
    let unlocked =
        reconcile_stash_with_snapshot(ledger, snapshot, lang, english_game_names, prev_level);
    if ledger.smart_stash.alerts != prev_alerts || ledger.smart_stash.last_level_jump != prev_jump {
        changes += 1;
    }
    (changes, unlocked)
}

pub fn push_chat_turn(ledger: &mut CharacterLedger, turn: ChatTurn) {
    ledger.chat_history.push(turn);
    if ledger.chat_history.len() > MAX_CHAT_TURNS {
        let drain = ledger.chat_history.len() - MAX_CHAT_TURNS;
        ledger.chat_history.drain(0..drain);
    }
    ledger.updated_at = Utc::now();
}

fn res_number_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"([+-]?\d+)(?:\([^)]*\))?%").unwrap())
}

fn flat_number_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\+(\d+)(?:\([^)]*\))?").unwrap())
}

/// Computes quick gear resistance & flat life sums across equipped items (EN + PT-BR)
/// so the AI Strategist immediately spots resistance holes and low-life bottlenecks.
pub fn summarize_gear_stats(snapshot: &LiveCharacterSnapshot) -> GearStatsSummary {
    let mut sum = GearStatsSummary {
        equipped_slots_count: snapshot.equipped_items.len(),
        ..Default::default()
    };

    let core_slots = [
        "Weapon1",
        "Offhand1",
        "Helmet",
        "BodyArmour",
        "Gloves",
        "Boots",
        "Amulet",
        "Ring1",
        "Ring2",
        "Belt",
    ];
    let w1_locks_offhand = snapshot
        .equipped_items
        .get("Weapon1")
        .is_some_and(crate::models::EquippedItem::locks_offhand);
    for s in core_slots {
        if s == "Offhand1" && w1_locks_offhand {
            continue;
        }
        if !snapshot.equipped_items.contains_key(s) {
            sum.empty_core_slots.push(s.to_string());
        }
    }

    let pct_re = res_number_regex();
    let flat_re = flat_number_regex();

    for (slot_key, item) in &snapshot.equipped_items {
        // Skip temporary/swapped items like flasks/charms/weapon2 from passive gear resistance totals
        if matches!(
            slot_key.as_str(),
            "LifeFlask" | "ManaFlask" | "Charm" | "Charm2" | "Charm3" | "Weapon2" | "Offhand2"
        ) {
            continue;
        }
        accumulate_item_stats(item, pct_re, flat_re, &mut sum);
    }
    for jewel in snapshot.socketed_jewels.values() {
        accumulate_item_stats(jewel, pct_re, flat_re, &mut sum);
    }

    sum
}

fn accumulate_item_stats(
    item: &crate::models::EquippedItem,
    pct_re: &Regex,
    flat_re: &Regex,
    sum: &mut GearStatsSummary,
) {
    let all_lines = item
        .implicits
        .iter()
        .chain(item.explicits.iter())
        .chain(item.runes_and_enchants.iter());
    for line in all_lines {
        let lower = line.to_lowercase();
        let is_res = (lower.contains("resistance") || lower.contains("resistência"))
            && !lower.contains("penetrat")
            && !lower.contains("penetra")
            && !lower.contains("maximum ")
            && !lower.contains("máxima");
        if is_res {
            if let Some(cap) = pct_re.captures(&lower) {
                if let Ok(val) = cap[1].parse::<i32>() {
                    if lower.contains("all elemental")
                        || lower.contains("todas as resistências elementais")
                    {
                        sum.fire_res_gear_total += val;
                        sum.cold_res_gear_total += val;
                        sum.lightning_res_gear_total += val;
                    } else {
                        if lower.contains("fire") || lower.contains("fogo") {
                            sum.fire_res_gear_total += val;
                        }
                        if lower.contains("cold")
                            || lower.contains("frio")
                            || lower.contains("gelo")
                        {
                            sum.cold_res_gear_total += val;
                        }
                        if lower.contains("lightning")
                            || lower.contains("elétric")
                            || lower.contains("raio")
                        {
                            sum.lightning_res_gear_total += val;
                        }
                        if lower.contains("chaos") || lower.contains("caos") {
                            sum.chaos_res_gear_total += val;
                        }
                    }
                }
            }
        } else if (lower.contains("maximum life") || lower.contains("vida máxima"))
            && !lower.contains('%')
        {
            if let Some(cap) = flat_re.captures(&lower) {
                if let Ok(val) = cap[1].parse::<i32>() {
                    sum.flat_life_gear_total += val;
                }
            }
        }
    }
}

/// Ultra-compact strategic rubric (~300 tokens) injected into fast Drop Triage (`<=30s`)
/// and Passive Re-Analysis calls so the AI stays sharp without reading a 6k-token dump.
pub fn build_compact_triage_rubric_json(
    snapshot: &LiveCharacterSnapshot,
    ledger: &CharacterLedger,
) -> serde_json::Value {
    let gear_stats = summarize_gear_stats(snapshot);
    let mut active_gems: Vec<String> = snapshot
        .skill_groups
        .iter()
        .filter(|g| g.enabled)
        .take(10)
        .map(|g| {
            let lvl = g.level.map(|l| format!(" Lv.{l}")).unwrap_or_default();
            if g.supports.is_empty() {
                format!("{}{lvl}", g.active_gem)
            } else {
                format!("{}{lvl} [{}]", g.active_gem, g.supports.join(" + "))
            }
        })
        .collect();
    if active_gems.is_empty() {
        active_gems = snapshot
            .captured_gems
            .iter()
            .take(10)
            .map(|g| match g.level {
                Some(lvl) => format!("{} (Lv.{})", g.name, lvl),
                None => g.name.clone(),
            })
            .collect();
    }
    let slot_targets: Vec<serde_json::Value> = ledger
        .slot_priorities
        .iter()
        .take(6)
        .map(|sp| {
            serde_json::json!({
                "slot": sp.slot,
                "urgency": sp.urgency,
                "target_mods": sp.target_mods,
            })
        })
        .collect();

    serde_json::json!({
        "character": {
            "name": snapshot.character.character_name,
            "ascendancy": snapshot.character.class_or_ascendancy,
            "level": snapshot.character.level,
            "act": snapshot.character.estimated_act,
            "deaths": snapshot.character.deaths,
            "charm_slots": snapshot.charm_slot_capacity(),
        },
        "gear_vitals": {
            "fire_res": gear_stats.fire_res_gear_total,
            "cold_res": gear_stats.cold_res_gear_total,
            "lightning_res": gear_stats.lightning_res_gear_total,
            "chaos_res": gear_stats.chaos_res_gear_total,
            "flat_life": gear_stats.flat_life_gear_total,
            "empty_slots": gear_stats.empty_core_slots,
        },
        "build": {
            "archetype": ledger.archetype,
            "goal": ledger.goal,
            "strategy_summary": ledger.strategy_summary,
            "slot_priorities": slot_targets,
            "active_gems": active_gems,
            "stash_craft_budget": build_compact_stash_budget_line(ledger),
        }
    })
}

/// Builds a rich, graph-grounded JSON context combining live character state, official PoE 2
/// passive tree frontier, socketed jewels, and persistent Ledger for Strategist turns.
pub fn build_ai_context_json(
    snapshot: &LiveCharacterSnapshot,
    ledger: &CharacterLedger,
) -> serde_json::Value {
    let bundled = crate::skilltree::SkillTreeGraph::load_bundled();
    build_ai_context_json_with_tree(snapshot, ledger, &bundled)
}

pub fn build_ai_context_json_with_tree(
    snapshot: &LiveCharacterSnapshot,
    ledger: &CharacterLedger,
    tree: &crate::skilltree::SkillTreeGraph,
) -> serde_json::Value {
    let gear_stats = summarize_gear_stats(snapshot);
    let frontier = tree.compute_frontier(
        snapshot,
        &ledger.planned_passive_ids,
        crate::skilltree::MAX_NEXT_MAIN_HOPS,
        crate::skilltree::MAX_NEXT_ASC_HOPS,
    );

    let ascendancy_nodes: Vec<serde_json::Value> = frontier
        .allocated_enriched
        .iter()
        .filter(|p| p.is_ascendancy)
        .map(|p| {
            serde_json::json!({
                "id": p.id,
                "name_client": p.name_client,
                "name_en": p.name_en,
                "stats": p.stats,
            })
        })
        .collect();
    let allocated_notables: Vec<serde_json::Value> = frontier
        .allocated_enriched
        .iter()
        .filter(|p| !p.is_ascendancy && matches!(p.kind.as_str(), "keystone" | "notable" | "jewel"))
        .map(|p| {
            serde_json::json!({
                "id": p.id,
                "kind": p.kind,
                "name_client": p.name_client,
                "name_en": p.name_en,
                "stats": p.stats,
                "socketed_jewel": p.socketed_jewel.as_ref().map(|j| serde_json::json!({
                    "name": j.name,
                    "mods": j.explicits,
                })),
            })
        })
        .collect();

    let immediate_1_hop: Vec<serde_json::Value> = frontier
        .adjacent_1_hop_main
        .iter()
        .take(20)
        .map(|r| {
            serde_json::json!({
                "node_id": r.node_id,
                "kind": r.kind,
                "name_en": r.name_en,
                "hop_cost": 1,
                "stats": r.stats,
            })
        })
        .collect();
    let reachable_asc: Vec<serde_json::Value> = frontier
        .reachable_ascendancy
        .iter()
        .take(8)
        .map(|r| {
            serde_json::json!({
                "node_id": r.node_id,
                "name_en": r.name_en,
                "hop_cost": r.hop_cost,
                "path": r.path_names,
                "stats": r.stats,
            })
        })
        .collect();
    let reachable_main: Vec<serde_json::Value> = frontier
        .reachable_main
        .iter()
        .take(28)
        .map(|r| {
            serde_json::json!({
                "node_id": r.node_id,
                "kind": r.kind,
                "name_en": r.name_en,
                "hop_cost": r.hop_cost,
                "next_1_hop_step": r.path_names.first(),
                "path": r.path_names,
                "stats": r.stats,
            })
        })
        .collect();

    let equipped_compact: BTreeMap<&str, serde_json::Value> = snapshot
        .equipped_items
        .iter()
        .map(|(slot, it)| {
            (
                slot.as_str(),
                serde_json::json!({
                    "name": it.name,
                    "base_type": it.base_type,
                    "rarity": it.rarity,
                    "item_level": it.item_level,
                    "quality": it.quality,
                    "sockets": it.sockets,
                    "implicits": it.implicits,
                    "explicits": it.explicits,
                    "runes": it.runes_and_enchants,
                }),
            )
        })
        .collect();

    let skill_groups_compact: Vec<serde_json::Value> = snapshot
        .skill_groups
        .iter()
        .map(|g| {
            serde_json::json!({
                "active_gem": g.active_gem,
                "level": g.level,
                "quality": g.quality,
                "slot": g.slot,
                "enabled": g.enabled,
                "supports": g.supports,
            })
        })
        .collect();

    let gems_compact: Vec<serde_json::Value> = snapshot
        .captured_gems
        .iter()
        .map(|g| {
            serde_json::json!({
                "name": g.name,
                "kind": g.kind,
                "level": g.level,
                "quality": g.quality,
                "tags": g.tags,
                "cost": g.cost,
            })
        })
        .collect();

    let recent_decisions: Vec<&str> = ledger
        .decisions
        .iter()
        .rev()
        .take(8)
        .map(|d| d.summary.as_str())
        .collect();

    serde_json::json!({
        "character": {
            "name": snapshot.character.character_name,
            "class_or_ascendancy": snapshot.character.class_or_ascendancy,
            "canonical_ascendancy": frontier.ascendancy_name,
            "level": snapshot.character.level,
            "estimated_act": snapshot.character.estimated_act,
            "current_scene": snapshot.character.current_scene_name,
            "quest_passive_rewards": snapshot.character.quest_passive_rewards,
            "deaths": snapshot.character.deaths,
            "charm_slot_capacity": snapshot.charm_slot_capacity(),
        },
        "gear_summary": gear_stats,
        "passive_graph": {
            "allocated_total": frontier.allocated_total,
            "main_allocated_count": frontier.main_allocated_count,
            "ascendancy_allocated_count": frontier.ascendancy_allocated_count,
            "estimated_unspent_main_points": frontier.estimated_unspent_points,
            "matched_in_official_tree": frontier.matched_in_graph,
            "unseen_path_unlocked": frontier.unseen_path_unlocked,
            "planned_passive_ids": ledger.planned_passive_ids,
            "allocated_ascendancy": ascendancy_nodes,
            "allocated_notables_and_jewels": allocated_notables,
            "immediate_1_hop_connected_nodes": immediate_1_hop,
            "reachable_unallocated_ascendancy": reachable_asc,
            "reachable_unallocated_main": reachable_main,
        },
        "equipped_items": equipped_compact,
        "equipped_skill_links": skill_groups_compact,
        "captured_gems": gems_compact,
        "smart_stash": build_smart_stash_ai_summary(ledger),
        "ledger": {
            "setup_completed": ledger.setup_completed,
            "archetype": ledger.archetype,
            "goal": ledger.goal,
            "strategy_summary": ledger.strategy_summary,
            "slot_priorities": ledger.slot_priorities,
            "gem_plan": ledger.gem_plan,
            "recent_decisions": recent_decisions,
        }
    })
}
