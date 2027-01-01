import { useCallback, useEffect, useRef, useState } from 'react';
import { Archive, Layers, Monitor, RefreshCw, X } from 'lucide-react';
import {
  adjustStashQuantity,
  captureClipboardItem,
  checkApiHealth,
  choosePassiveOption,
  clearEvalCache,
  closeOverlayWindow,
  closeSecondScreenWindow,
  copyToClipboard,
  deleteHeldDrop,
  deleteSkillGroup,
  deleteStashItem,
  deleteTriageDrop,
  equipHeldDrop,
  equipTriageDrop,
  evaluateVisionImageBase64,
  exportBuildPlanner,
  fetchAiStatus,
  fetchLedger,
  fetchSnapshot,
  fetchStatus,
  holdTriageDrop,
  installGnomeOverlayBridge,
  launchCliLogin,
  openOverlayWindow,
  openSecondScreenWindow,
  probeApiHealth,
  reanalyzePassives,
  refreshSkillTreeFromGgg,
  removeCapturedGem,
  removeEquippedItem,
  removeSocketedJewel,
  resetCharacterLedger,
  runStashAudit,
  scanScreenNow,
  scanSkillsImageBase64,
  scanSkillsScreenNow,
  scanStashImageBase64,
  scanStashTabNow,
  sendStrategistChat,
  setActiveSkillGroup,
  setActiveWeaponSet,
  setCaptureMode,
  setClipboardWatcher,
  subscribeLiveEvents,
  syncClientLogNow,
  tagHeldDrop,
  testAiConnection,
  updateAiConfig,
  upsertSkillGroup,
  upsertStashItem,
} from './api';
import { CharacterView } from './components/CharacterView';
import { PasteModal, SettingsModal, SettingsTab } from './components/Modals';
import { PassivesView } from './components/PassivesView';
import {
  BrandCrest,
  GiBranchArrow,
  GiCompass,
  GiCrestedHelmet,
  GiGamepad,
} from './components/RpgIcons';
import { StashView } from './components/StashView';
import { StrategistView } from './components/StrategistView';
import { COPY } from './i18n';
import {
  AiConfigUpdate,
  AiProviderKind,
  AiPublicStatus,
  CaptureMode,
  CharacterLedger,
  GearSlot,
  Language,
  LiveCharacterSnapshot,
  RuntimeStatus,
  StashDrawer,
} from './types';
import {
  LANG_STORAGE_KEY,
  SetupPhase,
  readSetupPhase,
  readStoredLang,
  writeSetupPhase,
  writeStoredLang,
} from './utils/stats';
import { displayGameName } from './utils/englishNames';

type NavTab = 'character' | 'stash' | 'strategist' | 'passives';

const EMPTY_SNAPSHOT: LiveCharacterSnapshot = {
  schema_version: 2,
  updated_at: '',
  character: {
    character_name: null,
    class_or_ascendancy: null,
    level: null,
    current_area_code: null,
    current_scene_name: null,
    current_area_level: null,
    estimated_act: null,
    deaths: 0,
    quest_passive_rewards: 0,
    respec_unallocations: 0,
    last_log_timestamp: null,
  },
  allocated_passives: {},
  oauth_passive_hashes: [],
  equipped_items: {},
  skill_groups: [],
  captured_gems: [],
  recent_events: [],
  active_sources: [],
};

export function App() {
  const [lang, setLangState] = useState<Language>(readStoredLang);
  const [tab, setTab] = useState<NavTab>('character');
  const [snapshot, setSnapshot] = useState<LiveCharacterSnapshot>(EMPTY_SNAPSHOT);
  const [status, setStatus] = useState<RuntimeStatus | null>(null);
  const [aiStatus, setAiStatus] = useState<AiPublicStatus | null>(null);
  const [ledger, setLedger] = useState<CharacterLedger | null>(null);
  const [apiOnline, setApiOnline] = useState(false);
  const [webGamepad, setWebGamepad] = useState(false);
  const [busy, setBusy] = useState(false);
  const [aiBusy, setAiBusy] = useState(false);
  const [pendingChatMessage, setPendingChatMessage] = useState<string | null>(null);
  const [evaluatingLabel, setEvaluatingLabel] = useState<string | null>(null);
  const [justCapturedSlots, setJustCapturedSlots] = useState<Record<string, number>>({});
  const [lastCapturedInfo, setLastCapturedInfo] = useState<{
    slot: string;
    name: string;
    at: number;
  } | null>(null);
  const [toast, setToast] = useState<{ text: string; isError?: boolean } | null>(null);

  // Persisted Strategist setup phase (survives tab switches so user NEVER gets kicked back!)
  const [setupPhase, setSetupPhaseState] = useState<SetupPhase>(() => readSetupPhase() ?? 'paths');
  const [reconfiguring, setReconfiguring] = useState(false);

  // Modals
  const [pasteOpen, setPasteOpen] = useState(false);
  const [pasteSlot, setPasteSlot] = useState<string | undefined>(undefined);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>('commands');

  // Strict sequence guards
  const langRef = useRef<Language>(lang);
  langRef.current = lang;
  const aiStatusRef = useRef<AiPublicStatus | null>(aiStatus);
  aiStatusRef.current = aiStatus;
  const aiStatusSeqRef = useRef(0);
  const aiMutationsInFlightRef = useRef(0);
  const statusSeqRef = useRef(0);
  const snapSeqRef = useRef(0);
  const ledgerSeqRef = useRef(0);
  const healthSeqRef = useRef(0);
  const apiErrRef = useRef<string | null>(null);
  const togglingCtrlCRef = useRef(false);
  const toastTimerRef = useRef<number | null>(null);
  const flashTimersRef = useRef<Record<string, number>>({});

  const triggerSlotFlash = useCallback((slotKey: string, name?: string) => {
    const now = Date.now();
    setJustCapturedSlots((prev) => ({ ...prev, [slotKey]: now }));
    if (name) {
      setLastCapturedInfo({ slot: slotKey, name, at: now });
    }
    if (flashTimersRef.current[slotKey]) {
      window.clearTimeout(flashTimersRef.current[slotKey]);
    }
    flashTimersRef.current[slotKey] = window.setTimeout(() => {
      setJustCapturedSlots((prev) => {
        if (!(slotKey in prev)) return prev;
        const copy = { ...prev };
        delete copy[slotKey];
        return copy;
      });
      delete flashTimersRef.current[slotKey];
    }, 2400);
  }, []);

  const t = COPY[lang];

  const refreshAiStatus = useCallback(async (isCancelled?: () => boolean) => {
    if (aiMutationsInFlightRef.current > 0) return;
    const aiSeq = ++aiStatusSeqRef.current;
    try {
      const nextAi = await fetchAiStatus();
      if (!isCancelled?.() && aiStatusSeqRef.current === aiSeq) {
        aiStatusRef.current = nextAi;
        setAiStatus(nextAi);
      }
    } catch {
      // ignore transient backend unavailability
    }
  }, []);

  const setLang = useCallback((next: Language) => {
    setLangState(next);
    langRef.current = next;
    writeStoredLang(next);
    aiMutationsInFlightRef.current += 1;
    const aiSeq = ++aiStatusSeqRef.current;
    void updateAiConfig({ response_language: next })
      .then((nextAi) => {
        if (aiStatusSeqRef.current === aiSeq) {
          aiStatusRef.current = nextAi;
          setAiStatus(nextAi);
        }
      })
      .catch(() => {
        // ignore transient backend unavailability during startup
      })
      .finally(() => {
        aiMutationsInFlightRef.current -= 1;
      });
  }, []);

  const setSetupPhase = useCallback((phase: SetupPhase) => {
    setSetupPhaseState(phase);
    writeSetupPhase(phase);
  }, []);

  const showToast = useCallback((text: string, isError = false) => {
    setToast({ text, isError });
    if (toastTimerRef.current) window.clearTimeout(toastTimerRef.current);
    toastTimerRef.current = window.setTimeout(() => {
      setToast((prev) => (prev?.text === text ? null : prev));
    }, 4200);
  }, []);

  const refreshAll = useCallback(
    async (isCancelled?: () => boolean) => {
      const sSeq = statusSeqRef.current;
      const snSeq = snapSeqRef.current;
      const lSeq = ledgerSeqRef.current;
      const aiSeq = aiStatusSeqRef.current;
      try {
        const [st, snap, led, ai] = await Promise.all([
          fetchStatus(),
          fetchSnapshot(),
          fetchLedger().catch(() => null),
          fetchAiStatus().catch(() => null),
        ]);
        if (isCancelled?.()) return;
        if (snapSeqRef.current === snSeq) setSnapshot(snap);
        if (led && ledgerSeqRef.current === lSeq) setLedger(led);
        if (ai && aiStatusSeqRef.current === aiSeq) {
          aiStatusSeqRef.current += 1;
          aiStatusRef.current = ai;
          setAiStatus(ai);
        }
        if (statusSeqRef.current !== sSeq) return;
        apiErrRef.current = st.api_error ?? null;
        setStatus(st);
        if (st.api_error) {
          healthSeqRef.current += 1;
          setApiOnline(false);
          showToast(st.api_error, true);
          return;
        }
        const hSeq = ++healthSeqRef.current;
        const ok = await probeApiHealth();
        if (isCancelled?.() || apiErrRef.current || healthSeqRef.current !== hSeq) return;
        setApiOnline(ok);
        if (ok && !aiStatusRef.current) {
          void refreshAiStatus(isCancelled);
        }
      } catch {
        if (!isCancelled?.() && statusSeqRef.current === sSeq) setApiOnline(false);
      }
    },
    [refreshAiStatus, showToast],
  );

  useEffect(() => {
    let cancelled = false;
    const isCancelled = () => cancelled;
    void refreshAll(isCancelled);

    const unsub = subscribeLiveEvents({
      onSnapshot: (next) => {
        if (cancelled) return;
        snapSeqRef.current += 1;
        setSnapshot(next);
      },
      onLedger: (next) => {
        if (cancelled) return;
        ledgerSeqRef.current += 1;
        setLedger(next);
      },
      onClipboardCaptured: (info) => {
        if (cancelled) return;
        if (info.slot !== 'Stash') {
          triggerSlotFlash(info.slot, info.name);
        }
        showToast(`${info.name} (${info.slot})`);
      },
      onEvaluatingDrop: (info) => {
        if (cancelled) return;
        setEvaluatingLabel(info.name);
      },
      onDropEvaluated: (ev) => {
        if (cancelled) return;
        setEvaluatingLabel(null);
        showToast(`${ev.verdict} (${ev.score}) · ${ev.item.name}`);
      },
      onLevelUpAlert: (alert) => {
        if (cancelled) return;
        const activeLang = langRef.current;
        const preferEn = aiStatusRef.current?.english_game_names !== false;
        const node =
          preferEn || activeLang === 'en'
            ? alert.next_passive_en || alert.next_passive_pt
            : alert.next_passive_pt || alert.next_passive_en;
        const prefix = COPY[activeLang].overlay.levelUp;
        const unlocked = alert.unlocked_stash_items ?? [];
        const stashMsg =
          unlocked.length > 0
            ? ` · ${COPY[activeLang].nav.stash}: ${unlocked.slice(0, 2).join(', ')}`
            : '';
        showToast(`${prefix}${node ? ` ${node}` : ''}${stashMsg}`);
      },
      onAiError: (info) => {
        if (cancelled) return;
        setEvaluatingLabel(null);
        showToast(info.error, true);
      },
      onStatus: (next) => {
        if (cancelled) return;
        statusSeqRef.current += 1;
        apiErrRef.current = next.api_error ?? null;
        setStatus(next);
        if (next.api_error) {
          healthSeqRef.current += 1;
          setApiOnline(false);
          showToast(next.api_error, true);
        } else if (next.api_listening) {
          const hSeq = ++healthSeqRef.current;
          void checkApiHealth().then((ok) => {
            if (!cancelled && !apiErrRef.current && healthSeqRef.current === hSeq) {
              setApiOnline(ok);
              if (ok && !aiStatusRef.current) {
                void refreshAiStatus(isCancelled);
              }
            }
          });
        } else {
          healthSeqRef.current += 1;
          setApiOnline(false);
        }
      },
    });

    const checkPads = () => {
      const pads = typeof navigator.getGamepads === 'function' ? navigator.getGamepads() : [];
      setWebGamepad(Array.from(pads).some(Boolean));
    };
    checkPads();
    window.addEventListener('gamepadconnected', checkPads);
    window.addEventListener('gamepaddisconnected', checkPads);

    const onStorage = (e: StorageEvent) => {
      if (e.key === LANG_STORAGE_KEY && (e.newValue === 'en' || e.newValue === 'pt-BR')) {
        langRef.current = e.newValue;
        setLangState(e.newValue);
      }
    };
    window.addEventListener('storage', onStorage);

    const onFocus = () => {
      if (!cancelled) {
        void refreshAiStatus(isCancelled);
      }
    };
    window.addEventListener('focus', onFocus);

    return () => {
      cancelled = true;
      if (toastTimerRef.current) window.clearTimeout(toastTimerRef.current);
      for (const timer of Object.values(flashTimersRef.current)) {
        window.clearTimeout(timer);
      }
      flashTimersRef.current = {};
      window.removeEventListener('gamepadconnected', checkPads);
      window.removeEventListener('gamepaddisconnected', checkPads);
      window.removeEventListener('storage', onStorage);
      window.removeEventListener('focus', onFocus);
      unsub();
    };
  }, [refreshAll, refreshAiStatus, showToast, triggerSlotFlash]);

  const handleSyncLog = async () => {
    setBusy(true);
    const snSeq = snapSeqRef.current;
    const lSeq = ledgerSeqRef.current;
    try {
      const next = await syncClientLogNow();
      if (snapSeqRef.current === snSeq) {
        snapSeqRef.current += 1;
        setSnapshot(next);
      }
      const led = await fetchLedger().catch(() => null);
      if (led && ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(led);
      }
      showToast(t.toast.synced);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleToggleCtrlC = async () => {
    if (togglingCtrlCRef.current) return;
    if (!status) {
      showToast(t.toast.unavailable, true);
      return;
    }
    togglingCtrlCRef.current = true;
    try {
      const next = await setClipboardWatcher(!status.clipboard_watcher_enabled);
      statusSeqRef.current += 1;
      setStatus((prev) => (prev ? { ...prev, clipboard_watcher_enabled: next } : prev));
      showToast(next ? t.toast.ctrlCOn : t.toast.ctrlCOff);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      togglingCtrlCRef.current = false;
    }
  };

  const captureMode = status?.capture_mode;
  useEffect(() => {
    setLastCapturedInfo(null);
  }, [captureMode]);

  const handleChangeCaptureMode = async (mode: CaptureMode) => {
    try {
      const next = await setCaptureMode(mode);
      statusSeqRef.current += 1;
      setStatus((prev) => (prev ? { ...prev, capture_mode: next } : prev));
      setLastCapturedInfo(null);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleChangeWeaponSet = async (weaponSet: 1 | 2) => {
    try {
      const next = await setActiveWeaponSet(weaponSet);
      statusSeqRef.current += 1;
      setStatus((prev) => (prev ? { ...prev, active_weapon_set: next } : prev));
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleSelectActiveSkill = async (activeGem: string | null) => {
    try {
      const next = await setActiveSkillGroup(activeGem);
      statusSeqRef.current += 1;
      setStatus((prev) => (prev ? { ...prev, active_skill_group: next } : prev));
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleUpsertSkillGroup = async (payload: {
    active_gem: string;
    level?: number | null;
    supports?: string[];
  }) => {
    setBusy(true);
    const snSeq = snapSeqRef.current;
    const prevIdx = (snapshot.skill_groups ?? []).findIndex(
      (g) => g.active_gem.trim().toLowerCase() === payload.active_gem.trim().toLowerCase(),
    );
    try {
      const nextSnap = await upsertSkillGroup(payload);
      if (snapSeqRef.current === snSeq) {
        snapSeqRef.current += 1;
        setSnapshot(nextSnap);
      }
      const targetRaw = payload.active_gem.trim().toLowerCase();
      const targetEn = displayGameName(payload.active_gem, true).trim().toLowerCase();
      const matchedGroup =
        (nextSnap.skill_groups ?? []).find((g) => {
          const gRaw = g.active_gem.trim().toLowerCase();
          const gEn = displayGameName(g.active_gem, true).trim().toLowerCase();
          return gRaw === targetRaw || gEn === targetEn;
        }) ?? (prevIdx >= 0 ? nextSnap.skill_groups?.[prevIdx] : undefined);
      const flashedName = matchedGroup?.active_gem ?? payload.active_gem;
      triggerSlotFlash(`Skill:${flashedName}`, flashedName);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteSkillGroup = async (activeGem: string) => {
    setBusy(true);
    const snSeq = snapSeqRef.current;
    try {
      await deleteSkillGroup(activeGem);
      const nextSnap = await fetchSnapshot();
      if (snapSeqRef.current === snSeq) {
        snapSeqRef.current += 1;
        setSnapshot(nextSnap);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleScanSkillsScreen = async () => {
    setBusy(true);
    const snSeq = snapSeqRef.current;
    try {
      const res = await scanSkillsScreenNow();
      if (snapSeqRef.current === snSeq) {
        snapSeqRef.current += 1;
        setSnapshot(res.snapshot);
      }
      showToast(`${t.toast.skillsScanned} (${res.skills_count})`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    } finally {
      setBusy(false);
    }
  };

  const handleScanSkillsImage = async (b64: string, mime: string) => {
    setBusy(true);
    const snSeq = snapSeqRef.current;
    try {
      const res = await scanSkillsImageBase64(b64, mime);
      if (snapSeqRef.current === snSeq) {
        snapSeqRef.current += 1;
        setSnapshot(res.snapshot);
      }
      showToast(`${t.toast.skillsScanned} (${res.skills_count})`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    } finally {
      setBusy(false);
    }
  };

  const handleToggleEnglishNames = async () => {
    const current = aiStatus?.english_game_names ?? status?.english_game_names ?? true;
    const nextVal = !current;
    try {
      const saved = await handleSaveAiConfig({ english_game_names: nextVal });
      statusSeqRef.current += 1;
      setStatus((prev) =>
        prev ? { ...prev, english_game_names: saved.english_game_names ?? nextVal } : prev,
      );
      const led = await fetchLedger().catch(() => null);
      if (led) {
        ledgerSeqRef.current += 1;
        setLedger(led);
      }
    } catch {
      // toast already shown by handleSaveAiConfig
    }
  };

  const handleCaptureClipboard = async (
    rawText: string,
    slotOverride?: string,
    mode?: CaptureMode,
  ) => {
    setBusy(true);
    const snSeq = snapSeqRef.current;
    const lSeq = ledgerSeqRef.current;
    try {
      const res = await captureClipboardItem(rawText, slotOverride, mode);
      if (res.kind === 'evaluated' && res.evaluation && res.ledger) {
        if (ledgerSeqRef.current === lSeq) {
          ledgerSeqRef.current += 1;
          setLedger(res.ledger);
        }
        showToast(`${res.evaluation.verdict} (${res.evaluation.score}) · ${res.evaluation.item.name}`);
      } else if ((res.kind === 'stash_gear' || res.kind === 'stash_stack') && res.ledger) {
        if (ledgerSeqRef.current === lSeq) {
          ledgerSeqRef.current += 1;
          setLedger(res.ledger);
        }
        showToast(`${t.toast.stashCaptured}: ${res.name ?? ''}`);
      } else {
        const snap = await fetchSnapshot();
        if (snapSeqRef.current === snSeq) {
          snapSeqRef.current += 1;
          setSnapshot(snap);
        }
        const capturedSlot = res.slot ?? 'Gem';
        const capturedName = res.item?.name ?? res.gem?.name ?? 'Captured';
        triggerSlotFlash(capturedSlot, capturedName);
        showToast(`${capturedName} (${capturedSlot})`);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    } finally {
      setBusy(false);
    }
  };

  const handleEvaluateImage = async (b64: string, mime: string) => {
    setBusy(true);
    setEvaluatingLabel('Vision');
    const lSeq = ledgerSeqRef.current;
    try {
      const res = await evaluateVisionImageBase64(b64, mime);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(res.ledger);
      }
      showToast(`${res.evaluation.verdict} (${res.evaluation.score}) · ${res.evaluation.item.name}`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    } finally {
      setEvaluatingLabel(null);
      setBusy(false);
    }
  };

  const handleScanScreen = async () => {
    setBusy(true);
    setEvaluatingLabel('Screen Scan');
    const lSeq = ledgerSeqRef.current;
    try {
      const ev = await scanScreenNow();
      const led = await fetchLedger().catch(() => null);
      if (led && ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(led);
      }
      showToast(`${ev.verdict} (${ev.score}) · ${ev.item.name}`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setEvaluatingLabel(null);
      setBusy(false);
    }
  };

  const handleRemoveItem = async (slot: GearSlot) => {
    setBusy(true);
    const snSeq = snapSeqRef.current;
    try {
      await removeEquippedItem(slot);
      const snap = await fetchSnapshot();
      if (snapSeqRef.current === snSeq) {
        snapSeqRef.current += 1;
        setSnapshot(snap);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleRemoveJewel = async (socketId: string) => {
    setBusy(true);
    const snSeq = snapSeqRef.current;
    try {
      await removeSocketedJewel(socketId);
      const snap = await fetchSnapshot();
      if (snapSeqRef.current === snSeq) {
        snapSeqRef.current += 1;
        setSnapshot(snap);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleRemoveGem = async (gemId: string) => {
    setBusy(true);
    const snSeq = snapSeqRef.current;
    try {
      await removeCapturedGem(gemId);
      const snap = await fetchSnapshot();
      if (snapSeqRef.current === snSeq) {
        snapSeqRef.current += 1;
        setSnapshot(snap);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleEquipTriage = async (evalId: string) => {
    setBusy(true);
    const snSeq = snapSeqRef.current;
    const lSeq = ledgerSeqRef.current;
    try {
      const res = await equipTriageDrop(evalId);
      if (snapSeqRef.current === snSeq) {
        snapSeqRef.current += 1;
        setSnapshot(res.snapshot);
      }
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(res.ledger);
      }
      showToast(t.toast.equipped);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleHoldTriage = async (evalId: string) => {
    const lSeq = ledgerSeqRef.current;
    try {
      const next = await holdTriageDrop(evalId);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(next);
      }
      showToast(t.toast.held);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleDeleteTriage = async (evalId: string) => {
    const lSeq = ledgerSeqRef.current;
    try {
      const next = await deleteTriageDrop(evalId);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(next);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleEquipHeld = async (evalId: string) => {
    setBusy(true);
    const snSeq = snapSeqRef.current;
    const lSeq = ledgerSeqRef.current;
    try {
      const res = await equipHeldDrop(evalId);
      if (snapSeqRef.current === snSeq) {
        snapSeqRef.current += 1;
        setSnapshot(res.snapshot);
      }
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(res.ledger);
      }
      showToast(t.toast.equipped);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteHeld = async (evalId: string) => {
    const lSeq = ledgerSeqRef.current;
    try {
      const next = await deleteHeldDrop(evalId);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(next);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleTagHeld = async (evalId: string, stashTag: string | null) => {
    const lSeq = ledgerSeqRef.current;
    try {
      const next = await tagHeldDrop(evalId, stashTag);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(next);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleScanStashTab = async (drawerHint?: string) => {
    const lSeq = ledgerSeqRef.current;
    try {
      const res = await scanStashTabNow(drawerHint);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(res.ledger);
      }
      showToast(`${t.toast.stashScanned} (${res.items_count})`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    }
  };

  const handleScanStashImage = async (b64: string, mime: string, drawerHint?: string) => {
    const lSeq = ledgerSeqRef.current;
    try {
      const res = await scanStashImageBase64(b64, mime, drawerHint);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(res.ledger);
      }
      showToast(`${t.toast.stashScanned} (${res.items_count})`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    }
  };

  const handleUpsertStashItem = async (payload: {
    drawer: StashDrawer;
    name: string;
    quantity: number;
    level?: number | null;
  }) => {
    const lSeq = ledgerSeqRef.current;
    try {
      const next = await upsertStashItem(payload);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(next);
      }
      showToast(`${t.toast.stashCaptured}: ${payload.name}`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    }
  };

  const handleAdjustStashQuantity = async (itemId: string, delta: number) => {
    const reqSeq = ++ledgerSeqRef.current;
    try {
      const res = await adjustStashQuantity(itemId, delta);
      if (ledgerSeqRef.current === reqSeq) {
        setLedger(res.ledger);
      }
      if (delta < 0) showToast(t.toast.stashConsumed);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleDeleteStashItem = async (itemId: string) => {
    const lSeq = ledgerSeqRef.current;
    try {
      const next = await deleteStashItem(itemId);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(next);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleRunStashAudit = async (focus: 'all' | 'gear' | 'gems') => {
    setAiBusy(true);
    const lSeq = ledgerSeqRef.current;
    try {
      const res = await runStashAudit(focus);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(res.ledger);
      }
      showToast(t.toast.stashAudited);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setAiBusy(false);
    }
  };

  const handleChoosePassive = async (id: string) => {
    setAiBusy(true);
    const lSeq = ledgerSeqRef.current;
    try {
      const res = await choosePassiveOption(id, true);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(res.ledger);
      }
      showToast(t.toast.passiveReanalyzed);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setAiBusy(false);
    }
  };

  const handleReanalyzePassives = async () => {
    setAiBusy(true);
    const lSeq = ledgerSeqRef.current;
    try {
      const res = await reanalyzePassives();
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(res.ledger);
      }
      showToast(t.toast.passiveReanalyzed);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setAiBusy(false);
    }
  };

  const handleClearEvalCache = async () => {
    setBusy(true);
    try {
      await clearEvalCache();
      showToast(t.toast.cacheCleared);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleRefreshSkillTree = async () => {
    setBusy(true);
    try {
      await refreshSkillTreeFromGgg();
      showToast(t.toast.treeRefreshed);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleInstallGnomeBridge = async () => {
    setBusy(true);
    try {
      const st = await installGnomeOverlayBridge();
      statusSeqRef.current += 1;
      setStatus((prev) => (prev ? { ...prev, gnome_bridge: st } : prev));
      showToast(t.toast.gnomeInstalled);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleSaveAiConfig = async (update: AiConfigUpdate): Promise<AiPublicStatus> => {
    setBusy(true);
    aiMutationsInFlightRef.current += 1;
    const aiSeq = ++aiStatusSeqRef.current;
    try {
      const next = await updateAiConfig(update);
      if (aiStatusSeqRef.current === aiSeq) {
        aiStatusRef.current = next;
        setAiStatus(next);
      }
      showToast(t.toast.providerSaved);
      return next;
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    } finally {
      aiMutationsInFlightRef.current -= 1;
      setBusy(false);
    }
  };

  const handleLaunchCliLogin = async (provider: AiProviderKind) => {
    try {
      const res = await launchCliLogin(provider);
      showToast(res.message);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleSendChat = async (message: string, isInitialSetup = false) => {
    setAiBusy(true);
    if (!isInitialSetup) {
      setPendingChatMessage(message);
    }
    const lSeq = ledgerSeqRef.current;
    try {
      const res = await sendStrategistChat(message, isInitialSetup);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(res.ledger);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    } finally {
      setPendingChatMessage(null);
      setAiBusy(false);
    }
  };

  const handleResetLedger = async () => {
    setBusy(true);
    const lSeq = ledgerSeqRef.current;
    try {
      const next = await resetCharacterLedger();
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(next);
      }
      setSetupPhase('paths');
      setReconfiguring(false);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleToggleOverlay = async () => {
    try {
      if (status?.overlay_open) await closeOverlayWindow();
      else await openOverlayWindow('overlay');
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleToggleSecondScreen = async () => {
    try {
      if (status?.second_screen_open) await closeSecondScreenWindow();
      else await openSecondScreenWindow();
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleExportBuild = async () => {
    setBusy(true);
    try {
      const name = snapshot.character.character_name
        ? `${snapshot.character.character_name} ExileTome`
        : undefined;
      await exportBuildPlanner(name);
      showToast(t.toast.exported);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleCopyJson = async () => {
    try {
      await copyToClipboard(JSON.stringify({ snapshot, ledger }, null, 2));
      showToast(t.toast.copiedJson);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const gamepadActive = Boolean(status?.gamepad_connected) || webGamepad;
  const englishNames = aiStatus?.english_game_names ?? status?.english_game_names ?? true;
  const passiveCount =
    Object.keys(snapshot.allocated_passives).length ||
    (snapshot.oauth_passive_hashes?.length ?? 0);
  const stashTotalCount =
    (ledger?.held_items?.length ?? 0) + (ledger?.smart_stash?.items?.length ?? 0);
  const stashAlertCount = ledger?.smart_stash?.alerts?.length ?? 0;

  return (
    <div className="shell-root">
      {/* Slim 46px Brass-Hairline RPG Topbar */}
      <header className="shell-topbar">
        <div className="shell-topbar-left">
          <div className="shell-brand">
            <BrandCrest size={22} />
            <span className="shell-brand-text">
              Exile<span className="shell-brand-gold">Tome</span>
            </span>
          </div>

          <nav className="shell-nav" aria-label="Primary Navigation">
            <button
              type="button"
              className={`nav-tab ${tab === 'character' ? 'is-active' : ''}`}
              aria-current={tab === 'character' ? 'page' : undefined}
              onClick={() => setTab('character')}
            >
              <GiCrestedHelmet size={15} aria-hidden="true" />
              <span>{t.nav.character}</span>
            </button>

            <button
              type="button"
              className={`nav-tab ${tab === 'stash' ? 'is-active' : ''}`}
              aria-current={tab === 'stash' ? 'page' : undefined}
              onClick={() => setTab('stash')}
            >
              <Archive size={14} strokeWidth={1.9} aria-hidden="true" />
              <span>{t.nav.stash}</span>
              {stashTotalCount > 0 && <span className="nav-count">{stashTotalCount}</span>}
              {stashAlertCount > 0 && <span className="nav-pip is-ok" aria-hidden="true" />}
            </button>

            <button
              type="button"
              className={`nav-tab ${tab === 'strategist' ? 'is-active' : ''}`}
              aria-current={tab === 'strategist' ? 'page' : undefined}
              onClick={() => setTab('strategist')}
            >
              <GiCompass size={15} aria-hidden="true" />
              <span>{t.nav.strategist}</span>
              {ledger?.setup_completed && <span className="nav-pip is-gold" aria-hidden="true" />}
            </button>

            <button
              type="button"
              className={`nav-tab ${tab === 'passives' ? 'is-active' : ''}`}
              aria-current={tab === 'passives' ? 'page' : undefined}
              onClick={() => setTab('passives')}
            >
              <GiBranchArrow size={15} aria-hidden="true" />
              <span>{t.nav.passives}</span>
              {passiveCount > 0 && <span className="nav-count">{passiveCount}</span>}
            </button>
          </nav>
        </div>

        <div className="shell-topbar-right">
          <button
            type="button"
            className={`btn-rpg btn-sm ${status?.overlay_open ? 'btn-ok' : ''}`}
            onClick={() => void handleToggleOverlay()}
            title={t.settings.cmdOverlayDesc}
          >
            <Layers size={13} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.nav.overlay}</span>
          </button>

          <button
            type="button"
            className={`btn-rpg btn-sm ${status?.second_screen_open ? 'btn-ok' : ''}`}
            onClick={() => void handleToggleSecondScreen()}
            title={t.settings.cmdSecondScreenDesc}
          >
            <Monitor size={13} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.nav.secondScreen}</span>
          </button>

          <button
            type="button"
            className="btn-rpg btn-ghost btn-sm"
            disabled={busy}
            onClick={() => void handleSyncLog()}
            title={t.nav.sync}
            aria-label={t.nav.sync}
          >
            <RefreshCw size={13} strokeWidth={1.75} aria-hidden="true" />
            <span className={`live-dot ${apiOnline ? 'is-ok' : 'is-err'}`} aria-hidden="true" />
          </button>

          <button
            type="button"
            className="btn-rpg btn-ghost btn-sm"
            onClick={() => {
              setSettingsTab('commands');
              setSettingsOpen(true);
            }}
            title={t.settings.title}
          >
            <GiGamepad size={15} className={gamepadActive ? 'pad-ready-icon' : ''} aria-hidden="true" />
            <span>{t.nav.commands}</span>
          </button>

          <button
            type="button"
            className="btn-lang-mini"
            onClick={() => setLang(lang === 'pt-BR' ? 'en' : 'pt-BR')}
            aria-label={t.settings.language}
          >
            {lang === 'pt-BR' ? 'PT' : 'EN'}
          </button>
        </div>
      </header>

      {/* Zero-Scroll Main Stage */}
      <main className="shell-stage">
        {tab === 'character' && (
          <CharacterView
            lang={lang}
            englishNames={englishNames}
            snapshot={snapshot}
            ledger={ledger}
            status={status}
            busy={busy}
            evaluatingLabel={evaluatingLabel}
            justCapturedSlots={justCapturedSlots}
            lastCapturedInfo={lastCapturedInfo}
            onChangeCaptureMode={(m) => void handleChangeCaptureMode(m)}
            onChangeWeaponSet={(ws) => void handleChangeWeaponSet(ws)}
            onSelectActiveSkill={(gem) => void handleSelectActiveSkill(gem)}
            onUpsertSkillGroup={handleUpsertSkillGroup}
            onDeleteSkillGroup={handleDeleteSkillGroup}
            onScanSkillsScreen={handleScanSkillsScreen}
            onScanSkillsImage={handleScanSkillsImage}
            onScanScreen={() => void handleScanScreen()}
            onOpenPaste={(slot) => {
              setPasteSlot(slot);
              setPasteOpen(true);
            }}
            onOpenStash={() => setTab('stash')}
            onRemoveItem={(slot) => void handleRemoveItem(slot)}
            onRemoveJewel={(sid) => void handleRemoveJewel(sid)}
            onRemoveGem={(id) => void handleRemoveGem(id)}
            onEquipTriage={(id) => void handleEquipTriage(id)}
            onHoldTriage={(id) => void handleHoldTriage(id)}
            onDeleteTriage={(id) => void handleDeleteTriage(id)}
          />
        )}

        {tab === 'stash' && (
          <StashView
            lang={lang}
            englishNames={englishNames}
            snapshot={snapshot}
            ledger={ledger}
            status={status}
            busy={busy}
            aiBusy={aiBusy}
            onChangeCaptureMode={(m) => void handleChangeCaptureMode(m)}
            onScanStashTab={handleScanStashTab}
            onScanStashImage={handleScanStashImage}
            onUpsertStashItem={handleUpsertStashItem}
            onAdjustQuantity={handleAdjustStashQuantity}
            onDeleteStackItem={handleDeleteStashItem}
            onEquipHeld={handleEquipHeld}
            onDeleteHeld={handleDeleteHeld}
            onTagHeld={handleTagHeld}
            onRunAudit={handleRunStashAudit}
          />
        )}

        {tab === 'strategist' && (
          <StrategistView
            lang={lang}
            snapshot={snapshot}
            aiStatus={aiStatus}
            ledger={ledger}
            busy={busy}
            aiBusy={aiBusy}
            pendingUserMessage={pendingChatMessage}
            setupPhase={setupPhase}
            reconfiguring={reconfiguring}
            onSetSetupPhase={setSetupPhase}
            onSetReconfiguring={setReconfiguring}
            onSaveAiConfig={handleSaveAiConfig}
            onLaunchCliLogin={handleLaunchCliLogin}
            onTestAi={testAiConnection}
            onSendChat={handleSendChat}
            onResetLedger={handleResetLedger}
          />
        )}

        {tab === 'passives' && (
          <PassivesView
            lang={lang}
            englishNames={englishNames}
            snapshot={snapshot}
            ledger={ledger}
            busy={busy}
            aiBusy={aiBusy}
            onExportBuild={() => void handleExportBuild()}
            onChoosePassive={(id) => void handleChoosePassive(id)}
            onReanalyzePassives={() => void handleReanalyzePassives()}
            onPasteJewel={(sid) => {
              setPasteSlot(sid);
              setPasteOpen(true);
            }}
            onOpenStrategist={() => setTab('strategist')}
          />
        )}
      </main>

      <PasteModal
        open={pasteOpen}
        lang={lang}
        defaultSlot={pasteSlot}
        captureMode={status?.capture_mode ?? 'evaluate'}
        busy={busy}
        onClose={() => setPasteOpen(false)}
        onCapture={handleCaptureClipboard}
        onEvaluateImage={handleEvaluateImage}
        onScanStashImage={(b64, mime) => handleScanStashImage(b64, mime, 'auto')}
      />

      <SettingsModal
        open={settingsOpen}
        initialTab={settingsTab}
        lang={lang}
        status={status}
        aiStatus={aiStatus}
        apiOnline={apiOnline}
        gamepadActive={gamepadActive}
        busy={busy}
        onClose={() => setSettingsOpen(false)}
        onSetLang={setLang}
        onSaveAiConfig={handleSaveAiConfig}
        onLaunchCliLogin={handleLaunchCliLogin}
        onTestAi={testAiConnection}
        onToggleOverlay={() => void handleToggleOverlay()}
        onToggleSecondScreen={() => void handleToggleSecondScreen()}
        onToggleCtrlC={() => void handleToggleCtrlC()}
        onToggleEnglishNames={() => void handleToggleEnglishNames()}
        onInstallGnomeBridge={() => void handleInstallGnomeBridge()}
        onClearEvalCache={() => void handleClearEvalCache()}
        onRefreshSkillTree={() => void handleRefreshSkillTree()}
        onExportBuild={() => void handleExportBuild()}
        onCopyJson={() => void handleCopyJson()}
      />

      {toast && (
        <div className="toast-anchor">
          <div
            className={`rpg-toast ${toast.isError ? 'is-err' : 'is-ok'}`}
            role={toast.isError ? 'alert' : 'status'}
            aria-live={toast.isError ? 'assertive' : 'polite'}
          >
            <span>{toast.text}</span>
            <button
              type="button"
              className="btn-icon-quiet"
              aria-label="Dismiss"
              onClick={() => setToast(null)}
            >
              <X size={13} strokeWidth={2} aria-hidden="true" />
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
