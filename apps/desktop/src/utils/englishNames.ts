import { EquippedItem, Language, PassiveRecommendation } from '../types';

const ITEM_CLASS_PT_TO_EN: Record<string, string> = {
  varinhas: 'Wands',
  focos: 'Foci',
  talismãs: 'Talismans',
  talismas: 'Talismans',
  cajados: 'Staves',
  bastões: 'Quarterstaves',
  bastoes: 'Quarterstaves',
  bordões: 'Quarterstaves',
  bordoes: 'Quarterstaves',
  bestas: 'Crossbows',
  arcos: 'Bows',
  aljavas: 'Quivers',
  cetros: 'Sceptres',
  lanças: 'Spears',
  lancas: 'Spears',
  'espadas de duas mãos': 'Two Hand Swords',
  'espadas de duas maos': 'Two Hand Swords',
  'machados de duas mãos': 'Two Hand Axes',
  'machados de duas maos': 'Two Hand Axes',
  'maças de duas mãos': 'Two Hand Maces',
  'macas de duas maos': 'Two Hand Maces',
  'espadas de uma mão': 'One Hand Swords',
  'espadas de uma mao': 'One Hand Swords',
  'machados de uma mão': 'One Hand Axes',
  'machados de uma mao': 'One Hand Axes',
  'maças de uma mão': 'One Hand Maces',
  'macas de uma mao': 'One Hand Maces',
  adagas: 'Daggers',
  garras: 'Claws',
  manguais: 'Flails',
  escudos: 'Shields',
  broquéis: 'Bucklers',
  broqueis: 'Bucklers',
  elmos: 'Helmets',
  capacetes: 'Helmets',
  peitorais: 'Body Armours',
  'armaduras corporais': 'Body Armours',
  luvas: 'Gloves',
  botas: 'Boots',
  amuletos: 'Amulets',
  anéis: 'Rings',
  aneis: 'Rings',
  cintos: 'Belts',
  patuás: 'Charms',
  patuas: 'Charms',
  'frascos de vida': 'Life Flasks',
  'frascos de mana': 'Mana Flasks',
  joias: 'Jewels',
  encaixáveis: 'Socketables',
  encaixaveis: 'Socketables',
  'moeda empilhável': 'Stackable Currency',
  'moeda empilhavel': 'Stackable Currency',
  'gemas de habilidade brutas': 'Uncut Skill Gems',
  'gemas de reforço brutas': 'Uncut Support Gems',
  'gemas de reforco brutas': 'Uncut Support Gems',
  'gemas espirituais brutas': 'Uncut Spirit Gems',
  'gemas de espírito brutas': 'Uncut Spirit Gems',
  'gemas de habilidade': 'Skill Gems',
  'gemas de reforço': 'Support Gems',
  'gemas de reforco': 'Support Gems',
  'gemas espirituais': 'Spirit Gems',
  'gemas de espírito': 'Spirit Gems',
  'pedras de guia': 'Waystones',
  relíquias: 'Relics',
  reliquias: 'Relics',
};

const EXACT_PT_TO_EN: Record<string, string> = {
  arrastilha: 'Keelhaul',
  'cinto de linho': 'Linen Belt',
  'cinto de couro grosso': 'Heavy Belt',
  'cinto de couro cru': 'Rawhide Belt',
  'cinto de placas': 'Plate Belt',
  'cinto ornamentado': 'Ornate Belt',
  'cinto largo': 'Wide Belt',
  'cinto longo': 'Long Belt',
  'cinto fino': 'Fine Belt',
  'cinto utilitário': 'Utility Belt',
  'cinto utilitario': 'Utility Belt',
  'talismã de metamorfo': 'Changeling Talisman',
  'talisma de metamorfo': 'Changeling Talisman',
  'varinha de osso': 'Bone Wand',
  'varinha harmônica': 'Attuned Wand',
  'varinha harmonica': 'Attuned Wand',
  'varinha sifão': 'Siphoning Wand',
  'varinha sifao': 'Siphoning Wand',
  'varinha volátil': 'Volatile Wand',
  'varinha volatil': 'Volatile Wand',
  'varinha murcha': 'Withered Wand',
  'varinha seca': 'Withered Wand',
  'varinha de galvano': 'Galvanic Wand',
  'foco de galhas': 'Twig Focus',
  'foco de cristal': 'Crystal Focus',
  'foco entrelaçado': 'Woven Focus',
  'foco entrelacado': 'Woven Focus',
  'foco de penas': 'Plumed Focus',
  'foco de vudu': 'Voodoo Focus',
  'coroa de cultista': 'Cultist Crown',
  'coroa de galhos': 'Twig Circlet',
  'tiara de galhos': 'Twig Circlet',
  'placas do saqueador': 'Raider Plate',
  'luvas costuradas': 'Stitched Gloves',
  'sandálias de palha': 'Straw Sandals',
  'sandalias de palha': 'Straw Sandals',
  'amuleto de jade': 'Jade Amulet',
  'amuleto de âmbar': 'Amber Amulet',
  'amuleto de ambar': 'Amber Amulet',
  'amuleto de lápis': 'Lapis Amulet',
  'amuleto de lapis': 'Lapis Amulet',
  'amuleto carmesim': 'Crimson Amulet',
  'amuleto solar': 'Solar Amulet',
  'amuleto estelar': 'Stellar Amulet',
  'amuleto de ouro': 'Gold Amulet',
  'amuleto de sangue': 'Bloodstone Amulet',
  'anel de rubi': 'Ruby Ring',
  'anel de safira': 'Sapphire Ring',
  'anel de topázio': 'Topaz Ring',
  'anel de topazio': 'Topaz Ring',
  'anel de ametista': 'Amethyst Ring',
  'anel de ferro': 'Iron Ring',
  'anel de ouro': 'Gold Ring',
  'anel prismático': 'Prismatic Ring',
  'anel prismatico': 'Prismatic Ring',
  'anel de pérola': 'Pearl Ring',
  'anel de perola': 'Pearl Ring',
  'anel de esmeralda': 'Emerald Ring',
  'anel de lazúli': 'Lazuli Ring',
  'anel de lazuli': 'Lazuli Ring',
  safira: 'Sapphire',
  esmeralda: 'Emerald',
  rubi: 'Ruby',
  diamante: 'Diamond',
  // Common PoE 2 Gems & Runes/Orbs
  emaranhar: 'Entangle',
  'vinhas surradoras': 'Thrashing Vines',
  'vinhas açoite': 'Thrashing Vines',
  'vinhas acoite': 'Thrashing Vines',
  tempestade: 'Thunderstorm',
  vulnerabilidade: 'Vulnerability',
  vulcão: 'Volcano',
  vulcao: 'Volcano',
  bote: 'Pounce',
  'enxame voraz': 'Ravenous Swarm',
  'cargas intensificadas': 'Heightened Charges',
  'crescimento acelerado': 'Accelerated Growth',
  'área concentrada': 'Concentrated Area',
  'area concentrada': 'Concentrated Area',
  brutalidade: 'Brutality',
  frenesi: 'Frenzy',
  persistência: 'Persistence',
  persistencia: 'Persistence',
  inspiração: 'Inspiration',
  inspiracao: 'Inspiration',
  sobrecarga: 'Overabundance',
  'maldição intensificada': 'Heightened Curse',
  'maldicao intensificada': 'Heightened Curse',
  'runa da tempestade': 'Storm Rune',
  'runa do deserto': 'Desert Rune',
  'runa glacial': 'Glacial Rune',
  'runa corporal': 'Body Rune',
  'runa mental': 'Mind Rune',
  'runa de ferro': 'Iron Rune',
  'orbe exaltado': 'Exalted Orb',
  'orbe régio': 'Regal Orb',
  'orbe regio': 'Regal Orb',
  'orbe da alquimia': 'Orb of Alchemy',
  'orbe do artífice': "Artificer's Orb",
  'orbe do artifice': "Artificer's Orb",
  'orbe do caos': 'Chaos Orb',
  'orbe divino': 'Divine Orb',
  'orbe vaal': 'Vaal Orb',
};

const CHARM_PREFIX_PT_TO_EN: Array<[string, string]> = [
  ['patuá de safira', 'Sapphire Charm'],
  ['patua de safira', 'Sapphire Charm'],
  ['patuá de topázio', 'Topaz Charm'],
  ['patua de topazio', 'Topaz Charm'],
  ['patuá de rubi', 'Ruby Charm'],
  ['patua de rubi', 'Ruby Charm'],
  ['patuá de ametista', 'Amethyst Charm'],
  ['patua de ametista', 'Amethyst Charm'],
  ['patuá de pedra', 'Stone Charm'],
  ['patua de pedra', 'Stone Charm'],
  ['patuá de prata', 'Silver Charm'],
  ['patua de prata', 'Silver Charm'],
  ['patuá de descongelamento', 'Thawing Charm'],
  ['patua de descongelamento', 'Thawing Charm'],
  ['patuá de degelo', 'Thawing Charm'],
  ['patua de degelo', 'Thawing Charm'],
  ['patuá de aterramento', 'Grounding Charm'],
  ['patua de aterramento', 'Grounding Charm'],
  ['patuá de extinção', 'Dousing Charm'],
  ['patua de extincao', 'Dousing Charm'],
  ['patuá estancador', 'Staunching Charm'],
  ['patua estancador', 'Staunching Charm'],
  ['patuá de estancamento', 'Staunching Charm'],
  ['patua de estancamento', 'Staunching Charm'],
  ['patuá antídoto', 'Antidote Charm'],
  ['patua antidoto', 'Antidote Charm'],
  ['patuá dourado', 'Golden Charm'],
  ['patua dourado', 'Golden Charm'],
  ['patuá de ferro', 'Iron Charm'],
  ['patua de ferro', 'Iron Charm'],
];

const FLASK_PREFIX_PT_TO_EN: Array<[string, string]> = [
  ['frasco de vida menor', 'Lesser Life Flask'],
  ['frasco de vida médio', 'Medium Life Flask'],
  ['frasco de vida medio', 'Medium Life Flask'],
  ['frasco de vida maior', 'Greater Life Flask'],
  ['frasco de vida grandioso', 'Grand Life Flask'],
  ['frasco de vida gigante', 'Giant Life Flask'],
  ['frasco de vida colossal', 'Colossal Life Flask'],
  ['frasco de vida gargantuesco', 'Gargantuan Life Flask'],
  ['frasco de vida transcendente', 'Transcendent Life Flask'],
  ['frasco de vida supremo', 'Ultimate Life Flask'],
  ['frasco de mana menor', 'Lesser Mana Flask'],
  ['frasco de mana médio', 'Medium Mana Flask'],
  ['frasco de mana medio', 'Medium Mana Flask'],
  ['frasco de mana maior', 'Greater Mana Flask'],
  ['frasco de mana grandioso', 'Grand Mana Flask'],
  ['frasco de mana gigante', 'Giant Mana Flask'],
  ['frasco de mana colossal', 'Colossal Mana Flask'],
  ['frasco de mana gargantuesco', 'Gargantuan Mana Flask'],
  ['frasco de mana transcendente', 'Transcendent Mana Flask'],
  ['frasco de mana supremo', 'Ultimate Mana Flask'],
];

export function displayItemClass(itemClass: string, englishEnabled: boolean): string {
  const trimmed = (itemClass ?? '').trim();
  if (!trimmed || !englishEnabled) return trimmed;
  return ITEM_CLASS_PT_TO_EN[trimmed.toLowerCase()] ?? trimmed;
}

export function displayGameName(name: string, englishEnabled: boolean): string {
  const trimmed = (name ?? '').trim();
  if (!trimmed || !englishEnabled) return trimmed;
  const lower = trimmed.toLowerCase();
  const exact = EXACT_PT_TO_EN[lower];
  if (exact) return exact;
  for (const [prefix, en] of CHARM_PREFIX_PT_TO_EN) {
    if (lower.startsWith(prefix)) return en;
  }
  for (const [prefix, en] of FLASK_PREFIX_PT_TO_EN) {
    if (lower.startsWith(prefix)) return en;
  }
  if (lower.startsWith('frasco de vida')) return 'Life Flask';
  if (lower.startsWith('frasco de mana')) return 'Mana Flask';
  if (lower.includes('gema de habilidade bruta') || lower.includes('gema bruta')) {
    return 'Uncut Skill Gem';
  }
  if (lower.includes('gema de reforço bruta') || lower.includes('gema de suporte bruta')) {
    return 'Uncut Support Gem';
  }
  if (lower.includes('gema espiritual bruta') || lower.includes('gema de espírito bruta')) {
    return 'Uncut Spirit Gem';
  }
  return trimmed;
}

/**
 * Returns clean display title + optional English base subtitle for an equipped or evaluated item.
 */
export function displayItemTitles(
  item: Pick<EquippedItem, 'name' | 'base_type' | 'item_class' | 'rarity'>,
  englishEnabled: boolean,
): { title: string; base: string } {
  const enName = displayGameName(item.name, englishEnabled);
  const enBase = displayGameName(item.base_type || item.item_class || '', englishEnabled);
  if (
    englishEnabled &&
    (item.rarity === 'Magic' || item.rarity === 'Normal') &&
    enBase &&
    enBase !== item.base_type &&
    enName === item.name
  ) {
    return { title: enBase, base: '' };
  }
  return {
    title: enName || enBase,
    base: enBase && enBase.toLowerCase() !== enName.toLowerCase() ? enBase : '',
  };
}

export function displayPassiveName(
  rec: Pick<PassiveRecommendation, 'name_en' | 'name_pt'>,
  lang: Language,
  englishEnabled: boolean,
): string {
  if (englishEnabled || lang === 'en') {
    return rec.name_en || rec.name_pt;
  }
  return rec.name_pt || rec.name_en;
}
