use crate::models::{CapturedStashItem, LiveCharacterSnapshot};
use crate::store::{load_json_or_default, save_json_atomic};
use chrono::{DateTime, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::OnceLock;

const MAX_TRIAGE_ITEMS: usize = 40;
const MAX_CHAT_TURNS: usize = 40;
const MAX_DECISIONS: usize = 30;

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
    /// `"passive"` | `"ascendancy"`
    #[serde(default = "default_passive_kind")]
    pub kind: String,
    pub reason: String,
    #[serde(default)]
    pub priority: u32,
    #[serde(default)]
    pub completed: bool,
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
    #[serde(default)]
    pub slot_priorities: Vec<SlotUpgradeTarget>,
    #[serde(default)]
    pub gem_plan: Vec<GemPlanEntry>,
    #[serde(default)]
    pub decisions: Vec<LedgerDecision>,
    #[serde(default)]
    pub triage_items: Vec<EvaluatedDrop>,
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
            slot_priorities: Vec::new(),
            gem_plan: Vec::new(),
            decisions: Vec::new(),
            triage_items: Vec::new(),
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
            || !self.slot_priorities.is_empty()
            || !self.gem_plan.is_empty()
            || !self.decisions.is_empty()
            || !self.triage_items.is_empty()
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

/// Reconciles the character's AI Passive Roadmap against live `Client.txt` allocations,
/// auto-checking any recommended passive node the player has already allocated in-game.
pub fn reconcile_ledger_with_snapshot(
    ledger: &mut CharacterLedger,
    snapshot: &LiveCharacterSnapshot,
) -> usize {
    if ledger.passive_roadmap.is_empty() || snapshot.allocated_passives.is_empty() {
        return 0;
    }

    let allocated_ids: HashSet<String> = snapshot
        .allocated_passives
        .keys()
        .map(|k| k.trim().to_lowercase())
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

    if newly_completed > 0 {
        ledger.updated_at = Utc::now();
    }
    newly_completed
}

/// Applies an AI-emitted `LedgerPatch` onto `ledger`, preserving existing completion state
/// and keeping history lists bounded.
pub fn apply_ledger_patch(
    ledger: &mut CharacterLedger,
    patch: LedgerPatch,
    snapshot: &LiveCharacterSnapshot,
) {
    if let Some(done) = patch.setup_completed {
        ledger.setup_completed = done;
    }
    if let Some(archetype) = patch.archetype.filter(|s| !s.trim().is_empty()) {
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
    ledger.triage_items.insert(0, drop);
    if ledger.triage_items.len() > MAX_TRIAGE_ITEMS {
        ledger.triage_items.truncate(MAX_TRIAGE_ITEMS);
    }
    ledger.updated_at = Utc::now();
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
    for s in core_slots {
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
            "LifeFlask" | "ManaFlask" | "Charm" | "Weapon2" | "Offhand2"
        ) {
            continue;
        }
        let all_lines = item
            .implicits
            .iter()
            .chain(item.explicits.iter())
            .chain(item.runes_and_enchants.iter());
        for line in all_lines {
            let lower = line.to_lowercase();
            let is_res = lower.contains("resistance") || lower.contains("resistência");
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

    sum
}

/// Builds a compact, high-signal JSON context combining live character state + persistent Ledger
/// for injection into every AI Strategist / Evaluator prompt.
pub fn build_ai_context_json(
    snapshot: &LiveCharacterSnapshot,
    ledger: &CharacterLedger,
) -> serde_json::Value {
    let gear_stats = summarize_gear_stats(snapshot);

    let ascendancy_nodes: Vec<&str> = snapshot
        .allocated_passives
        .values()
        .filter(|p| p.is_ascendancy)
        .map(|p| p.name.as_str())
        .collect();
    let regular_passives: Vec<&str> = snapshot
        .allocated_passives
        .values()
        .filter(|p| !p.is_ascendancy)
        .map(|p| p.name.as_str())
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
        .take(10)
        .map(|d| d.summary.as_str())
        .collect();

    serde_json::json!({
        "character": {
            "name": snapshot.character.character_name,
            "class_or_ascendancy": snapshot.character.class_or_ascendancy,
            "level": snapshot.character.level,
            "estimated_act": snapshot.character.estimated_act,
            "current_scene": snapshot.character.current_scene_name,
            "quest_passive_rewards": snapshot.character.quest_passive_rewards,
            "deaths": snapshot.character.deaths,
        },
        "gear_summary": gear_stats,
        "ascendancy_nodes": ascendancy_nodes,
        "allocated_passives": regular_passives,
        "equipped_items": equipped_compact,
        "captured_gems": gems_compact,
        "ledger": {
            "setup_completed": ledger.setup_completed,
            "archetype": ledger.archetype,
            "goal": ledger.goal,
            "strategy_summary": ledger.strategy_summary,
            "passive_roadmap": ledger.passive_roadmap,
            "slot_priorities": ledger.slot_priorities,
            "gem_plan": ledger.gem_plan,
            "recent_decisions": recent_decisions,
        }
    })
}
