use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Canonical equipment slot identifiers across Clipboard, Screen Vision, and GGG API.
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
    Charm2,
    Charm3,
    Jewel,
    Unknown,
}

impl GearSlot {
    pub fn is_charm(&self) -> bool {
        matches!(self, GearSlot::Charm | GearSlot::Charm2 | GearSlot::Charm3)
    }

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
            GearSlot::Charm2 => "Charm2",
            GearSlot::Charm3 => "Charm3",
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
            "Charm" | "Charm1" | "Charm 1" => GearSlot::Charm,
            "Charm2" | "Charm 2" => GearSlot::Charm2,
            "Charm3" | "Charm 3" => GearSlot::Charm3,
            "Jewel" => GearSlot::Jewel,
            _ => GearSlot::Unknown,
        }
    }

    /// Maps official GGG API `inventoryId` (plus optional `x` slot index and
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
    ScreenVision,
    GggOAuth,
    BuildPlanner,
    #[serde(other)]
    Unknown,
}

/// Controls what passive `Ctrl+C` capture does:
/// - `Evaluate` (default): evaluates drops/stash items in parallel via AI Triage without overwriting equipped gear
/// - `Equip`: updates equipped gear slots, charms, jewels, and gems when the user activates "Update Equipment"
/// - `Stash`: captures gear, gems, runes/socketables, and currency stacks directly into Smart Stash
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CaptureMode {
    Equip,
    #[default]
    Evaluate,
    Stash,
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

impl EquippedItem {
    /// Returns true if this equipped item is a Path of Exile 2 two-handed weapon class
    /// (Staves, Quarterstaves, Talismans, Crossbows, Bows, Two Hand Swords/Axes/Maces).
    pub fn is_two_handed(&self) -> bool {
        is_two_handed_weapon(&self.item_class, &self.base_type)
    }

    /// Returns true if this two-handed weapon physically locks the offhand slot (all 2H weapons
    /// EXCEPT Bows, which allow equipping a Quiver in PoE 2).
    pub fn locks_offhand(&self) -> bool {
        two_handed_locks_offhand(&self.item_class, &self.base_type)
    }

    /// Returns true if this equipped item is a Quiver (EN or PT-BR).
    pub fn is_quiver(&self) -> bool {
        let cls = self.item_class.trim().to_lowercase();
        let base = self.base_type.trim().to_lowercase();
        cls.contains("quiver")
            || cls.contains("aljava")
            || base.contains("quiver")
            || base.contains("aljava")
    }
}

/// Detects Path of Exile 2 two-handed weapon classes in both EN and PT-BR.
pub fn is_two_handed_weapon(item_class: &str, base_type: &str) -> bool {
    let cls = item_class.trim().to_lowercase();
    let base = base_type.trim().to_lowercase();
    let blob = format!("{cls} {base}");

    if cls.contains("one hand")
        || cls.contains("uma mão")
        || cls.contains("uma mao")
        || cls == "wands"
        || cls == "varinhas"
        || cls == "sceptres"
        || cls == "cetros"
        || cls == "spears"
        || cls == "lanças"
        || cls == "lancas"
        || cls == "daggers"
        || cls == "adagas"
        || cls == "claws"
        || cls == "garras"
        || cls == "flails"
        || cls == "manguais"
        || cls == "foci"
        || cls == "focos"
        || cls == "shields"
        || cls == "escudos"
        || cls == "bucklers"
        || cls == "broquéis"
        || cls == "broqueis"
        || cls == "quivers"
        || cls == "aljavas"
    {
        return false;
    }

    if cls.contains("two hand")
        || cls.contains("duas mãos")
        || cls.contains("duas maos")
        || cls == "staves"
        || cls == "cajados"
        || cls == "quarterstaves"
        || cls == "bastões"
        || cls == "bastoes"
        || cls == "bordões"
        || cls == "bordoes"
        || cls == "crossbows"
        || cls == "bestas"
        || cls == "bows"
        || cls == "arcos"
        || cls == "talismans"
        || cls == "talismãs"
        || cls == "talismas"
    {
        return true;
    }

    // Fallback on base_type when item_class is absent or generic
    blob.contains("quarterstaff")
        || blob.contains("crossbow")
        || blob.contains("talisman")
        || blob.contains("talismã")
        || blob.contains("talisma")
        || blob.contains("greatbow")
        || blob.contains("shortbow")
        || blob.contains("longbow")
        || blob.contains("composite bow")
        || blob.contains("recurve bow")
        || blob.contains("warden bow")
        || blob.contains("dualstring bow")
        || blob.contains("cultist bow")
        || blob.contains("zealot bow")
        || blob.contains("greatsword")
        || blob.contains("greataxe")
        || blob.contains("greatmaul")
        || blob.contains("warstaff")
        || blob.contains("cajado")
        || blob.contains("besta")
        || (blob.contains("staff") && !blob.contains("quarterstaff"))
}

/// Returns true when a two-handed weapon locks the offhand completely (all 2H weapons except Bows).
pub fn two_handed_locks_offhand(item_class: &str, base_type: &str) -> bool {
    if !is_two_handed_weapon(item_class, base_type) {
        return false;
    }
    let cls = item_class.trim().to_lowercase();
    let base = base_type.trim().to_lowercase();
    let is_bow = cls == "bows"
        || cls == "arcos"
        || ((base.contains("bow") || base.contains("arco"))
            && !base.contains("crossbow")
            && !base.contains("besta"));
    !is_bow
}

/// A Skill, Spirit, Support, or Uncut Gem captured via PoE 2 `Ctrl+C` or Screen Vision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapturedGem {
    pub id: String,
    pub name: String,
    /// `"active"` | `"support"` | `"spirit"` | `"uncut"` | `"unknown"`
    pub kind: String,
    pub item_class: String,
    pub level: Option<u32>,
    pub quality: Option<u32>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub cost: Option<String>,
    pub cast_time: Option<String>,
    #[serde(default)]
    pub requirements: Vec<String>,
    #[serde(default)]
    pub mods: Vec<String>,
    pub raw_text: Option<String>,
    pub source: DataSource,
    pub captured_at: DateTime<Utc>,
}

/// Universal PoE 2 item representation for AI Drop/Stash evaluation (equipment, gems,
/// currency, runes, soul cores, waystones, tablets, relics, jewels, etc.).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapturedStashItem {
    pub id: String,
    /// `"equipment"` | `"gem"` | `"currency"` | `"waystone"` | `"rune"` | `"relic"` | `"other"`
    pub category: String,
    pub slot: GearSlot,
    pub item_class: String,
    pub rarity: ItemRarity,
    pub name: String,
    pub base_type: String,
    pub item_level: Option<u32>,
    pub quality: Option<u32>,
    pub sockets: Option<String>,
    #[serde(default)]
    pub requirements: Vec<String>,
    #[serde(default)]
    pub implicits: Vec<String>,
    #[serde(default)]
    pub explicits: Vec<String>,
    #[serde(default)]
    pub runes_and_enchants: Vec<String>,
    pub raw_text: Option<String>,
    pub source: DataSource,
    pub captured_at: DateTime<Utc>,
}

impl CapturedStashItem {
    pub fn from_equipped(id: String, item: &EquippedItem) -> Self {
        Self {
            id,
            category: "equipment".to_string(),
            slot: item.slot.clone(),
            item_class: item.item_class.clone(),
            rarity: item.rarity.clone(),
            name: item.name.clone(),
            base_type: item.base_type.clone(),
            item_level: item.item_level,
            quality: item.quality,
            sockets: item.sockets.clone(),
            requirements: item.requirements.clone(),
            implicits: item.implicits.clone(),
            explicits: item.explicits.clone(),
            runes_and_enchants: item.runes_and_enchants.clone(),
            raw_text: item.raw_text.clone(),
            source: item.source.clone(),
            captured_at: item.captured_at,
        }
    }

    pub fn to_equipped(&self, slot_override: Option<GearSlot>) -> Option<EquippedItem> {
        let slot = slot_override.unwrap_or_else(|| self.slot.clone());
        if slot == GearSlot::Unknown
            || matches!(self.rarity, ItemRarity::Currency | ItemRarity::Gem)
        {
            return None;
        }
        Some(EquippedItem {
            slot,
            item_class: self.item_class.clone(),
            rarity: self.rarity.clone(),
            name: self.name.clone(),
            base_type: self.base_type.clone(),
            item_level: self.item_level,
            quality: self.quality,
            sockets: self.sockets.clone(),
            requirements: self.requirements.clone(),
            implicits: self.implicits.clone(),
            explicits: self.explicits.clone(),
            runes_and_enchants: self.runes_and_enchants.clone(),
            raw_text: self.raw_text.clone(),
            source: self.source.clone(),
            captured_at: Utc::now(),
        })
    }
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
    /// Numeric passive node hashes returned by official API (kept separate from Client.txt IDs).
    #[serde(default)]
    pub oauth_passive_hashes: Vec<u64>,
    /// Equipped items keyed by canonical GearSlot key.
    pub equipped_items: BTreeMap<String, EquippedItem>,
    /// Jewels socketed into allocated passive tree Jewel Sockets (keyed by passive `jewel_slot*` ID).
    #[serde(default)]
    pub socketed_jewels: BTreeMap<String, EquippedItem>,
    /// Active skill + support link groups.
    #[serde(default)]
    pub skill_groups: Vec<GemLinkGroup>,
    /// Individual Skill, Spirit, Support, and Uncut Gems captured via Ctrl+C or Vision.
    #[serde(default)]
    pub captured_gems: Vec<CapturedGem>,
    /// Recent chronological log events (level-ups, zone changes, passives, deaths).
    #[serde(default)]
    pub recent_events: Vec<RecentEvent>,
    /// Which official/sanctioned sources contributed to this snapshot.
    #[serde(default)]
    pub active_sources: Vec<DataSource>,
}

impl Default for LiveCharacterSnapshot {
    fn default() -> Self {
        Self {
            schema_version: 2,
            updated_at: Utc::now(),
            character: LogSummary::default(),
            allocated_passives: BTreeMap::new(),
            oauth_passive_hashes: Vec::new(),
            equipped_items: BTreeMap::new(),
            socketed_jewels: BTreeMap::new(),
            skill_groups: Vec::new(),
            captured_gems: Vec::new(),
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

    /// Detects how many Charm (`Patuá`) slots the character currently has available based on
    /// their equipped Belt's base implicit (`Has N Charm Slots` / `Tem N Espaços de Patuá`) plus
    /// additive explicit mods (`+1/+2 Charm Slots` / `+1/+2 Espaços de Patuá`), clamped to 1..=3
    /// and always at least the highest currently equipped Charm slot index.
    pub fn charm_slot_capacity(&self) -> usize {
        use regex::Regex;
        use std::sync::OnceLock;
        static BASE_CHARM_RE: OnceLock<Regex> = OnceLock::new();
        static BONUS_CHARM_RE: OnceLock<Regex> = OnceLock::new();
        let base_re = BASE_CHARM_RE.get_or_init(|| {
            Regex::new(r"(?i)(?:has|tem)\s+(\d+)(?:\([^)]*\))?\s+(?:charm\s+slots?|espa[cç]os?\s+de\s+patu[aá])").unwrap()
        });
        let bonus_re = BONUS_CHARM_RE.get_or_init(|| {
            Regex::new(r"(?i)\+(\d+)(?:\([^)]*\))?\s+(?:to\s+)?(?:charm\s+slots?|espa[cç]os?\s+de\s+patu[aá])").unwrap()
        });

        let mut base = 1usize;
        let mut bonus = 0usize;
        if let Some(belt) = self.equipped_items.get("Belt") {
            for line in belt
                .implicits
                .iter()
                .chain(belt.explicits.iter())
                .chain(belt.runes_and_enchants.iter())
            {
                if let Some(m) = base_re.captures(line) {
                    if let Ok(n) = m[1].parse::<usize>() {
                        base = base.max(n);
                    }
                } else if let Some(m) = bonus_re.captures(line) {
                    if let Ok(n) = m[1].parse::<usize>() {
                        bonus = bonus.saturating_add(n);
                    }
                }
            }
        }
        let mut cap = base.saturating_add(bonus).clamp(1, 3);
        if self.equipped_items.contains_key("Charm3") {
            cap = cap.max(3);
        } else if self.equipped_items.contains_key("Charm2") {
            cap = cap.max(2);
        }
        cap
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiscoveredPaths {
    pub client_log_path: Option<String>,
    pub build_planner_dir: Option<String>,
    pub snapshot_file_path: String,
    #[serde(default)]
    pub ledger_file_path: String,
    #[serde(default)]
    pub ai_config_path: String,
    #[serde(default)]
    pub eval_cache_path: String,
    #[serde(default)]
    pub skilltree_cache_path: String,
    pub os: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingTriageItem {
    pub id: String,
    pub name: String,
    pub category: String,
    pub slot: String,
    pub started_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GnomeBridgeStatus {
    pub is_gnome_wayland: bool,
    pub installed: bool,
    pub enabled: bool,
    pub active: bool,
    pub needs_relogin: bool,
    pub extension_dir: Option<String>,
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
    #[serde(default)]
    pub capture_mode: CaptureMode,
    #[serde(default = "default_weapon_set")]
    pub active_weapon_set: u8,
    #[serde(default)]
    pub active_skill_group: Option<String>,
    #[serde(default = "default_true_flag")]
    pub english_game_names: bool,
    pub log_watcher_active: bool,
    #[serde(default)]
    pub overlay_open: bool,
    #[serde(default)]
    pub overlay_mode: String,
    #[serde(default)]
    pub second_screen_open: bool,
    #[serde(default)]
    pub gamepad_connected: bool,
    #[serde(default)]
    pub ai_configured: bool,
    #[serde(default)]
    pub ai_provider_label: Option<String>,
    #[serde(default)]
    pub eval_cache_entries: usize,
    #[serde(default)]
    pub eval_cache_hits: u64,
    #[serde(default)]
    pub skilltree_nodes: usize,
    #[serde(default)]
    pub pending_triage: Vec<PendingTriageItem>,
    #[serde(default)]
    pub gnome_bridge: GnomeBridgeStatus,
    pub oauth: OAuthConfigState,
}

fn default_weapon_set() -> u8 {
    1
}

fn default_true_flag() -> bool {
    true
}
