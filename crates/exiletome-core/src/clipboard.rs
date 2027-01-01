use crate::models::{
    CapturedGem, CapturedStashItem, DataSource, EquippedItem, GearSlot, ItemRarity,
};
use chrono::Utc;
use regex::Regex;
use std::sync::OnceLock;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ClipboardParseError {
    #[error("Clipboard text does not look like a Path of Exile 2 item export")]
    NotAPoeItem,
}

/// Universal parsed PoE 2 Ctrl+C capture covering Equipment, Gems, and all other items
/// (Currency, Runes, Soul Cores, Waystones, Tablets, Relics, Uncut Gems, etc.).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedClipboardEntry {
    Equipment(EquippedItem),
    Gem(CapturedGem),
    Other(CapturedStashItem),
}

fn number_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(\d+)").unwrap())
}

fn is_cannot_use_warning(line: &str) -> bool {
    let lower = line.trim().to_lowercase();
    lower.starts_with("you cannot use this item")
        || lower.starts_with("você não pode usar este item")
        || lower.starts_with("voce nao pode usar este item")
}

fn is_stack_size_line(line: &str) -> bool {
    let Some((label, _)) = line.split_once(':') else {
        return false;
    };
    let normalized: String = label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    matches!(
        normalized.as_str(),
        "stack size" | "tamanho da pilha" | "pilha"
    )
}

fn split_poe_sections(raw: &str) -> (bool, Vec<Vec<&str>>) {
    let mut saw_separator = false;
    let mut sections: Vec<Vec<&str>> = Vec::new();
    let mut current: Vec<&str> = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed == "--------" {
            saw_separator = true;
            if !current.is_empty() {
                sections.push(std::mem::take(&mut current));
            }
        } else if !trimmed.is_empty() {
            current.push(trimmed);
        }
    }
    if !current.is_empty() {
        sections.push(current);
    }

    (saw_separator, sections)
}

fn is_poe_header_line(line: &str) -> bool {
    line.starts_with("Item Class:")
        || line.starts_with("Classe do Item:")
        || line.starts_with("Rarity:")
        || line.starts_with("Raridade:")
}

struct ParsedClipboardHeader {
    item_class: String,
    rarity: ItemRarity,
    header_names: Vec<String>,
    body_start_idx: usize,
}

fn parse_clipboard_header(
    sections: &[Vec<&str>],
) -> Result<ParsedClipboardHeader, ClipboardParseError> {
    if sections.is_empty() {
        return Err(ClipboardParseError::NotAPoeItem);
    }

    let mut item_class = String::new();
    let mut rarity = ItemRarity::Unknown;
    let mut header_names: Vec<String> = Vec::new();
    let mut saw_unusable_warning = false;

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
        } else if is_cannot_use_warning(line) {
            saw_unusable_warning = true;
        } else {
            header_names.push((*line).to_string());
        }
    }

    // PoE 2 inserts `"You cannot use this item. Its stats will be ignored"` in section 0 and places
    // the item's header/name block in section 1. Pull them cleanly without leaking into mods/explicits.
    let mut body_start_idx = 1usize;
    if saw_unusable_warning && header_names.is_empty() && sections.len() > 1 {
        for line in &sections[1] {
            if let Some(v) = line
                .strip_prefix("Item Class:")
                .or_else(|| line.strip_prefix("Classe do Item:"))
            {
                if item_class.is_empty() {
                    item_class = v.trim().to_string();
                }
            } else if let Some(v) = line
                .strip_prefix("Rarity:")
                .or_else(|| line.strip_prefix("Raridade:"))
            {
                if rarity == ItemRarity::Unknown {
                    rarity = parse_rarity(v);
                }
            } else if !is_cannot_use_warning(line) {
                header_names.push((*line).to_string());
            }
        }
        body_start_idx = 2;
    }

    if item_class.is_empty() && rarity == ItemRarity::Unknown {
        return Err(ClipboardParseError::NotAPoeItem);
    }

    Ok(ParsedClipboardHeader {
        item_class,
        rarity,
        header_names,
        body_start_idx,
    })
}

/// Quick check whether arbitrary clipboard text is an official PoE 2 Ctrl+C item or gem export
/// (supports both English and Portuguese game clients).
pub fn is_poe_clipboard_item(text: &str) -> bool {
    let (saw_separator, sections) = split_poe_sections(text);
    if !saw_separator || sections.is_empty() {
        return false;
    }
    if sections[0].iter().any(|l| is_poe_header_line(l)) {
        return true;
    }
    if sections[0].iter().any(|l| is_cannot_use_warning(l)) {
        if let Some(sec1) = sections.get(1) {
            return sec1.iter().any(|l| is_poe_header_line(l));
        }
    }
    false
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

fn is_gem_class(item_class: &str, name: &str, rarity: &ItemRarity) -> bool {
    if matches!(rarity, ItemRarity::Gem) {
        return true;
    }
    let cls = item_class.to_lowercase();
    let lower_name = name.to_lowercase();
    cls.contains("skill gem")
        || cls.contains("support gem")
        || cls.contains("spirit gem")
        || cls.contains("uncut")
        || cls.contains("gema")
        || lower_name.contains("uncut skill gem")
        || lower_name.contains("uncut support gem")
        || lower_name.contains("uncut spirit gem")
        || lower_name.contains("gema bruta")
        || lower_name.contains("gema de reforço bruta")
        || lower_name.contains("gema espiritual bruta")
}

fn has_whole_word(text: &str, words: &[&str]) -> bool {
    text.split(|c: char| !c.is_alphabetic())
        .any(|w| words.contains(&w))
}

pub(crate) fn infer_gem_kind(item_class: &str, name: &str) -> &'static str {
    let cls = item_class.to_lowercase();
    let lower_name = name.to_lowercase();
    let is_uncut = cls.contains("uncut")
        || lower_name.contains("uncut")
        || cls.contains("não lapidada")
        || cls.contains("nao lapidada")
        || lower_name.contains("não lapidada")
        || lower_name.contains("nao lapidada")
        || has_whole_word(&cls, &["bruta", "brutas"])
        || has_whole_word(&lower_name, &["bruta", "brutas"]);
    if is_uncut {
        "uncut"
    } else if cls.contains("support")
        || cls.contains("suporte")
        || cls.contains("reforço")
        || cls.contains("reforco")
    {
        "support"
    } else if cls.contains("spirit")
        || cls.contains("espírito")
        || cls.contains("espirito")
        || cls.contains("espiritual")
        || cls.contains("espirituais")
    {
        "spirit"
    } else if cls.contains("skill") || cls.contains("habilidade") || cls.contains("gema") {
        "active"
    } else {
        "unknown"
    }
}

fn infer_stash_category(item_class: &str, rarity: &ItemRarity, slot: &GearSlot) -> &'static str {
    if matches!(rarity, ItemRarity::Gem) {
        return "gem";
    }
    let cls = item_class.to_lowercase();
    if cls.contains("waystone")
        || cls.contains("pedra de guia")
        || cls.contains("tablet")
        || cls.contains("tábua")
        || cls.contains("tabua")
    {
        "waystone"
    } else if cls.contains("rune")
        || cls.contains("runa")
        || cls.contains("soul core")
        || cls.contains("núcleo de alma")
        || cls.contains("nucleo de alma")
        || cls.contains("socketable")
        || cls.contains("encaixável")
    {
        "rune"
    } else if cls.contains("relic") || cls.contains("relíquia") || cls.contains("reliquia") {
        "relic"
    } else if matches!(rarity, ItemRarity::Currency)
        || cls.contains("currency")
        || cls.contains("moeda")
        || cls.contains("omen")
        || cls.contains("presságio")
        || cls.contains("catalyst")
        || cls.contains("catalisador")
        || cls.contains("distilled")
        || cls.contains("destilado")
        || cls.contains("essence")
        || cls.contains("essência")
    {
        "currency"
    } else if *slot != GearSlot::Unknown {
        "equipment"
    } else {
        "other"
    }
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
    } else if cls.contains("talisman") || cls.contains("talismã") || cls.contains("talisma") {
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
        || cls.contains("maca")
        || cls.contains("spear")
        || cls.contains("lança")
        || cls.contains("lanca")
        || cls.contains("quarterstaff")
        || cls.contains("bastão")
        || cls.contains("bastões")
        || cls.contains("bastoes")
        || cls.contains("bordão")
        || cls.contains("bordões")
        || cls.contains("bordoes")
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

fn make_entry_id(prefix: &str, name: &str) -> String {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(36)
        .collect();
    let rand_suffix: u32 = rand::random();
    if slug.is_empty() {
        format!("{prefix}-{rand_suffix:08x}")
    } else {
        format!("{prefix}-{slug}-{rand_suffix:08x}")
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
    let (saw_separator, sections) = split_poe_sections(&normalized);
    if !saw_separator || sections.is_empty() {
        return Err(ClipboardParseError::NotAPoeItem);
    }

    let ParsedClipboardHeader {
        item_class,
        rarity,
        header_names,
        body_start_idx,
    } = parse_clipboard_header(&sections)?;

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

    for sec in sections.iter().skip(body_start_idx) {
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
        if is_base_stat_section && !matches!(rarity, ItemRarity::Currency | ItemRarity::Gem) {
            continue;
        }

        // Classify mod lines (implicit, rune/enchant, or explicit)
        for l in sec {
            // Skip PoE 2 Ctrl+Alt+C metadata headers like `{ Prefix Modifier "..." }`
            if l.starts_with('{') && l.ends_with('}') {
                continue;
            }
            if is_stack_size_line(l) {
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
                && !is_cannot_use_warning(l)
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

/// Parses a PoE 2 Skill / Spirit / Support / Uncut Gem exported via `Ctrl+C` (EN or PT-BR).
pub fn parse_poe2_clipboard_gem(raw: &str) -> Result<CapturedGem, ClipboardParseError> {
    if !is_poe_clipboard_item(raw) {
        return Err(ClipboardParseError::NotAPoeItem);
    }
    let item = parse_poe2_clipboard_item(raw, None)?;
    if !is_gem_class(&item.item_class, &item.name, &item.rarity) {
        return Err(ClipboardParseError::NotAPoeItem);
    }

    let normalized = raw.replace("\r\n", "\n");
    let (saw_separator, sections) = split_poe_sections(&normalized);
    if !saw_separator || sections.is_empty() {
        return Err(ClipboardParseError::NotAPoeItem);
    }
    let header = parse_clipboard_header(&sections)?;
    let body_start_idx = header.body_start_idx;

    let num_re = number_regex();
    let mut level: Option<u32> = None;
    let mut quality: Option<u32> = item.quality;
    let mut tags: Vec<String> = Vec::new();
    let mut cost: Option<String> = None;
    let mut cast_time: Option<String> = None;
    let mut mods: Vec<String> = Vec::new();

    for (sec_idx, sec) in sections.iter().enumerate().skip(body_start_idx) {
        let first = sec[0];
        if first.starts_with("Requirements:")
            || first.starts_with("Requisitos:")
            || first.starts_with("Requires:")
            || first.starts_with("Requer:")
            || first.starts_with("Place into")
            || first.starts_with("Coloque em")
            || first.starts_with("Right click")
            || first.starts_with("Clique com o botão direito")
        {
            continue;
        }

        // First body section on PoE 2 gems usually contains comma-separated tags + Level + Cost + Cast Time
        let mut is_meta_sec = false;
        for (line_idx, l) in sec.iter().enumerate() {
            if is_cannot_use_warning(l) || is_stack_size_line(l) {
                continue;
            }
            if l.starts_with("Level:") || l.starts_with("Nível:") {
                if let Some(cap) = num_re.captures(l) {
                    level = cap[1].parse::<u32>().ok();
                }
                is_meta_sec = true;
            } else if l.starts_with("Quality:") || l.starts_with("Qualidade:") {
                if let Some(cap) = num_re.captures(l) {
                    quality = cap[1].parse::<u32>().ok();
                }
                is_meta_sec = true;
            } else if l.starts_with("Cost:")
                || l.starts_with("Custo:")
                || l.starts_with("Mana Cost:")
                || l.starts_with("Custo de Mana:")
                || l.starts_with("Reservation:")
                || l.starts_with("Reserva:")
                || l.starts_with("Cost Multiplier:")
                || l.starts_with("Multiplicador de Custo:")
            {
                cost = Some((*l).to_string());
                is_meta_sec = true;
            } else if l.starts_with("Cast Time:") || l.starts_with("Tempo de Conjuração:") {
                cast_time = Some((*l).to_string());
                is_meta_sec = true;
            } else if sec_idx == body_start_idx
                && line_idx == 0
                && l.contains(',')
                && !l.contains(':')
            {
                tags = l
                    .split(',')
                    .map(|t| t.trim().to_string())
                    .filter(|t| !t.is_empty())
                    .collect();
                is_meta_sec = true;
            } else if !is_meta_sec && !(l.starts_with('{') && l.ends_with('}')) {
                mods.push((*l).to_string());
            }
        }
    }

    // Also inspect name for `(Level N)` / `(Nível N)` on Uncut Gems
    if level.is_none() {
        if let Some(cap) = num_re.captures(&item.name) {
            level = cap[1].parse::<u32>().ok();
        }
    }

    let kind = infer_gem_kind(&item.item_class, &item.name).to_string();
    Ok(CapturedGem {
        id: make_entry_id("gem", &item.name),
        name: item.name,
        kind,
        item_class: item.item_class,
        level,
        quality,
        tags,
        cost,
        cast_time,
        requirements: item.requirements,
        mods,
        raw_text: Some(raw.to_string()),
        source: DataSource::Clipboard,
        captured_at: Utc::now(),
    })
}

/// Universal PoE 2 `Ctrl+C` parser: classifies any copied PoE 2 entity into Equipment, Gem, or Other
/// (Currency, Runes, Soul Cores, Waystones, Tablets, Relics, etc.) without dropping anything.
pub fn parse_poe2_clipboard_any(
    raw: &str,
    slot_override: Option<GearSlot>,
) -> Result<ParsedClipboardEntry, ClipboardParseError> {
    let mut item = parse_poe2_clipboard_item(raw, slot_override)?;

    if is_gem_class(&item.item_class, &item.name, &item.rarity) {
        if let Ok(gem) = parse_poe2_clipboard_gem(raw) {
            return Ok(ParsedClipboardEntry::Gem(gem));
        }
    }

    if is_equippable_item(&item) {
        return Ok(ParsedClipboardEntry::Equipment(item));
    }

    if matches!(item.rarity, ItemRarity::Currency | ItemRarity::Gem) {
        item.slot = GearSlot::Unknown;
    }

    let category = infer_stash_category(&item.item_class, &item.rarity, &item.slot).to_string();
    let stash_item = CapturedStashItem {
        id: make_entry_id(&category, &item.name),
        category,
        slot: item.slot,
        item_class: item.item_class,
        rarity: item.rarity,
        name: item.name,
        base_type: item.base_type,
        item_level: item.item_level,
        quality: item.quality,
        sockets: item.sockets,
        requirements: item.requirements,
        implicits: item.implicits,
        explicits: item.explicits,
        runes_and_enchants: item.runes_and_enchants,
        raw_text: item.raw_text,
        source: DataSource::Clipboard,
        captured_at: item.captured_at,
    };
    Ok(ParsedClipboardEntry::Other(stash_item))
}
