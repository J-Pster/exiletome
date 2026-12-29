import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import AsyncStorage from '@react-native-async-storage/async-storage';
import { BuildDefinition, Language } from '@/types/build';
import { BUILDS, getBuildById } from '@/data/builds';

const STORAGE_KEY = '@exiletome/state/v1';

export interface PersistedState {
  language: Language;
  selectedBuildId: string;
  characterLevel: number;
  currentAct: 1 | 2 | 3 | 4 | 5;
  ownedSkillLevels: Record<string, number>;
  ownedSupports: Record<string, boolean>;
  checkedAscendancy: Record<string, boolean>;
  checkedRewards: Record<string, boolean>;
  checkedGear: Record<string, boolean>;
}

const DEFAULT_STATE: PersistedState = {
  language: 'en',
  selectedBuildId: 'plant-oracle-druid',
  characterLevel: 22,
  currentAct: 2,
  ownedSkillLevels: {
    entangle: 7,
    thunderstorm: 6,
    vulnerability: 7,
    volcano: 5,
    pounce: 3,
    'ravenous-swarm': 6,
  },
  ownedSupports: {
    'accelerated-growth': true,
  },
  checkedAscendancy: {
    'asc-1': true,
  },
  checkedRewards: {
    'a1-beira': true,
    'a1-crowbell': true,
    'a1-king-mists': true,
    'a1-una-lute': true,
    'a1-salvage': true,
    'a1-candlemass': true,
    'a2-sekhemas': true,
    'a2-kabala': true,
  },
  checkedGear: {},
};

function isPlainObject(v: unknown): v is Record<string, unknown> {
  return typeof v === 'object' && v !== null && !Array.isArray(v);
}

function sanitizeNumberRecord(raw: unknown, maxVal: number): Record<string, number> | null {
  if (!isPlainObject(raw)) return null;
  const out: Record<string, number> = {};
  for (const [k, v] of Object.entries(raw)) {
    if (typeof v === 'number' && Number.isFinite(v)) {
      out[k] = Math.max(0, Math.min(maxVal, Math.round(v)));
    }
  }
  return out;
}

function sanitizeBooleanRecord(raw: unknown): Record<string, boolean> | null {
  if (!isPlainObject(raw)) return null;
  const out: Record<string, boolean> = {};
  for (const [k, v] of Object.entries(raw)) {
    if (typeof v === 'boolean') {
      out[k] = v;
    }
  }
  return out;
}

export function sanitizePersistedState(raw: unknown): PersistedState {
  if (!isPlainObject(raw)) return DEFAULT_STATE;

  const language: Language = raw.language === 'pt-BR' || raw.language === 'en' ? raw.language : DEFAULT_STATE.language;
  const validBuildIds = new Set(BUILDS.map((b) => b.id));
  const selectedBuildId =
    typeof raw.selectedBuildId === 'string' && validBuildIds.has(raw.selectedBuildId)
      ? raw.selectedBuildId
      : DEFAULT_STATE.selectedBuildId;

  const characterLevel =
    typeof raw.characterLevel === 'number' && Number.isFinite(raw.characterLevel)
      ? Math.max(1, Math.min(100, Math.round(raw.characterLevel)))
      : DEFAULT_STATE.characterLevel;

  const rawAct = raw.currentAct;
  const currentAct: 1 | 2 | 3 | 4 | 5 =
    rawAct === 1 || rawAct === 2 || rawAct === 3 || rawAct === 4 || rawAct === 5
      ? rawAct
      : DEFAULT_STATE.currentAct;

  // Replace maps directly when present so an explicit reset (`{}`) stays empty across restarts.
  const ownedSkillLevels = sanitizeNumberRecord(raw.ownedSkillLevels, 20) ?? DEFAULT_STATE.ownedSkillLevels;
  const ownedSupports = sanitizeBooleanRecord(raw.ownedSupports) ?? DEFAULT_STATE.ownedSupports;
  const checkedAscendancy = sanitizeBooleanRecord(raw.checkedAscendancy) ?? DEFAULT_STATE.checkedAscendancy;
  const checkedRewards = sanitizeBooleanRecord(raw.checkedRewards) ?? DEFAULT_STATE.checkedRewards;
  const checkedGear = sanitizeBooleanRecord(raw.checkedGear) ?? DEFAULT_STATE.checkedGear;

  return {
    language,
    selectedBuildId,
    characterLevel,
    currentAct,
    ownedSkillLevels,
    ownedSupports,
    checkedAscendancy,
    checkedRewards,
    checkedGear,
  };
}

interface AppContextValue {
  state: PersistedState;
  hydrated: boolean;
  build: BuildDefinition;
  setLanguage: (lang: Language) => void;
  toggleLanguage: () => void;
  setCharacterLevel: (level: number) => void;
  setCurrentAct: (act: 1 | 2 | 3 | 4 | 5) => void;
  setSkillLevel: (skillId: string, level: number) => void;
  toggleSupport: (supportId: string) => void;
  toggleAscendancy: (stepId: string) => void;
  toggleReward: (rewardId: string) => void;
  toggleGear: (slotId: string) => void;
  resetProgress: () => void;
}

const AppContext = createContext<AppContextValue | null>(null);

export function AppProvider({ children }: { children: React.ReactNode }) {
  const [state, setState] = useState<PersistedState>(DEFAULT_STATE);
  const [hydrated, setHydrated] = useState(false);
  const userMutatedBeforeHydrateRef = useRef(false);
  const writeChainRef = useRef<Promise<void>>(Promise.resolve());

  useEffect(() => {
    let active = true;
    AsyncStorage.getItem(STORAGE_KEY)
      .then((raw) => {
        if (!active || !raw || userMutatedBeforeHydrateRef.current) return;
        const parsed: unknown = JSON.parse(raw);
        setState(sanitizePersistedState(parsed));
      })
      .catch(() => {
        // Fallback silently to default state if storage is unavailable or corrupted
      })
      .finally(() => {
        if (active) setHydrated(true);
      });
    return () => {
      active = false;
    };
  }, []);

  // Persist changes serially outside React state updaters
  useEffect(() => {
    if (!hydrated && !userMutatedBeforeHydrateRef.current) return;
    const snapshot = JSON.stringify(state);
    writeChainRef.current = writeChainRef.current
      .then(() => AsyncStorage.setItem(STORAGE_KEY, snapshot))
      .catch(() => {});
  }, [state, hydrated]);

  const update = useCallback((updater: (prev: PersistedState) => PersistedState) => {
    userMutatedBeforeHydrateRef.current = true;
    setState(updater);
  }, []);

  const setLanguage = useCallback(
    (language: Language) => update((s) => ({ ...s, language })),
    [update],
  );

  const toggleLanguage = useCallback(
    () => update((s) => ({ ...s, language: s.language === 'en' ? 'pt-BR' : 'en' })),
    [update],
  );

  const setCharacterLevel = useCallback(
    (level: number) => {
      if (!Number.isFinite(level)) return;
      const clamped = Math.max(1, Math.min(100, Math.round(level)));
      update((s) => ({ ...s, characterLevel: clamped }));
    },
    [update],
  );

  const setCurrentAct = useCallback(
    (currentAct: 1 | 2 | 3 | 4 | 5) => update((s) => ({ ...s, currentAct })),
    [update],
  );

  const setSkillLevel = useCallback(
    (skillId: string, level: number) => {
      if (!Number.isFinite(level)) return;
      const clamped = Math.max(0, Math.min(20, Math.round(level)));
      update((s) => ({
        ...s,
        ownedSkillLevels: { ...s.ownedSkillLevels, [skillId]: clamped },
      }));
    },
    [update],
  );

  const toggleSupport = useCallback(
    (supportId: string) =>
      update((s) => ({
        ...s,
        ownedSupports: { ...s.ownedSupports, [supportId]: !s.ownedSupports[supportId] },
      })),
    [update],
  );

  const toggleAscendancy = useCallback(
    (stepId: string) =>
      update((s) => ({
        ...s,
        checkedAscendancy: { ...s.checkedAscendancy, [stepId]: !s.checkedAscendancy[stepId] },
      })),
    [update],
  );

  const toggleReward = useCallback(
    (rewardId: string) =>
      update((s) => ({
        ...s,
        checkedRewards: { ...s.checkedRewards, [rewardId]: !s.checkedRewards[rewardId] },
      })),
    [update],
  );

  const toggleGear = useCallback(
    (slotId: string) =>
      update((s) => ({
        ...s,
        checkedGear: { ...s.checkedGear, [slotId]: !s.checkedGear[slotId] },
      })),
    [update],
  );

  const resetProgress = useCallback(() => {
    update((s) => ({
      language: s.language,
      selectedBuildId: s.selectedBuildId,
      characterLevel: 1,
      currentAct: 1,
      ownedSkillLevels: {},
      ownedSupports: {},
      checkedAscendancy: {},
      checkedRewards: {},
      checkedGear: {},
    }));
  }, [update]);

  const build = useMemo(() => getBuildById(state.selectedBuildId), [state.selectedBuildId]);

  const value = useMemo<AppContextValue>(
    () => ({
      state,
      hydrated,
      build,
      setLanguage,
      toggleLanguage,
      setCharacterLevel,
      setCurrentAct,
      setSkillLevel,
      toggleSupport,
      toggleAscendancy,
      toggleReward,
      toggleGear,
      resetProgress,
    }),
    [
      state,
      hydrated,
      build,
      setLanguage,
      toggleLanguage,
      setCharacterLevel,
      setCurrentAct,
      setSkillLevel,
      toggleSupport,
      toggleAscendancy,
      toggleReward,
      toggleGear,
      resetProgress,
    ],
  );

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}

export function useApp() {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error('useApp must be used within AppProvider');
  return ctx;
}
