import { EquippedItem, Language } from '../types';

export const LANG_STORAGE_KEY = 'exiletome.lang';
export const OVERLAY_OPACITY_KEY = 'exiletome.overlay_opacity';
export const GAMEPAD_STYLE_KEY = 'exiletome.gamepad_style';
export const SETUP_PHASE_KEY = 'exiletome.setup_phase';

export type GamepadGlyphStyle = 'xbox' | 'playstation';
export type SetupPhase = 'provider' | 'paths' | 'custom';

export function readStoredLang(): Language {
  try {
    const v = window.localStorage.getItem(LANG_STORAGE_KEY);
    if (v === 'en' || v === 'pt-BR') return v;
  } catch {
    // ignore storage errors
  }
  return 'pt-BR';
}

export function writeStoredLang(lang: Language): void {
  try {
    window.localStorage.setItem(LANG_STORAGE_KEY, lang);
  } catch {
    // ignore
  }
}

export function readOverlayOpacity(): number {
  try {
    const raw = window.localStorage.getItem(OVERLAY_OPACITY_KEY);
    if (raw) {
      const n = Number(raw);
      if (Number.isFinite(n) && n >= 0.4 && n <= 0.96) return n;
    }
  } catch {
    // ignore
  }
  return 0.78;
}

export function writeOverlayOpacity(val: number): void {
  const clamped = Math.min(0.96, Math.max(0.4, Math.round(val * 100) / 100));
  try {
    window.localStorage.setItem(OVERLAY_OPACITY_KEY, String(clamped));
  } catch {
    // ignore
  }
}

export function readGamepadStyle(): GamepadGlyphStyle {
  try {
    const v = window.localStorage.getItem(GAMEPAD_STYLE_KEY);
    if (v === 'playstation' || v === 'xbox') return v;
  } catch {
    // ignore
  }
  return 'xbox';
}

export function writeGamepadStyle(style: GamepadGlyphStyle): void {
  try {
    window.localStorage.setItem(GAMEPAD_STYLE_KEY, style);
  } catch {
    // ignore
  }
}

export function readSetupPhase(): SetupPhase | null {
  try {
    const v = window.sessionStorage.getItem(SETUP_PHASE_KEY);
    if (v === 'provider' || v === 'paths' || v === 'custom') return v;
  } catch {
    // ignore
  }
  return null;
}

export function writeSetupPhase(phase: SetupPhase): void {
  try {
    window.sessionStorage.setItem(SETUP_PHASE_KEY, phase);
  } catch {
    // ignore
  }
}

export interface GearVitals {
  fireRes: number;
  coldRes: number;
  lightningRes: number;
  chaosRes: number;
  flatLife: number;
  flatEs: number;
}

const RES_PERCENT_RE = /([+-]?\d+)(?:\([^)]*\))?%/;

function firstSignedInt(line: string): number | null {
  const m = line.match(/([+-]?\d+)/);
  return m ? parseInt(m[1], 10) : null;
}

function firstResPercent(line: string): number | null {
  const m = line.match(RES_PERCENT_RE);
  return m ? parseInt(m[1], 10) : null;
}

function isExcludedResistanceMod(lower: string): boolean {
  return (
    lower.includes('penetra') ||
    lower.includes('maximum') ||
    lower.includes('máxim') ||
    lower.includes('maxim') ||
    lower.includes('enem') ||
    lower.includes('inimig') ||
    lower.includes('monster') ||
    lower.includes('monstr') ||
    lower.includes('exposure') ||
    lower.includes('exposiç') ||
    lower.includes('exposic')
  );
}

/**
 * Extracts real elemental resistances and flat life/ES totals from equipped items
 * across both EN and PT-BR PoE 2 tooltip strings.
 */
export function computeGearVitals(
  items: Record<string, EquippedItem>,
  socketedJewels?: Record<string, EquippedItem>,
): GearVitals {
  const totals: GearVitals = {
    fireRes: 0,
    coldRes: 0,
    lightningRes: 0,
    chaosRes: 0,
    flatLife: 0,
    flatEs: 0,
  };

  const permanentItems: EquippedItem[] = [];
  for (const [slot, item] of Object.entries(items)) {
    // Skip inactive Weapon2/Offhand2 and conditional Flasks/Charms when summing permanent gear stats
    if (
      slot === 'Weapon2' ||
      slot === 'Offhand2' ||
      slot === 'LifeFlask' ||
      slot === 'ManaFlask' ||
      slot === 'Charm' ||
      slot === 'Charm2' ||
      slot === 'Charm3'
    ) {
      continue;
    }
    permanentItems.push(item);
  }
  if (socketedJewels) {
    for (const j of Object.values(socketedJewels)) {
      permanentItems.push(j);
    }
  }

  for (const item of permanentItems) {
    const lines = [...item.implicits, ...item.explicits, ...item.runes_and_enchants];
    for (const rawLine of lines) {
      const l = rawLine.toLowerCase();
      const isResLine =
        l.includes('resistance') || l.includes('resistência') || l.includes('resistencia');

      if (isResLine) {
        if (isExcludedResistanceMod(l)) continue;
        const pct = firstResPercent(rawLine);
        if (pct === null) continue;

        if (
          l.includes('all elemental') ||
          l.includes('todas as resistências elementais') ||
          l.includes('todas as resistencias elementais') ||
          l.includes('todas as resistências a danos elementais') ||
          l.includes('todas as resistencias a danos elementais')
        ) {
          totals.fireRes += pct;
          totals.coldRes += pct;
          totals.lightningRes += pct;
          continue;
        }

        if (l.includes('fire') || l.includes('fogo')) {
          totals.fireRes += pct;
        }
        if (l.includes('cold') || l.includes('frio') || l.includes('gelo')) {
          totals.coldRes += pct;
        }
        if (
          l.includes('lightning') ||
          l.includes('elétric') ||
          l.includes('eletric') ||
          l.includes('raio')
        ) {
          totals.lightningRes += pct;
        }
        if (l.includes('chaos') || l.includes('caos')) {
          totals.chaosRes += pct;
        }
        continue;
      }

      const val = firstSignedInt(rawLine);
      if (val === null) continue;

      if (
        (l.includes('to maximum life') ||
          l.includes('à vida máxima') ||
          l.includes('de vida máxima') ||
          l.includes('a vida maxima')) &&
        !l.includes('%')
      ) {
        totals.flatLife += val;
      } else if (
        (l.includes('to maximum energy shield') ||
          l.includes('ao escudo de energia máximo') ||
          l.includes('de escudo de energia máximo')) &&
        !l.includes('%')
      ) {
        totals.flatEs += val;
      }
    }
  }

  return totals;
}

/** Detects charm slot capacity (1..3) from equipped Belt mods & currently equipped charms. */
export function detectCharmSlotCapacity(items: Record<string, EquippedItem>): number {
  let base = 1;
  let bonus = 0;
  const belt = items.Belt;
  if (belt) {
    const lines = [...belt.implicits, ...belt.explicits, ...belt.runes_and_enchants];
    const baseRe =
      /(?:has|tem)\s+(\d+)(?:\([^)]*\))?\s+(?:charm\s+slots?|espa[cç]os?\s+de\s+patu[aá])/i;
    const bonusRe =
      /\+(\d+)(?:\([^)]*\))?\s+(?:to\s+)?(?:charm\s+slots?|espa[cç]os?\s+de\s+patu[aá])/i;
    for (const line of lines) {
      const bm = line.match(baseRe);
      if (bm) {
        const n = parseInt(bm[1], 10);
        if (Number.isFinite(n)) base = Math.max(base, n);
        continue;
      }
      const am = line.match(bonusRe);
      if (am) {
        const n = parseInt(am[1], 10);
        if (Number.isFinite(n)) bonus += n;
      }
    }
  }
  let cap = Math.min(3, Math.max(1, base + bonus));
  if (items.Charm3) cap = Math.max(cap, 3);
  else if (items.Charm2) cap = Math.max(cap, 2);
  return cap;
}

/** Detects Path of Exile 2 two-handed weapon classes in both EN and PT-BR. */
export function isTwoHandedWeapon(
  item?: Pick<EquippedItem, 'item_class' | 'base_type'> | null,
): boolean {
  if (!item) return false;
  const cls = (item.item_class ?? '').trim().toLowerCase();
  const base = (item.base_type ?? '').trim().toLowerCase();
  const blob = `${cls} ${base}`;

  if (
    cls.includes('one hand') ||
    cls.includes('uma mão') ||
    cls.includes('uma mao') ||
    cls === 'wands' ||
    cls === 'varinhas' ||
    cls === 'sceptres' ||
    cls === 'cetros' ||
    cls === 'spears' ||
    cls === 'lanças' ||
    cls === 'lancas' ||
    cls === 'daggers' ||
    cls === 'adagas' ||
    cls === 'claws' ||
    cls === 'garras' ||
    cls === 'flails' ||
    cls === 'manguais' ||
    cls === 'foci' ||
    cls === 'focos' ||
    cls === 'shields' ||
    cls === 'escudos' ||
    cls === 'bucklers' ||
    cls === 'broquéis' ||
    cls === 'broqueis' ||
    cls === 'quivers' ||
    cls === 'aljavas'
  ) {
    return false;
  }

  if (
    cls.includes('two hand') ||
    cls.includes('duas mãos') ||
    cls.includes('duas maos') ||
    cls === 'staves' ||
    cls === 'cajados' ||
    cls === 'quarterstaves' ||
    cls === 'bastões' ||
    cls === 'bastoes' ||
    cls === 'bordões' ||
    cls === 'bordoes' ||
    cls === 'crossbows' ||
    cls === 'bestas' ||
    cls === 'bows' ||
    cls === 'arcos' ||
    cls === 'talismans' ||
    cls === 'talismãs' ||
    cls === 'talismas'
  ) {
    return true;
  }

  return (
    blob.includes('quarterstaff') ||
    blob.includes('crossbow') ||
    blob.includes('talisman') ||
    blob.includes('talismã') ||
    blob.includes('talisma') ||
    blob.includes('greatbow') ||
    blob.includes('shortbow') ||
    blob.includes('longbow') ||
    blob.includes('composite bow') ||
    blob.includes('recurve bow') ||
    blob.includes('warden bow') ||
    blob.includes('dualstring bow') ||
    blob.includes('cultist bow') ||
    blob.includes('zealot bow') ||
    blob.includes('greatsword') ||
    blob.includes('greataxe') ||
    blob.includes('greatmaul') ||
    blob.includes('warstaff') ||
    blob.includes('cajado') ||
    blob.includes('besta') ||
    (blob.includes('staff') && !blob.includes('quarterstaff'))
  );
}

/** Returns true when a two-handed weapon locks the offhand completely (all 2H weapons except Bows). */
export function twoHandedLocksOffhand(
  item?: Pick<EquippedItem, 'item_class' | 'base_type'> | null,
): boolean {
  if (!item || !isTwoHandedWeapon(item)) return false;
  const cls = (item.item_class ?? '').trim().toLowerCase();
  const base = (item.base_type ?? '').trim().toLowerCase();
  const isBow =
    cls === 'bows' ||
    cls === 'arcos' ||
    ((base.includes('bow') || base.includes('arco')) &&
      !base.includes('crossbow') &&
      !base.includes('besta'));
  return !isBow;
}
