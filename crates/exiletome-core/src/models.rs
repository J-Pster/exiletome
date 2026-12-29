use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Canonical equipment slot identifiers across Clipboard, PoB2, and GGG OAuth API.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GearSlot {
    Weapon1,
    Offhand1,
    Weapon2,
    Offhand2,
    Helmet,
    BodyArmour,
    Gloves,
    Boots,
    Amulet,
    Ring1,
    Ring2,
    Belt,
    LifeFlask,
    ManaFlask,
    Charm,
    Jewel,
    Unknown,
}

impl GearSlot {
    pub fn as_key(&self) -> &'static str {
        match self {
            GearSlot::Weapon1 => "Weapon1",
            GearSlot::Offhand1 => "Offhand1",
            GearSlot::Weapon2 => "Weapon2",
            GearSlot::Offhand2 => "Offhand2",
            GearSlot::Helmet => "Helmet",
            GearSlot::BodyArmour => "BodyArmour",
            GearSlot::Gloves => "Gloves",
            GearSlot::Boots => "Boots",
            GearSlot::Amulet => "Amulet",
            GearSlot::Ring1 => "Ring1",
            GearSlot::Ring2 => "Ring2",
            GearSlot::Belt => "Belt",
            GearSlot::LifeFlask => "LifeFlask",
            GearSlot::ManaFlask => "ManaFlask",
            GearSlot::Charm => "Charm",
            GearSlot::Jewel => "Jewel",
            GearSlot::Unknown => "Unknown",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key.trim() {
            "Weapon1" | "Weapon" | "MainHand" => GearSlot::Weapon1,
            "Offhand1" | "Offhand" | "OffHand" => GearSlot::Offhand1,
            "Weapon2" => GearSlot::Weapon2,
            "Offhand2" | "Offhand 2" => GearSlot::Offhand2,
            "Helmet" | "Helm" => GearSlot::Helmet,
            "BodyArmour" | "Body Armour" | "Body" => GearSlot::BodyArmour,
            "Gloves" => GearSlot::Gloves,
            "Boots" => GearSlot::Boots,
            "Amulet" => GearSlot::Amulet,
            "Ring1" | "Ring 1" | "Ring" => GearSlot::Ring1,
            "Ring2" | "Ring 2" => GearSlot::Ring2,
            "Belt" => GearSlot::Belt,
            "LifeFlask" | "Life Flask" => GearSlot::LifeFlask,
            "ManaFlask" | "Mana Flask" => GearSlot::ManaFlask,
            "Charm" | "Charm 1" | "Charm 2" | "Charm 3" => GearSlot::Charm,
            "Jewel" => GearSlot::Jewel,
            _ => GearSlot::Unknown,
        }
    }

    /// Maps Path of Building 2 `<Slot name="...">` identifiers to canonical `GearSlot`.
    /// In PoB2 XML, "Weapon 1" / "Weapon 2" are Set I main-hand / off-hand, and
    /// "Weapon 1 Swap" / "Weapon 2 Swap" are Set II main-hand / off-hand.
    pub fn from_pob2_slot(slot: &str) -> Self {
        let trimmed = slot.trim();
        match trimmed {
            "Weapon 1" => GearSlot::Weapon1,
            "Weapon 2" => GearSlot::Offhand1,
            "Weapon 1 Swap" => GearSlot::Weapon2,
            "Weapon 2 Swap" => GearSlot::Offhand2,
            "Helmet" => GearSlot::Helmet,
            "Body Armour" => GearSlot::BodyArmour,
            "Gloves" => GearSlot::Gloves,
            "Boots" => GearSlot::Boots,
            "Amulet" => GearSlot::Amulet,
            "Ring 1" => GearSlot::Ring1,
            "Ring 2" => GearSlot::Ring2,
            "Belt" => GearSlot::Belt,
            "Flask 1" | "Life Flask" => GearSlot::LifeFlask,
            "Flask 2" | "Mana Flask" => GearSlot::ManaFlask,
            "Charm" | "Charm 1" | "Charm 2" | "Charm 3" => GearSlot::Charm,
            _ if trimmed == "Jewel" || trimmed.starts_with("Jewel ") => GearSlot::Jewel,
            _ => Self::from_key(trimmed),
        }
    }

    /// Maps official GGG OAuth API `inventoryId` (plus optional `x` slot index and
    /// `typeLine`/`baseType`) to canonical `GearSlot`.
    pub fn from_ggg_inventory(
        inventory_id: &str,
        x: Option<u32>,
        type_line: &str,
        base_type: &str,
    ) -> Self {
        match inventory_id.trim() {
            "Weapon" | "MainHand" | "Weapon1" => GearSlot::Weapon1,
            "Offhand" | "OffHand" | "Offhand1" => GearSlot::Offhand1,
            "Weapon2" => GearSlot::Weapon2,
            "Offhand2" => GearSlot::Offhand2,
            "Helm" | "Helmet" => GearSlot::Helmet,
            "BodyArmour" | "Body Armour" | "Body" => GearSlot::BodyArmour,
            "Gloves" => GearSlot::Gloves,
            "Boots" => GearSlot::Boots,
            "Amulet" => GearSlot::Amulet,
            "Ring" | "Ring1" => GearSlot::Ring1,
            "Ring2" => GearSlot::Ring2,
            "Belt" => GearSlot::Belt,
            "Flask" => {
                let lower_type = type_line.to_lowercase();
                let lower_base = base_type.to_lowercase();
                if lower_type.contains("life")
                    || lower_base.contains("life")
                    || lower_type.contains("vida")
                    || lower_base.contains("vida")
                {
                    GearSlot::LifeFlask
                } else if lower_type.contains("mana") || lower_base.contains("mana") {
                    GearSlot::ManaFlask
                } else if lower_type.contains("charm")
                    || lower_base.contains("charm")
                    || lower_type.contains("patuá")
                    || lower_base.contains("patuá")
                    || lower_type.contains("patua")
                    || lower_base.contains("patua")
                    || lower_type.contains("amuleto de cinto")
                    || lower_base.contains("amuleto de cinto")
                {
                    GearSlot::Charm
                } else {
                    match x {
                        Some(0) => GearSlot::LifeFlask,
                        Some(1) => GearSlot::ManaFlask,
                        _ => GearSlot::Unknown,
                    }
                }
            }
            "Charm" | "Charms" => GearSlot::Charm,
            "PassiveJewels" | "Jewel" => GearSlot::Jewel,
            _ => GearSlot::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemRarity {
    Normal,
    Magic,
    Rare,
    Unique,
    Gem,
    Currency,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataSource {
    ClientLog,
    Clipboard,
    PathOfBuilding2,
    GggOAuth,
    BuildPlanner,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquippedItem {
    pub slot: GearSlot,
    pub item_class: String,
    pub rarity: ItemRarity,
    pub name: String,
    pub base_type: String,
    pub item_level: Option<u32>,
    pub quality: Option<u32>,
    pub sockets: Option<String>,
    pub requirements: Vec<String>,
    pub implicits: Vec<String>,
    pub explicits: Vec<String>,
    pub runes_and_enchants: Vec<String>,
    pub raw_text: Option<String>,
    pub source: DataSource,
    pub captured_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassiveNodeEntry {
    pub id: String,
    pub name: String,
    pub is_ascendancy: bool,
    pub allocated_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemLinkGroup {
    pub slot: String,
    pub active_gem: String,
    pub level: Option<u32>,
    pub quality: Option<u32>,
    pub enabled: bool,
    pub supports: Vec<String>,
    pub source: DataSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentEvent {
    pub timestamp: String,
    pub kind: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct LogSummary {
    pub character_name: Option<String>,
    pub class_or_ascendancy: Option<String>,
    pub level: Option<u32>,
    pub current_area_code: Option<String>,
    pub current_scene_name: Option<String>,
    pub current_area_level: Option<u32>,
    pub estimated_act: Option<u32>,
    pub deaths: u32,
    pub quest_passive_rewards: u32,
    pub respec_unallocations: u32,
    pub last_log_timestamp: Option<String>,
}

/// Complete, unified character snapshot persisted to `~/.exiletome/live-character.json`
/// and served via the embedded Rust Local API (`GET /api/snapshot`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveCharacterSnapshot {
    pub schema_version: u32,
    pub updated_at: DateTime<Utc>,
    pub character: LogSummary,
    /// Allocated passive skill nodes reconstructed from `Client.txt`, keyed by PoE 2 node ID.
    pub allocated_passives: BTreeMap<String, PassiveNodeEntry>,
    /// Numeric passive node hashes returned by the official GGG OAuth API (kept separate
    /// from `Client.txt` string IDs to avoid double-counting and cross-source overwrites).
    #[serde(default)]
    pub oauth_passive_hashes: Vec<u64>,
    /// Equipped items keyed by canonical GearSlot key.
    pub equipped_items: BTreeMap<String, EquippedItem>,
    /// Active skill + support link groups (from PoB2, GGG OAuth, or clipboard).
    pub skill_groups: Vec<GemLinkGroup>,
    /// Recent chronological log events (level-ups, zone changes, passives, deaths).
    pub recent_events: Vec<RecentEvent>,
    /// Which official/sanctioned sources contributed to this snapshot.
    pub active_sources: Vec<DataSource>,
}

impl Default for LiveCharacterSnapshot {
    fn default() -> Self {
        Self {
            schema_version: 1,
            updated_at: Utc::now(),
            character: LogSummary::default(),
            allocated_passives: BTreeMap::new(),
            oauth_passive_hashes: Vec::new(),
            equipped_items: BTreeMap::new(),
            skill_groups: Vec::new(),
            recent_events: Vec::new(),
            active_sources: Vec::new(),
        }
    }
}

impl LiveCharacterSnapshot {
    pub fn record_source(&mut self, src: DataSource) {
        if !self.active_sources.contains(&src) {
            self.active_sources.push(src);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiscoveredPaths {
    pub client_log_path: Option<String>,
    pub build_planner_dir: Option<String>,
    pub pob2_builds_dir: Option<String>,
    pub snapshot_file_path: String,
    pub os: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthConfigState {
    pub client_id: Option<String>,
    pub redirect_uri: String,
    pub has_access_token: bool,
    pub scopes: Vec<String>,
    pub registration_email: String,
}

impl Default for OAuthConfigState {
    fn default() -> Self {
        Self {
            client_id: None,
            redirect_uri: "http://127.0.0.1:48721/api/oauth/callback".to_string(),
            has_access_token: false,
            scopes: vec!["account:characters".to_string()],
            registration_email: "oauth@grindinggear.com".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeStatus {
    pub api_url: String,
    pub bind_mode: String,
    pub anti_ban_compliant: bool,
    #[serde(default)]
    pub api_listening: bool,
    #[serde(default)]
    pub api_error: Option<String>,
    pub paths: DiscoveredPaths,
    pub clipboard_watcher_enabled: bool,
    pub log_watcher_active: bool,
    pub oauth: OAuthConfigState,
}
