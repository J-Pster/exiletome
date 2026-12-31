import { useEffect, useRef, useState } from 'react';
import {
  Camera,
  Check,
  ClipboardCopy,
  Gamepad2,
  GitBranch,
  Layers,
  Monitor,
  Radio,
  Scale,
  TrendingUp,
  X,
} from 'lucide-react';
import {
  closeOverlayWindow,
  deleteTriageDrop,
  equipTriageDrop,
  fetchLedger,
  fetchSnapshot,
  fetchStatus,
  openOverlayWindow,
  scanScreenNow,
  setCaptureMode,
  setClipboardWatcher,
  subscribeLiveEvents,
  updateAiConfig,
} from '../api';
import { UI_COPY } from '../i18n';
import {
  CaptureMode,
  CharacterLedger,
  DropVerdict,
  EvaluatedDrop,
  Language,
  LevelUpAlertPayload,
  LiveCharacterSnapshot,
  OverlayMode,
  RuntimeStatus,
} from '../types';
import { BrandMark } from './BrandMark';

function verdictClass(verdict: DropVerdict): string {
  switch (verdict) {
    case 'UPGRADE':
      return 'verdict-upgrade';
    case 'CRAFT':
      return 'verdict-craft';
    case 'KEEP':
      return 'verdict-keep';
    case 'SELL':
      return 'verdict-sell';
  }
}

const LANG_STORAGE_KEY = 'exiletome.lang';

function readStoredLang(): Language {
  try {
    const stored = window.localStorage.getItem(LANG_STORAGE_KEY);
    if (stored === 'en' || stored === 'pt-BR') return stored;
  } catch {
    // ignore
  }
  return 'pt-BR';
}

export function OverlayHud() {
  const [lang, setLangState] = useState<Language>(readStoredLang);
  const toggleLang = () => {
    setLangState((prev) => {
      const next: Language = prev === 'pt-BR' ? 'en' : 'pt-BR';
      try {
        window.localStorage.setItem(LANG_STORAGE_KEY, next);
      } catch {
        // ignore
      }
      void updateAiConfig({ response_language: next }).catch(() => {
        // ignore transient backend unavailability
      });
      return next;
    });
  };
  const [status, setStatus] = useState<RuntimeStatus | null>(null);
  const [snapshot, setSnapshot] = useState<LiveCharacterSnapshot | null>(null);
  const [ledger, setLedger] = useState<CharacterLedger | null>(null);
  const [evaluatingName, setEvaluatingName] = useState<string | null>(null);
  const [levelAlert, setLevelAlert] = useState<LevelUpAlertPayload | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const statusEventSeqRef = useRef(0);
  const snapshotEventSeqRef = useRef(0);
  const ledgerEventSeqRef = useRef(0);
  const levelAlertTimerRef = useRef<number | null>(null);

  const t = UI_COPY[lang];

  useEffect(() => {
    let cancelled = false;
    const statusSeqAtStart = statusEventSeqRef.current;
    const snapshotSeqAtStart = snapshotEventSeqRef.current;
    const ledgerSeqAtStart = ledgerEventSeqRef.current;

    Promise.all([fetchStatus(), fetchSnapshot(), fetchLedger()])
      .then(([st, snap, led]) => {
        if (cancelled) return;
        if (statusEventSeqRef.current === statusSeqAtStart) setStatus(st);
        if (snapshotEventSeqRef.current === snapshotSeqAtStart) setSnapshot(snap);
        if (ledgerEventSeqRef.current === ledgerSeqAtStart) setLedger(led);
      })
      .catch((err) => {
        if (!cancelled) {
          setErrorMsg(err instanceof Error ? err.message : String(err));
        }
      });

    const unsub = subscribeLiveEvents({
      onSnapshot: (snap) => {
        snapshotEventSeqRef.current += 1;
        setSnapshot(snap);
      },
      onStatus: (st) => {
        statusEventSeqRef.current += 1;
        setStatus(st);
      },
      onLedger: (led) => {
        ledgerEventSeqRef.current += 1;
        setLedger(led);
      },
      onEvaluatingDrop: (info) => {
        setErrorMsg(null);
        setEvaluatingName(info.name);
      },
      onDropEvaluated: () => {
        setEvaluatingName(null);
        setErrorMsg(null);
      },
      onLevelUpAlert: (alert) => {
        setLevelAlert(alert);
        if (levelAlertTimerRef.current !== null) {
          window.clearTimeout(levelAlertTimerRef.current);
        }
        levelAlertTimerRef.current = window.setTimeout(() => {
          levelAlertTimerRef.current = null;
          setLevelAlert(null);
        }, 15000);
      },
      onAiError: (info) => {
        setEvaluatingName(null);
        setErrorMsg(info.error);
      },
    });

    const onStorage = (e: StorageEvent) => {
      if (e.key === LANG_STORAGE_KEY && (e.newValue === 'en' || e.newValue === 'pt-BR')) {
        setLangState(e.newValue);
      }
    };
    window.addEventListener('storage', onStorage);

    return () => {
      cancelled = true;
      if (levelAlertTimerRef.current !== null) {
        window.clearTimeout(levelAlertTimerRef.current);
        levelAlertTimerRef.current = null;
      }
      window.removeEventListener('storage', onStorage);
      unsub();
    };
  }, []);

  const overlayMode: OverlayMode = status?.overlay_mode === 'dock' ? 'dock' : 'overlay';
  const captureMode: CaptureMode = status?.capture_mode ?? 'evaluate';
  const ctrlCActive = Boolean(status?.clipboard_watcher_enabled);
  const nextPassive = ledger?.passive_roadmap.find((p) => !p.completed) ?? null;
  const latestDrop: EvaluatedDrop | null = ledger?.triage_items[0] ?? null;

  const handleToggleMode = async (nextMode: OverlayMode) => {
    try {
      setErrorMsg(null);
      await openOverlayWindow(nextMode);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  };

  const handleToggleCapture = async () => {
    if (!status) return;
    try {
      setErrorMsg(null);
      const next = await setClipboardWatcher(!status.clipboard_watcher_enabled);
      statusEventSeqRef.current += 1;
      setStatus((prev) => (prev ? { ...prev, clipboard_watcher_enabled: next } : prev));
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  };

  const handleModeSwitch = async (mode: CaptureMode) => {
    try {
      setErrorMsg(null);
      const next = await setCaptureMode(mode);
      statusEventSeqRef.current += 1;
      setStatus((prev) => (prev ? { ...prev, capture_mode: next } : prev));
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  };

  const handleCloseOverlay = async () => {
    try {
      setErrorMsg(null);
      await closeOverlayWindow();
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  };

  const handleScan = async () => {
    setBusy(true);
    setErrorMsg(null);
    setEvaluatingName('Screen Scan');
    try {
      await scanScreenNow();
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setEvaluatingName(null);
      setBusy(false);
    }
  };

  const handleEquip = async (id: string) => {
    setBusy(true);
    const snapSeqBefore = ++snapshotEventSeqRef.current;
    const ledgerSeqBefore = ++ledgerEventSeqRef.current;
    try {
      setErrorMsg(null);
      const res = await equipTriageDrop(id);
      if (snapshotEventSeqRef.current === snapSeqBefore) {
        setSnapshot(res.snapshot);
      }
      if (ledgerEventSeqRef.current === ledgerSeqBefore) {
        setLedger(res.ledger);
      }
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDismiss = async (id: string) => {
    setBusy(true);
    const ledgerSeqBefore = ++ledgerEventSeqRef.current;
    try {
      setErrorMsg(null);
      const next = await deleteTriageDrop(id);
      if (ledgerEventSeqRef.current === ledgerSeqBefore) {
        setLedger(next);
      }
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="hud-root">
      {/* Draggable compact titlebar */}
      <header className="hud-header" data-tauri-drag-region>
        <div className="hud-brand" data-tauri-drag-region>
          <BrandMark size={18} />
          <span className="hud-char-name">
            {snapshot?.character.character_name ?? t.overlay.title}
          </span>
          {snapshot?.character.level != null && (
            <span className="hud-level">
              {t.character.levelShort} {snapshot.character.level}
            </span>
          )}
        </div>

        <div className="hud-controls">
          <button
            type="button"
            className={`hud-mode-btn ${overlayMode === 'overlay' ? 'active' : ''}`}
            title={t.overlay.modeOverlay}
            onClick={() => void handleToggleMode('overlay')}
          >
            <Layers size={12} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.overlay.modeOverlay}</span>
          </button>
          <button
            type="button"
            className={`hud-mode-btn ${overlayMode === 'dock' ? 'active' : ''}`}
            title={t.overlay.modeDock}
            onClick={() => void handleToggleMode('dock')}
          >
            <Monitor size={12} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.overlay.modeDock}</span>
          </button>
          <button
            type="button"
            className="hud-mode-btn"
            onClick={toggleLang}
          >
            {lang === 'pt-BR' ? 'PT' : 'EN'}
          </button>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            style={{ width: 26, height: 26 }}
            aria-label="Close HUD"
            onClick={() => void handleCloseOverlay()}
          >
            <X size={14} strokeWidth={1.75} aria-hidden="true" />
          </button>
        </div>
      </header>

      <main className="hud-body">
        {/* Level-up Alert Banner */}
        {levelAlert && (
          <div className="hud-level-banner" role="status">
            <TrendingUp size={14} strokeWidth={1.75} aria-hidden="true" />
            <span>
              {t.overlay.levelUpBanner}{' '}
              {lang === 'pt-BR'
                ? levelAlert.next_passive_pt || levelAlert.next_passive_en || ''
                : levelAlert.next_passive_en || levelAlert.next_passive_pt || ''}
            </span>
          </div>
        )}

        {/* Next Recommended Passive Card */}
        <section className="hud-card" aria-label={t.overlay.nextPassiveTitle}>
          <div className="hud-card-label">
            <GitBranch size={13} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.overlay.nextPassiveTitle}</span>
          </div>
          {nextPassive ? (
            <>
              <div className="hud-passive-name">
                {lang === 'pt-BR'
                  ? nextPassive.name_pt || nextPassive.name_en
                  : nextPassive.name_en || nextPassive.name_pt}
                {nextPassive.kind === 'ascendancy' && (
                  <span className="chip accent" style={{ marginLeft: 6 }}>
                    ASC
                  </span>
                )}
              </div>
              {nextPassive.name_pt &&
                nextPassive.name_en &&
                nextPassive.name_pt !== nextPassive.name_en && (
                  <div className="roadmap-sub">
                    {lang === 'pt-BR' ? nextPassive.name_en : nextPassive.name_pt}
                  </div>
                )}
              <div className="hud-muted">{nextPassive.reason}</div>
            </>
          ) : (
            <div className="hud-muted">{t.overlay.noNextPassive}</div>
          )}
        </section>

        {/* Live Capture Controls */}
        <div className="hud-actions-row">
          <div className="lang-toggle" role="group" aria-label="Capture mode">
            <button
              type="button"
              className={captureMode === 'evaluate' ? 'active' : ''}
              onClick={() => void handleModeSwitch('evaluate')}
            >
              {t.gear.modeEvaluate}
            </button>
            <button
              type="button"
              className={captureMode === 'equip' ? 'active' : ''}
              onClick={() => void handleModeSwitch('equip')}
            >
              {t.gear.modeEquip}
            </button>
          </div>

          <button
            type="button"
            className={`btn btn-sm ${ctrlCActive ? 'btn-ok' : 'btn-primary'}`}
            onClick={() => void handleToggleCapture()}
          >
            {ctrlCActive ? (
              <Radio size={13} strokeWidth={1.75} aria-hidden="true" />
            ) : (
              <ClipboardCopy size={13} strokeWidth={1.75} aria-hidden="true" />
            )}
            <span>Ctrl+C</span>
          </button>

          <button
            type="button"
            className="btn btn-sm"
            disabled={busy}
            onClick={() => void handleScan()}
          >
            <Camera size={13} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.gear.scanScreen}</span>
          </button>
        </div>

        {/* Latest AI Verdict Card */}
        <section className="hud-card" aria-label={t.overlay.latestEvalTitle}>
          <div className="hud-card-label">
            <Scale size={13} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.overlay.latestEvalTitle}</span>
          </div>

          {evaluatingName ? (
            <div className="chat-thinking">
              {t.overlay.evaluatingNow} ({evaluatingName})
            </div>
          ) : errorMsg ? (
            <div className="field-error" role="alert">
              {errorMsg}
            </div>
          ) : latestDrop ? (
            <>
              <div className="triage-head">
                <span className={`verdict-badge ${verdictClass(latestDrop.verdict)}`}>
                  {latestDrop.verdict} · {latestDrop.score}
                </span>
                <div className="triage-actions">
                  {(latestDrop.item.slot !== 'Unknown' || latestDrop.item.category === 'gem') && (
                    <button
                      type="button"
                      className="btn btn-sm btn-ok"
                      disabled={busy}
                      onClick={() => void handleEquip(latestDrop.id)}
                    >
                      <Check size={12} strokeWidth={2.5} aria-hidden="true" />
                      <span>{t.gear.equipDrop}</span>
                    </button>
                  )}
                  <button
                    type="button"
                    className="btn btn-ghost btn-icon"
                    style={{ width: 26, height: 26 }}
                    aria-label={t.gear.dismiss}
                    onClick={() => void handleDismiss(latestDrop.id)}
                  >
                    <X size={13} strokeWidth={1.75} aria-hidden="true" />
                  </button>
                </div>
              </div>
              <div className={`hud-item-name rarity-${latestDrop.item.rarity}`}>
                {latestDrop.item.name}
              </div>
              <div className="triage-headline">{latestDrop.headline}</div>
              {latestDrop.comparison.length > 0 && (
                <ul className="triage-deltas">
                  {latestDrop.comparison.slice(0, 3).map((c, i) => (
                    <li key={i}>{c}</li>
                  ))}
                </ul>
              )}
            </>
          ) : (
            <div className="hud-muted">{t.overlay.noEvalYet}</div>
          )}
        </section>

        <div className="hud-footer">
          <Gamepad2 size={13} strokeWidth={1.75} aria-hidden="true" />
          <span>{t.overlay.gamepadHint}</span>
        </div>
      </main>
    </div>
  );
}
