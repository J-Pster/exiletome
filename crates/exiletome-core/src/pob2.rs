use crate::clipboard::parse_poe2_clipboard_item;
use crate::models::{
    DataSource, EquippedItem, GearSlot, GemLinkGroup, ItemRarity, LiveCharacterSnapshot,
};
use base64::engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use chrono::Utc;
use flate2::read::ZlibDecoder;
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use thiserror::Error;

const MAX_DECOMPRESSED_BYTES: usize = 8 * 1024 * 1024; // 8 MiB zip-bomb guard
const MAX_POBBIN_RESPONSE_BYTES: usize = 4 * 1024 * 1024; // 4 MiB HTTP response cap

#[derive(Debug, Error)]
pub enum Pob2Error {
    #[error("Invalid Path of Building 2 share code: {0}")]
    InvalidShareCode(String),
    #[error("Unsupported URL host; only official https://pobb.in/<id> links are allowed")]
    UnsupportedHost,
    #[error("HTTP error fetching pobb.in build: {0}")]
    Http(#[from] reqwest::Error),
    #[error("XML parse error: {0}")]
    Xml(String),
    #[error("PoB2 payload exceeded safety limit")]
    PayloadTooLarge,
}

#[derive(Debug, Clone)]
pub struct Pob2ImportSummary {
    pub class_name: Option<String>,
    pub ascendancy: Option<String>,
    pub level: Option<u32>,
    pub items_imported: usize,
    pub skill_groups_imported: usize,
}

/// Parsed PoB2 XML data ready to be merged into a `LiveCharacterSnapshot` under a short lock.
#[derive(Debug, Clone)]
pub struct ParsedPob2Build {
    pub class_name: Option<String>,
    pub ascendancy: Option<String>,
    pub level: Option<u32>,
    pub equipped_items: Vec<EquippedItem>,
    pub skill_groups: Vec<GemLinkGroup>,
}

/// Decodes a Path of Building 2 share code (base64url + zlib) into raw XML text.
pub fn decode_pob2_share_code(code: &str) -> Result<String, Pob2Error> {
    let clean: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.is_empty() {
        return Err(Pob2Error::InvalidShareCode("empty input".to_string()));
    }

    let compressed = URL_SAFE_NO_PAD
        .decode(&clean)
        .or_else(|_| URL_SAFE.decode(&clean))
        .or_else(|_| STANDARD.decode(&clean))
        .map_err(|e| Pob2Error::InvalidShareCode(e.to_string()))?;

    let mut decoder = ZlibDecoder::new(compressed.as_slice());
    let mut limited = (&mut decoder).take((MAX_DECOMPRESSED_BYTES + 1) as u64);
    let mut bytes = Vec::new();
    limited
        .read_to_end(&mut bytes)
        .map_err(|e| Pob2Error::InvalidShareCode(format!("zlib decode failed: {e}")))?;

    if bytes.len() > MAX_DECOMPRESSED_BYTES {
        return Err(Pob2Error::PayloadTooLarge);
    }

    String::from_utf8(bytes)
        .map_err(|e| Pob2Error::InvalidShareCode(format!("invalid UTF-8 in PoB2 XML: {e}")))
}

/// Safely fetches raw PoB2 share code from a `https://pobb.in/<id>` URL (strict host allowlist,
/// no cross-host redirects, and bounded streaming body read).
pub async fn fetch_pobbin_code(url: &str) -> Result<String, Pob2Error> {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("https://pobb.in/")
        .or_else(|| trimmed.strip_prefix("http://pobb.in/"))
        .ok_or(Pob2Error::UnsupportedHost)?;

    let stripped_slashes = rest.trim_end_matches('/');
    let slug = stripped_slashes
        .strip_suffix("/raw")
        .unwrap_or(stripped_slashes);
    if slug.is_empty()
        || !slug
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(Pob2Error::UnsupportedHost);
    }

    let raw_url = format!("https://pobb.in/{slug}/raw");
    let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 3 {
            return attempt.error("too many redirects on pobb.in");
        }
        let target = attempt.url();
        let allowed_port = target.port().is_none() || target.port() == Some(443);
        if target.scheme() == "https" && target.host_str() == Some("pobb.in") && allowed_port {
            attempt.follow()
        } else {
            attempt.error("redirect outside https://pobb.in is forbidden")
        }
    });

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .redirect(redirect_policy)
        .user_agent("ExileTome/0.2 (https://github.com/exiletome)")
        .build()?;

    let mut resp = client.get(raw_url).send().await?.error_for_status()?;
    if let Some(len) = resp.content_length() {
        if len > MAX_POBBIN_RESPONSE_BYTES as u64 {
            return Err(Pob2Error::PayloadTooLarge);
        }
    }

    let mut bytes = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        if bytes.len().saturating_add(chunk.len()) > MAX_POBBIN_RESPONSE_BYTES {
            return Err(Pob2Error::PayloadTooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }

    String::from_utf8(bytes)
        .map_err(|e| Pob2Error::InvalidShareCode(format!("invalid UTF-8 response: {e}")))
}

/// Resolves a `https://pobb.in/...` link, base64url PoB2 share code, or raw PoB2 XML into XML text
/// without holding any snapshot lock.
pub async fn resolve_pob2_xml(input: &str) -> Result<String, Pob2Error> {
    let trimmed = input.trim();
    if trimmed.starts_with('<') {
        Ok(trimmed.to_string())
    } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let code = fetch_pobbin_code(trimmed).await?;
        decode_pob2_share_code(&code)
    } else {
        decode_pob2_share_code(trimmed)
    }
}

/// Imports either a `https://pobb.in/...` link, a base64url PoB2 share code, or raw PoB2 XML.
pub async fn import_pob2_input(
    input: &str,
    snapshot: &mut LiveCharacterSnapshot,
) -> Result<Pob2ImportSummary, Pob2Error> {
    let xml = resolve_pob2_xml(input).await?;
    let parsed = parse_pob2_xml(&xml)?;
    Ok(apply_parsed_pob2(parsed, snapshot))
}

/// Parses a Path of Building 2 XML document into a `ParsedPob2Build` without mutating any snapshot.
pub fn parse_pob2_xml(xml: &str) -> Result<ParsedPob2Build, Pob2Error> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut class_name: Option<String> = None;
    let mut ascendancy: Option<String> = None;
    let mut level: Option<u32> = None;

    // Items by numeric PoB item id -> raw item text
    let mut items_by_id: HashMap<String, String> = HashMap::new();
    // Active ItemSet tracking so multi-set PoB2 builds import only the active gear set
    let mut active_item_set: Option<String> = None;
    let mut current_item_set_idx: Option<usize> = None;
    let mut item_sets: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let mut top_level_slots: Vec<(String, String)> = Vec::new();

    // Active SkillSet tracking so multi-set PoB2 builds import only the active skill set
    let mut active_skill_set: Option<String> = None;
    let mut current_skill_set_idx: Option<usize> = None;
    let mut skill_sets: Vec<(String, Vec<GemLinkGroup>)> = Vec::new();
    let mut top_level_skills: Vec<GemLinkGroup> = Vec::new();

    let mut current_item_id: Option<String> = None;
    let mut current_item_text = String::new();
    let mut in_skill = false;
    let mut current_skill_slot = String::new();
    let mut current_skill_enabled = true;
    let mut current_gems: Vec<(String, Option<u32>, Option<u32>, bool)> = Vec::new();

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match tag.as_str() {
                    "Build" => {
                        for attr in e.attributes().flatten() {
                            let k = String::from_utf8_lossy(attr.key.as_ref());
                            let v = attr.unescape_value().unwrap_or_default().to_string();
                            match k.as_ref() {
                                "className" if !v.is_empty() => class_name = Some(v),
                                "ascendClassName" if !v.is_empty() && v != "None" => {
                                    ascendancy = Some(v)
                                }
                                "level" => level = v.parse::<u32>().ok(),
                                _ => {}
                            }
                        }
                    }
                    "Items" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"activeItemSet" {
                                let v = attr.unescape_value().unwrap_or_default().to_string();
                                if !v.is_empty() {
                                    active_item_set = Some(v);
                                }
                            }
                        }
                    }
                    "ItemSet" => {
                        let mut set_id = String::new();
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"id" {
                                set_id = attr.unescape_value().unwrap_or_default().to_string();
                            }
                        }
                        item_sets.push((set_id, Vec::new()));
                        current_item_set_idx = Some(item_sets.len() - 1);
                    }
                    "Item" => {
                        current_item_id = None;
                        current_item_text.clear();
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"id" {
                                current_item_id =
                                    Some(attr.unescape_value().unwrap_or_default().to_string());
                            }
                        }
                    }
                    "Slot" => {
                        if let Some(idx) = current_item_set_idx {
                            extract_slot_mapping(e, &mut item_sets[idx].1);
                        } else {
                            extract_slot_mapping(e, &mut top_level_slots);
                        }
                    }
                    "Skills" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"activeSkillSet" {
                                let v = attr.unescape_value().unwrap_or_default().to_string();
                                if !v.is_empty() {
                                    active_skill_set = Some(v);
                                }
                            }
                        }
                    }
                    "SkillSet" => {
                        let mut set_id = String::new();
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"id" {
                                set_id = attr.unescape_value().unwrap_or_default().to_string();
                            }
                        }
                        skill_sets.push((set_id, Vec::new()));
                        current_skill_set_idx = Some(skill_sets.len() - 1);
                    }
                    "Skill" => {
                        in_skill = true;
                        current_skill_slot.clear();
                        current_skill_enabled = true;
                        current_gems.clear();
                        for attr in e.attributes().flatten() {
                            let k = String::from_utf8_lossy(attr.key.as_ref());
                            let v = attr.unescape_value().unwrap_or_default().to_string();
                            match k.as_ref() {
                                "slot" => current_skill_slot = v,
                                "enabled" => current_skill_enabled = v != "false",
                                _ => {}
                            }
                        }
                    }
                    "Gem" if in_skill => {
                        extract_gem_entry(e, &mut current_gems);
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(ref e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match tag.as_str() {
                    "Build" => {
                        for attr in e.attributes().flatten() {
                            let k = String::from_utf8_lossy(attr.key.as_ref());
                            let v = attr.unescape_value().unwrap_or_default().to_string();
                            match k.as_ref() {
                                "className" if !v.is_empty() => class_name = Some(v),
                                "ascendClassName" if !v.is_empty() && v != "None" => {
                                    ascendancy = Some(v)
                                }
                                "level" => level = v.parse::<u32>().ok(),
                                _ => {}
                            }
                        }
                    }
                    "ItemSet" => {
                        let mut set_id = String::new();
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"id" {
                                set_id = attr.unescape_value().unwrap_or_default().to_string();
                            }
                        }
                        item_sets.push((set_id, Vec::new()));
                    }
                    "SkillSet" => {
                        let mut set_id = String::new();
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"id" {
                                set_id = attr.unescape_value().unwrap_or_default().to_string();
                            }
                        }
                        skill_sets.push((set_id, Vec::new()));
                    }
                    "Slot" => {
                        if let Some(idx) = current_item_set_idx {
                            extract_slot_mapping(e, &mut item_sets[idx].1);
                        } else {
                            extract_slot_mapping(e, &mut top_level_slots);
                        }
                    }
                    "Gem" if in_skill => {
                        extract_gem_entry(e, &mut current_gems);
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(ref e)) => {
                if current_item_id.is_some() {
                    if let Ok(txt) = e.unescape() {
                        if !current_item_text.is_empty() {
                            current_item_text.push('\n');
                        }
                        current_item_text.push_str(&txt);
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag == "ItemSet" {
                    current_item_set_idx = None;
                } else if tag == "SkillSet" {
                    current_skill_set_idx = None;
                } else if tag == "Item" {
                    if let Some(id) = current_item_id.take() {
                        items_by_id.insert(id, current_item_text.clone());
                    }
                    current_item_text.clear();
                } else if tag == "Skill" && in_skill {
                    in_skill = false;
                    if let Some((active_name, active_lvl, active_qual, _)) = current_gems.first() {
                        let supports = current_gems
                            .iter()
                            .skip(1)
                            .filter(|g| g.3)
                            .map(|g| g.0.clone())
                            .collect();
                        let group = GemLinkGroup {
                            slot: if current_skill_slot.is_empty() {
                                "Skill".to_string()
                            } else {
                                current_skill_slot.clone()
                            },
                            active_gem: active_name.clone(),
                            level: *active_lvl,
                            quality: *active_qual,
                            enabled: current_skill_enabled,
                            supports,
                            source: DataSource::PathOfBuilding2,
                        };
                        if let Some(idx) = current_skill_set_idx {
                            skill_sets[idx].1.push(group);
                        } else {
                            top_level_skills.push(group);
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(Pob2Error::Xml(e.to_string())),
            _ => {}
        }
        buf.clear();
    }

    // Select strictly the active ItemSet (defaulting to first ItemSet when activeItemSet is absent,
    // and only falling back to top-level Slots when no ItemSets exist at all).
    let slot_to_item_id: Vec<(String, String)> = if !item_sets.is_empty() {
        if let Some(ref active) = active_item_set {
            item_sets
                .into_iter()
                .find(|(id, _)| id == active)
                .map(|(_, slots)| slots)
                .unwrap_or_default()
        } else {
            item_sets
                .into_iter()
                .next()
                .map(|(_, slots)| slots)
                .unwrap_or_default()
        }
    } else {
        top_level_slots
    };

    // Select strictly the active SkillSet (defaulting to first SkillSet when activeSkillSet is absent,
    // and only falling back to top-level Skills when no SkillSets exist at all).
    let skill_groups: Vec<GemLinkGroup> = if !skill_sets.is_empty() {
        if let Some(ref active) = active_skill_set {
            skill_sets
                .into_iter()
                .find(|(id, _)| id == active)
                .map(|(_, skills)| skills)
                .unwrap_or_default()
        } else {
            skill_sets
                .into_iter()
                .next()
                .map(|(_, skills)| skills)
                .unwrap_or_default()
        }
    } else {
        top_level_skills
    };

    let mut equipped_items = Vec::new();
    for (slot_name, item_id) in slot_to_item_id {
        if item_id == "0" || item_id.is_empty() {
            continue;
        }
        let slot = GearSlot::from_pob2_slot(&slot_name);
        if slot == GearSlot::Unknown {
            continue;
        }
        if let Some(raw_text) = items_by_id.get(&item_id) {
            equipped_items.push(parse_pob_item_block(raw_text, slot));
        }
    }

    Ok(ParsedPob2Build {
        class_name,
        ascendancy,
        level,
        equipped_items,
        skill_groups,
    })
}

/// Applies an already-parsed PoB2 build onto `snapshot` (pure in-memory merge).
pub fn apply_parsed_pob2(
    parsed: ParsedPob2Build,
    snapshot: &mut LiveCharacterSnapshot,
) -> Pob2ImportSummary {
    if let Some(ref asc) = parsed.ascendancy {
        snapshot.character.class_or_ascendancy = Some(asc.clone());
    } else if let Some(ref cls) = parsed.class_name {
        if snapshot.character.class_or_ascendancy.is_none() {
            snapshot.character.class_or_ascendancy = Some(cls.clone());
        }
    }
    if let Some(lvl) = parsed.level {
        snapshot.character.level = Some(lvl);
    }

    let mut imported_slots: HashSet<String> = HashSet::new();
    for item in parsed.equipped_items {
        if item.slot == GearSlot::Unknown {
            continue;
        }
        let key = item.slot.as_key().to_string();
        snapshot.equipped_items.insert(key.clone(), item);
        imported_slots.insert(key);
    }

    let skill_groups_imported = parsed.skill_groups.len();
    if !parsed.skill_groups.is_empty() {
        snapshot.skill_groups = parsed.skill_groups;
    }

    snapshot.record_source(DataSource::PathOfBuilding2);
    snapshot.updated_at = Utc::now();

    Pob2ImportSummary {
        class_name: parsed.class_name,
        ascendancy: parsed.ascendancy,
        level: parsed.level,
        items_imported: imported_slots.len(),
        skill_groups_imported,
    }
}

/// Parses a Path of Building 2 XML document and merges character class/level,
/// equipped items, and skill/support gem link groups into `snapshot`.
pub fn apply_pob2_xml(
    xml: &str,
    snapshot: &mut LiveCharacterSnapshot,
) -> Result<Pob2ImportSummary, Pob2Error> {
    let parsed = parse_pob2_xml(xml)?;
    Ok(apply_parsed_pob2(parsed, snapshot))
}

fn extract_slot_mapping(e: &quick_xml::events::BytesStart<'_>, out: &mut Vec<(String, String)>) {
    let mut name = String::new();
    let mut item_id = String::new();
    for attr in e.attributes().flatten() {
        let k = String::from_utf8_lossy(attr.key.as_ref());
        let v = attr.unescape_value().unwrap_or_default().to_string();
        match k.as_ref() {
            "name" => name = v,
            "itemId" => item_id = v,
            _ => {}
        }
    }
    if !name.is_empty() && !item_id.is_empty() {
        out.push((name, item_id));
    }
}

fn extract_gem_entry(
    e: &quick_xml::events::BytesStart<'_>,
    out: &mut Vec<(String, Option<u32>, Option<u32>, bool)>,
) {
    let mut name_spec: Option<String> = None;
    let mut skill_id: Option<String> = None;
    let mut level = None;
    let mut quality = None;
    let mut enabled = true;
    for attr in e.attributes().flatten() {
        let k = String::from_utf8_lossy(attr.key.as_ref());
        let v = attr.unescape_value().unwrap_or_default().to_string();
        match k.as_ref() {
            "nameSpec" if !v.is_empty() => name_spec = Some(v),
            "skillId" if !v.is_empty() => skill_id = Some(v),
            "level" => level = v.parse::<u32>().ok(),
            "quality" => quality = v.parse::<u32>().ok(),
            "enabled" => enabled = v != "false",
            _ => {}
        }
    }
    if let Some(name) = name_spec.or(skill_id) {
        out.push((name, level, quality, enabled));
    }
}

/// Parses a PoB2 XML `<Item>` text block into an `EquippedItem`.
fn parse_pob_item_block(raw: &str, slot: GearSlot) -> EquippedItem {
    // Try clipboard parser first if it uses standard separators
    if let Ok(mut parsed) = parse_poe2_clipboard_item(raw, Some(slot.clone())) {
        parsed.source = DataSource::PathOfBuilding2;
        return parsed;
    }

    // PoB2 XML item blocks often omit `--------` dividers and put `Rarity: RARE` directly on line 1
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    let mut rarity = ItemRarity::Unknown;
    let mut name = String::new();
    let mut base_type = String::new();
    let mut item_level = None;
    let mut quality = None;
    let mut sockets = None;
    let mut explicits = Vec::new();
    let mut in_header = true;

    for line in &lines {
        if let Some(r) = line.strip_prefix("Rarity:") {
            rarity = match r.trim().to_ascii_lowercase().as_str() {
                "normal" => ItemRarity::Normal,
                "magic" => ItemRarity::Magic,
                "rare" => ItemRarity::Rare,
                "unique" => ItemRarity::Unique,
                _ => ItemRarity::Unknown,
            };
        } else if line.starts_with("Item Class:") {
            continue;
        } else if let Some(ilvl) = line.strip_prefix("Item Level:") {
            in_header = false;
            item_level = ilvl.trim().parse::<u32>().ok();
        } else if let Some(q) = line.strip_prefix("Quality:") {
            in_header = false;
            quality = q
                .trim()
                .trim_start_matches('+')
                .trim_end_matches('%')
                .parse::<u32>()
                .ok();
        } else if let Some(s) = line.strip_prefix("Sockets:") {
            in_header = false;
            sockets = Some(s.trim().to_string());
        } else if line.starts_with("Implicits:")
            || line.starts_with("LevelReq:")
            || line.starts_with("Unique ID:")
            || line.starts_with("ArmourBasePercentile:")
            || line.starts_with("EnergyShieldBasePercentile:")
            || line.starts_with("EvasionBasePercentile:")
            || line.starts_with("Crafted:")
            || line.starts_with("Prefix:")
            || line.starts_with("Suffix:")
            || line.starts_with("Variant:")
            || line.starts_with("Selected Variant:")
            || line.starts_with("Radius:")
            || line.starts_with("Limited to:")
        {
            in_header = false;
            continue;
        } else if in_header && name.is_empty() {
            name = (*line).to_string();
            if !matches!(rarity, ItemRarity::Rare | ItemRarity::Unique) {
                base_type = name.clone();
                in_header = false;
            }
        } else if in_header
            && base_type.is_empty()
            && matches!(rarity, ItemRarity::Rare | ItemRarity::Unique)
        {
            base_type = (*line).to_string();
            in_header = false;
        } else {
            in_header = false;
            explicits.push((*line).to_string());
        }
    }

    if base_type.is_empty() {
        base_type = name.clone();
    }

    EquippedItem {
        slot: slot.clone(),
        item_class: slot.as_key().to_string(),
        rarity,
        name: if name.is_empty() {
            "PoB2 Item".to_string()
        } else {
            name
        },
        base_type,
        item_level,
        quality,
        sockets,
        requirements: Vec::new(),
        implicits: Vec::new(),
        explicits,
        runes_and_enchants: Vec::new(),
        raw_text: Some(raw.to_string()),
        source: DataSource::PathOfBuilding2,
        captured_at: Utc::now(),
    }
}
