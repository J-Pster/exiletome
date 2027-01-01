use crate::models::{CapturedGem, CapturedStashItem, EquippedItem};
use crate::stash::{lookup_canonical_currency, lookup_canonical_rune, lookup_canonical_uncut_gem};

const ITEM_CLASS_PT_TO_EN: &[(&str, &str)] = &[
    ("varinhas", "Wands"),
    ("focos", "Foci"),
    ("talismãs", "Talismans"),
    ("talismas", "Talismans"),
    ("cajados", "Staves"),
    ("bastões", "Quarterstaves"),
    ("bastoes", "Quarterstaves"),
    ("bordões", "Quarterstaves"),
    ("bordoes", "Quarterstaves"),
    ("bestas", "Crossbows"),
    ("arcos", "Bows"),
    ("aljavas", "Quivers"),
    ("cetros", "Sceptres"),
    ("lanças", "Spears"),
    ("lancas", "Spears"),
    ("espadas de duas mãos", "Two Hand Swords"),
    ("espadas de duas maos", "Two Hand Swords"),
    ("machados de duas mãos", "Two Hand Axes"),
    ("machados de duas maos", "Two Hand Axes"),
    ("maças de duas mãos", "Two Hand Maces"),
    ("macas de duas maos", "Two Hand Maces"),
    ("espadas de uma mão", "One Hand Swords"),
    ("espadas de uma mao", "One Hand Swords"),
    ("machados de uma mão", "One Hand Axes"),
    ("machados de uma mao", "One Hand Axes"),
    ("maças de uma mão", "One Hand Maces"),
    ("macas de uma mao", "One Hand Maces"),
    ("adagas", "Daggers"),
    ("garras", "Claws"),
    ("manguais", "Flails"),
    ("escudos", "Shields"),
    ("broquéis", "Bucklers"),
    ("broqueis", "Bucklers"),
    ("elmos", "Helmets"),
    ("capacetes", "Helmets"),
    ("peitorais", "Body Armours"),
    ("armaduras corporais", "Body Armours"),
    ("luvas", "Gloves"),
    ("botas", "Boots"),
    ("amuletos", "Amulets"),
    ("anéis", "Rings"),
    ("aneis", "Rings"),
    ("cintos", "Belts"),
    ("patuás", "Charms"),
    ("patuas", "Charms"),
    ("frascos de vida", "Life Flasks"),
    ("frascos de mana", "Mana Flasks"),
    ("joias", "Jewels"),
    ("encaixáveis", "Socketables"),
    ("encaixaveis", "Socketables"),
    ("moeda empilhável", "Stackable Currency"),
    ("moeda empilhavel", "Stackable Currency"),
    ("gemas de habilidade brutas", "Uncut Skill Gems"),
    ("gemas de reforço brutas", "Uncut Support Gems"),
    ("gemas de reforco brutas", "Uncut Support Gems"),
    ("gemas espirituais brutas", "Uncut Spirit Gems"),
    ("gemas de espírito brutas", "Uncut Spirit Gems"),
    ("gemas de habilidade", "Skill Gems"),
    ("gemas de reforço", "Support Gems"),
    ("gemas de reforco", "Support Gems"),
    ("gemas espirituais", "Spirit Gems"),
    ("gemas de espírito", "Spirit Gems"),
    ("pedras de guia", "Waystones"),
    ("relíquias", "Relics"),
    ("reliquias", "Relics"),
];

const EXACT_PT_TO_EN: &[(&str, &str)] = &[
    // Common PoE 2 Uniques & Bases
    ("arrastilha", "Keelhaul"),
    ("cinto de linho", "Linen Belt"),
    ("cinto de couro grosso", "Heavy Belt"),
    ("cinto de couro cru", "Rawhide Belt"),
    ("cinto de placas", "Plate Belt"),
    ("cinto ornamentado", "Ornate Belt"),
    ("cinto largo", "Wide Belt"),
    ("cinto longo", "Long Belt"),
    ("cinto fino", "Fine Belt"),
    ("cinto utilitário", "Utility Belt"),
    ("cinto utilitario", "Utility Belt"),
    ("talismã de metamorfo", "Changeling Talisman"),
    ("talisma de metamorfo", "Changeling Talisman"),
    ("varinha de osso", "Bone Wand"),
    ("varinha harmônica", "Attuned Wand"),
    ("varinha harmonica", "Attuned Wand"),
    ("varinha sifão", "Siphoning Wand"),
    ("varinha sifao", "Siphoning Wand"),
    ("varinha volátil", "Volatile Wand"),
    ("varinha volatil", "Volatile Wand"),
    ("varinha murcha", "Withered Wand"),
    ("varinha seca", "Withered Wand"),
    ("varinha de galvano", "Galvanic Wand"),
    ("foco de galhas", "Twig Focus"),
    ("foco de cristal", "Crystal Focus"),
    ("foco entrelaçado", "Woven Focus"),
    ("foco entrelacado", "Woven Focus"),
    ("foco de penas", "Plumed Focus"),
    ("foco de vudu", "Voodoo Focus"),
    ("coroa de cultista", "Cultist Crown"),
    ("coroa de galhos", "Twig Circlet"),
    ("tiara de galhos", "Twig Circlet"),
    ("placas do saqueador", "Raider Plate"),
    ("luvas costuradas", "Stitched Gloves"),
    ("sandálias de palha", "Straw Sandals"),
    ("sandalias de palha", "Straw Sandals"),
    ("amuleto de jade", "Jade Amulet"),
    ("amuleto de âmbar", "Amber Amulet"),
    ("amuleto de ambar", "Amber Amulet"),
    ("amuleto de lápis", "Lapis Amulet"),
    ("amuleto de lapis", "Lapis Amulet"),
    ("amuleto carmesim", "Crimson Amulet"),
    ("amuleto solar", "Solar Amulet"),
    ("amuleto estelar", "Stellar Amulet"),
    ("amuleto de ouro", "Gold Amulet"),
    ("amuleto de sangue", "Bloodstone Amulet"),
    ("anel de rubi", "Ruby Ring"),
    ("anel de safira", "Sapphire Ring"),
    ("anel de topázio", "Topaz Ring"),
    ("anel de topazio", "Topaz Ring"),
    ("anel de ametista", "Amethyst Ring"),
    ("anel de ferro", "Iron Ring"),
    ("anel de ouro", "Gold Ring"),
    ("anel prismático", "Prismatic Ring"),
    ("anel prismatico", "Prismatic Ring"),
    ("anel de pérola", "Pearl Ring"),
    ("anel de perola", "Pearl Ring"),
    ("anel de esmeralda", "Emerald Ring"),
    ("anel de lazúli", "Lazuli Ring"),
    ("anel de lazuli", "Lazuli Ring"),
    ("safira", "Sapphire"),
    ("esmeralda", "Emerald"),
    ("rubi", "Ruby"),
    ("diamante", "Diamond"),
    // Common PoE 2 Skill / Spirit / Support Gems (PT-BR -> EN)
    ("emaranhar", "Entangle"),
    ("vinhas surradoras", "Thrashing Vines"),
    ("vinhas açoite", "Thrashing Vines"),
    ("vinhas acoite", "Thrashing Vines"),
    ("tempestade", "Thunderstorm"),
    ("vulnerabilidade", "Vulnerability"),
    ("vulcão", "Volcano"),
    ("vulcao", "Volcano"),
    ("bote", "Pounce"),
    ("enxame voraz", "Ravenous Swarm"),
    ("cargas intensificadas", "Heightened Charges"),
    ("crescimento acelerado", "Accelerated Growth"),
    ("área concentrada", "Concentrated Area"),
    ("area concentrada", "Concentrated Area"),
    ("efeito concentrado", "Concentrated Effect"),
    ("conjurador arcano", "Arcane Tempo"),
    ("ritmo arcano", "Arcane Tempo"),
    ("fúria lunar", "Lunar Assault"),
    ("furia lunar", "Lunar Assault"),
    ("salto feroz", "Pounce"),
    ("brutalidade", "Brutality"),
    ("frenesi", "Frenzy"),
    ("persistência", "Persistence"),
    ("persistencia", "Persistence"),
    ("inspiração", "Inspiration"),
    ("inspiracao", "Inspiration"),
    ("sobrecarga", "Overabundance"),
    ("maldição intensificada", "Heightened Curse"),
    ("maldicao intensificada", "Heightened Curse"),
];

const CHARM_PREFIX_PT_TO_EN: &[(&str, &str)] = &[
    ("patuá de safira", "Sapphire Charm"),
    ("patua de safira", "Sapphire Charm"),
    ("patuá de topázio", "Topaz Charm"),
    ("patua de topazio", "Topaz Charm"),
    ("patuá de rubi", "Ruby Charm"),
    ("patua de rubi", "Ruby Charm"),
    ("patuá de ametista", "Amethyst Charm"),
    ("patua de ametista", "Amethyst Charm"),
    ("patuá de pedra", "Stone Charm"),
    ("patua de pedra", "Stone Charm"),
    ("patuá de prata", "Silver Charm"),
    ("patua de prata", "Silver Charm"),
    ("patuá de descongelamento", "Thawing Charm"),
    ("patua de descongelamento", "Thawing Charm"),
    ("patuá de degelo", "Thawing Charm"),
    ("patua de degelo", "Thawing Charm"),
    ("patuá de aterramento", "Grounding Charm"),
    ("patua de aterramento", "Grounding Charm"),
    ("patuá de extinção", "Dousing Charm"),
    ("patua de extincao", "Dousing Charm"),
    ("patuá estancador", "Staunching Charm"),
    ("patua estancador", "Staunching Charm"),
    ("patuá de estancamento", "Staunching Charm"),
    ("patua de estancamento", "Staunching Charm"),
    ("patuá antídoto", "Antidote Charm"),
    ("patua antidoto", "Antidote Charm"),
    ("patuá dourado", "Golden Charm"),
    ("patua dourado", "Golden Charm"),
    ("patuá de ferro", "Iron Charm"),
    ("patua de ferro", "Iron Charm"),
];

const FLASK_TIER_PT_TO_EN: &[(&str, &str)] = &[
    ("frasco de vida menor", "Lesser Life Flask"),
    ("frasco de vida médio", "Medium Life Flask"),
    ("frasco de vida medio", "Medium Life Flask"),
    ("frasco de vida maior", "Greater Life Flask"),
    ("frasco de vida grandioso", "Grand Life Flask"),
    ("frasco de vida gigante", "Giant Life Flask"),
    ("frasco de vida colossal", "Colossal Life Flask"),
    ("frasco de vida gargantuesco", "Gargantuan Life Flask"),
    ("frasco de vida transcendente", "Transcendent Life Flask"),
    ("frasco de vida supremo", "Ultimate Life Flask"),
    ("frasco de mana menor", "Lesser Mana Flask"),
    ("frasco de mana médio", "Medium Mana Flask"),
    ("frasco de mana medio", "Medium Mana Flask"),
    ("frasco de mana maior", "Greater Mana Flask"),
    ("frasco de mana grandioso", "Grand Mana Flask"),
    ("frasco de mana gigante", "Giant Mana Flask"),
    ("frasco de mana colossal", "Colossal Mana Flask"),
    ("frasco de mana gargantuesco", "Gargantuan Mana Flask"),
    ("frasco de mana transcendente", "Transcendent Mana Flask"),
    ("frasco de mana supremo", "Ultimate Mana Flask"),
];

/// Translates a localized PoE 2 `item_class` to canonical English when recognized.
pub fn translate_item_class_to_en(item_class: &str) -> String {
    let trimmed = item_class.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_lowercase();
    for (pt, en) in ITEM_CLASS_PT_TO_EN {
        if lower == *pt {
            return (*en).to_string();
        }
    }
    trimmed.to_string()
}

/// Translates known PT-BR PoE 2 item names, base types, charms, flasks, currencies, runes,
/// and uncut gems into canonical English (matching PoE 2's `show_english_item_names=true`).
pub fn translate_game_name_to_en(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_lowercase();

    for (pt, en) in EXACT_PT_TO_EN {
        if lower == *pt {
            return Some((*en).to_string());
        }
    }
    for (pt_prefix, en) in CHARM_PREFIX_PT_TO_EN {
        if lower.starts_with(pt_prefix) {
            return Some((*en).to_string());
        }
    }
    for (pt_prefix, en) in FLASK_TIER_PT_TO_EN {
        if lower.starts_with(pt_prefix) {
            return Some((*en).to_string());
        }
    }
    if lower.starts_with("frasco de vida") {
        return Some("Life Flask".to_string());
    }
    if lower.starts_with("frasco de mana") {
        return Some("Mana Flask".to_string());
    }

    if let Some(rune) = lookup_canonical_rune(trimmed) {
        return Some(rune.canonical_en);
    }
    if let Some((canon, _, _)) = lookup_canonical_currency(trimmed) {
        if !canon.is_empty() {
            return Some(canon);
        }
    }
    if let Some((canon, _)) = lookup_canonical_uncut_gem(trimmed) {
        return Some(canon.to_string());
    }

    None
}

/// Returns the English display name for `name` when `english_game_names` is enabled and a
/// canonical translation is known; otherwise returns `name` unchanged.
pub fn display_name_for_english(name: &str, english_game_names: bool) -> String {
    if english_game_names {
        if let Some(en) = translate_game_name_to_en(name) {
            return en;
        }
    }
    name.to_string()
}

/// Canonicalizes an `EquippedItem`'s class, base type, and known Charm/Flask/Unique names to English
/// when `english_game_names` is enabled (preserving `raw_text` untouched).
pub fn canonicalize_equipped_item_to_english(item: &mut EquippedItem) {
    if !item.item_class.is_empty() {
        item.item_class = translate_item_class_to_en(&item.item_class);
    }
    if let Some(en_base) = translate_game_name_to_en(&item.base_type) {
        item.base_type = en_base;
    }
    if let Some(en_name) = translate_game_name_to_en(&item.name) {
        item.name = en_name;
    }
}

/// Canonicalizes a `CapturedStashItem`'s class, base type, and known game names to English
/// (preserving `raw_text` untouched).
pub fn canonicalize_stash_item_to_english(item: &mut CapturedStashItem) {
    if !item.item_class.is_empty() {
        item.item_class = translate_item_class_to_en(&item.item_class);
    }
    if let Some(en_base) = translate_game_name_to_en(&item.base_type) {
        item.base_type = en_base;
    }
    if let Some(en_name) = translate_game_name_to_en(&item.name) {
        item.name = en_name;
    }
}

/// Canonicalizes a `CapturedGem`'s class and known gem names to English (preserving `raw_text`).
pub fn canonicalize_gem_to_english(gem: &mut CapturedGem) {
    if !gem.item_class.is_empty() {
        gem.item_class = translate_item_class_to_en(&gem.item_class);
    }
    if let Some(en_name) = translate_game_name_to_en(&gem.name) {
        gem.name = en_name;
    }
}
