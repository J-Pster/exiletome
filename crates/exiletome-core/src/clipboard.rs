use crate::models::{DataSource, EquippedItem, GearSlot, ItemRarity};
use chrono::Utc;
use regex::Regex;
use std::sync::OnceLock;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ClipboardParseError {
    #[error("Clipboard text does not look like a Path of Exile 2 item export")]
    NotAPoeItem,
}

fn number_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(\d+)").unwrap())
}

/// Quick check whether arbitrary clipboard text is an official PoE 2 Ctrl+C item export
/// (supports both English and Portuguese game clients).
pub fn is_poe_clipboard_item(text: &str) -> bool {
    let trimmed = text.trim();
    if !trimmed.contains("--------") {
        return false;
    }
    let has_class = trimmed.starts_with("Item Class:")
        || trimmed.starts_with("Classe do Item:")
        || trimmed.contains("\nItem Class:")
        || trimmed.contains("\nClasse do Item:");
    let has_rarity = trimmed.contains("Rarity:") || trimmed.contains("Raridade:");
    has_class || has_rarity
}

fn parse_rarity(val: &str) -> ItemRarity {
    match val.trim().to_lowercase().as_str() {
        "normal" => ItemRarity::Normal,
        "magic" | "mágico" | "mágica" => ItemRarity::Magic,
        "rare" | "raro" | "rara" => ItemRarity::Rare,
        "unique" | "único" | "única" => ItemRarity::Unique,
        "gem" | "gema" => ItemRarity::Gem,
        "currency" | "moeda" => ItemRarity::Currency,
        _ => ItemRarity::Unknown,
    }
}

/// Returns true if a parsed clipboard item belongs to an equippable loadout slot
/// (excluding Currency, Gems, Waystones, and unmapped items).
pub fn is_equippable_item(item: &EquippedItem) -> bool {
    !matches!(item.rarity, ItemRarity::Currency | ItemRarity::Gem) && item.slot != GearSlot::Unknown
}

/// Infers the most likely equipment slot from a PoE 2 item class (EN or PT-BR).
pub fn infer_slot_from_class(item_class: &str, name: &str) -> GearSlot {
    let cls = item_class.to_lowercase();
    let lower_name = name.to_lowercase();

    // Check Charms BEFORE Amulet/Belt/Talisman because PT-BR uses "Patuá(s)" / "Amuleto(s) de Cinto" / "Talismã(s) de Cinto"
    if cls.contains("charm")
        || cls.contains("patuá")
        || cls.contains("patua")
        || cls.contains("amuleto de cinto")
        || cls.contains("amuletos de cinto")
        || cls.contains("talismã de cinto")
        || cls.contains("talismãs de cinto")
    {
        GearSlot::Charm
    } else if cls.contains("helmet") || cls.contains("elmo") || cls.contains("capacet") {
        GearSlot::Helmet
    } else if cls.contains("body armour")
        || cls.contains("peitoral")
        || cls.contains("peitorais")
        || cls.contains("armadura")
    {
        GearSlot::BodyArmour
    } else if cls.contains("glove") || cls.contains("luva") {
        GearSlot::Gloves
    } else if cls.contains("boot") || cls.contains("bota") {
        GearSlot::Boots
    } else if cls.contains("amulet") || cls.contains("amuleto") {
        GearSlot::Amulet
    } else if cls.contains("ring") || cls.contains("anéis") || cls.contains("anel") {
        GearSlot::Ring1
    } else if cls.contains("belt") || cls.contains("cinto") {
        GearSlot::Belt
    } else if cls.contains("focus")
        || cls.contains("foci")
        || cls.contains("foco")
        || cls.contains("shield")
        || cls.contains("escudo")
        || cls.contains("buckler")
        || cls.contains("broquel")
        || cls.contains("broquéis")
        || cls.contains("quiver")
        || cls.contains("aljava")
    {
        GearSlot::Offhand1
    } else if cls.contains("talisman") || cls.contains("talismã") {
        GearSlot::Weapon2
    } else if cls.contains("staff")
        || cls.contains("staves")
        || cls.contains("cajado")
        || cls.contains("wand")
        || cls.contains("varinha")
        || cls.contains("sceptre")
        || cls.contains("cetro")
        || cls.contains("bow")
        || cls.contains("arco")
        || cls.contains("crossbow")
        || cls.contains("besta")
        || cls.contains("mace")
        || cls.contains("maça")
        || cls.contains("spear")
        || cls.contains("lança")
        || cls.contains("quarterstaff")
        || cls.contains("bastão")
        || cls.contains("bastões")
        || cls.contains("sword")
        || cls.contains("espada")
        || cls.contains("axe")
        || cls.contains("machado")
        || cls.contains("dagger")
        || cls.contains("adaga")
        || cls.contains("claw")
        || cls.contains("garra")
        || cls.contains("flail")
        || cls.contains("mangual")
        || cls.contains("manguais")
    {
        GearSlot::Weapon1
    } else if cls.contains("life flask")
        || cls.contains("frasco de vida")
        || cls.contains("frascos de vida")
        || lower_name.contains("life flask")
        || lower_name.contains("frasco de vida")
        || lower_name.contains("frascos de vida")
    {
        GearSlot::LifeFlask
    } else if cls.contains("mana flask")
        || cls.contains("frasco de mana")
        || cls.contains("frascos de mana")
        || lower_name.contains("mana flask")
        || lower_name.contains("frasco de mana")
        || lower_name.contains("frascos de mana")
    {
        GearSlot::ManaFlask
    } else if cls.contains("jewel") || cls.contains("joia") {
        GearSlot::Jewel
    } else {
        GearSlot::Unknown
    }
}

/// Parses an official PoE 2 `Ctrl+C` / `Ctrl+Alt+C` item text block into an `EquippedItem`.
pub fn parse_poe2_clipboard_item(
    raw: &str,
    slot_override: Option<GearSlot>,
) -> Result<EquippedItem, ClipboardParseError> {
    if !is_poe_clipboard_item(raw) {
        return Err(ClipboardParseError::NotAPoeItem);
    }

    let normalized = raw.replace("\r\n", "\n");
    let sections: Vec<Vec<&str>> = normalized
        .split("--------")
        .map(|sec| {
            sec.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
        })
        .filter(|sec| !sec.is_empty())
        .collect();

    if sections.is_empty() {
        return Err(ClipboardParseError::NotAPoeItem);
    }

    let mut item_class = String::new();
    let mut rarity = ItemRarity::Unknown;
    let mut header_names: Vec<String> = Vec::new();

    for line in &sections[0] {
        if let Some(v) = line
            .strip_prefix("Item Class:")
            .or_else(|| line.strip_prefix("Classe do Item:"))
        {
            item_class = v.trim().to_string();
        } else if let Some(v) = line
            .strip_prefix("Rarity:")
            .or_else(|| line.strip_prefix("Raridade:"))
        {
            rarity = parse_rarity(v);
        } else {
            header_names.push((*line).to_string());
        }
    }

    let (name, base_type) = match header_names.len() {
        0 => ("Unknown Item".to_string(), item_class.clone()),
        1 => (header_names[0].clone(), header_names[0].clone()),
        _ => (header_names[0].clone(), header_names[1].clone()),
    };

    let mut item_level: Option<u32> = None;
    let mut quality: Option<u32> = None;
    let mut sockets: Option<String> = None;
    let mut requirements: Vec<String> = Vec::new();
    let mut implicits: Vec<String> = Vec::new();
    let mut explicits: Vec<String> = Vec::new();
    let mut runes_and_enchants: Vec<String> = Vec::new();

    let num_re = number_regex();

    for sec in sections.iter().skip(1) {
        let first = sec[0];

        // Item level section
        if first.starts_with("Item Level:") || first.starts_with("Nível do Item:") {
            if let Some(cap) = num_re.captures(first) {
                item_level = cap[1].parse::<u32>().ok();
            }
            continue;
        }

        // Sockets section
        if first.starts_with("Sockets:") || first.starts_with("Encaixes:") {
            sockets = Some(
                first
                    .split_once(':')
                    .map(|(_, v)| v.trim().to_string())
                    .unwrap_or_default(),
            );
            continue;
        }

        // Requirements section (multi-line or PoE 2 inline `Requires: Level 16, 28 Str` / `Requer: Nível 16, 28 For`)
        if first.starts_with("Requirements:")
            || first.starts_with("Requisitos:")
            || first.starts_with("Requires:")
            || first.starts_with("Requer:")
        {
            if let Some((_, rest)) = first.split_once(':') {
                let trimmed = rest.trim();
                if !trimmed.is_empty() {
                    requirements.push(trimmed.to_string());
                }
            }
            for l in sec.iter().skip(1) {
                requirements.push((*l).to_string());
            }
            continue;
        }

        // Skip flavor/corrupted/note-only sections
        if first.starts_with("Note:")
            || first.starts_with("Nota:")
            || first.starts_with("Place into")
            || first.starts_with("Coloque em")
        {
            continue;
        }

        // Extract Quality if inside stats section
        let mut is_base_stat_section = false;
        for l in sec {
            if l.starts_with("Quality:") || l.starts_with("Qualidade:") {
                if let Some(cap) = num_re.captures(l) {
                    quality = cap[1].parse::<u32>().ok();
                }
                is_base_stat_section = true;
            } else if l.starts_with("Physical Damage:")
                || l.starts_with("Dano Físico:")
                || l.starts_with("Armour:")
                || l.starts_with("Armadura:")
                || l.starts_with("Energy Shield:")
                || l.starts_with("Escudo de Energia:")
                || l.starts_with("Evasion Rating:")
                || l.starts_with("Evasão:")
                || l.starts_with("Critical Hit Chance:")
                || l.starts_with("Chance de Golpe Crítico:")
                || l.starts_with("Attacks per Second:")
                || l.starts_with("Ataques por Segundo:")
            {
                is_base_stat_section = true;
            }
        }
        if is_base_stat_section {
            continue;
        }

        // Classify mod lines (implicit, rune/enchant, or explicit)
        for l in sec {
            // Skip PoE 2 Ctrl+Alt+C metadata headers like `{ Prefix Modifier "..." }`
            if l.starts_with('{') && l.ends_with('}') {
                continue;
            }
            if l.ends_with("(implicit)") || l.ends_with("(implícito)") {
                implicits.push((*l).to_string());
            } else if l.ends_with("(rune)")
                || l.ends_with("(runa)")
                || l.ends_with("(enchant)")
                || l.ends_with("(encantamento)")
            {
                runes_and_enchants.push((*l).to_string());
            } else if *l != "Corrupted"
                && *l != "Corrompido"
                && *l != "Unidentified"
                && *l != "Não Identificado"
            {
                explicits.push((*l).to_string());
            }
        }
    }

    let slot = slot_override.unwrap_or_else(|| infer_slot_from_class(&item_class, &base_type));

    Ok(EquippedItem {
        slot,
        item_class,
        rarity,
        name,
        base_type,
        item_level,
        quality,
        sockets,
        requirements,
        implicits,
        explicits,
        runes_and_enchants,
        raw_text: Some(raw.to_string()),
        source: DataSource::Clipboard,
        captured_at: Utc::now(),
    })
}
