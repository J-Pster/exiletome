import { Fragment, ReactNode, useCallback, useEffect, useRef, useState } from 'react';
import {
  ChevronDown,
  ChevronRight,
  Copy,
  Gamepad2,
  Layers,
  RefreshCw,
  Settings,
  X,
} from 'lucide-react';
import {
  captureClipboardItem,
  checkApiHealth,
  closeOverlayWindow,
  copyToClipboard,
  deleteTriageDrop,
  equipTriageDrop,
  evaluateVisionImageBase64,
  exportBuildPlanner,
  fetchAiStatus,
  fetchLedger,
  fetchSnapshot,
  fetchStatus,
  launchCliLogin,
  openOverlayWindow,
  probeApiHealth,
  removeCapturedGem,
  removeEquippedItem,
  resetCharacterLedger,
  scanScreenNow,
  sendStrategistChat,
  setCaptureMode,
  setClipboardWatcher,
  subscribeLiveEvents,
  syncClientLogNow,
  testAiConnection,
  toggleLedgerPassive,
  updateAiConfig,
} from './api';
import { BrandMark } from './components/BrandMark';
import { EquipmentPaperdoll } from './components/EquipmentPaperdoll';
import { PasteItemDialog, SettingsSheet } from './components/Modals';
import { PassivesView } from './components/PassivesView';
import { StrategistView } from './components/StrategistView';
import { UI_COPY } from './i18n';
import {
  AiConfigUpdate,
  AiProviderKind,
  AiPublicStatus,
  CaptureMode,
  CharacterLedger,
  GearSlot,
  Language,
  LiveCharacterSnapshot,
  OverlayMode,
  RuntimeStatus,
} from './types';

type TabId = 'character' | 'strategist' | 'passives';
type ActiveOverlay = 'paste' | 'settings' | null;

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

const LANG_STORAGE_KEY = 'exiletome.lang';

function readStoredLang(): Language {
  try {
    const stored = window.localStorage.getItem(LANG_STORAGE_KEY);
    if (stored === 'en' || stored === 'pt-BR') return stored;
  } catch {
    // ignore storage errors in restricted webviews
  }
  return 'pt-BR';
}

export function App() {
  const [lang, setLangState] = useState<Language>(readStoredLang);
  const langRef = useRef<Language>(lang);
  langRef.current = lang;
  const aiStatusSeqRef = useRef(0);
  const setLang = useCallback((next: Language) => {
    setLangState(next);
    langRef.current = next;
    try {
      window.localStorage.setItem(LANG_STORAGE_KEY, next);
    } catch {
      // ignore
    }
    const aiSeqBefore = ++aiStatusSeqRef.current;
    void updateAiConfig({ response_language: next })
      .then((nextAi) => {
        if (aiStatusSeqRef.current === aiSeqBefore) {
          setAiStatus(nextAi);
        }
      })
      .catch(() => {
        // ignore transient backend unavailability during startup
      });
  }, []);
  const [tab, setTab] = useState<TabId>('character');
  const [snapshot, setSnapshot] = useState<LiveCharacterSnapshot>(EMPTY_SNAPSHOT);
  const [status, setStatus] = useState<RuntimeStatus | null>(null);
  const [aiStatus, setAiStatus] = useState<AiPublicStatus | null>(null);
  const [ledger, setLedger] = useState<CharacterLedger | null>(null);
  const [apiOnline, setApiOnline] = useState(false);
  const [webGamepadConnected, setWebGamepadConnected] = useState(false);
  const [busy, setBusy] = useState(false);
  const [aiBusy, setAiBusy] = useState(false);
  const [evaluatingLabel, setEvaluatingLabel] = useState<string | null>(null);
  const [forceSetupStep, setForceSetupStep] = useState<1 | 2 | 3 | null>(null);
  const [toast, setToast] = useState<{ text: string; isError?: boolean } | null>(null);

  const [activeOverlay, setActiveOverlay] = useState<ActiveOverlay>(null);
  const [pasteSlot, setPasteSlot] = useState<GearSlot | undefined>(undefined);
  const [activityExpanded, setActivityExpanded] = useState(false);

  const pasteOpen = activeOverlay === 'paste';
  const settingsOpen = activeOverlay === 'settings';

  // Sequence guards preserving strict concurrency safety across live events + startup probes
  const latestApiErrorRef = useRef<string | null>(null);
  const statusEventSeqRef = useRef(0);
  const snapshotEventSeqRef = useRef(0);
  const ledgerEventSeqRef = useRef(0);
  const healthProbeSeqRef = useRef(0);
  const removingItemRef = useRef(false);
  const togglingCtrlCRef = useRef(false);
  const settingsBtnRef = useRef<HTMLButtonElement>(null);

  const t = UI_COPY[lang];

  const showToast = useCallback((text: string, isError = false) => {
    setToast({ text, isError });
    window.setTimeout(() => {
      setToast((prev) => (prev?.text === text ? null : prev));
    }, 4500);
  }, []);

  const refreshStatusAndHealth = useCallback(
    async (withStartupRetry = false, notifyError = false, isCancelled?: () => boolean) => {
      const statusSeqAtStart = statusEventSeqRef.current;
      const aiSeqAtStart = aiStatusSeqRef.current;
      try {
        const [st, ai] = await Promise.all([fetchStatus(), fetchAiStatus().catch(() => null)]);
        if (isCancelled?.()) return;
        if (ai && aiStatusSeqRef.current === aiSeqAtStart) {
          setAiStatus(ai);
        }
        if (statusEventSeqRef.current !== statusSeqAtStart) return;
        latestApiErrorRef.current = st.api_error ?? null;
        setStatus(st);
        if (st.api_error) {
          healthProbeSeqRef.current += 1;
          setApiOnline(false);
          if (notifyError) {
            showToast(st.api_error, true);
          }
          return;
        }
        const probeSeq = ++healthProbeSeqRef.current;
        const healthy = withStartupRetry ? await probeApiHealth() : await checkApiHealth();
        if (
          isCancelled?.() ||
          latestApiErrorRef.current ||
          healthProbeSeqRef.current !== probeSeq ||
          statusEventSeqRef.current !== statusSeqAtStart
        ) {
          return;
        }
        setApiOnline(healthy);
      } catch {
        if (!isCancelled?.() && statusEventSeqRef.current === statusSeqAtStart) {
          setApiOnline(false);
        }
      }
    },
    [showToast],
  );

  const refreshAll = useCallback(
    async (isCancelled?: () => boolean) => {
      const statusSeqAtStart = statusEventSeqRef.current;
      const snapshotSeqAtStart = snapshotEventSeqRef.current;
      const ledgerSeqAtStart = ledgerEventSeqRef.current;
      const aiSeqAtStart = aiStatusSeqRef.current;
      try {
        const [st, snap, led, ai] = await Promise.all([
          fetchStatus(),
          fetchSnapshot(),
          fetchLedger().catch(() => null),
          fetchAiStatus().catch(() => null),
        ]);
        if (isCancelled?.()) return;
        if (snapshotEventSeqRef.current === snapshotSeqAtStart) {
          setSnapshot(snap);
        }
        if (led && ledgerEventSeqRef.current === ledgerSeqAtStart) {
          setLedger(led);
        }
        if (ai && aiStatusSeqRef.current === aiSeqAtStart) {
          setAiStatus(ai);
        }
        if (statusEventSeqRef.current !== statusSeqAtStart) return;
        latestApiErrorRef.current = st.api_error ?? null;
        setStatus(st);
        if (st.api_error) {
          healthProbeSeqRef.current += 1;
          setApiOnline(false);
          showToast(st.api_error, true);
          return;
        }
        const probeSeq = ++healthProbeSeqRef.current;
        const healthy = await probeApiHealth();
        if (
          isCancelled?.() ||
          latestApiErrorRef.current ||
          healthProbeSeqRef.current !== probeSeq ||
          statusEventSeqRef.current !== statusSeqAtStart
        ) {
          return;
        }
        setApiOnline(healthy);
      } catch {
        if (!isCancelled?.() && statusEventSeqRef.current === statusSeqAtStart) {
          setApiOnline(false);
        }
      }
    },
    [showToast],
  );

  useEffect(() => {
    let cancelled = false;
    const isCancelled = () => cancelled;

    refreshAll(isCancelled);
    const unsub = subscribeLiveEvents({
      onSnapshot: (nextSnap) => {
        if (cancelled) return;
        snapshotEventSeqRef.current += 1;
        setSnapshot(nextSnap);
      },
      onLedger: (nextLedger) => {
        if (cancelled) return;
        ledgerEventSeqRef.current += 1;
        setLedger(nextLedger);
      },
      onClipboardCaptured: (info) => {
        if (cancelled) return;
        showToast(`${info.name} (${info.slot})`);
      },
      onEvaluatingDrop: (info) => {
        if (cancelled) return;
        setEvaluatingLabel(info.name);
      },
      onDropEvaluated: (ev) => {
        if (cancelled) return;
        setEvaluatingLabel(null);
        showToast(`${ev.verdict} (${ev.score}) — ${ev.item.name}`);
      },
      onLevelUpAlert: (alert) => {
        if (cancelled) return;
        const currentLang = langRef.current;
        const banner = UI_COPY[currentLang].overlay.levelUpBanner;
        const nextNode =
          currentLang === 'pt-BR'
            ? alert.next_passive_pt || alert.next_passive_en
            : alert.next_passive_en || alert.next_passive_pt;
        showToast(nextNode ? `${banner} ${nextNode}` : banner);
      },
      onAiError: (info) => {
        if (cancelled) return;
        setEvaluatingLabel(null);
        showToast(info.error, true);
      },
      onStatus: (nextStatus) => {
        if (cancelled) return;
        statusEventSeqRef.current += 1;
        latestApiErrorRef.current = nextStatus.api_error ?? null;
        setStatus(nextStatus);
        if (nextStatus.api_error) {
          healthProbeSeqRef.current += 1;
          setApiOnline(false);
          showToast(nextStatus.api_error, true);
        } else if (nextStatus.api_listening) {
          const probeSeq = ++healthProbeSeqRef.current;
          checkApiHealth().then((healthy) => {
            if (cancelled || latestApiErrorRef.current || healthProbeSeqRef.current !== probeSeq) {
              return;
            }
            setApiOnline(healthy);
          });
        } else {
          healthProbeSeqRef.current += 1;
          setApiOnline(false);
        }
      },
    });

    const onFocus = () => {
      void refreshStatusAndHealth(false, false, isCancelled);
    };
    window.addEventListener('focus', onFocus);

    // Web Gamepad API cross-platform controller detection
    const checkWebGamepads = () => {
      const pads = typeof navigator.getGamepads === 'function' ? navigator.getGamepads() : [];
      setWebGamepadConnected(Array.from(pads).some(Boolean));
    };
    checkWebGamepads();
    window.addEventListener('gamepadconnected', checkWebGamepads);
    window.addEventListener('gamepaddisconnected', checkWebGamepads);
    const onStorage = (e: StorageEvent) => {
      if (e.key === LANG_STORAGE_KEY && (e.newValue === 'en' || e.newValue === 'pt-BR')) {
        langRef.current = e.newValue;
        setLangState(e.newValue);
      }
    };
    window.addEventListener('storage', onStorage);

    return () => {
      cancelled = true;
      window.removeEventListener('focus', onFocus);
      window.removeEventListener('gamepadconnected', checkWebGamepads);
      window.removeEventListener('gamepaddisconnected', checkWebGamepads);
      window.removeEventListener('storage', onStorage);
      unsub();
    };
  }, [refreshAll, refreshStatusAndHealth, showToast]);

  const handleSyncLog = async () => {
    setBusy(true);
    const snapshotSeqBefore = snapshotEventSeqRef.current;
    try {
      const next = await syncClientLogNow();
      if (snapshotEventSeqRef.current === snapshotSeqBefore) {
        snapshotEventSeqRef.current += 1;
        setSnapshot(next);
      }
      const ledgerSeqBeforeFetch = ledgerEventSeqRef.current;
      const led = await fetchLedger().catch(() => null);
      if (led && ledgerEventSeqRef.current === ledgerSeqBeforeFetch) {
        ledgerEventSeqRef.current += 1;
        setLedger(led);
      }
      showToast(t.toasts.synced);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleCopyJson = async () => {
    try {
      await copyToClipboard(JSON.stringify({ snapshot, ledger }, null, 2));
      showToast(t.toasts.copiedJson);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleToggleCtrlCWatcher = async () => {
    if (togglingCtrlCRef.current) return;
    if (!status) {
      showToast(t.toasts.serviceUnavailable, true);
      return;
    }
    togglingCtrlCRef.current = true;
    try {
      const next = await setClipboardWatcher(!status.clipboard_watcher_enabled);
      statusEventSeqRef.current += 1;
      setStatus((prev) => (prev ? { ...prev, clipboard_watcher_enabled: next } : prev));
      showToast(next ? t.gear.ctrlCActive : t.gear.ctrlCPaused);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      togglingCtrlCRef.current = false;
    }
  };

  const handleChangeCaptureMode = async (mode: CaptureMode) => {
    try {
      const next = await setCaptureMode(mode);
      statusEventSeqRef.current += 1;
      setStatus((prev) => (prev ? { ...prev, capture_mode: next } : prev));
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleCaptureClipboard = async (
    rawText: string,
    slotOverride?: string,
    mode?: CaptureMode,
  ) => {
    setBusy(true);
    const ledgerSeqBefore = ++ledgerEventSeqRef.current;
    try {
      const res = await captureClipboardItem(rawText, slotOverride, mode);
      if (res.kind === 'evaluated' && res.evaluation && res.ledger) {
        if (ledgerEventSeqRef.current === ledgerSeqBefore) {
          setLedger(res.ledger);
        }
        showToast(`${res.evaluation.verdict} (${res.evaluation.score}) — ${res.evaluation.item.name}`);
      } else {
        const snapshotSeqBeforeFetch = snapshotEventSeqRef.current;
        const snap = await fetchSnapshot();
        if (snapshotEventSeqRef.current === snapshotSeqBeforeFetch) {
          snapshotEventSeqRef.current += 1;
          setSnapshot(snap);
        }
        const label = res.item?.name ?? res.gem?.name ?? 'Captured';
        showToast(`${label} (${res.slot ?? 'Gem'})`);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    } finally {
      setBusy(false);
    }
  };

  const handleEvaluateImage = async (imageBase64: string, mimeType: string) => {
    setBusy(true);
    setEvaluatingLabel('Vision');
    const ledgerSeqBefore = ++ledgerEventSeqRef.current;
    try {
      const res = await evaluateVisionImageBase64(imageBase64, mimeType);
      if (ledgerEventSeqRef.current === ledgerSeqBefore) {
        setLedger(res.ledger);
      }
      showToast(`${res.evaluation.verdict} (${res.evaluation.score}) — ${res.evaluation.item.name}`);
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
    try {
      const ev = await scanScreenNow();
      const ledgerSeqBeforeFetch = ledgerEventSeqRef.current;
      const led = await fetchLedger().catch(() => null);
      if (led && ledgerEventSeqRef.current === ledgerSeqBeforeFetch) {
        ledgerEventSeqRef.current += 1;
        setLedger(led);
      }
      showToast(`${ev.verdict} (${ev.score}) — ${ev.item.name}`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setEvaluatingLabel(null);
      setBusy(false);
    }
  };

  const handleRemoveItem = async (slot: GearSlot) => {
    if (busy || removingItemRef.current) return;
    removingItemRef.current = true;
    setBusy(true);
    try {
      await removeEquippedItem(slot);
      const snapshotSeqBeforeFetch = snapshotEventSeqRef.current;
      const snap = await fetchSnapshot();
      if (snapshotEventSeqRef.current === snapshotSeqBeforeFetch) {
        snapshotEventSeqRef.current += 1;
        setSnapshot(snap);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      removingItemRef.current = false;
      setBusy(false);
    }
  };

  const handleRemoveGem = async (gemId: string) => {
    if (busy) return;
    setBusy(true);
    try {
      await removeCapturedGem(gemId);
      const snapshotSeqBeforeFetch = snapshotEventSeqRef.current;
      const snap = await fetchSnapshot();
      if (snapshotEventSeqRef.current === snapshotSeqBeforeFetch) {
        snapshotEventSeqRef.current += 1;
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
    const snapSeqBefore = ++snapshotEventSeqRef.current;
    const ledgerSeqBefore = ++ledgerEventSeqRef.current;
    try {
      const res = await equipTriageDrop(evalId);
      if (snapshotEventSeqRef.current === snapSeqBefore) {
        setSnapshot(res.snapshot);
      }
      if (ledgerEventSeqRef.current === ledgerSeqBefore) {
        setLedger(res.ledger);
      }
      showToast(t.toasts.equippedDrop);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteTriage = async (evalId: string) => {
    const ledgerSeqBefore = ++ledgerEventSeqRef.current;
    try {
      const next = await deleteTriageDrop(evalId);
      if (ledgerEventSeqRef.current === ledgerSeqBefore) {
        setLedger(next);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleSaveAiConfig = async (update: AiConfigUpdate) => {
    setBusy(true);
    const aiSeqBefore = ++aiStatusSeqRef.current;
    try {
      const nextAi = await updateAiConfig(update);
      if (aiStatusSeqRef.current === aiSeqBefore) {
        setAiStatus(nextAi);
      }
      showToast(t.toasts.providerSaved);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    } finally {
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
    const ledgerSeqBefore = ++ledgerEventSeqRef.current;
    try {
      const res = await sendStrategistChat(message, isInitialSetup);
      if (ledgerEventSeqRef.current === ledgerSeqBefore) {
        setLedger(res.ledger);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    } finally {
      setAiBusy(false);
    }
  };

  const handleToggleRoadmapPassive = async (id: string) => {
    const ledgerSeqBefore = ++ledgerEventSeqRef.current;
    try {
      const next = await toggleLedgerPassive(id);
      if (ledgerEventSeqRef.current === ledgerSeqBefore) {
        setLedger(next);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleResetLedger = async () => {
    setBusy(true);
    const ledgerSeqBefore = ++ledgerEventSeqRef.current;
    try {
      const next = await resetCharacterLedger();
      if (ledgerEventSeqRef.current === ledgerSeqBefore) {
        setLedger(next);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleToggleOverlay = async () => {
    try {
      if (status?.overlay_open) {
        await closeOverlayWindow();
      } else {
        const mode: OverlayMode = status?.overlay_mode === 'dock' ? 'dock' : 'overlay';
        await openOverlayWindow(mode);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleOpenOverlayMode = async (mode: OverlayMode) => {
    try {
      await openOverlayWindow(mode);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleCloseOverlay = async () => {
    try {
      await closeOverlayWindow();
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
      showToast(t.toasts.exported);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const gamepadActive = Boolean(status?.gamepad_connected) || webGamepadConnected;
  const passiveCount =
    Object.keys(snapshot.allocated_passives).length ||
    (snapshot.oauth_passive_hashes?.length ?? 0);
  const char = snapshot.character;
  const hasCharacter = Boolean(
    char.character_name ||
      char.class_or_ascendancy ||
      char.level != null ||
      passiveCount > 0 ||
      Object.keys(snapshot.equipped_items).length > 0 ||
      (snapshot.captured_gems?.length ?? 0) > 0,
  );
  const charMetaItems: Array<{ key: string; node: ReactNode }> = [];
  if (char.class_or_ascendancy) {
    charMetaItems.push({
      key: 'class',
      node: <span className="char-class">{char.class_or_ascendancy}</span>,
    });
  }
  if (char.estimated_act != null) {
    charMetaItems.push({
      key: 'act',
      node: (
        <span>
          {t.character.act} {char.estimated_act}
        </span>
      ),
    });
  }
  if (char.current_scene_name) {
    charMetaItems.push({
      key: 'scene',
      node: <span>{char.current_scene_name}</span>,
    });
  }

  return (
    <div className="app-root">
      {/* Slim 56px Top Navigation Bar */}
      <header className="topbar">
        <div className="topbar-left">
          <div className="brand-lockup">
            <BrandMark size={24} />
            <span>
              Exile<span className="brand-accent">Tome</span>
            </span>
          </div>

          <nav className="primary-tabs" aria-label="Main navigation">
            <button
              type="button"
              className={`tab-btn ${tab === 'character' ? 'active' : ''}`}
              aria-current={tab === 'character' ? 'page' : undefined}
              onClick={() => setTab('character')}
            >
              <span>{t.nav.character}</span>
            </button>
            <button
              type="button"
              className={`tab-btn ${tab === 'strategist' ? 'active' : ''}`}
              aria-current={tab === 'strategist' ? 'page' : undefined}
              onClick={() => setTab('strategist')}
            >
              <span>{t.nav.strategist}</span>
              {ledger?.setup_completed && <span className="tab-count">AI</span>}
            </button>
            <button
              type="button"
              className={`tab-btn ${tab === 'passives' ? 'active' : ''}`}
              aria-current={tab === 'passives' ? 'page' : undefined}
              onClick={() => setTab('passives')}
            >
              <span>{t.nav.passives}</span>
              {passiveCount > 0 && <span className="tab-count">{passiveCount}</span>}
            </button>
          </nav>
        </div>

        <div className="topbar-right">
          {gamepadActive && (
            <span className="chip ok" title={t.settings.gamepadChordsSub}>
              <Gamepad2 size={13} strokeWidth={1.75} style={{ marginRight: 4 }} aria-hidden="true" />
              {t.status.gamepadReady}
            </span>
          )}

          <button
            type="button"
            className={`btn btn-sm ${status?.overlay_open ? 'btn-ok' : ''}`}
            onClick={() => void handleToggleOverlay()}
          >
            <Layers size={14} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.nav.hud}</span>
          </button>

          <div
            className={`live-indicator ${apiOnline ? 'online' : 'offline'}`}
            title={char.last_log_timestamp ?? undefined}
          >
            <span className="live-dot" aria-hidden="true" />
            <span>{apiOnline ? t.status.live : t.status.offline}</span>
          </div>

          <button
            type="button"
            className="btn btn-sm"
            disabled={busy}
            onClick={handleSyncLog}
          >
            <RefreshCw size={14} strokeWidth={1.75} aria-hidden="true" />
            <span>{busy ? t.status.syncing : t.status.sync}</span>
          </button>

          <div className="lang-toggle" role="group" aria-label="Language">
            <button
              type="button"
              className={lang === 'en' ? 'active' : ''}
              onClick={() => setLang('en')}
            >
              EN
            </button>
            <button
              type="button"
              className={lang === 'pt-BR' ? 'active' : ''}
              onClick={() => setLang('pt-BR')}
            >
              PT
            </button>
          </div>

          <button
            ref={settingsBtnRef}
            type="button"
            className="btn btn-ghost btn-icon"
            aria-label={t.nav.settings}
            aria-expanded={settingsOpen}
            onClick={() => setActiveOverlay('settings')}
          >
            <Settings size={17} strokeWidth={1.75} aria-hidden="true" />
          </button>
        </div>
      </header>

      <main className="workspace">
        <div className="workspace-inner">
          {tab === 'character' && (
            <>
              <section className="char-header" aria-label="Character summary">
                {hasCharacter ? (
                  <>
                    <div className="char-identity">
                      <div className="char-title-row">
                        <h1 className="char-name">{char.character_name ?? 'Exile'}</h1>
                        {char.level != null && (
                          <span className="char-level-pill">
                            {t.character.levelShort} {char.level}
                          </span>
                        )}
                        {ledger?.archetype && <span className="chip accent">{ledger.archetype}</span>}
                      </div>
                      {charMetaItems.length > 0 && (
                        <div className="char-meta-row">
                          {charMetaItems.map((item, idx) => (
                            <Fragment key={item.key}>
                              {idx > 0 && <span className="meta-sep">·</span>}
                              {item.node}
                            </Fragment>
                          ))}
                        </div>
                      )}
                    </div>

                    <div className="char-actions">
                      <button type="button" className="btn btn-sm" onClick={handleCopyJson}>
                        <Copy size={14} strokeWidth={1.75} aria-hidden="true" />
                        <span>{t.status.copyJson}</span>
                      </button>
                    </div>
                  </>
                ) : (
                  <div className="char-identity">
                    <h1 className="char-name">{t.character.emptyTitle}</h1>
                    <div className="char-meta-row">{t.character.emptyHint}</div>
                  </div>
                )}
              </section>

              <EquipmentPaperdoll
                lang={lang}
                snapshot={snapshot}
                ledger={ledger}
                status={status}
                busy={busy}
                evaluatingLabel={evaluatingLabel}
                onToggleCtrlCWatcher={handleToggleCtrlCWatcher}
                onChangeCaptureMode={handleChangeCaptureMode}
                onScanScreen={handleScanScreen}
                onOpenManualPaste={(slot) => {
                  setPasteSlot(slot);
                  setActiveOverlay('paste');
                }}
                onRemoveItem={handleRemoveItem}
                onRemoveGem={handleRemoveGem}
                onEquipTriage={handleEquipTriage}
                onDeleteTriage={handleDeleteTriage}
              />

              {snapshot.recent_events.length > 0 && (
                <section className="panel" style={{ gap: activityExpanded ? 10 : 0 }}>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    style={{
                      justifyContent: 'space-between',
                      width: '100%',
                      padding: '0 4px',
                      height: 28,
                    }}
                    aria-expanded={activityExpanded}
                    onClick={() => setActivityExpanded((v) => !v)}
                  >
                    <span className="panel-title">
                      {activityExpanded ? (
                        <ChevronDown size={15} strokeWidth={1.75} aria-hidden="true" />
                      ) : (
                        <ChevronRight size={15} strokeWidth={1.75} aria-hidden="true" />
                      )}
                      <span>{t.character.activity}</span>
                      <span className="count-muted">{snapshot.recent_events.length}</span>
                    </span>
                    <span className="activity-time">
                      {snapshot.recent_events[0]?.message.replace(/\s*\([^)]*\)\s*$/, '')}
                    </span>
                  </button>

                  {activityExpanded && (
                    <div className="activity-list">
                      {snapshot.recent_events.slice(0, 8).map((ev, idx) => (
                        <div key={`${ev.timestamp}-${idx}`} className="activity-row">
                          <span className="activity-time">{ev.timestamp || '--'}</span>
                          <span>{ev.message}</span>
                        </div>
                      ))}
                    </div>
                  )}
                </section>
              )}
            </>
          )}

          {tab === 'strategist' && (
            <StrategistView
              lang={lang}
              snapshot={snapshot}
              status={status}
              aiStatus={aiStatus}
              ledger={ledger}
              busy={busy}
              aiBusy={aiBusy}
              forceSetupStep={forceSetupStep}
              onClearForceSetupStep={() => setForceSetupStep(null)}
              onSaveAiConfig={handleSaveAiConfig}
              onLaunchCliLogin={handleLaunchCliLogin}
              onTestAi={testAiConnection}
              onToggleCtrlCWatcher={handleToggleCtrlCWatcher}
              onEnsureEquipMode={() => void handleChangeCaptureMode('equip')}
              onScanScreen={handleScanScreen}
              onSendChat={handleSendChat}
              onToggleRoadmapPassive={handleToggleRoadmapPassive}
              onResetLedger={handleResetLedger}
            />
          )}

          {tab === 'passives' && (
            <PassivesView
              lang={lang}
              snapshot={snapshot}
              ledger={ledger}
              busy={busy}
              onExportBuild={handleExportBuild}
              onToggleRoadmapPassive={handleToggleRoadmapPassive}
              onOpenStrategist={() => setTab('strategist')}
            />
          )}
        </div>
      </main>

      <PasteItemDialog
        open={pasteOpen}
        lang={lang}
        defaultSlot={pasteSlot}
        captureMode={status?.capture_mode ?? 'equip'}
        busy={busy}
        onClose={() => setActiveOverlay((prev) => (prev === 'paste' ? null : prev))}
        onCapture={handleCaptureClipboard}
        onEvaluateImage={handleEvaluateImage}
      />

      <SettingsSheet
        open={settingsOpen}
        lang={lang}
        status={status}
        aiStatus={aiStatus}
        apiOnline={apiOnline}
        gamepadActive={gamepadActive}
        busy={busy}
        onClose={() => setActiveOverlay((prev) => (prev === 'settings' ? null : prev))}
        onSetLang={setLang}
        onConfigureAi={() => {
          setTab('strategist');
          setForceSetupStep(1);
        }}
        onOpenOverlay={handleOpenOverlayMode}
        onCloseOverlay={handleCloseOverlay}
        onExportBuild={handleExportBuild}
        onToggleCtrlC={handleToggleCtrlCWatcher}
        onCopyJson={handleCopyJson}
      />

      {toast && (
        <div className="toast-container">
          <div
            className={`toast-bar ${toast.isError ? 'error' : ''}`}
            role={toast.isError ? 'alert' : 'status'}
            aria-live={toast.isError ? 'assertive' : 'polite'}
            aria-atomic="true"
          >
            <span>{toast.text}</span>
            <button
              type="button"
              className="toast-dismiss"
              aria-label="Dismiss"
              onClick={() => setToast(null)}
            >
              <X size={15} strokeWidth={1.75} aria-hidden="true" />
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
