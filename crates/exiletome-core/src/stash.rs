use crate::clipboard::ParsedClipboardEntry;
use crate::english_names::{
    canonicalize_equipped_item_to_english, canonicalize_gem_to_english, display_name_for_english,
};
use crate::ledger::{summarize_gear_stats, CharacterLedger, DropVerdict, EvaluatedDrop};
use crate::models::{
    CapturedStashItem, DataSource, EquippedItem, GearSlot, ItemRarity, LiveCharacterSnapshot,
};
use chrono::{DateTime, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub const MAX_STASH_STACK_ITEMS: usize = 300;
const MAX_STASH_TAG_LEN: usize = 32;

/// Auto-organized Smart Stash drawer categories (no manual 1:1 grid mirroring needed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StashDrawer {
    /// Equipment, crafting bases, uniques & spare jewels (backed by unified `ledger.held_items`).
    Gear,
    /// Uncut Skill / Support / Spirit gems and spare cut gems.
    Gems,
    /// Runes, Soul Cores, Catalysts, Talismans.
    Socketables,
    /// Crafting Orbs (Exalted, Regal, Alchemy, Artificer, Chaos, Divine...), Essences, Omens.
    Currency,
}

/// AI Stash Audit classification for stored equipment/bases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StashAuditAction {
    EquipNow,
    KeepLater,
    CraftBase,
    SellDisenchant,
}

/// Stackable or categorized stash entry (Gems, Runes/Soul Cores, Currency/Essences).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StashStackItem {
    pub id: String,
    pub drawer: StashDrawer,
    pub name: String,
    #[serde(default)]
    pub canonical_en: String,
    /// `"uncut_skill"` | `"uncut_support"` | `"uncut_spirit"` | `"cut_gem"`
    /// | `"rune"` | `"soul_core"` | `"catalyst"` | `"currency"` | `"essence"` | `"omen"` | `"other"`
    #[serde(default = "default_stack_kind")]
    pub kind: String,
    pub quantity: u32,
    #[serde(default)]
    pub level: Option<u32>,
    #[serde(default)]
    pub effect: String,
    #[serde(default)]
    pub mods: Vec<String>,
    #[serde(default)]
    pub stash_tag: Option<String>,
    pub source: DataSource,
    pub updated_at: DateTime<Utc>,
}

fn default_stack_kind() -> String {
    "other".to_string()
}

/// Deterministic zero-AI alert categories computed directly from live gear + `Client.txt` + Smart Stash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StashAlertKind {
    LevelUnlocked,
    EmptySocketRune,
    ReadyUpgrade,
    UncutGemReady,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StashActionableAlert {
    pub id: String,
    pub kind: StashAlertKind,
    pub title: String,
    pub detail: String,
    #[serde(default)]
    pub target_slot: Option<String>,
    #[serde(default)]
    pub item_id: Option<String>,
    /// `"equip_held"` | `"consume_stack"` | `"open_gems"` | `"open_gear"`
    #[serde(default)]
    pub action_kind: String,
}

/// Persistent Smart Stash state attached to each `CharacterLedger`.
/// Note: Stored equipment, crafting bases, uniques & spare jewels live cleanly in
/// `CharacterLedger.held_items` (unified with `Segurar` from Drop Triage — single source of truth).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SmartStash {
    #[serde(default)]
    pub items: Vec<StashStackItem>,
    #[serde(default)]
    pub alerts: Vec<StashActionableAlert>,
    #[serde(default)]
    pub last_audit_summary: Option<String>,
    #[serde(default)]
    pub last_audit_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub last_scanned_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub last_level_jump: Option<(u32, u32)>,
}

impl SmartStash {
    pub fn has_data(&self) -> bool {
        !self.items.is_empty()
            || self.last_audit_summary.is_some()
            || self.last_scanned_at.is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpsertQuantityMode {
    /// Overwrite stack quantity (used by Vision Scan and explicit `Stack Size: N/M` Ctrl+C).
    Set,
    /// Increment existing stack quantity (used by non-stackable Uncut Gem Ctrl+C or `+1`).
    Add,
}

/// Result of capturing a `Ctrl+C` item while `CaptureMode::Stash` is active.
#[derive(Debug, Clone)]
pub enum StashCaptureOutcome {
    HeldGear(Box<EvaluatedDrop>),
    Stack(StashStackItem, UpsertQuantityMode),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalRuneSpec {
    pub canonical_en: String,
    pub kind: &'static str,
    /// `"lightning"` | `"fire"` | `"cold"` | `"chaos"` | `"life"` | `"mana"` | `"defence"` | `"utility"`
    pub stat_role: &'static str,
    pub res_bonus: i32,
    pub effect_en: String,
    pub effect_pt: String,
}

#[derive(Debug, Clone, Copy)]
struct BaseRuneSpec {
    canonical_en: &'static str,
    kind: &'static str,
    stat_role: &'static str,
    res_bonus: i32,
    effect_en: &'static str,
    effect_pt: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PoE2Tier {
    Lesser,
    Greater,
    Perfect,
}

impl PoE2Tier {
    fn en_prefix(self) -> &'static str {
        match self {
            PoE2Tier::Lesser => "Lesser",
            PoE2Tier::Greater => "Greater",
            PoE2Tier::Perfect => "Perfect",
        }
    }

    fn pt_label(self) -> &'static str {
        match self {
            PoE2Tier::Lesser => "Menor",
            PoE2Tier::Greater => "Maior",
            PoE2Tier::Perfect => "Perfeito",
        }
    }
}

impl CanonicalRuneSpec {
    fn from_base(base: BaseRuneSpec) -> Self {
        Self {
            canonical_en: base.canonical_en.to_string(),
            kind: base.kind,
            stat_role: base.stat_role,
            res_bonus: base.res_bonus,
            effect_en: base.effect_en.to_string(),
            effect_pt: base.effect_pt.to_string(),
        }
    }

    fn from_tiered(base: BaseRuneSpec, tier: PoE2Tier) -> Self {
        let canonical_en = format!("{} {}", tier.en_prefix(), base.canonical_en);
        let res_bonus = if base.res_bonus > 0 {
            match tier {
                PoE2Tier::Lesser => 10,
                PoE2Tier::Greater => 18,
                PoE2Tier::Perfect => 22,
            }
        } else {
            0
        };
        let (effect_en, effect_pt) = if res_bonus > 0 {
            match base.stat_role {
                "lightning" => (
                    format!("+{res_bonus}% Lightning Res (Armour) / Lightning Dmg (Weapon)"),
                    format!("+{res_bonus}% Res. Elétrica (Armadura) / Dano Elétrico (Arma)"),
                ),
                "fire" => (
                    format!("+{res_bonus}% Fire Res (Armour) / Fire Dmg (Weapon)"),
                    format!("+{res_bonus}% Res. Fogo (Armadura) / Dano de Fogo (Arma)"),
                ),
                "cold" => (
                    format!("+{res_bonus}% Cold Res (Armour) / Cold Dmg (Weapon)"),
                    format!("+{res_bonus}% Res. Gelo (Armadura) / Dano de Gelo (Arma)"),
                ),
                _ => (
                    format!("+{res_bonus}% Res (Armour)"),
                    format!("+{res_bonus}% Res. (Armadura)"),
                ),
            }
        } else {
            let (role_en, role_pt) = match base.stat_role {
                "life" => (
                    "Life / Recovery (Armour / Weapon)",
                    "Vida / Recuperação (Armadura / Arma)",
                ),
                "mana" => (
                    "Mana / Regen (Armour / Weapon)",
                    "Mana / Regen (Armadura / Arma)",
                ),
                "defence" => (
                    "Defences / Phys or Stun (Armour / Weapon)",
                    "Defesas / Físico ou Atordoamento (Armadura / Arma)",
                ),
                _ => ("Utility (Armour / Weapon)", "Utilidade (Armadura / Arma)"),
            };
            (
                format!("{} tier — {role_en}", tier.en_prefix()),
                format!("Tier {} — {role_pt}", tier.pt_label()),
            )
        };
        Self {
            canonical_en,
            kind: base.kind,
            stat_role: base.stat_role,
            res_bonus,
            effect_en,
            effect_pt,
        }
    }
}

const CANONICAL_RUNES: &[(&[&str], BaseRuneSpec)] = &[
    (
        &["storm rune", "runa da tempestade", "runa tempestade"],
        BaseRuneSpec {
            canonical_en: "Storm Rune",
            kind: "rune",
            stat_role: "lightning",
            res_bonus: 12,
            effect_en: "+12% Lightning Res (Armour) / +1-20 Lightning Dmg (Weapon)",
            effect_pt: "+12% Res. Elétrica (Armadura) / +1-20 Dano Elétrico (Arma)",
        },
    ),
    (
        &["desert rune", "runa do deserto", "runa deserto"],
        BaseRuneSpec {
            canonical_en: "Desert Rune",
            kind: "rune",
            stat_role: "fire",
            res_bonus: 12,
            effect_en: "+12% Fire Res (Armour) / +7-11 Fire Dmg (Weapon)",
            effect_pt: "+12% Res. Fogo (Armadura) / +7-11 Dano de Fogo (Arma)",
        },
    ),
    (
        &["glacial rune", "runa glacial", "runa de gelo"],
        BaseRuneSpec {
            canonical_en: "Glacial Rune",
            kind: "rune",
            stat_role: "cold",
            res_bonus: 12,
            effect_en: "+12% Cold Res (Armour) / +6-10 Cold Dmg (Weapon)",
            effect_pt: "+12% Res. Gelo (Armadura) / +6-10 Dano de Gelo (Arma)",
        },
    ),
    (
        &["body rune", "runa corporal", "runa do corpo"],
        BaseRuneSpec {
            canonical_en: "Body Rune",
            kind: "rune",
            stat_role: "life",
            res_bonus: 0,
            effect_en: "+25 Maximum Life (Armour) / Leech 3% Phys as Life (Weapon)",
            effect_pt: "+25 Vida Máxima (Armadura) / Rouba 3% Físico como Vida (Arma)",
        },
    ),
    (
        &["mind rune", "runa mental", "runa da mente"],
        BaseRuneSpec {
            canonical_en: "Mind Rune",
            kind: "rune",
            stat_role: "mana",
            res_bonus: 0,
            effect_en: "+25 Maximum Mana (Armour) / Leech 2% Phys as Mana (Weapon)",
            effect_pt: "+25 Mana Máxima (Armadura) / Rouba 2% Físico como Mana (Arma)",
        },
    ),
    (
        &["iron rune", "runa de ferro", "runa ferro"],
        BaseRuneSpec {
            canonical_en: "Iron Rune",
            kind: "rune",
            stat_role: "defence",
            res_bonus: 0,
            effect_en: "+20% Armour/Evasion/ES (Armour) / +20% Phys Dmg (Weapon)",
            effect_pt: "+20% Armadura/Evasão/ES (Armadura) / +20% Dano Físico (Arma)",
        },
    ),
    (
        &["rebirth rune", "runa do renascimento", "runa renascimento"],
        BaseRuneSpec {
            canonical_en: "Rebirth Rune",
            kind: "rune",
            stat_role: "life",
            res_bonus: 0,
            effect_en: "0.3% Life Regen/s (Armour) / Gain 20 Life on Kill (Weapon)",
            effect_pt: "0.3% Regen Vida/s (Armadura) / +20 Vida ao Matar (Arma)",
        },
    ),
    (
        &[
            "inspiration rune",
            "runa da inspiração",
            "runa da inspiracao",
            "runa inspiracao",
        ],
        BaseRuneSpec {
            canonical_en: "Inspiration Rune",
            kind: "rune",
            stat_role: "mana",
            res_bonus: 0,
            effect_en: "+15% Mana Regen (Armour) / Gain 16 Mana on Kill (Weapon)",
            effect_pt: "+15% Regen de Mana (Armadura) / +16 Mana ao Matar (Arma)",
        },
    ),
    (
        &["stone rune", "runa de pedra", "runa pedra"],
        BaseRuneSpec {
            canonical_en: "Stone Rune",
            kind: "rune",
            stat_role: "defence",
            res_bonus: 0,
            effect_en: "+40 Stun Threshold (Armour) / +25% Stun Buildup (Weapon)",
            effect_pt: "+40 Limiar de Atordoamento (Armadura)",
        },
    ),
    (
        &[
            "vision rune",
            "runa da visão",
            "runa da visao",
            "runa visao",
        ],
        BaseRuneSpec {
            canonical_en: "Vision Rune",
            kind: "rune",
            stat_role: "utility",
            res_bonus: 0,
            effect_en: "+10% Life & Mana Recovery (Armour) / +80 Accuracy (Weapon)",
            effect_pt: "+10% Recuperação de Vida e Mana (Armadura)",
        },
    ),
    (
        &[
            "soul core of tacati",
            "núcleo de alma de tacati",
            "nucleo de alma de tacati",
        ],
        BaseRuneSpec {
            canonical_en: "Soul Core of Tacati",
            kind: "soul_core",
            stat_role: "chaos",
            res_bonus: 7,
            effect_en: "+7% Chaos Res (Armour) / +15% Chance to Poison (Weapon)",
            effect_pt: "+7% Res. Caos (Armadura) / +15% Chance de Veneno (Arma)",
        },
    ),
    (
        &[
            "soul core of puhuarte",
            "núcleo de alma de puhuarte",
            "nucleo de alma de puhuarte",
        ],
        BaseRuneSpec {
            canonical_en: "Soul Core of Puhuarte",
            kind: "soul_core",
            stat_role: "fire",
            res_bonus: 0,
            effect_en: "+1% Max Fire Res (Armour) / +30% Ignite Chance (Weapon)",
            effect_pt: "+1% Res. Máx. Fogo (Armadura)",
        },
    ),
    (
        &[
            "soul core of zalatl",
            "núcleo de alma de zalatl",
            "nucleo de alma de zalatl",
        ],
        BaseRuneSpec {
            canonical_en: "Soul Core of Zalatl",
            kind: "soul_core",
            stat_role: "mana",
            res_bonus: 0,
            effect_en: "+2% Max Mana (Armour) / Recover 2% Mana on Kill (Weapon)",
            effect_pt: "+2% Mana Máxima (Armadura)",
        },
    ),
    (
        &[
            "soul core of jiquani",
            "núcleo de alma de jiquani",
            "nucleo de alma de jiquani",
        ],
        BaseRuneSpec {
            canonical_en: "Soul Core of Jiquani",
            kind: "soul_core",
            stat_role: "life",
            res_bonus: 0,
            effect_en: "+2% Max Life (Armour) / Recover 2% Life on Kill (Weapon)",
            effect_pt: "+2% Vida Máxima (Armadura)",
        },
    ),
    (
        &[
            "soul core of azcapa",
            "núcleo de alma de azcapa",
            "nucleo de alma de azcapa",
        ],
        BaseRuneSpec {
            canonical_en: "Soul Core of Azcapa",
            kind: "soul_core",
            stat_role: "utility",
            res_bonus: 0,
            effect_en: "+10% Rarity of Items Found (Armour) / +15 Spirit (Weapon)",
            effect_pt: "+10% Raridade de Itens (Armadura) / +15 Espírito (Arma)",
        },
    ),
];

const CANONICAL_CURRENCIES: &[(&[&str], &str, &str, &str)] = &[
    (
        &["exalted orb", "orbe exaltado"],
        "Exalted Orb",
        "currency",
        "Adds 1 modifier to a Rare item",
    ),
    (
        &["regal orb", "orbe régio", "orbe regio"],
        "Regal Orb",
        "currency",
        "Upgrades Magic → Rare + 1 mod",
    ),
    (
        &["orb of alchemy", "orbe da alquimia", "orbe de alquimia"],
        "Orb of Alchemy",
        "currency",
        "Upgrades Normal → Rare (4 mods)",
    ),
    (
        &[
            "artificer's orb",
            "artificers orb",
            "orbe do artífice",
            "orbe do artifice",
        ],
        "Artificer's Orb",
        "currency",
        "Adds 1 Rune Socket to Martial Weapon or Armour",
    ),
    (
        &[
            "orb of transmutation",
            "orbe da transmutação",
            "orbe da transmutacao",
        ],
        "Orb of Transmutation",
        "currency",
        "Upgrades Normal → Magic",
    ),
    (
        &[
            "orb of augmentation",
            "orbe da ampliação",
            "orbe da ampliacao",
        ],
        "Orb of Augmentation",
        "currency",
        "Adds 1 mod to a Magic item",
    ),
    (
        &["chaos orb", "orbe do caos", "orbe de caos"],
        "Chaos Orb",
        "currency",
        "Removes 1 mod and adds 1 new mod on Rare",
    ),
    (
        &["divine orb", "orbe divino"],
        "Divine Orb",
        "currency",
        "Rerolls numeric values of modifiers",
    ),
    (
        &["vaal orb", "orbe vaal"],
        "Vaal Orb",
        "currency",
        "Corrupts an item unpredictably",
    ),
    (
        &["orb of annulment", "orbe da anulação", "orbe da anulacao"],
        "Orb of Annulment",
        "currency",
        "Removes 1 random modifier",
    ),
    (
        &["orb of chance", "orbe da chance"],
        "Orb of Chance",
        "currency",
        "Randomly upgrades Normal → Unique or destroys",
    ),
    (
        &["lesser jeweller's orb", "orbe do joalheiro menor"],
        "Lesser Jeweller's Orb",
        "currency",
        "Adds 3rd Support Socket to a Skill Gem",
    ),
    (
        &[
            "greater jeweller's orb",
            "orbe do joalheiro maior",
            "orbe do joalheiro superior",
        ],
        "Greater Jeweller's Orb",
        "currency",
        "Adds 4th Support Socket to a Skill Gem",
    ),
    (
        &["perfect jeweller's orb", "orbe do joalheiro perfeito"],
        "Perfect Jeweller's Orb",
        "currency",
        "Adds 5th Support Socket to a Skill Gem",
    ),
    (
        &["gemcutter's prism", "prisma do lapidador"],
        "Gemcutter's Prism",
        "currency",
        "Improves Quality of a Skill Gem",
    ),
    (
        &["armourer's scrap", "sucata de armeiro", "sucata do armeiro"],
        "Armourer's Scrap",
        "currency",
        "Improves Quality of Armour",
    ),
    (
        &["blacksmith's whetstone", "pedra de amolar"],
        "Blacksmith's Whetstone",
        "currency",
        "Improves Quality of Martial Weapon",
    ),
    (
        &[
            "arcanist's etcher",
            "gravador arcanista",
            "buril do arcanista",
        ],
        "Arcanist's Etcher",
        "currency",
        "Improves Quality of Caster Weapon",
    ),
    (
        &["glassblower's bauble", "enfeite do soprador de vidro"],
        "Glassblower's Bauble",
        "currency",
        "Improves Quality of a Flask",
    ),
];

pub fn normalize_slug(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_dash = false;
    for ch in input.trim().to_lowercase().chars() {
        let mapped = match ch {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' => 'u',
            'ç' => 'c',
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        };
        if mapped == '-' {
            if !prev_dash && !out.is_empty() {
                out.push('-');
                prev_dash = true;
            }
        } else {
            out.push(mapped);
            prev_dash = false;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "item".to_string()
    } else {
        out
    }
}

pub fn sanitize_stash_tag(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let cleaned: String = trimmed
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_STASH_TAG_LEN)
        .collect();
    let final_str = cleaned.trim().to_string();
    if final_str.is_empty() {
        None
    } else {
        Some(final_str)
    }
}

fn normalize_lookup_name(input: &str) -> String {
    input
        .trim()
        .replace(['’', '‘', '`'], "'")
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_tier_token(tok: &str) -> Option<PoE2Tier> {
    match tok {
        "lesser" | "menor" => Some(PoE2Tier::Lesser),
        "greater" | "maior" | "superior" => Some(PoE2Tier::Greater),
        "perfect" | "perfeito" | "perfeita" => Some(PoE2Tier::Perfect),
        _ => None,
    }
}

/// Extracts a PoE 2 tier modifier (EN prefix, PT-BR suffix, or PT-BR post-noun adjective)
/// returning `(tier, base_without_tier)`.
fn extract_poe2_tier(normalized: &str) -> Option<(PoE2Tier, String)> {
    let words: Vec<&str> = normalized.split(' ').collect();
    if words.len() < 2 {
        return None;
    }
    if let Some(tier) = parse_tier_token(words[0]) {
        return Some((tier, words[1..].join(" ")));
    }
    if let Some(tier) = parse_tier_token(words[words.len() - 1]) {
        return Some((tier, words[..words.len() - 1].join(" ")));
    }
    if words.len() >= 3 && matches!(words[0], "runa" | "orbe") {
        if let Some(tier) = parse_tier_token(words[1]) {
            let mut rest = Vec::with_capacity(words.len() - 1);
            rest.push(words[0]);
            rest.extend_from_slice(&words[2..]);
            return Some((tier, rest.join(" ")));
        }
    }
    None
}

pub fn lookup_canonical_rune(name: &str) -> Option<CanonicalRuneSpec> {
    let norm = normalize_lookup_name(name);
    for (aliases, spec) in CANONICAL_RUNES {
        if aliases.iter().any(|a| norm == *a) {
            return Some(CanonicalRuneSpec::from_base(*spec));
        }
    }
    if let Some((tier, base_name)) = extract_poe2_tier(&norm) {
        for (aliases, spec) in CANONICAL_RUNES {
            if spec.kind == "rune" && aliases.iter().any(|a| base_name == *a) {
                return Some(CanonicalRuneSpec::from_tiered(*spec, tier));
            }
        }
    }
    None
}

pub fn lookup_canonical_currency(name: &str) -> Option<(String, &'static str, String)> {
    let norm = normalize_lookup_name(name);
    for (aliases, canonical_en, kind, effect) in CANONICAL_CURRENCIES {
        if aliases.iter().any(|a| norm == *a) {
            return Some(((*canonical_en).to_string(), *kind, (*effect).to_string()));
        }
    }
    if let Some((tier, base_name)) = extract_poe2_tier(&norm) {
        for (aliases, canonical_en, kind, effect) in CANONICAL_CURRENCIES {
            if canonical_en.starts_with("Lesser ")
                || canonical_en.starts_with("Greater ")
                || canonical_en.starts_with("Perfect ")
            {
                continue;
            }
            if aliases.iter().any(|a| base_name == *a) {
                return Some((
                    format!("{} {}", tier.en_prefix(), canonical_en),
                    *kind,
                    format!("{} tier — {}", tier.en_prefix(), effect),
                ));
            }
        }
    }
    if norm.contains("essence") || norm.contains("essência") || norm.contains("essencia") {
        return Some((
            String::new(),
            "essence",
            "Targeted crafting modifier".to_string(),
        ));
    }
    if norm.contains("omen") || norm.contains("presságio") || norm.contains("pressagio") {
        return Some((
            String::new(),
            "omen",
            "Ritual crafting or meta-modifier".to_string(),
        ));
    }
    None
}

/// Resolves EN + PT-BR Uncut Skill / Support / Spirit Gem names (including level suffixes
/// like `"Uncut Skill Gem (Level 9)"` or `"Gema de Suporte Bruta (Nível 2)"`) into canonical
/// `(canonical_en, kind)`.
pub fn lookup_canonical_uncut_gem(name: &str) -> Option<(&'static str, &'static str)> {
    let lower = name.trim().to_lowercase();
    let has_bruta_word = lower
        .split(|c: char| !c.is_alphabetic())
        .any(|w| matches!(w, "bruta" | "brutas"));
    let is_uncut = lower.contains("uncut")
        || lower.contains("não lapidada")
        || lower.contains("nao lapidada")
        || (has_bruta_word
            && (lower.contains("gema")
                || lower.contains("habilidade")
                || lower.contains("suporte")
                || lower.contains("reforço")
                || lower.contains("reforco")
                || lower.contains("espírito")
                || lower.contains("espirito")
                || lower.contains("espiritual")
                || lower.contains("espirituais")));
    if !is_uncut {
        return None;
    }
    if lower.contains("support")
        || lower.contains("suporte")
        || lower.contains("reforço")
        || lower.contains("reforco")
    {
        Some(("Uncut Support Gem", "uncut_support"))
    } else if lower.contains("spirit")
        || lower.contains("espírito")
        || lower.contains("espirito")
        || lower.contains("espiritual")
        || lower.contains("espirituais")
    {
        Some(("Uncut Spirit Gem", "uncut_spirit"))
    } else {
        Some(("Uncut Skill Gem", "uncut_skill"))
    }
}

fn extract_inline_gem_level(text: &str) -> Option<u32> {
    static GEM_LVL_RE: OnceLock<Regex> = OnceLock::new();
    let re = GEM_LVL_RE
        .get_or_init(|| Regex::new(r"(?i)(?:level|n[ií]vel|nv\.?|lv\.?)\s*:?\s*(\d+)").unwrap());
    re.captures(text)
        .and_then(|cap| cap[1].parse::<u32>().ok())
        .map(|lvl| lvl.clamp(1, 20))
}

/// Canonicalized stackable stash metadata shared across Vision scans and manual API upserts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalizedStashStack {
    pub id: String,
    pub drawer: StashDrawer,
    pub name: String,
    pub canonical_en: String,
    pub kind: String,
    pub level: Option<u32>,
    pub effect: String,
}

/// Canonicalizes PT-BR/EN runes, uncut/cut gems, and currencies/essences/omens into a single
/// stable `(drawer, canonical_en, kind, level, effect, id)` so Vision scans, Ctrl+C captures,
/// and manual StashView edits all converge on the exact same IDs and kinds.
pub fn canonicalize_stash_stack_fields(
    drawer: StashDrawer,
    name: &str,
    canonical_en: Option<&str>,
    kind: Option<&str>,
    level: Option<u32>,
    effect: Option<&str>,
    lang: &str,
) -> CanonicalizedStashStack {
    let trimmed_name = name.trim();
    let trimmed_canon = canonical_en.map(str::trim).filter(|s| !s.is_empty());
    let display_name = if !trimmed_name.is_empty() {
        trimmed_name.to_string()
    } else {
        trimmed_canon.unwrap_or("").to_string()
    };
    let mut resolved_canon = trimmed_canon.unwrap_or(&display_name).to_string();
    let mut resolved_drawer = drawer;
    let mut resolved_kind = kind
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .unwrap_or_default();
    let mut resolved_effect = effect.map(str::trim).unwrap_or("").to_string();
    let mut resolved_level = level;
    let is_en = lang == "en";

    if let Some(rune) =
        lookup_canonical_rune(&resolved_canon).or_else(|| lookup_canonical_rune(&display_name))
    {
        resolved_drawer = StashDrawer::Socketables;
        resolved_canon = rune.canonical_en.to_string();
        resolved_kind = rune.kind.to_string();
        if resolved_effect.is_empty() {
            resolved_effect = if is_en {
                rune.effect_en.to_string()
            } else {
                rune.effect_pt.to_string()
            };
        }
    } else if let Some((uncut_canon, uncut_kind)) = lookup_canonical_uncut_gem(&resolved_canon)
        .or_else(|| lookup_canonical_uncut_gem(&display_name))
    {
        if resolved_level.is_none() {
            resolved_level = trimmed_canon
                .and_then(extract_inline_gem_level)
                .or_else(|| extract_inline_gem_level(&display_name));
        }
        resolved_drawer = StashDrawer::Gems;
        resolved_canon = uncut_canon.to_string();
        resolved_kind = uncut_kind.to_string();
        if resolved_effect.is_empty() {
            resolved_effect = if is_en {
                "Engrave or upgrade a matching gem".to_string()
            } else {
                "Gravar ou subir o nível de uma gema".to_string()
            };
        }
    } else if let Some((canon, k, eff)) = lookup_canonical_currency(&resolved_canon)
        .or_else(|| lookup_canonical_currency(&display_name))
        .filter(|(canon, _, _)| !canon.is_empty() || resolved_drawer != StashDrawer::Gems)
    {
        resolved_drawer = StashDrawer::Currency;
        if !canon.is_empty() {
            resolved_canon = canon.clone();
        }
        if resolved_kind.is_empty() || !canon.is_empty() || matches!(k, "essence" | "omen") {
            resolved_kind = k.to_string();
        }
        if resolved_effect.is_empty() {
            resolved_effect = eff;
        }
    } else {
        let lower_canon = resolved_canon.to_lowercase();
        let lower_disp = display_name.to_lowercase();
        let is_soul_core = lower_canon.contains("soul core")
            || lower_disp.contains("soul core")
            || lower_canon.contains("núcleo de alma")
            || lower_disp.contains("núcleo de alma")
            || lower_canon.contains("nucleo de alma")
            || lower_disp.contains("nucleo de alma");
        let is_catalyst = lower_canon.contains("catalyst")
            || lower_disp.contains("catalyst")
            || lower_canon.contains("catalisador")
            || lower_disp.contains("catalisador");
        let is_explicit_socketable =
            matches!(resolved_kind.as_str(), "rune" | "soul_core" | "catalyst");

        if is_soul_core || is_catalyst || is_explicit_socketable {
            resolved_drawer = StashDrawer::Socketables;
            if is_soul_core {
                resolved_kind = "soul_core".to_string();
            } else if is_catalyst {
                resolved_kind = "catalyst".to_string();
            } else if resolved_kind.is_empty() {
                resolved_kind = "rune".to_string();
            }
        } else {
            match resolved_drawer {
                StashDrawer::Gems => {
                    if !matches!(
                        resolved_kind.as_str(),
                        "uncut_skill" | "uncut_support" | "uncut_spirit" | "cut_gem"
                    ) {
                        resolved_kind = "cut_gem".to_string();
                    }
                }
                StashDrawer::Socketables => {
                    if resolved_kind.is_empty() {
                        resolved_kind = "rune".to_string();
                    }
                }
                StashDrawer::Currency | StashDrawer::Gear => {
                    if resolved_kind.is_empty() {
                        resolved_kind = "currency".to_string();
                    }
                }
            }
        }
    }

    if resolved_drawer == StashDrawer::Gems {
        resolved_level = resolved_level.map(|lvl| lvl.clamp(1, 20));
    }

    let id = make_stack_item_id(resolved_drawer, &resolved_canon, resolved_level);
    CanonicalizedStashStack {
        id,
        drawer: resolved_drawer,
        name: display_name,
        canonical_en: resolved_canon,
        kind: resolved_kind,
        level: resolved_level,
        effect: resolved_effect,
    }
}

/// Extracts character required level from PoE 2 `requirements` lines or raw tooltip text (EN + PT-BR),
/// carefully ignoring `Item Level` / `Nível do Item`.
pub fn parse_required_level(requirements: &[String], raw_text: Option<&str>) -> Option<u32> {
    static REQ_LVL_RE: OnceLock<Regex> = OnceLock::new();
    let req_re = REQ_LVL_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:requires?:?\s*)?(?:level|n[ií]vel)\s*:?\s*(\d+)").unwrap()
    });

    for line in requirements {
        let lower = line.to_lowercase();
        if lower.contains("item level")
            || lower.contains("nível do item")
            || lower.contains("nivel do item")
        {
            continue;
        }
        if let Some(cap) = req_re.captures(line) {
            if let Ok(lvl) = cap[1].parse::<u32>() {
                if (1..=100).contains(&lvl) {
                    return Some(lvl);
                }
            }
        }
    }

    if let Some(raw) = raw_text {
        let mut in_req_block = false;
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed == "--------" {
                in_req_block = false;
                continue;
            }
            let lower = trimmed.to_lowercase();
            if lower.starts_with("item level:")
                || lower.starts_with("nível do item:")
                || lower.starts_with("nivel do item:")
            {
                continue;
            }
            if lower.starts_with("requires:")
                || lower.starts_with("requires ")
                || lower.starts_with("requirements:")
                || lower.starts_with("requer:")
                || lower.starts_with("requer ")
                || lower.starts_with("requisitos:")
            {
                in_req_block = true;
                if let Some(cap) = req_re.captures(trimmed) {
                    if let Ok(lvl) = cap[1].parse::<u32>() {
                        if (1..=100).contains(&lvl) {
                            return Some(lvl);
                        }
                    }
                }
                continue;
            }
            if in_req_block {
                if let Some(cap) = req_re.captures(trimmed) {
                    if let Ok(lvl) = cap[1].parse::<u32>() {
                        if (1..=100).contains(&lvl) {
                            return Some(lvl);
                        }
                    }
                }
            }
        }
    }

    None
}

/// Parses PoE 2 `Stack Size: 14/20` or PT-BR `Tamanho da Pilha: 14/20`.
/// Returns `(quantity, saw_explicit_stack_line)`.
pub fn parse_stack_size(raw_text: Option<&str>) -> (u32, bool) {
    static STACK_RE: OnceLock<Regex> = OnceLock::new();
    let re = STACK_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:stack\s+size|tamanho\s+da\s+pilha|pilha)\s*:\s*([0-9][0-9.,]*)(?:\s*/\s*[0-9.,]+)?").unwrap()
    });
    let Some(raw) = raw_text else {
        return (1, false);
    };
    for line in raw.lines() {
        if let Some(cap) = re.captures(line.trim()) {
            let digits: String = cap[1].chars().filter(|c| c.is_ascii_digit()).collect();
            if let Ok(val) = digits.parse::<u32>() {
                return (val.clamp(1, 999_999), true);
            }
        }
    }
    (1, false)
}

/// Counts unfilled Rune / Soul Core sockets on an equipped PoE 2 item.
pub fn count_empty_sockets(item: &EquippedItem) -> usize {
    let Some(raw_sockets) = item.sockets.as_deref() else {
        return 0;
    };
    let trimmed = raw_sockets.trim();
    if trimmed.is_empty() {
        return 0;
    }

    let total_sockets = if let Ok(n) = trimmed.parse::<usize>() {
        n.min(6)
    } else {
        trimmed
            .split(|c: char| c.is_whitespace() || c == '-')
            .filter(|tok| {
                !tok.is_empty()
                    && tok.chars().all(|c| {
                        matches!(
                            c.to_ascii_uppercase(),
                            'S' | 'R' | 'G' | 'B' | 'W' | 'A' | 'D'
                        )
                    })
            })
            .map(|tok| tok.len())
            .sum::<usize>()
            .min(6)
    };

    if total_sockets == 0 {
        return 0;
    }

    // Count socketed runes / soul cores (ignore implicit enchants like "(enchant)")
    let filled_sockets = item
        .runes_and_enchants
        .iter()
        .filter(|line| {
            let lower = line.to_lowercase();
            lower.ends_with("(rune)")
                || lower.ends_with("(runa)")
                || (!lower.ends_with("(enchant)") && !lower.ends_with("(encantamento)"))
        })
        .count();

    total_sockets.saturating_sub(filled_sockets)
}

pub fn make_stack_item_id(drawer: StashDrawer, canonical_en: &str, level: Option<u32>) -> String {
    let prefix = match drawer {
        StashDrawer::Gear => "gear",
        StashDrawer::Gems => "gem",
        StashDrawer::Socketables => "sock",
        StashDrawer::Currency => "curr",
    };
    let slug = normalize_slug(canonical_en);
    match level {
        Some(lvl) if drawer == StashDrawer::Gems => format!("{prefix}:{slug}:lv{lvl}"),
        _ => format!("{prefix}:{slug}"),
    }
}

/// Converts any parsed PoE 2 `Ctrl+C` clipboard entry into a Smart Stash capture outcome
/// (automatically placing Equipment/Jewels into `Gear`/`held_items` and Gems/Runes/Currency
/// into their matching auto-organized Smart Stash drawer).
pub fn classify_clipboard_entry_to_stash(
    entry: ParsedClipboardEntry,
    stash_tag: Option<String>,
    lang: &str,
    english_game_names: bool,
) -> StashCaptureOutcome {
    let tag = sanitize_stash_tag(stash_tag.as_deref());
    let now = Utc::now();

    match entry {
        ParsedClipboardEntry::Equipment(mut eq) => {
            if english_game_names {
                canonicalize_equipped_item_to_english(&mut eq);
            }
            let req_lvl = parse_required_level(&eq.requirements, eq.raw_text.as_deref());
            let id = format!("stash-gear-{:08x}", rand::random::<u32>());
            let stash_item = CapturedStashItem::from_equipped(id.clone(), &eq);
            let headline = if let Some(lvl) = req_lvl {
                if lang == "en" {
                    format!("Stored in Stash (Req. Lv. {lvl})")
                } else {
                    format!("Guardado no Baú (Req. Nv. {lvl})")
                }
            } else if lang == "en" {
                "Stored in Stash".to_string()
            } else {
                "Guardado no Baú".to_string()
            };
            let drop = EvaluatedDrop {
                id,
                item: stash_item,
                verdict: DropVerdict::Keep,
                score: 50,
                headline,
                comparison: Vec::new(),
                reasoning: if lang == "en" {
                    "Captured directly into Smart Stash. Run Stash Audit to score against your build.".to_string()
                } else {
                    "Capturado direto no Baú Inteligente. Use Auditar Baú para comparar com sua build.".to_string()
                },
                equipped_item_name: None,
                evaluated_by: "Smart Stash (Ctrl+C)".to_string(),
                evaluated_at: now,
                from_cache: false,
                stash_tag: tag,
                required_level: req_lvl,
                audit_action: None,
                audit_note: None,
            };
            StashCaptureOutcome::HeldGear(Box::new(drop))
        }
        ParsedClipboardEntry::Gem(mut gem) => {
            if english_game_names {
                canonicalize_gem_to_english(&mut gem);
            }
            let (qty, saw_stack) = parse_stack_size(gem.raw_text.as_deref());
            let uncut_match = lookup_canonical_uncut_gem(&gem.name)
                .or_else(|| lookup_canonical_uncut_gem(&gem.item_class))
                .or_else(|| (gem.kind == "uncut").then_some(("Uncut Skill Gem", "uncut_skill")))
                .map(|(canon, kind)| {
                    if kind == "uncut_skill" {
                        let lower_cls = gem.item_class.to_lowercase();
                        if lower_cls.contains("support")
                            || lower_cls.contains("suporte")
                            || lower_cls.contains("reforço")
                            || lower_cls.contains("reforco")
                        {
                            ("Uncut Support Gem", "uncut_support")
                        } else if lower_cls.contains("spirit")
                            || lower_cls.contains("espírito")
                            || lower_cls.contains("espirito")
                            || lower_cls.contains("espiritual")
                            || lower_cls.contains("espirituais")
                        {
                            ("Uncut Spirit Gem", "uncut_spirit")
                        } else {
                            (canon, kind)
                        }
                    } else {
                        (canon, kind)
                    }
                });

            let is_uncut = uncut_match.is_some();
            let (kind, canonical_en) = if let Some((canon, k)) = uncut_match {
                (k.to_string(), canon.to_string())
            } else {
                ("cut_gem".to_string(), gem.name.clone())
            };

            let effect = if !gem.mods.is_empty() {
                gem.mods[0].clone()
            } else if !gem.tags.is_empty() {
                gem.tags.join(" · ")
            } else if is_uncut {
                if lang == "en" {
                    "Engrave or upgrade a matching gem".to_string()
                } else {
                    "Gravar ou subir o nível de uma gema".to_string()
                }
            } else {
                gem.item_class.clone()
            };

            let mode = if saw_stack && qty > 1 {
                UpsertQuantityMode::Set
            } else {
                UpsertQuantityMode::Add
            };

            let id = make_stack_item_id(StashDrawer::Gems, &canonical_en, gem.level);
            let stored_name = if english_game_names && !canonical_en.is_empty() {
                canonical_en.clone()
            } else {
                gem.name
            };
            StashCaptureOutcome::Stack(
                StashStackItem {
                    id,
                    drawer: StashDrawer::Gems,
                    name: stored_name,
                    canonical_en,
                    kind,
                    quantity: qty,
                    level: gem.level,
                    effect,
                    mods: gem.mods,
                    stash_tag: tag,
                    source: DataSource::Clipboard,
                    updated_at: now,
                },
                mode,
            )
        }
        ParsedClipboardEntry::Other(other) => {
            let (qty, saw_stack) = parse_stack_size(other.raw_text.as_deref());
            let lower_name = other.name.to_lowercase();
            let lower_cls = other.item_class.to_lowercase();

            // Check Socketables (Runes, Soul Cores, Catalysts) first
            if let Some(rune) = lookup_canonical_rune(&other.name) {
                let is_tiered_non_res = rune.res_bonus == 0
                    && (rune.canonical_en.starts_with("Lesser ")
                        || rune.canonical_en.starts_with("Greater ")
                        || rune.canonical_en.starts_with("Perfect "));
                let effect = if is_tiered_non_res && !other.explicits.is_empty() {
                    other.explicits[0].clone()
                } else if lang == "en" {
                    rune.effect_en
                } else {
                    rune.effect_pt
                };
                let id = make_stack_item_id(StashDrawer::Socketables, &rune.canonical_en, None);
                let mode = if saw_stack {
                    UpsertQuantityMode::Set
                } else {
                    UpsertQuantityMode::Add
                };
                let stored_name = if english_game_names {
                    rune.canonical_en.clone()
                } else {
                    other.name
                };
                return StashCaptureOutcome::Stack(
                    StashStackItem {
                        id,
                        drawer: StashDrawer::Socketables,
                        name: stored_name,
                        canonical_en: rune.canonical_en,
                        kind: rune.kind.to_string(),
                        quantity: qty,
                        level: other.item_level,
                        effect,
                        mods: other.explicits,
                        stash_tag: tag,
                        source: DataSource::Clipboard,
                        updated_at: now,
                    },
                    mode,
                );
            }

            if other.category == "rune"
                || lower_cls.contains("socketable")
                || lower_cls.contains("encaix")
                || lower_name.contains("rune")
                || lower_name.contains("runa")
                || lower_name.contains("soul core")
                || lower_name.contains("núcleo de alma")
                || lower_name.contains("catalyst")
                || lower_name.contains("catalisador")
            {
                let kind = if lower_name.contains("soul core")
                    || lower_name.contains("núcleo de alma")
                {
                    "soul_core"
                } else if lower_name.contains("catalyst") || lower_name.contains("catalisador") {
                    "catalyst"
                } else {
                    "rune"
                };
                let effect = other
                    .explicits
                    .first()
                    .or_else(|| other.implicits.first())
                    .cloned()
                    .unwrap_or_else(|| other.item_class.clone());
                let id = make_stack_item_id(StashDrawer::Socketables, &other.name, None);
                let mode = if saw_stack {
                    UpsertQuantityMode::Set
                } else {
                    UpsertQuantityMode::Add
                };
                return StashCaptureOutcome::Stack(
                    StashStackItem {
                        id,
                        drawer: StashDrawer::Socketables,
                        name: other.name.clone(),
                        canonical_en: other.name,
                        kind: kind.to_string(),
                        quantity: qty,
                        level: other.item_level,
                        effect,
                        mods: other.explicits,
                        stash_tag: tag,
                        source: DataSource::Clipboard,
                        updated_at: now,
                    },
                    mode,
                );
            }

            // Currency / Essences / Omens / Other crafting mats
            let (canonical_en, kind, default_effect) = if let Some((canon, k, eff)) =
                lookup_canonical_currency(&other.name)
            {
                let c = if canon.is_empty() {
                    other.name.clone()
                } else {
                    canon
                };
                (c, k.to_string(), eff)
            } else {
                let k = if other.rarity == ItemRarity::Currency || other.category == "currency" {
                    "currency"
                } else {
                    "other"
                };
                (other.name.clone(), k.to_string(), other.item_class.clone())
            };

            let effect = if !other.explicits.is_empty() {
                other.explicits[0].clone()
            } else {
                default_effect
            };

            let id = make_stack_item_id(StashDrawer::Currency, &canonical_en, None);
            let mode = if saw_stack {
                UpsertQuantityMode::Set
            } else {
                UpsertQuantityMode::Add
            };
            let stored_name = if english_game_names && !canonical_en.is_empty() {
                canonical_en.clone()
            } else {
                other.name
            };

            StashCaptureOutcome::Stack(
                StashStackItem {
                    id,
                    drawer: StashDrawer::Currency,
                    name: stored_name,
                    canonical_en,
                    kind,
                    quantity: qty,
                    level: other.item_level,
                    effect,
                    mods: other.explicits,
                    stash_tag: tag,
                    source: DataSource::Clipboard,
                    updated_at: now,
                },
                mode,
            )
        }
    }
}

/// Inserts or updates a `StashStackItem` in `SmartStash`, preserving deterministic ordering and bounds.
pub fn upsert_stash_stack(
    stash: &mut SmartStash,
    mut incoming: StashStackItem,
    mode: UpsertQuantityMode,
) {
    if incoming.canonical_en.trim().is_empty() {
        incoming.canonical_en = incoming.name.clone();
    }
    if incoming.id.trim().is_empty() {
        incoming.id = make_stack_item_id(incoming.drawer, &incoming.canonical_en, incoming.level);
    }
    incoming.quantity = incoming.quantity.clamp(1, 999_999);
    incoming.stash_tag = sanitize_stash_tag(incoming.stash_tag.as_deref());

    if let Some(existing) = stash.items.iter_mut().find(|it| it.id == incoming.id) {
        existing.quantity = match mode {
            UpsertQuantityMode::Set => incoming.quantity,
            UpsertQuantityMode::Add => existing
                .quantity
                .saturating_add(incoming.quantity)
                .min(999_999),
        };
        if !incoming.name.trim().is_empty() {
            existing.name = incoming.name;
        }
        if !incoming.effect.trim().is_empty() {
            existing.effect = incoming.effect;
        }
        if !incoming.mods.is_empty() {
            existing.mods = incoming.mods;
        }
        if incoming.stash_tag.is_some() {
            existing.stash_tag = incoming.stash_tag;
        }
        existing.source = incoming.source;
        existing.updated_at = incoming.updated_at;
    } else {
        stash.items.push(incoming);
    }

    sort_and_bound_stash_items(&mut stash.items);
}

/// Adjusts a stack item's quantity by `delta` (removes item if it drops to `0`).
/// Returns `Some(new_quantity)` (0 when deleted), or `None` if item ID was not found.
pub fn adjust_stash_stack_quantity(
    stash: &mut SmartStash,
    item_id: &str,
    delta: i32,
) -> Option<u32> {
    let pos = stash.items.iter().position(|it| it.id == item_id)?;
    let cur = stash.items[pos].quantity as i64;
    let next = cur + (delta as i64);
    if next <= 0 {
        stash.items.remove(pos);
        return Some(0);
    }
    let clamped = (next as u32).min(999_999);
    stash.items[pos].quantity = clamped;
    stash.items[pos].updated_at = Utc::now();
    Some(clamped)
}

/// Merges items extracted by a Vision Stash Tab Scan into `SmartStash`.
/// When `replace_drawer` is true for a single detected specialty drawer, previous `ScreenVision`
/// entries in that drawer that disappeared from the scanned tab are pruned, while manual `Ctrl+C`
/// entries stay safe unless updated by ID.
pub fn merge_vision_stash_scan(
    stash: &mut SmartStash,
    scanned: Vec<StashStackItem>,
    replace_drawer: Option<StashDrawer>,
) -> usize {
    let now = Utc::now();
    let mut coalesced: Vec<StashStackItem> = Vec::with_capacity(scanned.len());
    let mut id_to_idx: HashMap<String, usize> = HashMap::with_capacity(scanned.len());

    for mut item in scanned {
        if item.quantity == 0 {
            continue;
        }
        if item.canonical_en.trim().is_empty() {
            item.canonical_en = item.name.clone();
        }
        if item.id.trim().is_empty() {
            item.id = make_stack_item_id(item.drawer, &item.canonical_en, item.level);
        }
        item.quantity = item.quantity.clamp(1, 999_999);

        if let Some(&idx) = id_to_idx.get(&item.id) {
            let existing = &mut coalesced[idx];
            existing.quantity = existing.quantity.saturating_add(item.quantity).min(999_999);
            if existing.name.trim().is_empty() && !item.name.trim().is_empty() {
                existing.name = item.name;
            }
            if existing.canonical_en.trim().is_empty() && !item.canonical_en.trim().is_empty() {
                existing.canonical_en = item.canonical_en;
            }
            if existing.effect.trim().is_empty() && !item.effect.trim().is_empty() {
                existing.effect = item.effect;
            }
            if existing.mods.is_empty() && !item.mods.is_empty() {
                existing.mods = item.mods;
            }
            if existing.stash_tag.is_none() && item.stash_tag.is_some() {
                existing.stash_tag = item.stash_tag;
            }
            if existing.level.is_none() && item.level.is_some() {
                existing.level = item.level;
            }
        } else {
            let idx = coalesced.len();
            id_to_idx.insert(item.id.clone(), idx);
            coalesced.push(item);
        }
    }

    let seen_ids: HashSet<String> = coalesced.iter().map(|i| i.id.clone()).collect();

    if let Some(target_drawer) = replace_drawer {
        let seen_families: HashSet<&'static str> = coalesced
            .iter()
            .filter(|i| i.drawer == target_drawer)
            .map(|i| vision_pruning_family(target_drawer, &i.kind))
            .collect();
        if !seen_families.is_empty() {
            stash.items.retain(|existing| {
                !(existing.drawer == target_drawer
                    && existing.source == DataSource::ScreenVision
                    && seen_families.contains(vision_pruning_family(target_drawer, &existing.kind))
                    && !seen_ids.contains(&existing.id))
            });
        }
    }

    let count = coalesced.len();
    for mut item in coalesced {
        item.source = DataSource::ScreenVision;
        item.updated_at = now;
        upsert_stash_stack(stash, item, UpsertQuantityMode::Set);
    }
    stash.last_scanned_at = Some(now);
    count
}

fn vision_pruning_family(drawer: StashDrawer, kind: &str) -> &'static str {
    let lower = kind.trim().to_lowercase();
    match drawer {
        StashDrawer::Currency => match lower.as_str() {
            "essence" => "currency:essence",
            "omen" => "currency:omen",
            "catalyst" => "currency:catalyst",
            _ => "currency:orb",
        },
        StashDrawer::Socketables => match lower.as_str() {
            "catalyst" => "socketables:catalyst",
            _ => "socketables:rune_core",
        },
        StashDrawer::Gems => "gems:all",
        StashDrawer::Gear => "gear:all",
    }
}

fn is_armour_offhand(item: &EquippedItem) -> bool {
    let cls = item.item_class.to_lowercase();
    cls.contains("shield")
        || cls.contains("escudo")
        || cls.contains("buckler")
        || cls.contains("broquel")
        || cls.contains("broquéis")
        || cls.contains("broqueis")
        || cls.contains("focus")
        || cls.contains("foci")
        || cls.contains("foco")
}

fn alert_priority_rank(kind: StashAlertKind) -> u8 {
    match kind {
        StashAlertKind::LevelUnlocked => 0,
        StashAlertKind::EmptySocketRune => 1,
        StashAlertKind::UncutGemReady => 2,
        StashAlertKind::ReadyUpgrade => 3,
    }
}

fn drawer_sort_rank(d: StashDrawer) -> u8 {
    match d {
        StashDrawer::Currency => 0,
        StashDrawer::Socketables => 1,
        StashDrawer::Gems => 2,
        StashDrawer::Gear => 3,
    }
}

fn sort_and_bound_stash_items(items: &mut Vec<StashStackItem>) {
    items.sort_by(|a, b| {
        drawer_sort_rank(a.drawer)
            .cmp(&drawer_sort_rank(b.drawer))
            .then_with(|| b.level.unwrap_or(0).cmp(&a.level.unwrap_or(0)))
            .then_with(|| b.quantity.cmp(&a.quantity))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    if items.len() > MAX_STASH_STACK_ITEMS {
        items.truncate(MAX_STASH_STACK_ITEMS);
    }
}

/// Deterministically reconciles `held_items` required levels and computes live zero-AI
/// `SmartStash.alerts` (Level-Up Unlocks, Ready Upgrades, Empty Socket + Matching Rune in Stash,
/// and Uncut Gem Upgrades). Returns titles of items unlocked by the current level or transition.
pub fn reconcile_stash_with_snapshot(
    ledger: &mut CharacterLedger,
    snapshot: &LiveCharacterSnapshot,
    lang: &str,
    english_game_names: bool,
    prev_level: Option<u32>,
) -> Vec<String> {
    let is_en = lang == "en";
    let char_level = snapshot.character.level;

    let effective_prev_level = match (char_level, prev_level) {
        (Some(lvl), Some(prev)) if prev < lvl => {
            ledger.smart_stash.last_level_jump = Some((prev, lvl));
            Some(prev)
        }
        (Some(lvl), _) => match ledger.smart_stash.last_level_jump {
            Some((saved_prev, saved_to)) if saved_to == lvl && saved_prev < lvl => Some(saved_prev),
            Some(_) => {
                ledger.smart_stash.last_level_jump = None;
                None
            }
            None => None,
        },
        (None, _) => None,
    };

    // 1. Backfill `required_level` deterministically on every held gear item
    for held in &mut ledger.held_items {
        if held.required_level.is_none() {
            held.required_level =
                parse_required_level(&held.item.requirements, held.item.raw_text.as_deref());
        }
    }

    let mut alerts: Vec<StashActionableAlert> = Vec::new();
    let mut unlocked_now_titles: Vec<String> = Vec::new();

    // 2. Held Equipment Level-Up Unlocks & Ready Upgrades
    for held in &ledger.held_items {
        let req = held.required_level;
        let meets_level = match (char_level, req) {
            (Some(lvl), Some(r)) => lvl >= r,
            (_, None) => true,
            (None, Some(_)) => false,
        };
        if !meets_level {
            continue;
        }

        let just_unlocked = match (char_level, req, effective_prev_level) {
            (Some(lvl), Some(r), Some(prev)) if prev < lvl => prev < r && lvl >= r,
            (Some(lvl), Some(r), _) => lvl == r,
            _ => false,
        };
        let is_upgrade = held.verdict == DropVerdict::Upgrade
            || held.audit_action == Some(StashAuditAction::EquipNow);
        let can_equip = held.item.category == "gem"
            || (held.item.slot != GearSlot::Unknown
                && !matches!(held.item.rarity, ItemRarity::Currency | ItemRarity::Gem));
        let action_kind = if can_equip { "equip_held" } else { "open_gear" };

        let held_display_name = display_name_for_english(&held.item.name, english_game_names);

        if just_unlocked {
            let slot_label = held.item.slot.as_key();
            let unlock_lvl = req.unwrap_or_else(|| char_level.unwrap_or(0));
            unlocked_now_titles.push(format!("{held_display_name} ({slot_label})"));
            alerts.push(StashActionableAlert {
                id: format!("unlock-{}", held.id),
                kind: StashAlertKind::LevelUnlocked,
                title: if is_en {
                    format!("Unlocked at Lv. {unlock_lvl}: {held_display_name}")
                } else {
                    format!("Destravou no Nv. {unlock_lvl}: {held_display_name}")
                },
                detail: if is_upgrade {
                    if is_en {
                        format!(
                            "Upgrade ({}) ready for {slot_label} — equip now.",
                            held.score
                        )
                    } else {
                        format!(
                            "Upgrade ({}) pronto para {slot_label} — pode equipar agora.",
                            held.score
                        )
                    }
                } else {
                    held.headline.clone()
                },
                target_slot: Some(slot_label.to_string()),
                item_id: Some(held.id.clone()),
                action_kind: action_kind.to_string(),
            });
        } else if is_upgrade {
            let slot_label = held.item.slot.as_key();
            alerts.push(StashActionableAlert {
                id: format!("ready-{}", held.id),
                kind: StashAlertKind::ReadyUpgrade,
                title: if is_en {
                    format!("Ready Upgrade in Stash: {held_display_name}")
                } else {
                    format!("Upgrade pronto no Baú: {held_display_name}")
                },
                detail: if is_en {
                    format!("Score {} for {slot_label} — {}", held.score, held.headline)
                } else {
                    format!("Score {} para {slot_label} — {}", held.score, held.headline)
                },
                target_slot: Some(slot_label.to_string()),
                item_id: Some(held.id.clone()),
                action_kind: action_kind.to_string(),
            });
        }
    }

    // 3. Deterministic Empty Socket + Matching Rune/Soul Core in Stash!
    let armour_slots = ["Helmet", "BodyArmour", "Gloves", "Boots", "Offhand1"];
    let mut empty_armour_sockets: Vec<(&str, &str, usize)> = Vec::new();
    for slot_key in armour_slots {
        if let Some(eq) = snapshot.equipped_items.get(slot_key) {
            if slot_key == "Offhand1" && !is_armour_offhand(eq) {
                continue;
            }
            let empty = count_empty_sockets(eq);
            if empty > 0 {
                empty_armour_sockets.push((slot_key, eq.name.as_str(), empty));
            }
        }
    }

    if !empty_armour_sockets.is_empty() {
        let stats = summarize_gear_stats(snapshot);
        let mut res_needs: Vec<(&str, &str, &str, i32)> = vec![
            (
                "lightning",
                "Lightning",
                "Raio",
                stats.lightning_res_gear_total,
            ),
            ("fire", "Fire", "Fogo", stats.fire_res_gear_total),
            ("cold", "Cold", "Gelo", stats.cold_res_gear_total),
        ];
        res_needs.sort_by_key(|(_, _, _, val)| *val);
        if stats.chaos_res_gear_total < 30 {
            res_needs.push(("chaos", "Chaos", "Caos", stats.chaos_res_gear_total));
        }

        let mut matched_socket_alerts = 0usize;
        let mut used_slots: HashSet<&str> = HashSet::new();

        for (role, label_en, label_pt, cur_val) in res_needs {
            if matched_socket_alerts >= 2
                || !empty_armour_sockets
                    .iter()
                    .any(|(_, _, remaining)| *remaining > 0)
            {
                break;
            }
            if role != "chaos" && cur_val >= 75 {
                continue;
            }
            // Pick highest flat resistance bonus rune/soul core in Smart Stash with quantity > 0
            let matching_rune = ledger
                .smart_stash
                .items
                .iter()
                .filter_map(|it| {
                    if it.drawer != StashDrawer::Socketables || it.quantity == 0 {
                        return None;
                    }
                    let spec = lookup_canonical_rune(&it.canonical_en)
                        .or_else(|| lookup_canonical_rune(&it.name))?;
                    if spec.stat_role == role && spec.res_bonus > 0 {
                        Some((it, spec))
                    } else {
                        None
                    }
                })
                .max_by_key(|(it, spec)| (spec.res_bonus, it.quantity));

            if let Some((rune_item, spec)) = matching_rune {
                let slot_idx = empty_armour_sockets
                    .iter()
                    .position(|(sk, _, remaining)| *remaining > 0 && !used_slots.contains(*sk))
                    .or_else(|| {
                        empty_armour_sockets
                            .iter()
                            .position(|(_, _, remaining)| *remaining > 0)
                    });
                let Some(idx) = slot_idx else {
                    break;
                };
                let (slot_key, gear_name, remaining) = &mut empty_armour_sockets[idx];
                *remaining -= 1;
                let slot_key = *slot_key;
                let gear_name = *gear_name;
                let gear_display = display_name_for_english(gear_name, english_game_names);
                let rune_display = if english_game_names && !rune_item.canonical_en.is_empty() {
                    rune_item.canonical_en.as_str()
                } else {
                    rune_item.name.as_str()
                };
                used_slots.insert(slot_key);
                let after_val = cur_val + spec.res_bonus;
                alerts.push(StashActionableAlert {
                    id: format!("socket-{slot_key}-{}", rune_item.id),
                    kind: StashAlertKind::EmptySocketRune,
                    title: if is_en {
                        format!("Empty socket in {gear_display} — socket 1× {rune_display}")
                    } else {
                        format!("Socket vazio em {gear_display} — encaixe 1× {rune_display}")
                    },
                    detail: if is_en {
                        format!(
                            "Free +{}% {label_en} Res ({cur_val}% → {after_val}%) using stash ({}× owned).",
                            spec.res_bonus, rune_item.quantity
                        )
                    } else {
                        format!(
                            "+{}% Res. {label_pt} grátis ({cur_val}% → {after_val}%) usando seu Baú ({}× no estoque).",
                            spec.res_bonus, rune_item.quantity
                        )
                    },
                    target_slot: Some(slot_key.to_string()),
                    item_id: Some(rune_item.id.clone()),
                    action_kind: "consume_stack".to_string(),
                });
                matched_socket_alerts += 1;
            }
        }
    }

    // 4. Uncut Skill / Spirit Gem upgrade ready in Stash
    let max_active_gem_lvl = if !snapshot.skill_groups.is_empty() {
        snapshot
            .skill_groups
            .iter()
            .filter(|g| g.enabled && !g.slot.eq_ignore_ascii_case("spirit"))
            .filter_map(|g| g.level)
            .max()
            .unwrap_or(0)
    } else {
        snapshot
            .captured_gems
            .iter()
            .filter(|g| g.kind == "active")
            .filter_map(|g| g.level)
            .max()
            .unwrap_or(0)
    };

    if let Some(best_uncut) = ledger
        .smart_stash
        .items
        .iter()
        .filter(|it| {
            it.drawer == StashDrawer::Gems
                && it.quantity > 0
                && it.kind == "uncut_skill"
                && it.level.is_some_and(|l| l > max_active_gem_lvl)
        })
        .max_by_key(|it| it.level.unwrap_or(0))
    {
        let g_lvl = best_uncut.level.unwrap_or(1);
        alerts.push(StashActionableAlert {
            id: format!("uncut-{}", best_uncut.id),
            kind: StashAlertKind::UncutGemReady,
            title: if is_en {
                format!(
                    "Uncut Skill Gem Lv. {g_lvl} ready in Stash ({}×)",
                    best_uncut.quantity
                )
            } else if english_game_names {
                format!(
                    "Uncut Skill Gem Nv. {g_lvl} no Baú ({}×)",
                    best_uncut.quantity
                )
            } else {
                format!(
                    "Gema de Habilidade Bruta Nv. {g_lvl} no Baú ({}×)",
                    best_uncut.quantity
                )
            },
            detail: if max_active_gem_lvl > 0 {
                if is_en {
                    format!("Higher than your current Lv. {max_active_gem_lvl} active gems — upgrade your main skill.")
                } else {
                    format!("Acima das suas gemas ativas atuais (Nv. {max_active_gem_lvl}) — suba sua skill principal.")
                }
            } else if is_en {
                "Ready to engrave or upgrade a skill gem.".to_string()
            } else {
                "Pronta para gravar ou subir o nível de uma habilidade.".to_string()
            },
            target_slot: None,
            item_id: Some(best_uncut.id.clone()),
            action_kind: "open_gems".to_string(),
        });
    }

    alerts.sort_by_key(|a| alert_priority_rank(a.kind));
    alerts.truncate(6);
    ledger.smart_stash.alerts = alerts;
    unlocked_now_titles
}

/// Builds a compact ~35-token stash budget string for fast (<30s) Drop Triage rubrics.
pub fn build_compact_stash_budget_line(ledger: &CharacterLedger) -> String {
    let mut parts: Vec<String> = Vec::new();
    for item in ledger
        .smart_stash
        .items
        .iter()
        .filter(|i| i.quantity > 0)
        .take(14)
    {
        let label = if !item.canonical_en.is_empty() {
            &item.canonical_en
        } else {
            &item.name
        };
        if let Some(lvl) = item.level {
            if item.drawer == StashDrawer::Gems {
                parts.push(format!("{label} Lv{lvl}x{}", item.quantity));
                continue;
            }
        }
        parts.push(format!("{label}x{}", item.quantity));
    }
    if !ledger.held_items.is_empty() {
        parts.push(format!("HeldGear:{}", ledger.held_items.len()));
    }
    parts.join(", ")
}

/// Builds the full Smart Stash JSON context fed into Strategist Chat & Stash Audit AI calls.
pub fn build_smart_stash_ai_summary(ledger: &CharacterLedger) -> serde_json::Value {
    let currency: Vec<serde_json::Value> = ledger
        .smart_stash
        .items
        .iter()
        .filter(|i| i.drawer == StashDrawer::Currency && i.quantity > 0)
        .take(30)
        .map(|i| {
            serde_json::json!({
                "name": i.name,
                "canonical_en": i.canonical_en,
                "kind": i.kind,
                "qty": i.quantity,
            })
        })
        .collect();

    let socketables: Vec<serde_json::Value> = ledger
        .smart_stash
        .items
        .iter()
        .filter(|i| i.drawer == StashDrawer::Socketables && i.quantity > 0)
        .take(25)
        .map(|i| {
            serde_json::json!({
                "name": i.name,
                "canonical_en": i.canonical_en,
                "kind": i.kind,
                "qty": i.quantity,
                "effect": i.effect,
            })
        })
        .collect();

    let gems: Vec<serde_json::Value> = ledger
        .smart_stash
        .items
        .iter()
        .filter(|i| i.drawer == StashDrawer::Gems && i.quantity > 0)
        .take(25)
        .map(|i| {
            serde_json::json!({
                "name": i.name,
                "kind": i.kind,
                "level": i.level,
                "qty": i.quantity,
            })
        })
        .collect();

    let held_gear: Vec<serde_json::Value> = ledger
        .held_items
        .iter()
        .take(25)
        .map(|h| {
            serde_json::json!({
                "id": h.id,
                "name": h.item.name,
                "base_type": h.item.base_type,
                "slot": h.item.slot,
                "rarity": h.item.rarity,
                "item_level": h.item.item_level,
                "required_level": h.required_level,
                "verdict": h.verdict,
                "score": h.score,
                "stash_tag": h.stash_tag,
                "explicits": h.item.explicits,
            })
        })
        .collect();

    serde_json::json!({
        "currency_and_craft": currency,
        "runes_and_socketables": socketables,
        "gems_stockpile": gems,
        "held_equipment_and_bases": held_gear,
        "active_deterministic_alerts": ledger.smart_stash.alerts.iter().map(|a| &a.title).collect::<Vec<_>>(),
    })
}
