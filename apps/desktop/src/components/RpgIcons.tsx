import {
  GiAllSeeingEye,
  GiAnvilImpact,
  GiArmorUpgrade,
  GiBeltArmor,
  GiBeveledStar,
  GiBigDiamondRing,
  GiBoltShield,
  GiBookAura,
  GiBoots,
  GiBranchArrow,
  GiBreastplate,
  GiCharm,
  GiCheckedShield,
  GiCheckMark,
  GiCoins,
  GiCompass,
  GiCrestedHelmet,
  GiCrossedSwords,
  GiCrown,
  GiCrystalBall,
  GiCrystalCluster,
  GiFireGem,
  GiFlame,
  GiGamepad,
  GiGauntlet,
  GiGemNecklace,
  GiHealthPotion,
  GiKeyboard,
  GiLightningArc,
  GiMagicPotion,
  GiOrbWand,
  GiPoisonBottle,
  GiRuneStone,
  GiScales,
  GiScrollQuill,
  GiSnowflake2,
  GiSparkSpirit,
  GiWizardStaff,
} from 'react-icons/gi';
import { CapturedGem, DropVerdict, GearSlot } from '../types';

/** ExileTome forged obsidian-gold grimoire emblem (100% vector, local). */
export function BrandCrest({ size = 24 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      aria-hidden="true"
      className="brand-crest"
    >
      <path
        d="M16 2L28 8.5V23.5L16 30L4 23.5V8.5L16 2Z"
        fill="#1a1611"
        stroke="#e2b866"
        strokeWidth="1.6"
      />
      <path
        d="M16 6.5L23.5 10.7V21.3L16 25.5L8.5 21.3V10.7L16 6.5Z"
        stroke="#8d703b"
        strokeWidth="1"
      />
      <path d="M16 9.5L19.8 16L16 22.5L12.2 16L16 9.5Z" fill="#e2b866" />
      <circle cx="16" cy="16" r="2" fill="#0c0b0a" />
    </svg>
  );
}

/** Authentic RPG game icon mapped to every PoE 2 equipment slot. */
export function SlotRpgIcon({
  slot,
  itemClass,
  size = 24,
}: {
  slot: GearSlot;
  itemClass?: string;
  size?: number;
}) {
  const cls = (itemClass ?? '').toLowerCase();
  const props = { size, 'aria-hidden': true as const, className: 'rpg-slot-svg' };

  switch (slot) {
    case 'Weapon1':
    case 'Weapon2':
      if (cls.includes('wand') || cls.includes('varinha')) return <GiOrbWand {...props} />;
      if (cls.includes('staff') || cls.includes('cajado')) return <GiWizardStaff {...props} />;
      return <GiCrossedSwords {...props} />;
    case 'Offhand1':
    case 'Offhand2':
      if (cls.includes('focus') || cls.includes('foco') || cls.includes('foci')) {
        return <GiCrystalBall {...props} />;
      }
      return <GiBoltShield {...props} />;
    case 'Helmet':
      return <GiCrestedHelmet {...props} />;
    case 'BodyArmour':
      return <GiBreastplate {...props} />;
    case 'Gloves':
      return <GiGauntlet {...props} />;
    case 'Boots':
      return <GiBoots {...props} />;
    case 'Amulet':
      return <GiGemNecklace {...props} />;
    case 'Ring1':
    case 'Ring2':
      return <GiBigDiamondRing {...props} />;
    case 'Belt':
      return <GiBeltArmor {...props} />;
    case 'LifeFlask':
      return <GiHealthPotion {...props} />;
    case 'ManaFlask':
      return <GiMagicPotion {...props} />;
    case 'Charm':
    case 'Charm2':
    case 'Charm3':
      return <GiCharm {...props} />;
    case 'Jewel':
      return <GiCrystalCluster {...props} />;
    default:
      return <GiRuneStone {...props} />;
  }
}

/** Elemental resistance RPG icons */
export function ElementIcon({
  element,
  size = 14,
}: {
  element: 'fire' | 'cold' | 'lightning' | 'chaos';
  size?: number;
}) {
  const props = { size, 'aria-hidden': true as const };
  switch (element) {
    case 'fire':
      return <GiFlame {...props} />;
    case 'cold':
      return <GiSnowflake2 {...props} />;
    case 'lightning':
      return <GiLightningArc {...props} />;
    case 'chaos':
      return <GiPoisonBottle {...props} />;
  }
}

/** Verdict RPG emblem */
export function VerdictIcon({ verdict, size = 14 }: { verdict: DropVerdict; size?: number }) {
  const props = { size, 'aria-hidden': true as const };
  switch (verdict) {
    case 'UPGRADE':
      return <GiArmorUpgrade {...props} />;
    case 'CRAFT':
      return <GiAnvilImpact {...props} />;
    case 'KEEP':
      return <GiCheckedShield {...props} />;
    case 'SELL':
      return <GiCoins {...props} />;
  }
}

/** Infers PoE 2 gem attribute color (str/dex/int/spirit/support) from gem metadata */
export function gemColorClass(gem: Pick<CapturedGem, 'kind' | 'tags' | 'requirements' | 'name'>): string {
  const kind = gem.kind.toLowerCase();
  if (kind === 'spirit') return 'gem-spirit';
  const blob = `${gem.name} ${gem.tags.join(' ')} ${gem.requirements.join(' ')}`.toLowerCase();
  if (blob.includes('str') || blob.includes('for') || blob.includes('fire') || blob.includes('fogo') || blob.includes('slam') || blob.includes('melee')) {
    return 'gem-str';
  }
  if (blob.includes('dex') || blob.includes('des') || blob.includes('poison') || blob.includes('plant') || blob.includes('planta') || blob.includes('bow') || blob.includes('proj')) {
    return 'gem-dex';
  }
  if (blob.includes('int') || blob.includes('spell') || blob.includes('feitiço') || blob.includes('lightning') || blob.includes('raio') || blob.includes('cold') || blob.includes('gelo') || blob.includes('curse') || blob.includes('maldição')) {
    return 'gem-int';
  }
  return kind === 'support' ? 'gem-support' : 'gem-int';
}

/** PoE 2 Colored Gem Socket Orb */
export function GemOrb({
  colorClass,
  kind,
  size = 26,
}: {
  colorClass: string;
  kind?: string;
  size?: number;
}) {
  const isSpirit = kind?.toLowerCase() === 'spirit' || colorClass === 'gem-spirit';
  const isSupport = kind?.toLowerCase() === 'support';
  return (
    <span
      className={`gem-orb ${colorClass} ${isSupport ? 'is-support' : ''}`}
      style={{ width: size, height: size }}
      aria-hidden="true"
    >
      {isSpirit ? (
        <GiSparkSpirit size={Math.round(size * 0.56)} />
      ) : isSupport ? (
        <GiCrystalCluster size={Math.round(size * 0.52)} />
      ) : (
        <GiFireGem size={Math.round(size * 0.56)} />
      )}
    </span>
  );
}

/** PoE 2 Passive Node Frame (Ascendancy Crown Diamond, Notable Star Hex, Allocated Check) */
export function PassiveNodeIcon({
  isAscendancy,
  completed,
  index,
}: {
  isAscendancy: boolean;
  completed?: boolean;
  index?: number;
}) {
  return (
    <span
      className={`passive-glyph ${isAscendancy ? 'is-asc' : ''} ${completed ? 'is-done' : ''}`}
      aria-hidden="true"
    >
      {completed ? (
        <GiCheckMark size={12} />
      ) : isAscendancy ? (
        <GiCrown size={13} />
      ) : index != null ? (
        <span className="passive-glyph-num">{index}</span>
      ) : (
        <GiBeveledStar size={12} />
      )}
    </span>
  );
}

export {
  GiAllSeeingEye,
  GiAnvilImpact,
  GiBeveledStar,
  GiBookAura,
  GiBranchArrow,
  GiCoins,
  GiCompass,
  GiCrestedHelmet,
  GiCrown,
  GiCrystalCluster,
  GiFireGem,
  GiGamepad,
  GiKeyboard,
  GiRuneStone,
  GiScales,
  GiScrollQuill,
};
