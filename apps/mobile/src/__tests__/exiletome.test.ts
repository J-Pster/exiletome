import { resolveTerm, resolveText } from '@/i18n';
import { plantOracleDruidBuild } from '@/data/builds/plantOracleDruid';
import { computeCampaignStats, getGemRecommendation } from '@/engine/gemAdvisor';
import { sanitizePersistedState } from '@/store/AppContext';

describe('ExileTome i18n dual-label resolver', () => {
  it('shows English only with no subtitle when language is en', () => {
    const res = resolveTerm({ en: 'Entangle', pt: 'Emaranhar' }, 'en');
    expect(res).toEqual({ primary: 'Entangle', subtitle: null });
  });

  it('shows Portuguese primary with English canonical subtitle when language is pt-BR', () => {
    const res = resolveTerm({ en: 'Entangle', pt: 'Emaranhar' }, 'pt-BR');
    expect(res).toEqual({ primary: 'Emaranhar', subtitle: 'Entangle' });
  });

  it('suppresses duplicate subtitle when EN and PT-BR names are identical', () => {
    const res = resolveTerm({ en: 'Keth', pt: 'Keth' }, 'pt-BR');
    expect(res).toEqual({ primary: 'Keth', subtitle: null });
  });

  it('resolves localized prose correctly', () => {
    expect(resolveText({ en: 'Hello', pt: 'Olá' }, 'en')).toBe('Hello');
    expect(resolveText({ en: 'Hello', pt: 'Olá' }, 'pt-BR')).toBe('Olá');
  });
});

describe('ExileTome persistence sanitization & reset safety', () => {
  it('preserves explicitly reset empty maps instead of resurrecting default progress', () => {
    const restored = sanitizePersistedState({
      language: 'pt-BR',
      selectedBuildId: 'plant-oracle-druid',
      characterLevel: 1,
      currentAct: 1,
      ownedSkillLevels: {},
      ownedSupports: {},
      checkedAscendancy: {},
      checkedRewards: {},
      checkedGear: {},
    });
    expect(restored.language).toBe('pt-BR');
    expect(restored.characterLevel).toBe(1);
    expect(restored.ownedSkillLevels).toEqual({});
    expect(restored.ownedSupports).toEqual({});
    expect(restored.checkedRewards).toEqual({});
  });

  it('recovers safely from corrupted storage values without crashing or producing NaN', () => {
    const restored = sanitizePersistedState({
      language: 'fr',
      selectedBuildId: 'unknown-build',
      characterLevel: Number.NaN,
      currentAct: 99,
      ownedSkillLevels: { entangle: 'broken', volcano: 25, pounce: -3 },
      ownedSupports: ['not-an-object'],
    });
    expect(restored.language).toBe('en');
    expect(restored.selectedBuildId).toBe('plant-oracle-druid');
    expect(restored.characterLevel).toBe(22);
    expect(restored.currentAct).toBe(2);
    expect(restored.ownedSkillLevels).toEqual({ volcano: 20, pounce: 0 });
    expect(restored.ownedSupports).toEqual({ 'accelerated-growth': true });
  });
});

describe('ExileTome data integrity (Plant Oracle Druid)', () => {
  const build = plantOracleDruidBuild;
  const skillIds = new Set(build.skills.map((s) => s.id));
  const supportIds = new Set(build.supports.map((s) => s.id));

  it('has zero dangling support references on skills and keeps symmetric mappings', () => {
    for (const skill of build.skills) {
      for (const supId of skill.recommendedSupportIds) {
        expect(supportIds.has(supId)).toBe(true);
        const sup = build.supports.find((s) => s.id === supId);
        expect(sup?.targetSkillIds).toContain(skill.id);
      }
    }
  });

  it('has zero dangling skill references on supports and rotations', () => {
    for (const sup of build.supports) {
      expect(sup.tier).toBeGreaterThanOrEqual(1);
      expect(sup.tier).toBeLessThanOrEqual(5);
      for (const skId of sup.targetSkillIds) {
        expect(skillIds.has(skId)).toBe(true);
      }
    }
    for (const rot of build.rotations) {
      for (const step of rot.steps) {
        expect(skillIds.has(step.skillId)).toBe(true);
      }
    }
  });

  it('keeps verified PoE2DB support tiers (Concentrated Area T1, Accelerated Growth T2, Cursed Ground T3, Heightened Curse T5)', () => {
    const ca = build.supports.find((s) => s.id === 'concentrated-area');
    const ag = build.supports.find((s) => s.id === 'accelerated-growth');
    const cg = build.supports.find((s) => s.id === 'cursed-ground');
    const hc = build.supports.find((s) => s.id === 'heightened-curse');
    expect(ca?.tier).toBe(1);
    expect(ag?.tier).toBe(2);
    expect(cg?.tier).toBe(3);
    expect(hc?.tier).toBe(5);
  });
});

describe('ExileTome Gem Cutter Advisor', () => {
  const build = plantOracleDruidBuild;

  it('recommends cutting Vulnerability at Skill Tier 7 when unowned', () => {
    const advice = getGemRecommendation(
      build,
      'skill',
      7,
      { entangle: 7, thunderstorm: 6, volcano: 5, pounce: 3 },
      {},
    );
    expect(advice.action).toBe('CUT_NEW');
    expect(advice.skill?.id).toBe('vulnerability');
  });

  it('recommends upgrading Thunderstorm at Skill Tier 7 once Vulnerability is owned', () => {
    const advice = getGemRecommendation(
      build,
      'skill',
      7,
      { entangle: 7, thunderstorm: 6, vulnerability: 7, volcano: 5, pounce: 3 },
      {},
    );
    expect(advice.action).toBe('UPGRADE_SECONDARY');
    expect(advice.skill?.id).toBe('thunderstorm');
    expect(advice.targetLevel).toBe(7);
  });

  it('does not recommend cutting retired Volcano at Skill Tier 8 or 9 when skipped', () => {
    const advice8 = getGemRecommendation(
      build,
      'skill',
      8,
      { entangle: 7, thunderstorm: 7, vulnerability: 7, pounce: 3 },
      {},
    );
    expect(advice8.skill?.id).not.toBe('volcano');

    const advice9 = getGemRecommendation(
      build,
      'skill',
      9,
      { entangle: 7, thunderstorm: 7, vulnerability: 7, pounce: 3 },
      {},
    );
    expect(advice9.action).toBe('CUT_NEW');
    expect(advice9.skill?.id).toBe('thrashing-vines');
  });

  it('NEVER recommends a Tier 3-5 support gem for a Tier 2 drop', () => {
    const advice = getGemRecommendation(
      build,
      'support',
      2,
      { entangle: 7, vulnerability: 7 },
      { 'accelerated-growth': true },
    );
    expect(advice.action).toBe('CUT_NEW');
    expect(advice.support).toBeDefined();
    expect(advice.support!.tier).toBeLessThanOrEqual(2);
    expect(advice.support!.id).not.toBe('heightened-curse');
  });

  it('recommends Tier 3 upgrades (not superseded Tier 1 versions) when dropping a Tier 3 Support Gem', () => {
    const advice = getGemRecommendation(
      build,
      'support',
      3,
      { entangle: 8, thunderstorm: 7, vulnerability: 7 },
      { 'accelerated-growth': true, 'considered-casting': true },
    );
    expect(advice.action).toBe('CUT_NEW');
    expect(advice.support?.tier).toBe(3);
    expect(advice.support?.id).not.toBe('zenith-1');
    expect(advice.support?.id).not.toBe('prolonged-duration-1');
  });

  it('computes campaign permanent rewards accurately including 100 Base Spirit total', () => {
    const stats = computeCampaignStats(build, {
      'a1-crowbell': true,
      'a1-king-mists': true,
      'a2-kabala': true,
      'a5-interlude-spirit': true,
    });
    expect(stats.completedRewards).toBe(4);
    expect(stats.passivePointsEarned).toBe(4);
    expect(stats.spiritEarned).toBe(70);
    expect(stats.spiritTotal).toBe(100);
  });
});
