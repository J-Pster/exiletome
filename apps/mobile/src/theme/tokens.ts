/**
 * ExileTome Design System — Obsidian Tome & Brass Cartography
 *
 * Single neutral family: warm charcoal stone.
 * Primary accent: burnished brass gold (#D6A954).
 * Semantic accents: verdant plant (#5DB075), crimson (#E06363), azure (#68ABE0).
 * All foreground/surface pairs meet WCAG AA (>= 4.5:1).
 */
export const colors = {
  bg: '#0C0B09',
  surface: '#161411',
  surfaceElevated: '#211E19',
  surfacePressed: '#2B2620',

  border: '#2E2922',
  borderStrong: '#4A4134',

  textPrimary: '#F3EFE6',
  textSecondary: '#B8AD99',
  textMuted: '#8F8573',

  gold: '#D6A954',
  goldBg: 'rgba(214, 169, 84, 0.14)',
  goldBorder: 'rgba(214, 169, 84, 0.36)',

  plant: '#5DB075',
  plantBg: 'rgba(93, 176, 117, 0.14)',
  plantBorder: 'rgba(93, 176, 117, 0.36)',

  crimson: '#E06363',
  crimsonBg: 'rgba(224, 99, 99, 0.14)',
  crimsonBorder: 'rgba(224, 99, 99, 0.36)',

  azure: '#68ABE0',
  azureBg: 'rgba(104, 171, 224, 0.14)',
  azureBorder: 'rgba(104, 171, 224, 0.36)',

  ember: '#E0864B',
  emberBg: 'rgba(224, 134, 75, 0.14)',
  emberBorder: 'rgba(224, 134, 75, 0.36)',
} as const;

export const radius = {
  sm: 8,
  md: 12,
  lg: 16,
  pill: 999,
} as const;

export const spacing = {
  xs: 4,
  sm: 8,
  md: 12,
  lg: 16,
  xl: 20,
  xxl: 28,
} as const;

export const typography = {
  hero: { fontSize: 24, fontWeight: '700' as const, letterSpacing: -0.3 },
  h1: { fontSize: 20, fontWeight: '700' as const, letterSpacing: -0.2 },
  h2: { fontSize: 16, fontWeight: '700' as const, letterSpacing: -0.1 },
  h3: { fontSize: 14, fontWeight: '600' as const },
  body: { fontSize: 14, fontWeight: '400' as const, lineHeight: 20 },
  caption: { fontSize: 12, fontWeight: '500' as const, lineHeight: 16 },
  micro: { fontSize: 11, fontWeight: '600' as const, letterSpacing: 0.4 },
} as const;
