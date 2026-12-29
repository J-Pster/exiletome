export type Language = 'en' | 'pt-BR';

/**
 * Bilingual game term. When a non-English language is active,
 * UI renders the selected language prominently with the canonical
 * English term underneath so players can match both the in-game
 * client and English community guides.
 */
export interface LocalizedTerm {
  en: string;
  pt: string;
}

export interface LocalizedText {
  en: string;
  pt: string;
}

export type GemCategory = 'skill' | 'support' | 'spirit';
export type GemAttribute = 'str' | 'dex' | 'int' | 'str-int' | 'hybrid';
export type BuildPhaseId = 'act1-2' | 'act3-4' | 'endgame';

export interface SupportGemItem {
  id: string;
  name: LocalizedTerm;
  /** Verified PoE2DB Support Gem Tier (1 to 5). */
  tier: 1 | 2 | 3 | 4 | 5;
  attribute: GemAttribute;
  targetSkillIds: string[];
  priority: 'core' | 'situational' | 'upgrade';
  replacesSupportId?: string;
  summary: LocalizedText;
  caution?: LocalizedText;
}

export interface SkillGemItem {
  id: string;
  name: LocalizedTerm;
  category: 'skill' | 'spirit';
  /** Uncut gem tier that unlocks this skill. */
  unlockTier: number;
  /** Target gem level to keep upgrading to (or null if level does not matter much). */
  keepUpgrading: boolean;
  /** Maximum phase where this skill is actively used. */
  phases: BuildPhaseId[];
  weaponSet: 'I' | 'II';
  attribute: GemAttribute;
  role: 'clear' | 'boss' | 'synergy' | 'curse' | 'spirit' | 'mobility';
  spiritCost?: number;
  /** Requirements note at key tiers. */
  reqNote: LocalizedText;
  description: LocalizedText;
  /** Ordered support gem IDs recommended for this skill. */
  recommendedSupportIds: string[];
  replacesSkillId?: string;
}

export interface RotationStep {
  order: number;
  skillId: string;
  action: LocalizedText;
}

export interface RotationPlan {
  id: 'clear' | 'boss';
  title: LocalizedText;
  subtitle: LocalizedText;
  steps: RotationStep[];
}

export interface AscendancyStep {
  id: string;
  trialNumber: 1 | 2 | 3 | 4;
  pointsTotal: 2 | 4 | 6 | 8;
  when: LocalizedText;
  name: LocalizedTerm;
  minorNode: LocalizedText;
  effect: LocalizedText;
  why: LocalizedText;
}

export interface AttributeRule {
  key: 'str' | 'dex' | 'int';
  name: LocalizedTerm;
  perPoint: LocalizedText;
  usedFor: LocalizedText;
  buildPriority: 'high' | 'medium' | 'low';
  advice: LocalizedText;
}

export interface PassiveMilestone {
  id: string;
  phase: BuildPhaseId;
  title: LocalizedText;
  searchKeywords: LocalizedText;
  priorities: LocalizedText[];
}

export interface GearSlotGuide {
  id: string;
  slot: LocalizedTerm;
  priority: 'critical' | 'high' | 'medium';
  targetStats: LocalizedText[];
  runesTip: LocalizedText;
  howToGet: LocalizedText;
}

export interface OrbGuideItem {
  id: string;
  name: LocalizedTerm;
  verdict: 'spend' | 'selective' | 'save';
  effect: LocalizedText;
  rule: LocalizedText;
}

export interface CampaignReward {
  id: string;
  act: 1 | 2 | 3 | 4 | 5;
  zone: LocalizedTerm;
  objective: LocalizedTerm;
  rewardType: 'passive' | 'spirit' | 'resistance' | 'life-mana' | 'utility' | 'bench';
  /** Numeric bonus amount for passive points (+2) or spirit (+30 / +40). */
  rewardAmount?: number;
  rewardBadge: LocalizedText;
  howToComplete: LocalizedText;
  recommendedChoice?: LocalizedText;
}

export interface ActBossTip {
  id: string;
  act: 1 | 2 | 3 | 4;
  bossName: LocalizedTerm;
  damageType: LocalizedText;
  tips: LocalizedText[];
}

export interface ExternalGuideLink {
  id: string;
  source: string;
  title: LocalizedText;
  url: string;
}

export interface BuildDefinition {
  id: string;
  name: LocalizedTerm;
  baseClass: LocalizedTerm;
  ascendancy: LocalizedTerm;
  archetype: LocalizedText;
  patchTag: string;
  difficulty: 'beginner' | 'intermediate' | 'advanced';
  summary: LocalizedText;
  skills: SkillGemItem[];
  supports: SupportGemItem[];
  rotations: RotationPlan[];
  ascendancySteps: AscendancyStep[];
  attributeRules: AttributeRule[];
  passiveMilestones: PassiveMilestone[];
  gearSlots: GearSlotGuide[];
  orbGuides: OrbGuideItem[];
  campaignRewards: CampaignReward[];
  bossTips: ActBossTip[];
  externalGuides: ExternalGuideLink[];
}
