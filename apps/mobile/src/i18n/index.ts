import { Language, LocalizedTerm, LocalizedText } from '@/types/build';

export interface ResolvedTerm {
  primary: string;
  /** Canonical English subtitle shown below primary when language is not English. */
  subtitle: string | null;
}

export function resolveTerm(term: LocalizedTerm, lang: Language): ResolvedTerm {
  if (lang === 'en') {
    return { primary: term.en, subtitle: null };
  }
  const primary = term.pt;
  const subtitle = term.en.trim().toLowerCase() !== term.pt.trim().toLowerCase() ? term.en : null;
  return { primary, subtitle };
}

export function resolveText(text: LocalizedText, lang: Language): string {
  return lang === 'en' ? text.en : text.pt;
}

export const uiStrings = {
  en: {
    tabs: {
      build: 'Build',
      gems: 'Gems',
      tree: 'Oracle',
      gear: 'Gear',
      acts: 'Acts',
    },
    header: {
      activeBuild: 'Active Build',
      level: 'Lv.',
      act: 'Act',
      endgame: 'Endgame',
      switchLanguage: 'Language',
    },
    build: {
      progressTitle: 'Build Progress',
      levelLabel: 'Character Level',
      actLabel: 'Current Act',
      decreaseLevel: 'Decrease character level',
      increaseLevel: 'Increase character level',
      rotationTitle: 'Combat Rotation',
      skillsTitle: 'Active Skill Links',
      phaseFilter: {
        'act1-2': 'Act 1–2',
        'act3-4': 'Act 3–4',
        endgame: 'Endgame',
      },
      roleLabels: {
        clear: 'CLEAR',
        boss: 'BOSS',
        synergy: 'SYNERGY',
        curse: 'CURSE',
        spirit: 'SPIRIT',
        mobility: 'MOBILITY',
      },
      spiritUnit: 'Spirit',
      weaponSet: 'Weapon Set',
      supports: 'Supports',
      tapToTrack: 'Tap level to update',
      owned: 'Equipped',
      notOwned: 'Not Cut Yet',
      guidesTitle: 'Reference Guides',
      openExternal: 'Open guide',
      resetProgress: 'Reset progress',
      resetConfirmTitle: 'Reset tracked progress?',
      resetConfirmBody: 'This resets your checked skills, supports, ascendancy and campaign rewards.',
      cancel: 'Cancel',
      confirm: 'Reset',
    },
    gems: {
      title: 'Uncut Gem Oracle',
      subtitle: 'Pick the gem type and tier you just dropped to see what to cut or upgrade.',
      categories: {
        skill: 'Skill Gem',
        support: 'Support Gem',
        spirit: 'Spirit Gem',
      },
      tierLabel: 'Dropped Tier',
      recommendationHeader: 'Best Action Right Now',
      actionBadges: {
        CUT_NEW: 'CUT NEW GEM',
        UPGRADE_CORE: 'UPGRADE CORE SKILL',
        UPGRADE_SECONDARY: 'UPGRADE SYNERGY',
        SAVE_FOR_LATER: 'SAVE IN STASH',
      },
      markOwned: 'Mark Owned',
      ownedBadge: 'Owned',
      tierCatalog: 'All Build Gems at This Tier',
      noGemsAtTier: 'No new unlocks at this tier — use it to upgrade your core skills above.',
      requirements: 'Requirements',
      forSkill: 'Link to',
      caution: 'Watch out',
      verifiedNote: 'Tiers verified against PoE2DB (Support Tiers I–V).',
    },
    tree: {
      ascendancyTitle: 'Oracle Ascendancy Order',
      trialLabel: 'Trial',
      pointsLabel: 'pts',
      respecNote: 'You can respec Ascendancy & Passive points with Gold at The Hooded One anytime.',
      attributesTitle: 'Attributes (STR / DEX / INT)',
      priorityBadges: {
        high: 'PRIMARY',
        medium: 'SECONDARY',
        low: 'REQUIREMENTS ONLY',
      },
      passivesTitle: 'Passive Tree Priorities',
      searchInTree: 'Search in tree',
    },
    gear: {
      gearTitle: 'Gear Priorities by Slot',
      priorities: {
        critical: 'CRITICAL',
        high: 'HIGH',
        medium: 'MEDIUM',
      },
      runesLabel: 'Runes / Sockets',
      sourceLabel: 'Where to find',
      orbsTitle: 'Currency & Crafting Rules',
      verdicts: {
        spend: 'USE FREELY',
        selective: 'GOOD BASES ONLY',
        save: 'SAVE / TRADE',
      },
      salvageTitle: 'Salvage vs Disenchant vs Sell',
      salvageRules: [
        'Socketed or Quality (%) gear -> Salvage Bench for crafting orbs.',
        'Unused Rare (yellow) gear -> Disenchant at NPC for Regal Shards.',
        'Magic (blue) trash -> Sell for Gold when you need vendor upgrades or respecs.',
      ],
    },
    acts: {
      title: 'Campaign Rewards & Bosses',
      allActs: 'All',
      interlude: 'Interlude',
      passivePoints: 'Passive Pts',
      spiritTotal: 'Spirit',
      rewardsCompleted: 'Completed',
      rewardsSection: 'Permanent Rewards Checklist',
      bossesSection: 'Boss Tips',
      recommended: 'Recommended choice',
      consumeTip: 'Remember to use Books & Skulls from your inventory after picking them up.',
    },
  },
  'pt-BR': {
    tabs: {
      build: 'Build',
      gems: 'Gemas',
      tree: 'Oráculo',
      gear: 'Gear',
      acts: 'Atos',
    },
    header: {
      activeBuild: 'Build Ativa',
      level: 'Nv.',
      act: 'Ato',
      endgame: 'Endgame',
      switchLanguage: 'Idioma',
    },
    build: {
      progressTitle: 'Progresso da Build',
      levelLabel: 'Nível do Personagem',
      actLabel: 'Ato Atual',
      decreaseLevel: 'Diminuir nível do personagem',
      increaseLevel: 'Aumentar nível do personagem',
      rotationTitle: 'Rotação de Combate',
      skillsTitle: 'Habilidades e Suportes',
      phaseFilter: {
        'act1-2': 'Ato 1–2',
        'act3-4': 'Ato 3–4',
        endgame: 'Endgame',
      },
      roleLabels: {
        clear: 'LIMPEZA',
        boss: 'CHEFE',
        synergy: 'SINERGIA',
        curse: 'MALDIÇÃO',
        spirit: 'ESPÍRITO',
        mobility: 'MOBILIDADE',
      },
      spiritUnit: 'Espírito',
      weaponSet: 'Conjunto',
      supports: 'Suportes',
      tapToTrack: 'Toque no nível para atualizar',
      owned: 'Equipada',
      notOwned: 'Não cortada',
      guidesTitle: 'Guias de Referência',
      openExternal: 'Abrir guia',
      resetProgress: 'Resetar progresso',
      resetConfirmTitle: 'Resetar progresso salvo?',
      resetConfirmBody: 'Isso limpa suas marcações de gemas, suportes, Ascensão e recompensas dos atos.',
      cancel: 'Cancelar',
      confirm: 'Resetar',
    },
    gems: {
      title: 'Oráculo de Gemas Brutas',
      subtitle: 'Escolha o tipo e o nível da gema que dropou para ver exatamente o que cortar ou upar.',
      categories: {
        skill: 'Habilidade',
        support: 'Reforço',
        spirit: 'Espírito',
      },
      tierLabel: 'Nível da Gema',
      recommendationHeader: 'Melhor Ação Agora',
      actionBadges: {
        CUT_NEW: 'CORTAR NOVA GEMA',
        UPGRADE_CORE: 'UPAR SKILL PRINCIPAL',
        UPGRADE_SECONDARY: 'UPAR SINERGIA',
        SAVE_FOR_LATER: 'GUARDAR NO BAÚ',
      },
      markOwned: 'Marcar como Obtida',
      ownedBadge: 'Obtida',
      tierCatalog: 'Gemas da Build Neste Nível',
      noGemsAtTier: 'Sem novas skills neste tier — use para subir o nível das suas skills principais acima.',
      requirements: 'Requisitos',
      forSkill: 'Encaixar em',
      caution: 'Atenção',
      verifiedNote: 'Tiers verificados no PoE2DB (Reforços Tier I–V).',
    },
    tree: {
      ascendancyTitle: 'Ordem da Ascensão — Oráculo',
      trialLabel: 'Provação',
      pointsLabel: 'pts',
      respecNote: 'Você pode resetar pontos de Passiva e Ascensão com Ouro no Encapuzado quando quiser.',
      attributesTitle: 'Atributos (FOR / DES / INT)',
      priorityBadges: {
        high: 'PRIORIDADE',
        medium: 'SECUNDÁRIO',
        low: 'SÓ REQUISITO',
      },
      passivesTitle: 'Prioridades na Árvore',
      searchInTree: 'Buscar na árvore',
    },
    gear: {
      gearTitle: 'Prioridade de Equipamentos',
      priorities: {
        critical: 'CRÍTICO',
        high: 'ALTA',
        medium: 'MÉDIA',
      },
      runesLabel: 'Runas / Encaixes',
      sourceLabel: 'Onde conseguir',
      orbsTitle: 'Moedas e Regras de Craft',
      verdicts: {
        spend: 'USE SEM MEDO',
        selective: 'BASES BOAS',
        save: 'GUARDE / TRADE',
      },
      salvageTitle: 'Reciclar vs Desencantar vs Vender',
      salvageRules: [
        'Itens com Encaixe (socket) ou Qualidade (%) -> Bancada de Reciclagem para materiais de craft.',
        'Itens Raros (amarelos) inúteis -> Desencante no NPC para Fragmentos Reais.',
        'Itens Mágicos (azuis) fracos -> Venda por Ouro para comprar armas nos NPCs ou resetar árvore.',
      ],
    },
    acts: {
      title: 'Recompensas dos Atos e Chefes',
      allActs: 'Todos',
      interlude: 'Interl.',
      passivePoints: 'Pts Passiva',
      spiritTotal: 'Espírito',
      rewardsCompleted: 'Concluídas',
      rewardsSection: 'Checklist de Bônus Permanentes',
      bossesSection: 'Dicas de Chefes',
      recommended: 'Escolha recomendada',
      consumeTip: 'Lembre-se de usar os Livros e Crânios no inventário depois de pegá-los!',
    },
  },
} as const;

export function getUiStrings(lang: Language) {
  return uiStrings[lang];
}
