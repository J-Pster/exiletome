import { BuildDefinition } from '@/types/build';

export const plantOracleDruidBuild: BuildDefinition = {
  id: 'plant-oracle-druid',
  name: {
    en: 'Plant Oracle Druid',
    pt: 'Druida Oráculo de Plantas',
  },
  baseClass: {
    en: 'Druid',
    pt: 'Druida',
  },
  ascendancy: {
    en: 'Oracle',
    pt: 'Oráculo',
  },
  archetype: {
    en: 'Physical Plant Spell Caster · Overgrown Explosions · Crit Endgame',
    pt: 'Mago de Plantas Físicas · Explosões Crescidas · Crítico no Endgame',
  },
  patchTag: 'PoE 2 · 0.4+',
  difficulty: 'beginner',
  summary: {
    en: 'Screen-wide slows with Entangle, watered by Thunderstorm to trigger Accelerated Growth flower explosions, melted on bosses with Thrashing Vines + Vulnerability.',
    pt: 'Limpa a tela inteira com lentidão do Emaranhar, regado pela Tempestade Relampejante para explodir flores de Crescimento Acelerado, e derrete chefes com Vinhas Surradoras + Vulnerabilidade.',
  },

  skills: [
    {
      id: 'entangle',
      name: { en: 'Entangle', pt: 'Emaranhar' },
      category: 'skill',
      unlockTier: 1,
      keepUpgrading: true,
      phases: ['act1-2', 'act3-4', 'endgame'],
      weaponSet: 'I',
      attribute: 'str-int',
      role: 'clear',
      reqNote: {
        en: 'Lv. 5: Char 14 (17 STR/INT) · Lv. 6: Char 18 (20 STR/INT) · Lv. 7: Char 22 (24 STR/INT)',
        pt: 'Nv. 5: Pers. 14 (17 FOR/INT) · Nv. 6: Pers. 18 (20 FOR/INT) · Nv. 7: Pers. 22 (24 FOR/INT)',
      },
      description: {
        en: 'Core clearing and crowd-control physical plant spell. Always keep at your highest usable gem level.',
        pt: 'Magia física de planta principal para limpar mapas e aplicar lentidão. Mantenha sempre no maior nível que conseguir equipar.',
      },
      recommendedSupportIds: [
        'accelerated-growth',
        'zenith-1',
        'zenith-2',
        'considered-casting',
        'rapid-casting-1',
        'brutality-2',
      ],
    },
    {
      id: 'thunderstorm',
      name: { en: 'Thunderstorm', pt: 'Tempestade Relampejante' },
      category: 'skill',
      unlockTier: 5,
      keepUpgrading: true,
      phases: ['act1-2', 'act3-4', 'endgame'],
      weaponSet: 'I',
      attribute: 'str-int',
      role: 'synergy',
      reqNote: {
        en: 'Unlocks at Tier 5 (Primal). Cast directly on top of Entangle / Thrashing Vines to Overgrow them.',
        pt: 'Libera no Tier 5 (Primal). Conjure em cima do Emaranhar / Vinhas Surradoras para regar e explodir as plantas.',
      },
      description: {
        en: 'Waters your active plants to trigger Overgrown flower explosions. Automated via Cast on Critical in Endgame.',
        pt: 'Rega suas plantas ativas para ativar explosões de Crescimento Acelerado. Automatizada com Conjurar no Crítico no Endgame.',
      },
      recommendedSupportIds: [
        'prolonged-duration-1',
        'prolonged-duration-2',
        'magnified-area-1',
        'rapid-casting-1',
      ],
    },
    {
      id: 'vulnerability',
      name: { en: 'Vulnerability', pt: 'Vulnerabilidade' },
      category: 'skill',
      unlockTier: 7,
      keepUpgrading: true,
      phases: ['act1-2', 'act3-4', 'endgame'],
      weaponSet: 'I',
      attribute: 'int',
      role: 'curse',
      reqNote: {
        en: 'Unlocks at Tier 7 (Occult). Requires Lv. 22 & 41 INT. Only cast on rares and bosses.',
        pt: 'Libera no Tier 7 (Oculto). Pede Nv. 22 e 41 INT. Jogue apenas em monstros raros e chefes.',
      },
      description: {
        en: 'Physical curse that breaks enemy armour so Entangle and Thrashing Vines deal heavily amplified physical damage.',
        pt: 'Maldição física que quebra a armadura do alvo para Emaranhar e Vinhas Surradoras darem muito mais dano.',
      },
      recommendedSupportIds: [
        'magnified-area-1',
        'prolonged-duration-1',
        'cursed-ground',
        'heightened-curse',
      ],
    },
    {
      id: 'thrashing-vines',
      name: { en: 'Thrashing Vines', pt: 'Vinhas Surradoras' },
      category: 'skill',
      unlockTier: 9,
      keepUpgrading: true,
      phases: ['act3-4', 'endgame'],
      weaponSet: 'I',
      attribute: 'str-int',
      role: 'boss',
      replacesSkillId: 'volcano',
      reqNote: {
        en: 'Unlocks at Tier 9 (Primal / Act 3). Replaces Volcano as your main single-target boss killer.',
        pt: 'Libera no Tier 9 (Primal / Ato 3). Substitui o Vulcão como sua principal magia de dano em chefes.',
      },
      description: {
        en: 'Heavy physical plant spell that slams aggressive vines onto bosses. Stack with Entangle + Thunderstorm + Vulnerability.',
        pt: 'Magia pesada de planta que esmaga chefes com vinhas agressivas. Combine com Emaranhar + Tempestade + Vulnerabilidade.',
      },
      recommendedSupportIds: [
        'considered-casting',
        'concentrated-area',
        'zenith-1',
        'zenith-2',
        'brutality-2',
        'accelerated-growth',
      ],
    },
    {
      id: 'volcano',
      name: { en: 'Volcano', pt: 'Vulcão' },
      category: 'skill',
      unlockTier: 1,
      keepUpgrading: false,
      phases: ['act1-2'],
      weaponSet: 'I',
      attribute: 'str-int',
      role: 'boss',
      reqNote: {
        en: 'Early Act 1–2 helper only. Do NOT spend high-tier uncut gems here — retired at Tier 9 for Thrashing Vines.',
        pt: 'Apenas apoio no Ato 1–2. NÃO gaste gemas altas aqui — você aposenta ela no Tier 9 para usar Vinhas Surradoras.',
      },
      description: {
        en: 'Temporary Act 1–2 extra boss damage before Thrashing Vines unlocks at Gem Level 9.',
        pt: 'Dano extra temporário em chefes no Ato 1–2 antes de liberar Vinhas Surradoras na gema Nível 9.',
      },
      recommendedSupportIds: ['prolonged-duration-1', 'magnified-area-1'],
    },
    {
      id: 'pounce',
      name: { en: 'Pounce', pt: 'Bote' },
      category: 'skill',
      unlockTier: 3,
      keepUpgrading: false,
      phases: ['act1-2', 'act3-4', 'endgame'],
      weaponSet: 'II',
      attribute: 'str-int',
      role: 'mobility',
      reqNote: {
        en: 'Keep on Weapon Set II (Talisman). Level 3 is fine — used for leaping over terrain and applying marks.',
        pt: 'Deixe no Conjunto de Armas II (Talismã). Nível 3 já basta — serve para pular obstáculos e aplicar marcas.',
      },
      description: {
        en: 'Werewolf leap mobility skill. Auto-swaps to Weapon Set II without affecting your Staff bonuses on Set I.',
        pt: 'Habilidade de pulo em forma de lobisomem. Troca automaticamente pro Conjunto II sem afetar os bônus do seu Cajado no Conjunto I.',
      },
      recommendedSupportIds: ['rapid-attacks-1', 'holy-descent'],
    },
    {
      id: 'ravenous-swarm',
      name: { en: 'Ravenous Swarm', pt: 'Enxame Voraz' },
      category: 'spirit',
      unlockTier: 4,
      keepUpgrading: false,
      phases: ['act1-2', 'act3-4'],
      weaponSet: 'I',
      attribute: 'int',
      role: 'spirit',
      spiritCost: 30,
      reqNote: {
        en: 'Spirit Gem (30 Spirit, pure INT — unlocked after King in the Mists in Act 1). Great automatic passive damage during campaign.',
        pt: 'Gema de Espírito (30 de Espírito, INT pura — liberado após Rei das Névoas no Ato 1). Ótimo dano passivo automático na campanha.',
      },
      description: {
        en: 'Persistent spirit aura that swarms nearby enemies automatically while you cast vines.',
        pt: 'Aura persistente de espírito que ataca inimigos próximos automaticamente enquanto você conjura vinhas.',
      },
      recommendedSupportIds: ['magnified-area-1', 'prolonged-duration-1'],
    },
    {
      id: 'barkskin',
      name: { en: 'Barkskin', pt: 'Pele de Casca' },
      category: 'spirit',
      unlockTier: 8,
      keepUpgrading: true,
      phases: ['act3-4', 'endgame'],
      weaponSet: 'I',
      attribute: 'str-int',
      role: 'spirit',
      spiritCost: 30,
      reqNote: {
        en: 'Spirit Gem (30 Spirit — slot once you get +30 Spirit from Ignagduk in Act 3).',
        pt: 'Gema de Espírito (30 de Espírito — equipe quando pegar +30 Espírito na Ignagduk no Ato 3).',
      },
      description: {
        en: 'Defensive Druid spirit buff that builds bonus Armour whenever you take hit damage to Energy Shield (capped by your equipped Armour).',
        pt: 'Buff defensivo de espírito do Druida que acumula Armadura bônus sempre que você sofre golpe no Escudo de Energia (limitado à sua Armadura equipada).',
      },
      recommendedSupportIds: [],
    },
    {
      id: 'cast-on-critical',
      name: { en: 'Cast on Critical', pt: 'Conjurar no Crítico' },
      category: 'spirit',
      unlockTier: 14,
      keepUpgrading: true,
      phases: ['endgame'],
      weaponSet: 'I',
      attribute: 'int',
      role: 'spirit',
      spiritCost: 100,
      replacesSkillId: 'ravenous-swarm',
      reqNote: {
        en: 'Tier 14 Meta Spirit Gem (100 Spirit). Pair with Oracle Forced Outcome + socket Thunderstorm inside it.',
        pt: 'Meta Gema de Espírito Tier 14 (100 de Espírito). Combine com Resultado Imposto do Oráculo + encaixe Tempestade dentro dela.',
      },
      description: {
        en: 'Endgame engine: your guaranteed Oracle crits automatically rain Thunderstorm onto your vines for effortless one-button clearing.',
        pt: 'Motor do endgame: seus críticos garantidos do Oráculo conjuram Tempestade automaticamente sobre suas vinhas.',
      },
      recommendedSupportIds: ['prolonged-duration-2'],
    },
  ],

  supports: [
    {
      id: 'zenith-1',
      name: { en: 'Zenith I', pt: 'Zênite I' },
      tier: 1,
      attribute: 'int',
      targetSkillIds: ['entangle', 'thrashing-vines'],
      priority: 'core',
      summary: {
        en: 'Supported spells deal more damage while you are above 90% maximum Mana.',
        pt: 'Magias reforçadas causam mais dano enquanto você está acima de 90% da Mana máxima.',
      },
    },
    {
      id: 'rapid-casting-1',
      name: { en: 'Rapid Casting I', pt: 'Conjuração Rápida I' },
      tier: 1,
      attribute: 'int',
      targetSkillIds: ['entangle', 'thunderstorm'],
      priority: 'core',
      summary: {
        en: 'Faster cast speed so Entangle and Thunderstorm feel crisp and safe against fast mobs.',
        pt: 'Aumenta a velocidade de conjuração para Emaranhar e Tempestade saírem mais rápidos.',
      },
    },
    {
      id: 'magnified-area-1',
      name: { en: 'Magnified Area I', pt: 'Área Ampliada I' },
      tier: 1,
      attribute: 'int',
      targetSkillIds: ['vulnerability', 'thunderstorm', 'ravenous-swarm', 'volcano'],
      priority: 'core',
      summary: {
        en: '+35% increased Area of Effect (+5 INT). Makes Vulnerability and Thunderstorm much easier to land on moving bosses.',
        pt: '+35% de Área de Efeito (+5 INT). Facilita acertar Vulnerabilidade e Tempestade em chefes que se mexem.',
      },
    },
    {
      id: 'prolonged-duration-1',
      name: { en: 'Prolonged Duration I', pt: 'Duração Prolongada I' },
      tier: 1,
      attribute: 'str',
      targetSkillIds: ['thunderstorm', 'vulnerability', 'volcano', 'ravenous-swarm'],
      priority: 'core',
      summary: {
        en: 'Extends how long Thunderstorm waters your plants and how long Vulnerability stays active on bosses.',
        pt: 'Aumenta o tempo que a Tempestade rega suas plantas e que a Vulnerabilidade fica ativa nos chefes.',
      },
    },
    {
      id: 'rapid-attacks-1',
      name: { en: 'Rapid Attacks I', pt: 'Ataques Rápidos I' },
      tier: 1,
      attribute: 'dex',
      targetSkillIds: ['pounce'],
      priority: 'situational',
      summary: {
        en: '+15% increased Attack Speed. Makes your Pounce leap snappier for dodging.',
        pt: '+15% de Velocidade de Ataque. Deixa o pulo do Bote mais rápido para escapar.',
      },
    },
    {
      id: 'accelerated-growth',
      name: { en: 'Accelerated Growth', pt: 'Crescimento Acelerado' },
      tier: 2,
      attribute: 'str-int',
      targetSkillIds: ['entangle', 'thrashing-vines'],
      priority: 'core',
      summary: {
        en: 'MANDATORY for Plant Druid. Overgrown vines sprout blooming flowers that explode in physical damage when watered by Thunderstorm.',
        pt: 'OBRIGATÓRIA para Druida de Plantas. Vinhas regadas pela Tempestade brotam flores que explodem em dano físico.',
      },
    },
    {
      id: 'considered-casting',
      name: { en: 'Considered Casting', pt: 'Conjuração Ponderada' },
      tier: 2,
      attribute: 'int',
      targetSkillIds: ['entangle', 'thrashing-vines'],
      priority: 'core',
      summary: {
        en: 'Big damage multiplier for self-cast spells at a small cast-speed trade-off. Huge on 3-link Entangle and Thrashing Vines.',
        pt: 'Ótimo multiplicador de dano para magias conjuradas por você. Excelente no 3º encaixe do Emaranhar e em Vinhas Surradoras.',
      },
    },
    {
      id: 'brutality-2',
      name: { en: 'Brutality II', pt: 'Brutalidade II' },
      tier: 2,
      attribute: 'str',
      targetSkillIds: ['entangle', 'thrashing-vines'],
      priority: 'situational',
      summary: {
        en: 'High More Physical Damage multiplier for pure physical plant scaling.',
        pt: 'Alto multiplicador de Mais Dano Físico para escala 100% física das plantas.',
      },
      caution: {
        en: 'Prevents the supported skill from dealing Elemental or Chaos damage. Skip if you stack Gain % as Extra Elemental.',
        pt: 'Impede a habilidade de causar dano Elemental ou Caos. Evite se sua árvore/gear der bônus de dano elemental extra.',
      },
    },
    {
      id: 'cursed-ground',
      name: { en: 'Cursed Ground', pt: 'Solo Amaldiçoado' },
      tier: 3,
      attribute: 'int',
      targetSkillIds: ['vulnerability'],
      priority: 'upgrade',
      summary: {
        en: 'Turns Vulnerability into persistent cursed ground zones (limit 2) that automatically curse bosses inside.',
        pt: 'Transforma Vulnerabilidade em zonas de solo amaldiçoado (limite 2) que aplicam a maldição automaticamente.',
      },
    },
    {
      id: 'zenith-2',
      name: { en: 'Zenith II', pt: 'Zênite II' },
      tier: 3,
      attribute: 'int',
      targetSkillIds: ['entangle', 'thrashing-vines'],
      priority: 'upgrade',
      replacesSupportId: 'zenith-1',
      summary: {
        en: 'Direct Tier 3 upgrade over Zenith I: more spell damage + mana efficiency above 90% Mana.',
        pt: 'Upgrade direto do Zênite I no Tier 3: mais dano de magia + eficiência de mana acima de 90%.',
      },
    },
    {
      id: 'prolonged-duration-2',
      name: { en: 'Prolonged Duration II', pt: 'Duração Prolongada II' },
      tier: 3,
      attribute: 'str',
      targetSkillIds: ['thunderstorm', 'cast-on-critical'],
      priority: 'upgrade',
      replacesSupportId: 'prolonged-duration-1',
      summary: {
        en: '+35% More Skill Effect Duration. Upgrades Prolonged Duration I for longer Thunderstorm uptime.',
        pt: '+35% Mais Duração de Efeito. Upgrade direto da Duração Prolongada I para a Tempestade durar bem mais.',
      },
    },
    {
      id: 'concentrated-area',
      name: { en: 'Concentrated Area', pt: 'Área Concentrada' },
      tier: 1,
      attribute: 'int',
      targetSkillIds: ['thrashing-vines'],
      priority: 'situational',
      summary: {
        en: 'Tier 1 (+5 INT): +30% More Area Damage with 50% less AoE — great single-target boss link for Thrashing Vines.',
        pt: 'Tier 1 (+5 INT): +30% Mais Dano em Área com 50% menos raio — ótimo para derreter chefes com Vinhas Surradoras.',
      },
    },
    {
      id: 'heightened-curse',
      name: { en: 'Heightened Curse', pt: 'Maldição Intensificada' },
      tier: 5,
      attribute: 'int',
      targetSkillIds: ['vulnerability'],
      priority: 'upgrade',
      summary: {
        en: 'Tier 5 endgame curse amplifier — dramatically strengthens Vulnerability armour shred on pinnacle bosses.',
        pt: 'Amplificador de maldição Tier 5 para endgame — fortalece muito a quebra de armadura da Vulnerabilidade em chefes.',
      },
    },
    {
      id: 'holy-descent',
      name: { en: 'Holy Descent', pt: 'Descida Sagrada' },
      tier: 5,
      attribute: 'str',
      targetSkillIds: ['pounce'],
      priority: 'situational',
      summary: {
        en: 'Tier 5 utility: landing Pounce creates Consecrated Ground for 8 seconds for free life regen.',
        pt: 'Utilidade Tier 5: pousar com o Bote cria Solo Consagrado por 8 segundos dando regeneração de vida.',
      },
    },
  ],

  rotations: [
    {
      id: 'clear',
      title: { en: 'Map & Pack Clearing', pt: 'Limpeza de Mapa / Grupos' },
      subtitle: {
        en: 'Keep moving while vines slow and explode packs behind you.',
        pt: 'Continue andando enquanto as vinhas desaceleram e explodem os bichos.',
      },
      steps: [
        {
          order: 1,
          skillId: 'entangle',
          action: {
            en: 'Cast Entangle ahead of the pack to snare and slow everything.',
            pt: 'Jogue Emaranhar na frente do grupo para prender e desacelerar tudo.',
          },
        },
        {
          order: 2,
          skillId: 'thunderstorm',
          action: {
            en: 'Drop Thunderstorm on top of dense packs to Overgrow vines and trigger Accelerated Growth pops.',
            pt: 'Jogue Tempestade em cima de grupos grandes para regar as vinhas e estourar as flores.',
          },
        },
        {
          order: 3,
          skillId: 'pounce',
          action: {
            en: 'Tap Pounce whenever you need quick gap-closing or terrain leaps.',
            pt: 'Use Bote quando precisar pular obstáculos ou se reposicionar rápido.',
          },
        },
      ],
    },
    {
      id: 'boss',
      title: { en: 'Boss Burst Window', pt: 'Combo em Chefes e Raros' },
      subtitle: {
        en: 'Layer all 4 skills, then circle-strafe while damage ticks.',
        pt: 'Empilhe as 4 habilidades e fique circulando enquanto o dano derrete.',
      },
      steps: [
        {
          order: 1,
          skillId: 'vulnerability',
          action: {
            en: 'Open with Vulnerability on the boss to shred physical armour.',
            pt: 'Comece jogando Vulnerabilidade no chefe para quebrar a armadura física.',
          },
        },
        {
          order: 2,
          skillId: 'entangle',
          action: {
            en: 'Lay down Entangle under the boss to apply slows and fissure damage.',
            pt: 'Jogue Emaranhar embaixo do chefe para aplicar lentidão e dano contínuo.',
          },
        },
        {
          order: 3,
          skillId: 'thrashing-vines',
          action: {
            en: 'Cast Thrashing Vines (or Volcano before Lv. 9) for heavy single-target slams.',
            pt: 'Conjure Vinhas Surradoras (ou Vulcão antes do Nv. 9) para explosão de dano único.',
          },
        },
        {
          order: 4,
          skillId: 'thunderstorm',
          action: {
            en: 'Drop Thunderstorm right over your vines to trigger Overgrown explosions, then dodge mechanics.',
            pt: 'Solte Tempestade em cima das vinhas para ativar as explosões e concentre-se em esquivar.',
          },
        },
      ],
    },
  ],

  ascendancySteps: [
    {
      id: 'asc-1',
      trialNumber: 1,
      pointsTotal: 2,
      when: { en: 'Act 2 · Trial of the Sekhemas', pt: 'Ato 2 · Provação dos Sekhemas' },
      name: { en: 'The Lesser Harm', pt: 'O Menor dos Males' },
      minorNode: {
        en: 'Top-left path (11 o’clock): -12% Enemy Critical Damage Bonus against you.',
        pt: 'Caminho de cima-esquerda (11h): -12% Bônus de Crítico de inimigos contra você.',
      },
      effect: {
        en: 'Enemy Hit Damage and Enemy Critical Hit Chance against you are Unlucky (rolled twice, lowest kept).',
        pt: 'Dano de golpes e chance de crítico de inimigos contra você têm Azar (rola 2x e fica o menor).',
      },
      why: {
        en: 'Immediate Act 2 tankiness (especially vs Lightning hits) AND sits directly on the path to Forced Outcome.',
        pt: 'Sobrevivência imediata no Ato 2 (especialmente contra Raio) E já deixa o caminho pronto pro Resultado Imposto.',
      },
    },
    {
      id: 'asc-2',
      trialNumber: 2,
      pointsTotal: 4,
      when: { en: 'Act 3 · Trial of Chaos', pt: 'Ato 3 · Provação do Caos' },
      name: { en: 'Forced Outcome', pt: 'Resultado Imposto' },
      minorNode: {
        en: 'Continue right along the top arc (1 o’clock -> 3 o’clock): +12% Critical Hit Chance.',
        pt: 'Continue para a direita pelo arco de cima (1h -> 3h): +12% Chance de Crítico.',
      },
      effect: {
        en: 'Inevitable Critical Hits — hits that can crit re-roll until they succeed (each failed re-roll applies 50% less Critical Damage Bonus to that hit).',
        pt: 'Golpes Críticos Inevitáveis — golpes capazes de critar rolam até dar crítico (cada reroll falho reduz em 50% o bônus de dano crítico daquele golpe).',
      },
      why: {
        en: 'Enables 100% reliable Cast on Critical + Thunderstorm in Endgame; keep stacking Crit Chance alongside Crit Bonus to minimize failed re-rolls.',
        pt: 'Habilita Conjurar no Crítico + Tempestade 100% confiável no Endgame; continue pegando Chance de Crítico junto com Dano Crítico para reduzir rerolls.',
      },
    },
    {
      id: 'asc-3',
      trialNumber: 3,
      pointsTotal: 6,
      when: { en: 'Late Campaign / Early Maps', pt: 'Fim da Campanha / Início dos Mapas' },
      name: { en: 'The Unseen Path', pt: 'O Caminho Invisível' },
      minorNode: {
        en: 'Bottom-left path (7 o’clock): +1 Passive Skill Point.',
        pt: 'Caminho de baixo-esquerda (7h): +1 Ponto de Habilidade Passiva.',
      },
      effect: {
        en: 'Unlocks 130+ hidden Oracle-only passive nodes across the outer Druid tree (Plant/Physical/Spell clusters).',
        pt: 'Destranca 130+ passivas secretas exclusivas do Oráculo na parte externa da árvore (Plantas/Físico/Magias).',
      },
      why: {
        en: 'By Lv. 45–60 your tree actually reaches the high-value outer Plant & Physical Spell secret clusters.',
        pt: 'No nível 45–60 sua árvore já alcança os grupos secretos fortes de Plantas e Magias Físicas na borda.',
      },
    },
    {
      id: 'asc-4',
      trialNumber: 4,
      pointsTotal: 8,
      when: { en: 'Endgame · 4th Trial', pt: 'Endgame · 4ª Provação' },
      name: { en: 'Entwined Realities', pt: 'Realidades Entrelaçadas' },
      minorNode: {
        en: 'Continue right from The Unseen Path along the bottom arc (5 o’clock -> 4 o’clock).',
        pt: 'Siga à direita saindo de O Caminho Invisível pelo arco inferior (5h -> 4h).',
      },
      effect: {
        en: 'Allocate non-Keystone passives in radius of allocated Keystones without pathing connections.',
        pt: 'Permite alocar passivas ao redor de Pedras-Chave (Keystones) sem precisar ligar o caminho até elas.',
      },
      why: {
        en: 'Saves 10–15 travel points in Endgame, letting you cherry-pick high-value Spell, Area and Defense clusters.',
        pt: 'Economiza 10–15 pontos de viagem no Endgame para pescar os melhores grupos de Magia, Área e Defesa.',
      },
    },
  ],

  attributeRules: [
    {
      key: 'int',
      name: { en: 'Intelligence', pt: 'Inteligência' },
      perPoint: { en: '+2 Maximum Mana per point', pt: '+2 Mana Máxima por ponto' },
      usedFor: {
        en: 'Staves, Wands, Focuses, Energy Shield gear, Blue gems (Vulnerability needs 41 INT at Lv. 7)',
        pt: 'Cajados, Varinhas, Focos, Escudo de Energia, Gemas Azuis (Vulnerabilidade pede 41 INT no Nv. 7)',
      },
      buildPriority: 'high',
      advice: {
        en: 'Keep INT high enough for Vulnerability and caster Staves; extra INT also smooths Mana sustain.',
        pt: 'Mantenha INT alta o suficiente para Vulnerabilidade e Cajados; sobra ajuda na Mana das magias.',
      },
    },
    {
      key: 'str',
      name: { en: 'Strength', pt: 'Força' },
      perPoint: { en: '+2 Maximum Life per point', pt: '+2 Vida Máxima por ponto' },
      usedFor: {
        en: 'Armour gear, Red gems, Primal Druid hybrid gems (Entangle / Thunderstorm / Thrashing Vines)',
        pt: 'Armaduras, Gemas Vermelhas e gemas híbridas do Druida (Emaranhar / Tempestade / Vinhas Surradoras)',
      },
      buildPriority: 'high',
      advice: {
        en: 'Once INT requirements are met, extra travel nodes in STR are the safest default because every point adds Life.',
        pt: 'Depois de bater os requisitos de INT, colocar pontos extras em FOR é o mais seguro pois dá Vida Máxima.',
      },
    },
    {
      key: 'dex',
      name: { en: 'Dexterity', pt: 'Destreza' },
      perPoint: { en: '+5–6 Accuracy Rating per point', pt: '+5–6 Precisão por ponto' },
      usedFor: {
        en: 'Evasion gear and Green support gems (e.g. Rapid Attacks I)',
        pt: 'Evasão e gemas de reforço Verdes (ex: Ataques Rápidos I)',
      },
      buildPriority: 'low',
      advice: {
        en: 'Spells NEVER miss in PoE 2. Only take the minimum DEX needed for a green support gem (10–15 DEX).',
        pt: 'Magias NUNCA erram no PoE 2. Pegue só o mínimo de DES se alguma gema verde exigir (10–15 DES).',
      },
    },
  ],

  passiveMilestones: [
    {
      id: 'pass-early',
      phase: 'act1-2',
      title: { en: 'Act 1–2: Plant Wheels & Spell Core', pt: 'Ato 1–2: Rodas de Planta e Dano de Magia' },
      searchKeywords: { en: 'plant, spell damage, physical', pt: 'planta, dano de magia, físico' },
      priorities: [
        {
          en: 'Refund early melee nodes if you split paths — focus 100% on Spell Damage, Physical Damage, and Plant wheels.',
          pt: 'Se abriu caminho corpo a corpo no início, reembolse com Ouro no Encapuzado e foque 100% em Magia, Físico e Plantas.',
        },
        {
          en: 'Rush the two green Plant notable wheels in the upper-left Druid section first.',
          pt: 'Corra primeiro para as duas rodas verdes de Plantas na região superior esquerda do Druida.',
        },
        {
          en: 'Pick up Cast Speed and Mana Regeneration notables along the way so Entangle never stalls.',
          pt: 'Pegue nós de Velocidade de Conjuração e Regeneração de Mana no caminho para não travar a mana.',
        },
      ],
    },
    {
      id: 'pass-mid',
      phase: 'act3-4',
      title: { en: 'Act 3–4: Area, Crit Prep & Defenses', pt: 'Ato 3–4: Área, Preparo de Crítico e Defesa' },
      searchKeywords: { en: 'area, critical, armour, energy shield', pt: 'área, crítico, armadura, escudo de energia' },
      priorities: [
        {
          en: 'Add Area of Effect and Skill Effect Duration nodes to maximize Overgrown flower overlap.',
          pt: 'Adicione Área de Efeito e Duração de Habilidade para sobrepor mais explosões de flores.',
        },
        {
          en: 'Invest in Energy Shield + Armour hybrid nodes (and "Armour applies to Elemental Damage" if reachable).',
          pt: 'Invista em nós híbridos de Armadura + Escudo de Energia para aguentar os chefes dos Atos 3–4.',
        },
        {
          en: 'Start grabbing Critical Damage Bonus notables once Forced Outcome is unlocked in Act 3.',
          pt: 'Comece a pegar nós de Bônus de Dano Crítico assim que liberar Resultado Imposto no Ato 3.',
        },
      ],
    },
    {
      id: 'pass-end',
      phase: 'endgame',
      title: { en: 'Endgame: Unseen Path Clusters & Crit Scaling', pt: 'Endgame: Nós do Caminho Invisível e Crítico' },
      searchKeywords: { en: 'oracle, plant, physical, critical bonus', pt: 'oráculo, planta, físico, bônus crítico' },
      priorities: [
        {
          en: 'Once The Unseen Path is allocated, grab hidden Plant Damage, Overgrow Chance, and Gain Extra Physical clusters.',
          pt: 'Com O Caminho Invisível ativo, pegue os nós secretos de Dano de Planta, Chance de Crescimento e Dano Físico Extra.',
        },
        {
          en: 'With Forced Outcome, scale BOTH Critical Hit Chance (to avoid the 50% less crit bonus per re-roll penalty) and Critical Damage Bonus.',
          pt: 'Com Resultado Imposto, escale TANTO Chance de Crítico (para evitar a penalidade de -50% de bônus crítico por reroll) quanto Bônus de Dano Crítico.',
        },
        {
          en: 'Evaluate Wildsurge Incantation only when your cast speed & mana sustain can handle shorter duration.',
          pt: 'Só pegue Wildsurge Incantation quando sua velocidade de conjuração e mana aguentarem a duração menor.',
        },
      ],
    },
  ],

  gearSlots: [
    {
      id: 'weapon',
      slot: { en: 'Staff (or Wand + Focus) · Set I', pt: 'Cajado (ou Varinha + Foco) · Conjunto I' },
      priority: 'critical',
      targetStats: [
        { en: '+1 to +3 Level of all Physical Spell Skills (or All Spell Skills) — #1 DPS stat', pt: '+1 a +3 Nível de Magias Físicas (ou todas as Magias) — status #1 de dano' },
        { en: '% Increased Spell Damage / Physical Damage', pt: '% Dano de Magia / Dano Físico Aumentado' },
        { en: '% Increased Cast Speed & Mana Regeneration', pt: '% Velocidade de Conjuração e Regeneração de Mana' },
      ],
      runesTip: {
        en: 'Socket Spell Damage / Mana Regen runes; remember Weapon Set II Talisman stats NEVER affect Set I spells.',
        pt: 'Encaixe runas de Dano de Magia / Mana; lembre que o Talismã no Conjunto II NÃO afeta suas magias do Conjunto I.',
      },
      howToGet: {
        en: 'Check town vendors EVERY time you level up, or transmute + augment white/blue Staves of your current Act.',
        pt: 'Olhe os vendedores da cidade TODA vez que subir de nível, ou jogue Transmutação + Aumento em cajados novos do seu Ato.',
      },
    },
    {
      id: 'boots',
      slot: { en: 'Boots', pt: 'Botas' },
      priority: 'critical',
      targetStats: [
        { en: '15–30% Increased Movement Speed (mandatory for dodging bosses & trials)', pt: '15–30% Velocidade de Movimento (obrigatório para esquivar de chefes e provações)' },
        { en: '+Maximum Life', pt: '+Vida Máxima' },
        { en: 'Elemental Resistances (Fire / Cold / Lightning)', pt: 'Resistências Elementais (Fogo / Gelo / Raio)' },
      ],
      runesTip: {
        en: 'Use Elemental Resistance runes to patch whichever resistance is lowest for the current Act.',
        pt: 'Coloque Runas de Resistência Elemental para tapar o buraco da resistência mais baixa do Ato.',
      },
      howToGet: {
        en: 'Vendors frequently sell blue Boots with Movement Speed — upgrade them with an Augment + Regal Orb.',
        pt: 'Vendedores quase sempre vendem Botas azuis com Velocidade de Movimento — melhore com Aumento + Orbe Real.',
      },
    },
    {
      id: 'body-armour',
      slot: { en: 'Body Armour / Helmet / Gloves', pt: 'Peitoral / Elmo / Luvas' },
      priority: 'high',
      targetStats: [
        { en: 'High +Maximum Life + Armour / Energy Shield hybrid bases', pt: '+Vida Máxima alta + bases híbridas de Armadura / Escudo de Energia' },
        { en: 'Cap Elemental Resistances toward 75% (Act 2: Lightning/Fire · Act 3: Fire/Chaos)', pt: 'Aproxime Resistências Elementais de 75% (Ato 2: Raio/Fogo · Ato 3: Fogo/Caos)' },
        { en: 'Extra Strength or Intelligence if needed for gem requirements', pt: 'Força ou Inteligência extra se precisar para requisitos de gema' },
      ],
      runesTip: {
        en: 'Runes can be overwritten anytime in PoE 2 — socket Resist/Life runes freely during the campaign.',
        pt: 'Runas podem ser sobrescritas depois no PoE 2 — encaixe Runas de Resistência/Vida sem pena na campanha.',
      },
      howToGet: {
        en: 'Salvage any spare socketed/quality armor drops to get Artificer Shards and add sockets to good rares.',
        pt: 'Recicle armaduras sobrando com encaixe/qualidade na Bancada para adicionar encaixes em seus raros bons.',
      },
    },
    {
      id: 'jewelry',
      slot: { en: 'Amulet & Rings', pt: 'Amuleto e Anéis' },
      priority: 'high',
      targetStats: [
        { en: 'Amulet: +Level of Spell Skills, Spirit (huge!), Life, Mana Regen, Attributes', pt: 'Amuleto: +Nível de Magias, Espírito (excelente!), Vida, Reg. de Mana, Atributos' },
        { en: 'Rings: Elemental Resistances, Maximum Life, Cast Speed, Mana', pt: 'Anéis: Resistências Elementais, Vida Máxima, Velocidade de Conjuração, Mana' },
      ],
      runesTip: {
        en: 'Keep 1–2 spare Resistance rings in Stash Tab 3 to swap before heavy elemental Act bosses.',
        pt: 'Guarde 1–2 anéis de Resistência na Aba 3 do baú para trocar antes de chefes elementais difíceis.',
      },
      howToGet: {
        en: 'Check vendors on level-up and gamble Rings/Amulets with spare Gold if a slot is 10+ levels behind.',
        pt: 'Olhe vendedores ao upar e aposte Ouro em Anéis/Amuletos se algum slot estiver 10+ níveis atrasado.',
      },
    },
  ],

  orbGuides: [
    {
      id: 'transmute-aug',
      name: { en: 'Orb of Transmutation & Augmentation', pt: 'Orbe de Transmutação e Aumento' },
      verdict: 'spend',
      effect: {
        en: 'Turns a white item blue (1 mod) and adds a 2nd mod.',
        pt: 'Transforma item branco em azul (1 mod) e adiciona um 2º mod.',
      },
      rule: {
        en: 'Use freely on current-Act Staves, Wands, Boots and Rings looking for +Spell Level or Move Speed.',
        pt: 'Use sem pena em Cajados, Varinhas, Botas e Anéis do seu Ato buscando +Nível de Magia ou Velocidade.',
      },
    },
    {
      id: 'regal',
      name: { en: 'Regal Orb', pt: 'Orbe Real' },
      verdict: 'selective',
      effect: {
        en: 'Upgrades a Magic (blue) item to Rare (yellow), keeping both mods and adding 1 new mod.',
        pt: 'Transforma um item Mágico (azul) em Raro (amarelo), mantendo os 2 mods e adicionando +1 novo.',
      },
      rule: {
        en: 'Use on blue items that ALREADY hit 2 great stats (e.g. +Spell Level Staff or Move Speed + Life Boots). Farm shards by disenchanting yellow trash.',
        pt: 'Use em itens azuis que JÁ vieram com 2 stats ótimos (Cajado +Nível ou Bota Velocidade+Vida). Faça fragmentos desencantando amarelos inúteis.',
      },
    },
    {
      id: 'lesser-jeweller',
      name: { en: "Lesser Jeweller's Orb", pt: 'Orbe do Joalheiro Inferior' },
      verdict: 'selective',
      effect: {
        en: 'Adds a 3rd support socket to a 2-socket Skill Gem.',
        pt: 'Adiciona um 3º encaixe de suporte a uma Gema de Habilidade.',
      },
      rule: {
        en: 'Priority #1: Entangle. Priority #2: Thrashing Vines (Act 3) or Thunderstorm. Never waste on Volcano.',
        pt: 'Prioridade #1: Emaranhar. Prioridade #2: Vinhas Surradoras (Ato 3) ou Tempestade. Nunca gaste em Vulcão.',
      },
    },
    {
      id: 'exalted',
      name: { en: 'Exalted Orb', pt: 'Orbe Exaltado' },
      verdict: 'save',
      effect: {
        en: 'Adds a new random modifier to a Rare item (up to 6 mods). Also the primary trade currency.',
        pt: 'Adiciona um modificador aleatório a um item Raro. Também é a principal moeda de comércio.',
      },
      rule: {
        en: 'Keep most of them in your Currency tab. Only slam 1 on an already-insane +2 Spell Level Staff or save to buy endgame upgrades.',
        pt: 'Guarde a maioria na aba Moedas. Só gaste em um Cajado +2 Nível já absurdo ou guarde para comprar upgrades no comércio.',
      },
    },
    {
      id: 'divine',
      name: { en: 'Divine Orb', pt: 'Orbe Divino' },
      verdict: 'save',
      effect: {
        en: 'Re-rolls numeric values of modifiers on an item. Ultra-rare high-end trade currency.',
        pt: 'Re-rola os valores numéricos dos atributos de um item. Moeda raríssima de alto valor.',
      },
      rule: {
        en: 'NEVER use for crafting during the campaign. Lock it straight into your Currency tab!',
        pt: 'NUNCA gaste em craft na campanha. Guarde direto na sua aba Moedas!',
      },
    },
  ],

  campaignRewards: [
    // ACT 1
    {
      id: 'a1-beira',
      act: 1,
      zone: { en: 'Clearfell', pt: 'Clearfell (Campina Limpa)' },
      objective: { en: 'Beira of the Rotten Pack', pt: 'Beira da Matilha Podre' },
      rewardType: 'resistance',
      rewardBadge: { en: '+10% Cold Resistance', pt: '+10% Resistência a Gelo' },
      howToComplete: {
        en: 'Kill Beira in Clearfell and consume the dropped Head of the Winter Wolf from your inventory.',
        pt: 'Mate a Beira em Clearfell e use o item dropado no seu inventário.',
      },
    },
    {
      id: 'a1-crowbell',
      act: 1,
      zone: { en: 'Hunting Grounds', pt: 'Campos de Caça' },
      objective: { en: 'The Crowbell', pt: 'Sino-Corvo (Crowbell)' },
      rewardType: 'passive',
      rewardBadge: { en: '+2 Passive Skill Points', pt: '+2 Pontos de Passiva' },
      howToComplete: {
        en: 'Defeat The Crowbell and read the Book of Specialisation from your inventory.',
        pt: 'Derrote o Sino-Corvo e use o Livro de Especialização no seu inventário.',
      },
    },
    {
      id: 'a1-king-mists',
      act: 1,
      zone: { en: 'Freythorn', pt: 'Freythorn' },
      objective: { en: 'The King in the Mists', pt: 'O Rei nas Névoas' },
      rewardType: 'spirit',
      rewardBadge: { en: '+30 Maximum Spirit', pt: '+30 Espírito Máximo' },
      howToComplete: {
        en: 'Complete the Ritual altars in Freythorn, defeat The King in the Mists, and consume the Gembloom Skull.',
        pt: 'Complete os altares de Ritual em Freythorn, derrote o Rei nas Névoas e use o Crânio no inventário.',
      },
    },
    {
      id: 'a1-una-lute',
      act: 1,
      zone: { en: 'Ogham Farmlands', pt: 'Terras Agrícolas de Ogham' },
      objective: { en: "Una's Lute", pt: 'Alaúde da Una' },
      rewardType: 'passive',
      rewardBadge: { en: '+2 Passive Skill Points', pt: '+2 Pontos de Passiva' },
      howToComplete: {
        en: 'Find Una’s Lute in the ruined hut in Ogham Farmlands and return it to Una in town.',
        pt: 'Pegue o Alaúde da Una na cabana em Ogham Farmlands e entregue para a Una no acampamento.',
      },
    },
    {
      id: 'a1-salvage',
      act: 1,
      zone: { en: 'Ogham Village', pt: 'Vila de Ogham' },
      objective: { en: 'Smithing Tools (Renly)', pt: 'Ferramentas de Ferreiro (Renly)' },
      rewardType: 'bench',
      rewardBadge: { en: 'Salvaging Bench', pt: 'Bancada de Reciclagem' },
      howToComplete: {
        en: 'Retrieve Renly’s Smithing Tools in Ogham Village to unlock the Salvaging Bench in camp.',
        pt: 'Pegue as ferramentas do Renly na Vila de Ogham para liberar a Bancada de Reciclagem.',
      },
    },
    {
      id: 'a1-candlemass',
      act: 1,
      zone: { en: 'Ogham Manor', pt: 'Mansão Ogham' },
      objective: { en: 'Candlemass, The Living Rite', pt: 'Candelária, o Rito Vivo' },
      rewardType: 'life-mana',
      rewardBadge: { en: '+20 Maximum Life', pt: '+20 Vida Máxima' },
      howToComplete: {
        en: 'Click the Psalm of Madness altar inside Ogham Manor, defeat Candlemass, and use the dropped essence.',
        pt: 'Interaja com o altar dentro da Mansão Ogham, derrote o chefe e use o item dropado.',
      },
    },

    // ACT 2
    {
      id: 'a2-sekhemas',
      act: 2,
      zone: { en: 'Traitors Passage -> Trial of the Sekhemas', pt: 'Passagem dos Traidores -> Provação dos Sekhemas' },
      objective: { en: '1st Ascendancy (Oracle)', pt: '1ª Ascensão (Oráculo)' },
      rewardType: 'utility',
      rewardBadge: { en: '+2 Ascendancy Points', pt: '+2 Pontos de Ascensão' },
      howToComplete: {
        en: 'Kill Balbala in Traitors Passage to get the quest Barya, clear Floor 1 (Rattlecage), choose Oracle -> The Lesser Harm.',
        pt: 'Mate Balbala, complete o 1º andar da Provação (Quebra-Terra) e pegue Oráculo -> O Menor dos Males.',
      },
    },
    {
      id: 'a2-kabala',
      act: 2,
      zone: { en: 'Keth', pt: 'Keth' },
      objective: { en: 'Kabala, Constrictor Queen', pt: 'Kabala, Rainha Constritora' },
      rewardType: 'passive',
      rewardBadge: { en: '+2 Passive Skill Points', pt: '+2 Pontos de Passiva' },
      howToComplete: {
        en: 'Defeat Kabala in Keth and consume the Book of Specialisation from your inventory.',
        pt: 'Derrote a Kabala em Keth e use o Livro de Especialização no seu inventário.',
      },
    },
    {
      id: 'a2-ancient-vows',
      act: 2,
      zone: { en: 'Valley of the Titans (Keth + Bone Pits)', pt: 'Vale dos Titãs (Keth + Fossos de Ossos)' },
      objective: { en: 'Ancient Vows (Medallion)', pt: 'Votos Antigos (Medalhão)' },
      rewardType: 'utility',
      rewardBadge: { en: 'Permanent Relic Buff', pt: 'Bônus Permanente do Altar' },
      howToComplete: {
        en: 'Drop Kabala Clan Relic from mobs in Keth + Sun Clan Relic from mobs in Bone Pits, then place both at the Valley of the Titans waypoint stairs.',
        pt: 'Drope a Relíquia Kabala em Keth + Relíquia do Sol nos Fossos de Ossos, depois encaixe as duas na escadaria do Waypoint do Vale dos Titãs.',
      },
      recommendedChoice: {
        en: '+15% Mana Recovery from Flasks (swappable anytime at the altar).',
        pt: '+15% Recuperação de Mana por Frascos (pode trocar no altar quando quiser).',
      },
    },
    {
      id: 'a2-final-letter',
      act: 2,
      zone: { en: 'Deshar', pt: 'Deshar' },
      objective: { en: 'The Final Letter', pt: 'A Carta Final' },
      rewardType: 'passive',
      rewardBadge: { en: '+2 Passive Skill Points', pt: '+2 Pontos de Passiva' },
      howToComplete: {
        en: 'Find the Fallen Dekhara body in Deshar, loot The Final Letter, and deliver it to Shambrin on the Caravan.',
        pt: 'Encontre o corpo caído em Deshar, pegue A Carta Final e entregue ao Shambrin na Caravana.',
      },
    },
    {
      id: 'a2-garukhan',
      act: 2,
      zone: { en: 'The Spires of Deshar', pt: 'Pináculos de Deshar' },
      objective: { en: 'Sisters of Garukhan Shrine', pt: 'Santuário das Irmãs de Garukhan' },
      rewardType: 'resistance',
      rewardBadge: { en: '+10% Lightning Resistance', pt: '+10% Resistência a Raio' },
      howToComplete: {
        en: 'Find and interact with the Sisters of Garukhan shrine in The Spires of Deshar (huge help for Act 2 final boss!).',
        pt: 'Encontre e interaja com o santuário nos Pináculos de Deshar (ajuda muito no chefe final do Ato 2!).',
      },
    },

    // ACT 3
    {
      id: 'a3-silverfist',
      act: 3,
      zone: { en: 'Jungle Ruins', pt: 'Ruínas da Selva' },
      objective: { en: 'Mighty Silverfist', pt: 'Punho-Prateado Poderoso' },
      rewardType: 'passive',
      rewardBadge: { en: '+2 Passive Skill Points', pt: '+2 Pontos de Passiva' },
      howToComplete: {
        en: 'Defeat the giant ape Mighty Silverfist in Jungle Ruins (watch his roll slam!) and consume the Book.',
        pt: 'Derrote o gorila gigante nas Ruínas da Selva (cuidado com a rolada!) e use o Livro.',
      },
    },
    {
      id: 'a3-ignagduk',
      act: 3,
      zone: { en: 'The Azak Bog', pt: 'Pântano de Azak' },
      objective: { en: 'Ignagduk, The Bog Witch', pt: 'Ignagduk, a Bruxa do Pântano' },
      rewardType: 'spirit',
      rewardBadge: { en: '+30 Maximum Spirit', pt: '+30 Espírito Máximo' },
      howToComplete: {
        en: 'Defeat Ignagduk in The Azak Bog and consume the Gembloom Skull to reach 60 Base Spirit.',
        pt: 'Derrote Ignagduk no Pântano de Azak e use o Crânio para chegar a 60 de Espírito base.',
      },
    },
    {
      id: 'a3-venom-crypts',
      act: 3,
      zone: { en: 'Venom Crypts', pt: 'Criptas de Veneno' },
      objective: { en: 'Servi’s Venom Draught', pt: 'Poção de Veneno da Servi' },
      rewardType: 'utility',
      rewardBadge: { en: 'Permanent Utility Buff', pt: 'Bônus Permanente de Utilidade' },
      howToComplete: {
        en: 'Find the Corpsewade Vial in Venom Crypts and hand it to Servi in camp to pick a permanent buff.',
        pt: 'Pegue o frasco nas Criptas de Veneno e entregue à Servi no acampamento.',
      },
      recommendedChoice: {
        en: '+25% Mana Regeneration Rate (best for Plant caster sustain) or +25% Stun Threshold.',
        pt: '+25% Velocidade de Regeneração de Mana (melhor para o Druida de Plantas).',
      },
    },
    {
      id: 'a3-chaos-trial',
      act: 3,
      zone: { en: 'Chimeral Wetlands -> Temple of Chaos', pt: 'Pântanos Quiméricos -> Templo do Caos' },
      objective: { en: '2nd Ascendancy (Forced Outcome)', pt: '2ª Ascensão (Resultado Imposto)' },
      rewardType: 'utility',
      rewardBadge: { en: '+2 Ascendancy Points', pt: '+2 Pontos de Ascensão' },
      howToComplete: {
        en: 'Defeat Xyclucian for the Chimeral Inscribed Ultimatum, complete 4 rooms in Trial of Chaos, and allocate Forced Outcome!',
        pt: 'Derrote Xyclucian para o Ultimato, complete 4 salas na Provação do Caos e aloque Resultado Imposto!',
      },
    },
    {
      id: 'a3-blackjaw',
      act: 3,
      zone: { en: "Jiquani's Machinarium", pt: 'Maquinário de Jiquani' },
      objective: { en: 'Blackjaw, The Remnant', pt: 'Mandíbula Negra, o Remanescente' },
      rewardType: 'resistance',
      rewardBadge: { en: '+10% Fire Resistance', pt: '+10% Resistência a Fogo' },
      howToComplete: {
        en: 'Use a Small Soul Core to open the side room in Jiquani’s Machinarium, kill Blackjaw, and consume the Flame Core.',
        pt: 'Abra a sala lateral no Maquinário de Jiquani, derrote o Mandíbula Negra e use o item dropado.',
      },
    },
    {
      id: 'a3-reforge',
      act: 3,
      zone: { en: 'The Molten Vault', pt: 'Cofre Derretido' },
      objective: { en: 'Mektul, The Forgemaster', pt: 'Mektul, o Mestre da Forja' },
      rewardType: 'bench',
      rewardBadge: { en: 'Reforging Bench', pt: 'Bancada de Reforja' },
      howToComplete: {
        en: 'Defeat Mektul before the lava fills the room and return Oswald’s Hammer to unlock 3-to-1 item reforging.',
        pt: 'Derrote Mektul antes da lava encher a sala e devolva o Martelo ao Oswald para liberar a Bancada de Reforja.',
      },
    },
    {
      id: 'a3-sacrificial-heart',
      act: 3,
      zone: { en: 'Aggorat', pt: 'Aggorat' },
      objective: { en: 'Sacrificial Heart', pt: 'Coração Sacrificial' },
      rewardType: 'passive',
      rewardBadge: { en: '+2 Passive Skill Points', pt: '+2 Pontos de Passiva' },
      howToComplete: {
        en: 'Loot the Sacrificial Heart from mobs in Utzaal/Aggorat, place it on the Sacrificial Dais altar in Aggorat, and stab it with the dagger.',
        pt: 'Drope o Coração Sacrificial em Utzaal/Aggorat, coloque no altar de sacrifício em Aggorat e crave a adaga nele.',
      },
    },

    // ACT 4
    {
      id: 'a4-omniphobia',
      act: 4,
      zone: { en: "Journey's End", pt: "Fim da Jornada (Journey's End)" },
      objective: { en: 'Omniphobia, Fear Manifest', pt: 'Omnifobia, Medo Manifesto' },
      rewardType: 'passive',
      rewardBadge: { en: '+2 Passive Skill Points', pt: '+2 Pontos de Passiva' },
      howToComplete: {
        en: 'Defeat Omniphobia and consume the Book of Specialisation from your inventory.',
        pt: 'Derrote Omnifobia e use o Livro de Especialização no seu inventário.',
      },
    },
    {
      id: 'a4-halls-dead',
      act: 4,
      zone: { en: 'Halls of the Dead', pt: 'Salões dos Mortos' },
      objective: { en: 'Trial of the Ancestors (Yama the White)', pt: 'Provação dos Ancestrais (Yama, o Branco)' },
      rewardType: 'passive',
      rewardAmount: 2,
      rewardBadge: { en: '+2 Passive Skill Points', pt: '+2 Pontos de Passiva' },
      howToComplete: {
        en: 'Complete the Halls of the Dead trials and speak to Hinekora for +2 Weapon Set Passive Skill Points.',
        pt: 'Complete os desafios nos Salões dos Mortos e fale com Hinekora para +2 Pontos de Passiva.',
      },
    },
    {
      id: 'a4-eye-hinekora',
      act: 4,
      zone: { en: 'Eye of Hinekora', pt: 'Olho de Hinekora' },
      objective: { en: 'Hinekora Blessings (Mana & Resists)', pt: 'Bênçãos de Hinekora (Mana e Resists)' },
      rewardType: 'utility',
      rewardBadge: { en: '+5% Max Mana & 3 Resist/Stat Choices', pt: '+5% Mana Máx. e 3 Escolhas' },
      howToComplete: {
        en: 'Navigate the Eye of Hinekora for +5% Maximum Mana and 3 permanent Resist/Attribute choices.',
        pt: 'Percorra o Olho de Hinekora para ganhar +5% Mana Máxima e 3 escolhas permanentes de Resistência/Atributo.',
      },
      recommendedChoice: {
        en: 'Take +5% Fire / Cold / Lightning Resistance unless you urgently need +5 STR/INT.',
        pt: 'Pegue +5% Resistência de Fogo / Gelo / Raio (muito mais difícil de conseguir em gear no endgame).',
      },
    },
    {
      id: 'a4-prison-flask',
      act: 4,
      zone: { en: 'Abandoned Prison', pt: 'Prisão Abandonada' },
      objective: { en: 'Flask Recovery Blessing', pt: 'Bênção de Recuperação de Frascos' },
      rewardType: 'life-mana',
      rewardBadge: { en: '+30% Life or Mana Flasks', pt: '+30% Frascos de Vida ou Mana' },
      howToComplete: {
        en: 'Interact with the shrine inside Abandoned Prison to pick a permanent flask bonus (swappable later).',
        pt: 'Interaja com o santuário na Prisão Abandonada para escolher o bônus permanente (pode trocar depois).',
      },
      recommendedChoice: {
        en: '+30% Life Recovery from Flasks for safer bossing (or Mana if your cast loop runs dry).',
        pt: '+30% Recuperação de Vida por Frascos para mais segurança em chefes (ou Mana se estiver secando).',
      },
    },
    {
      id: 'a5-interlude-spirit',
      act: 5,
      zone: { en: 'Interlude / Late Campaign Boss', pt: 'Interlúdio / Fim da Campanha' },
      objective: { en: 'Final Base Spirit Reward', pt: 'Recompensa Final de Espírito Base' },
      rewardType: 'spirit',
      rewardAmount: 40,
      rewardBadge: { en: '+40 Maximum Spirit (100 Total)', pt: '+40 Espírito Máximo (100 Total)' },
      howToComplete: {
        en: 'Complete the late-campaign Spirit encounter to reach 100 Base Spirit — unlocking Cast on Critical (100 Spirit) in Endgame.',
        pt: 'Complete o encontro final de Espírito da campanha para fechar 100 de Espírito base — liberando Conjurar no Crítico no Endgame.',
      },
    },
  ],

  bossTips: [
    {
      id: 'boss-a1-geoner',
      act: 1,
      bossName: { en: 'Count Geonor', pt: 'Conde Geonor' },
      damageType: { en: 'Cold & Physical', pt: 'Gelo e Físico' },
      tips: [
        { en: 'Stack Cold Resistance (Beira +10% + Sapphire Ring / Cold Runes).', pt: 'Empilhe Resistência a Gelo (Beira +10% + Anel de Safira / Runas de Gelo).' },
        { en: 'During the fog phase, listen for his voice line and dodge-roll right as he finishes speaking.', pt: 'Na fase da névoa, ouça a fala dele e dê esquiva exatamente quando ele terminar de falar.' },
      ],
    },
    {
      id: 'boss-a2-jamanra',
      act: 2,
      bossName: { en: 'Jamanra, The Abomination', pt: 'Jamanra, a Abominação' },
      damageType: { en: 'Heavy Lightning & Physical', pt: 'Raio Pesado e Físico' },
      tips: [
        { en: 'Get 50–75% Lightning Resistance (Sisters of Garukhan +10% + Topaz Rings + Lightning Runes)!', pt: 'Chegue com 50–75% de Resistência a Raio (Irmãs de Garukhan +10% + Anéis de Topázio + Runas de Raio)!' },
        { en: 'During the sandstorm phase, stand INSIDE Sekhema Asala’s golden shield bubble.', pt: 'Na fase da tempestade de areia, fique DENTRO do escudo dourado da Sekhema Asala.' },
        { en: 'Keep Vulnerability + Entangle + Thunderstorm rolling while dodging his lightning pylons.', pt: 'Mantenha Vulnerabilidade + Emaranhar + Tempestade ativos enquanto desvia dos pilares de raio.' },
      ],
    },
    {
      id: 'boss-a3-doryani',
      act: 3,
      bossName: { en: 'Doryani, Royal Thaumaturge', pt: 'Doryani, Taumaturgo Real' },
      damageType: { en: 'Fire, Lightning & Cold Beams', pt: 'Fogo, Raio e Raios de Gelo' },
      tips: [
        { en: 'By now you have Thrashing Vines (Lv. 9+) + Forced Outcome — drop Vulnerability + Vines + Thunderstorm on every window.', pt: 'Aqui você já tem Vinhas Surradoras (Nv. 9+) + Resultado Imposto — solte Vulnerabilidade + Vinhas + Tempestade em toda abertura.' },
        { en: 'When his mech shoots rotating lasers, hug close and walk in the same direction as the beam.', pt: 'Quando o robô disparar lasers giratórios, cole perto e ande na mesma direção do feixe.' },
      ],
    },
    {
      id: 'boss-a4-tavakai',
      act: 4,
      bossName: { en: 'Act 4 Island & Final Bosses', pt: 'Chefes das Ilhas e Final do Ato 4' },
      damageType: { en: 'Mixed Elemental & Heavy Slams', pt: 'Elemental Misto e Golpes Pesados' },
      tips: [
        { en: 'Upgrade your Staff for Act 4 item level (+2 to +3 Physical Spell Skills) and link a 4th socket if you drop a Greater Jeweller’s Orb.', pt: 'Atualize seu Cajado para o nível do Ato 4 (+2 a +3 Magias Físicas) e abra o 4º encaixe se cair um Orbe do Joalheiro Maior.' },
        { en: 'Keep 75% all elemental resistances and rely on Entangle slows + The Lesser Harm to stay safe.', pt: 'Mantenha 75% em todas as resistências elementais e conte com a lentidão do Emaranhar + O Menor dos Males.' },
      ],
    },
  ],

  externalGuides: [
    {
      id: 'guide-maxroll',
      source: 'Maxroll',
      title: { en: 'Plant Oracle Druid Leveling & Endgame', pt: 'Guia Plant Oracle Druid (Maxroll)' },
      url: 'https://maxroll.gg/poe2/build-guides',
    },
    {
      id: 'guide-mobalytics',
      source: 'Mobalytics',
      title: { en: 'PoE 2 Druid Builds & Community Guides', pt: 'Builds de Druida no Mobalytics' },
      url: 'https://mobalytics.gg/poe-2/builds',
    },
    {
      id: 'guide-poe2db',
      source: 'PoE2DB',
      title: { en: 'PoE2DB Verified Gem & Support Database', pt: 'PoE2DB — Banco Oficial de Gemas e Tiers' },
      url: 'https://poe2db.tw/us/Support_Gems',
    },
  ],
};
