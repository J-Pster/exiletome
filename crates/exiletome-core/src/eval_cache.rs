use crate::english_names::{display_name_for_english, translate_item_class_to_en};
use crate::ledger::{summarize_gear_stats, CharacterLedger, DropVerdict, EvaluatedDrop};
use crate::models::{CapturedStashItem, EquippedItem, GearSlot, LiveCharacterSnapshot};
use crate::store::{load_json_or_default, save_json_atomic};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

pub const MAX_EVAL_CACHE_ENTRIES: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedEvalRecord {
    pub fingerprint: String,
    pub verdict: DropVerdict,
    pub score: u8,
    pub headline: String,
    #[serde(default)]
    pub comparison: Vec<String>,
    pub reasoning: String,
    pub equipped_item_name: Option<String>,
    #[serde(default)]
    pub resolved_name: Option<String>,
    #[serde(default)]
    pub resolved_base_type: Option<String>,
    pub evaluated_by: String,
    pub cached_at: DateTime<Utc>,
    pub last_used_at: DateTime<Utc>,
    pub hits: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalCacheStats {
    pub entries: usize,
    pub max_entries: usize,
    pub total_hits: u64,
}

/// Persistent disk-backed LRU evaluation cache (capped at 500 entries, stored atomically at
/// `~/.exiletome/eval-cache.json`). Re-copying any previously evaluated item returns in <5ms
/// without hitting the AI provider or bloating RAM.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalLruCache {
    pub schema_version: u32,
    #[serde(default)]
    pub entries: Vec<CachedEvalRecord>,
    #[serde(default)]
    pub total_hits: u64,
}

impl Default for EvalLruCache {
    fn default() -> Self {
        Self {
            schema_version: 1,
            entries: Vec::new(),
            total_hits: 0,
        }
    }
}

impl EvalLruCache {
    pub fn get(&mut self, fingerprint: &str, item: &CapturedStashItem) -> Option<EvaluatedDrop> {
        let pos = self
            .entries
            .iter()
            .position(|e| e.fingerprint == fingerprint)?;
        let mut rec = self.entries.remove(pos);
        rec.last_used_at = Utc::now();
        rec.hits = rec.hits.saturating_add(1);
        self.total_hits = self.total_hits.saturating_add(1);

        let mut resolved_item = item.clone();
        if let Some(name) = rec
            .resolved_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            resolved_item.name = name.to_string();
        }
        if let Some(base_type) = rec
            .resolved_base_type
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            resolved_item.base_type = base_type.to_string();
        }

        let eval = EvaluatedDrop {
            id: format!("eval-{:08x}", rand::random::<u32>()),
            item: resolved_item,
            verdict: rec.verdict.clone(),
            score: rec.score,
            headline: rec.headline.clone(),
            comparison: rec.comparison.clone(),
            reasoning: rec.reasoning.clone(),
            equipped_item_name: rec.equipped_item_name.clone(),
            evaluated_by: rec.evaluated_by.clone(),
            evaluated_at: Utc::now(),
            from_cache: true,
            stash_tag: None,
            required_level: crate::stash::parse_required_level(
                &item.requirements,
                item.raw_text.as_deref(),
            ),
            audit_action: None,
            audit_note: None,
        };
        // Move to front (MRU position)
        self.entries.insert(0, rec);
        Some(eval)
    }

    pub fn put(&mut self, fingerprint: String, eval: &EvaluatedDrop) {
        self.entries.retain(|e| e.fingerprint != fingerprint);
        let now = Utc::now();
        let resolved_name = Some(eval.item.name.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let resolved_base_type = Some(eval.item.base_type.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        self.entries.insert(
            0,
            CachedEvalRecord {
                fingerprint,
                verdict: eval.verdict.clone(),
                score: eval.score,
                headline: eval.headline.clone(),
                comparison: eval.comparison.clone(),
                reasoning: eval.reasoning.clone(),
                equipped_item_name: eval.equipped_item_name.clone(),
                resolved_name,
                resolved_base_type,
                evaluated_by: eval.evaluated_by.clone(),
                cached_at: now,
                last_used_at: now,
                hits: 0,
            },
        );
        if self.entries.len() > MAX_EVAL_CACHE_ENTRIES {
            self.entries.truncate(MAX_EVAL_CACHE_ENTRIES);
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.total_hits = 0;
    }

    pub fn stats(&self) -> EvalCacheStats {
        EvalCacheStats {
            entries: self.entries.len(),
            max_entries: MAX_EVAL_CACHE_ENTRIES,
            total_hits: self.total_hits,
        }
    }
}

pub fn load_eval_cache(path: &Path) -> EvalLruCache {
    let mut cache: EvalLruCache = load_json_or_default(path);
    if cache.entries.len() > MAX_EVAL_CACHE_ENTRIES {
        cache.entries.truncate(MAX_EVAL_CACHE_ENTRIES);
    }
    cache
}

pub fn save_eval_cache_atomic(path: &Path, cache: &EvalLruCache) -> std::io::Result<()> {
    save_json_atomic(path, cache, false)
}

fn canonicalize_mod_list(lines: &[String]) -> Vec<String> {
    let mut out: Vec<String> = lines
        .iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    out.sort();
    out
}

struct CanonicalItemView<'a> {
    item_class: &'a str,
    rarity: &'a crate::models::ItemRarity,
    name: &'a str,
    base_type: &'a str,
    item_level: Option<u32>,
    quality: Option<u32>,
    sockets: Option<&'a str>,
    implicits: &'a [String],
    explicits: &'a [String],
    runes: &'a [String],
}

fn canonical_item_tuple(v: CanonicalItemView<'_>) -> serde_json::Value {
    let norm_class = translate_item_class_to_en(v.item_class).to_lowercase();
    let norm_name = display_name_for_english(v.name, true).trim().to_lowercase();
    let norm_base = display_name_for_english(v.base_type, true)
        .trim()
        .to_lowercase();
    serde_json::json!({
        "c": norm_class,
        "r": format!("{:?}", v.rarity),
        "n": norm_name,
        "b": norm_base,
        "il": v.item_level,
        "q": v.quality,
        "sk": v.sockets.map(|s| s.trim().to_lowercase()),
        "im": canonicalize_mod_list(v.implicits),
        "ex": canonicalize_mod_list(v.explicits),
        "ru": canonicalize_mod_list(v.runes),
    })
}

fn canonical_stash(it: &CapturedStashItem) -> serde_json::Value {
    canonical_item_tuple(CanonicalItemView {
        item_class: &it.item_class,
        rarity: &it.rarity,
        name: &it.name,
        base_type: &it.base_type,
        item_level: it.item_level,
        quality: it.quality,
        sockets: it.sockets.as_deref(),
        implicits: &it.implicits,
        explicits: &it.explicits,
        runes: &it.runes_and_enchants,
    })
}

fn canonical_equipped(eq: &EquippedItem) -> serde_json::Value {
    canonical_item_tuple(CanonicalItemView {
        item_class: &eq.item_class,
        rarity: &eq.rarity,
        name: &eq.name,
        base_type: &eq.base_type,
        item_level: eq.item_level,
        quality: eq.quality,
        sockets: eq.sockets.as_deref(),
        implicits: &eq.implicits,
        explicits: &eq.explicits,
        runes: &eq.runes_and_enchants,
    })
}

/// Checks if a candidate drop is effectively identical to an already-equipped item
/// (ignoring capture timestamps and volatile IDs), avoiding redundant AI evaluations.
pub fn find_matching_equipped_slot(
    candidate: &CapturedStashItem,
    snapshot: &LiveCharacterSnapshot,
) -> Option<String> {
    let cand_val = canonical_stash(candidate);

    for (slot_key, eq) in &snapshot.equipped_items {
        if canonical_equipped(eq) == cand_val {
            return Some(slot_key.clone());
        }
    }
    for (socket_id, eq) in &snapshot.socketed_jewels {
        if canonical_equipped(eq) == cand_val {
            return Some(format!("Jewel:{socket_id}"));
        }
    }
    None
}

fn slot_equipped_context_json(
    slot: &GearSlot,
    snapshot: &LiveCharacterSnapshot,
) -> serde_json::Value {
    match slot {
        GearSlot::Ring1 | GearSlot::Ring2 => serde_json::json!({
            "Ring1": snapshot.equipped_items.get("Ring1").map(canonical_equipped),
            "Ring2": snapshot.equipped_items.get("Ring2").map(canonical_equipped),
        }),
        GearSlot::Charm | GearSlot::Charm2 | GearSlot::Charm3 => {
            let charms: Vec<(&String, serde_json::Value)> = snapshot
                .equipped_items
                .iter()
                .filter(|(k, _)| k.starts_with("Charm"))
                .map(|(k, v)| (k, canonical_equipped(v)))
                .collect();
            serde_json::json!(charms)
        }
        GearSlot::Jewel => {
            let jewels: Vec<(&String, serde_json::Value)> = snapshot
                .socketed_jewels
                .iter()
                .map(|(k, v)| (k, canonical_equipped(v)))
                .collect();
            serde_json::json!(jewels)
        }
        GearSlot::Unknown => serde_json::Value::Null,
        other => snapshot
            .equipped_items
            .get(other.as_key())
            .map(canonical_equipped)
            .unwrap_or(serde_json::Value::Null),
    }
}

/// Computes a stable SHA-256 cache fingerprint for `(candidate item, current slot baseline,
/// character build rubric, response language, english game names flag)`. Automatically invalidates
/// when you equip a new item in that slot or change your build strategy!
pub fn compute_eval_fingerprint(
    candidate: &CapturedStashItem,
    snapshot: &LiveCharacterSnapshot,
    ledger: &CharacterLedger,
    response_language: &str,
    english_game_names: bool,
) -> String {
    let cand_json = canonical_stash(candidate);
    let slot_json = slot_equipped_context_json(&candidate.slot, snapshot);
    let gear_stats = summarize_gear_stats(snapshot);
    let mut gems: Vec<(String, String, Option<u32>)> = snapshot
        .captured_gems
        .iter()
        .map(|g| {
            (
                g.name.trim().to_lowercase(),
                g.kind.trim().to_lowercase(),
                g.level,
            )
        })
        .collect();
    gems.sort();

    let mut skill_groups: Vec<(String, String, Option<u32>, Vec<String>)> = snapshot
        .skill_groups
        .iter()
        .filter(|g| g.enabled)
        .map(|g| {
            let mut supports: Vec<String> = g
                .supports
                .iter()
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .collect();
            supports.sort();
            (
                g.active_gem.trim().to_lowercase(),
                g.slot.trim().to_lowercase(),
                g.level,
                supports,
            )
        })
        .collect();
    skill_groups.sort();

    let rubric_json = serde_json::json!({
        "lang": response_language,
        "en_names": english_game_names,
        "char": snapshot.character.character_name,
        "asc": snapshot.character.class_or_ascendancy,
        "arch": ledger.archetype,
        "goal": ledger.goal,
        "sum": ledger.strategy_summary,
        "sp": ledger.slot_priorities,
        "vitals": {
            "fr": gear_stats.fire_res_gear_total,
            "cr": gear_stats.cold_res_gear_total,
            "lr": gear_stats.lightning_res_gear_total,
            "chr": gear_stats.chaos_res_gear_total,
            "life": gear_stats.flat_life_gear_total,
            "empty": gear_stats.empty_core_slots,
        },
        "charm_cap": snapshot.charm_slot_capacity(),
        "gems": gems,
        "skill_groups": skill_groups,
    });

    let mut hasher = Sha256::new();
    hasher.update(cand_json.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(slot_json.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(rubric_json.to_string().as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}
