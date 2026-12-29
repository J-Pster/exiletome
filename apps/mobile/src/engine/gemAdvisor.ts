import { BuildDefinition, GemCategory, SkillGemItem, SupportGemItem } from '@/types/build';

export type RecommendationAction =
  | 'CUT_NEW'
  | 'UPGRADE_CORE'
  | 'UPGRADE_SECONDARY'
  | 'SAVE_FOR_LATER';

export interface GemAdvice {
  action: RecommendationAction;
  skill?: SkillGemItem;
  support?: SupportGemItem;
  targetSkillNames?: SkillGemItem[];
  currentLevel?: number;
  targetLevel?: number;
  reason: { en: string; pt: string };
}

/**
 * Computes the single best action when a player drops an Uncut Skill,
 * Support, or Spirit Gem at a given tier, taking into account which skills
 * and supports they already have equipped/owned.
 */
export function getGemRecommendation(
  build: BuildDefinition,
  category: GemCategory,
  tier: number,
  ownedSkillLevels: Record<string, number>,
  ownedSupportIds: Record<string, boolean>,
): GemAdvice {
  if (category === 'support') {
    // Supports superseded either because the upgraded version is owned OR available at this tier
    const supersededSupportIds = new Set(
      build.supports
        .filter(
          (s) =>
            s.replacesSupportId &&
            (Boolean(ownedSupportIds[s.id]) || s.tier <= tier),
        )
        .map((s) => s.replacesSupportId as string),
    );

    const hasOwnedTarget = (sup: SupportGemItem) =>
      sup.targetSkillIds.some((id) => (ownedSkillLevels[id] ?? 0) > 0);

    const prioWeight = (p: SupportGemItem['priority']) =>
      p === 'core' ? 0 : p === 'upgrade' ? 1 : 2;

    const candidateSupports = build.supports
      .filter(
        (s) =>
          s.tier <= tier &&
          !ownedSupportIds[s.id] &&
          !supersededSupportIds.has(s.id),
      )
      .sort((a, b) => {
        // 1. Prefer supports that link to a skill the player actually owns
        const aOwnedTarget = hasOwnedTarget(a) ? 0 : 1;
        const bOwnedTarget = hasOwnedTarget(b) ? 0 : 1;
        if (aOwnedTarget !== bOwnedTarget) return aOwnedTarget - bOwnedTarget;

        // 2. Prefer higher tier first so a Tier 3 drop isn't wasted on a Tier 1 support
        //    when a Tier 3 core/upgrade support is available
        if (a.tier !== b.tier) return b.tier - a.tier;

        // 3. Break ties by priority (core -> upgrade -> situational)
        return prioWeight(a.priority) - prioWeight(b.priority);
      });

    if (candidateSupports.length > 0) {
      const top = candidateSupports[0];
      const linkedSkills = build.skills.filter((sk) => top.targetSkillIds.includes(sk.id));
      return {
        action: 'CUT_NEW',
        support: top,
        targetSkillNames: linkedSkills,
        reason: {
          en: `Best unowned Tier ${top.tier} support available for your active skills right now.`,
          pt: `Melhor gema de reforço Tier ${top.tier} que você ainda não marcou para suas skills ativas.`,
        },
      };
    }

    return {
      action: 'SAVE_FOR_LATER',
      reason: {
        en: `You already have all recommended supports up to Tier ${tier}. Save this gem in your Gems stash tab for extra sockets or future unlocks.`,
        pt: `Você já tem todos os suportes recomendados até o Tier ${tier}. Guarde na aba Gemas para novos encaixes ou futuras habilidades.`,
      },
    };
  }

  const pool = build.skills.filter((s) => s.category === category);

  // Mark skills superseded either because their replacement is owned OR already unlocked at this tier
  const supersededIds = new Set(
    pool
      .filter(
        (s) =>
          s.replacesSkillId &&
          ((ownedSkillLevels[s.id] ?? 0) > 0 || s.unlockTier <= tier),
      )
      .map((s) => s.replacesSkillId as string),
  );

  // Also retire temporary early-only skills (keepUpgrading: false with a known replacement)
  // if the dropped gem is already close to or past the replacement's unlock tier
  for (const s of pool) {
    if (s.replacesSkillId && tier >= s.unlockTier - 1) {
      const replaced = pool.find((p) => p.id === s.replacesSkillId);
      if (replaced && !replaced.keepUpgrading) {
        supersededIds.add(replaced.id);
      }
    }
  }

  const roleOrder: Record<SkillGemItem['role'], number> = {
    clear: 0,
    boss: 1,
    synergy: 2,
    curse: 3,
    spirit: 4,
    mobility: 5,
  };

  const missingUnlocks = pool
    .filter(
      (s) =>
        s.unlockTier <= tier &&
        (ownedSkillLevels[s.id] ?? 0) === 0 &&
        !supersededIds.has(s.id),
    )
    .sort((a, b) => {
      const aExact = a.unlockTier === tier ? 0 : 1;
      const bExact = b.unlockTier === tier ? 0 : 1;
      if (aExact !== bExact) return aExact - bExact;
      return roleOrder[a.role] - roleOrder[b.role];
    });

  if (missingUnlocks.length > 0) {
    const pick = missingUnlocks[0];
    return {
      action: 'CUT_NEW',
      skill: pick,
      targetLevel: tier,
      reason: {
        en: `Unlock this skill now — it is part of your ${build.name.en} core setup (unlocks at Tier ${pick.unlockTier}).`,
        pt: `Desbloqueie esta habilidade agora — ela faz parte do núcleo de ${build.name.pt} (libera no Tier ${pick.unlockTier}).`,
      },
    };
  }

  const upgradeable = pool
    .filter(
      (s) =>
        s.keepUpgrading &&
        !supersededIds.has(s.id) &&
        (ownedSkillLevels[s.id] ?? 0) > 0 &&
        (ownedSkillLevels[s.id] ?? 0) < tier,
    )
    .sort((a, b) => roleOrder[a.role] - roleOrder[b.role]);

  if (upgradeable.length > 0) {
    const pick = upgradeable[0];
    const currentLevel = ownedSkillLevels[pick.id] ?? pick.unlockTier;
    const isCore = pick.role === 'clear' || pick.role === 'boss';
    return {
      action: isCore ? 'UPGRADE_CORE' : 'UPGRADE_SECONDARY',
      skill: pick,
      currentLevel,
      targetLevel: tier,
      reason: {
        en: `Upgrade from Lv. ${currentLevel} -> Lv. ${tier} for a direct base damage / effectiveness jump. Check attribute & level requirements before confirming.`,
        pt: `Suba do Nv. ${currentLevel} -> Nv. ${tier} para um salto direto de dano base/efeito. Confira os requisitos de nível e atributos antes de confirmar.`,
      },
    };
  }

  return {
    action: 'SAVE_FOR_LATER',
    reason: {
      en: `All your active ${category} gems are already at Level ${tier} or higher. Quick-deposit this uncut gem into your Gems tab for alts or future swaps.`,
      pt: `Todas as suas gemas ativas desta categoria já estão no Nível ${tier} ou acima. Guarde na aba Gemas para futuras trocas ou outros personagens.`,
    },
  };
}

export interface CampaignStats {
  totalRewards: number;
  completedRewards: number;
  passivePointsEarned: number;
  passivePointsTotal: number;
  spiritEarned: number;
  spiritTotal: number;
}

export function computeCampaignStats(
  build: BuildDefinition,
  checkedRewards: Record<string, boolean>,
): CampaignStats {
  let completedRewards = 0;
  let passivePointsEarned = 0;
  let passivePointsTotal = 0;
  let spiritEarned = 0;
  let spiritTotal = 0;

  for (const reward of build.campaignRewards) {
    const done = Boolean(checkedRewards[reward.id]);
    if (done) completedRewards += 1;

    if (reward.rewardType === 'passive') {
      const amount = reward.rewardAmount ?? 2;
      passivePointsTotal += amount;
      if (done) passivePointsEarned += amount;
    } else if (reward.rewardType === 'spirit') {
      const amount = reward.rewardAmount ?? 30;
      spiritTotal += amount;
      if (done) spiritEarned += amount;
    }
  }

  return {
    totalRewards: build.campaignRewards.length,
    completedRewards,
    passivePointsEarned,
    passivePointsTotal,
    spiritEarned,
    spiritTotal,
  };
}
