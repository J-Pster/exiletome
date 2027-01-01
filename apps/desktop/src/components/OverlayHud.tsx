import { useEffect, useMemo, useRef, useState } from 'react';
import { Archive, Camera, Check, Eye, Plus, X } from 'lucide-react';
import {
  closeOverlayWindow,
  deleteTriageDrop,
  equipTriageDrop,
  fetchLedger,
  fetchSnapshot,
  fetchStatus,
  holdTriageDrop,
  scanScreenNow,
  subscribeLiveEvents,
} from '../api';
import { COPY } from '../i18n';
import {
  CharacterLedger,
  DropVerdict,
  EvaluatedDrop,
  Language,
  LevelUpAlertPayload,
  LiveCharacterSnapshot,
  RuntimeStatus,
} from '../types';
import {
  LANG_STORAGE_KEY,
  OVERLAY_OPACITY_KEY,
  computeGearVitals,
  readOverlayOpacity,
  readStoredLang,
  writeOverlayOpacity,
} from '../utils/stats';
import { displayItemTitles, displayPassiveName } from '../utils/englishNames';
import { BrandCrest, ElementIcon, PassiveNodeIcon, VerdictIcon } from './RpgIcons';

function verdictTone(v: DropVerdict): string {
  switch (v) {
    case 'UPGRADE':
      return 'v-upgrade';
    case 'CRAFT':
      return 'v-craft';
    case 'KEEP':
      return 'v-keep';
    case 'SELL':
      return 'v-sell';
  }
}

/**
 * 1st-Monitor Semi-Transparent In-Game Overlay (`?view=overlay`).
 * Built for ~10% mid-combat attention: chrome-free translucent obsidian glass plate
 * with brass L-brackets, zero tabs/clutter, instant next-passive glance + ephemeral verdict toast.
 */
export function OverlayHud() {
  const [lang, setLang] = useState<Language>(readStoredLang);
  const [opacity, setOpacity] = useState<number>(readOverlayOpacity);
  const [showOpacitySlider, setShowOpacitySlider] = useState(false);
  const [status, setStatus] = useState<RuntimeStatus | null>(null);
  const [snapshot, setSnapshot] = useState<LiveCharacterSnapshot | null>(null);
  const [ledger, setLedger] = useState<CharacterLedger | null>(null);
  const [evaluatingName, setEvaluatingName] = useState<string | null>(null);
  const [levelAlert, setLevelAlert] = useState<LevelUpAlertPayload | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [modsOpen, setModsOpen] = useState(false);
  const [busy, setBusy] = useState(false);

  const levelTimerRef = useRef<number | null>(null);
  const statusSeqRef = useRef(0);
  const snapSeqRef = useRef(0);
  const ledgerSeqRef = useRef(0);
  const t = COPY[lang];

  // Mark root transparent so RGBA native Tauri window lets PoE 2 shine through
  useEffect(() => {
    document.documentElement.classList.add('is-transparent-overlay');
    document.body.classList.add('is-transparent-overlay');
    return () => {
      document.documentElement.classList.remove('is-transparent-overlay');
      document.body.classList.remove('is-transparent-overlay');
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    const sSeq = statusSeqRef.current;
    const snSeq = snapSeqRef.current;
    const lSeq = ledgerSeqRef.current;

    void fetchStatus()
      .then((st) => {
        if (!cancelled && statusSeqRef.current === sSeq) setStatus(st);
      })
      .catch(() => {});
    void fetchSnapshot()
      .then((snap) => {
        if (!cancelled && snapSeqRef.current === snSeq) setSnapshot(snap);
      })
      .catch(() => {});
    void fetchLedger()
      .then((led) => {
        if (!cancelled && ledgerSeqRef.current === lSeq) setLedger(led);
      })
      .catch(() => {});

    const unsub = subscribeLiveEvents({
      onSnapshot: (snap) => {
        if (cancelled) return;
        snapSeqRef.current += 1;
        setSnapshot(snap);
      },
      onStatus: (st) => {
        if (cancelled) return;
        statusSeqRef.current += 1;
        setStatus(st);
      },
      onLedger: (led) => {
        if (cancelled) return;
        ledgerSeqRef.current += 1;
        setLedger(led);
      },
      onEvaluatingDrop: (info) => {
        if (cancelled) return;
        setErrorMsg(null);
        setEvaluatingName(info.name);
      },
      onDropEvaluated: () => {
        if (cancelled) return;
        setEvaluatingName(null);
        setErrorMsg(null);
        setModsOpen(false);
      },
      onLevelUpAlert: (alert) => {
        if (cancelled) return;
        setLevelAlert(alert);
        if (levelTimerRef.current) window.clearTimeout(levelTimerRef.current);
        levelTimerRef.current = window.setTimeout(() => setLevelAlert(null), 14000);
      },
      onAiError: (info) => {
        if (cancelled) return;
        setEvaluatingName(null);
        setErrorMsg(info.error);
      },
    });

    const onStorage = (e: StorageEvent) => {
      if (e.key === LANG_STORAGE_KEY && (e.newValue === 'en' || e.newValue === 'pt-BR')) {
        setLang(e.newValue);
      }
      if (e.key === OVERLAY_OPACITY_KEY && e.newValue) {
        const n = Number(e.newValue);
        if (Number.isFinite(n) && n >= 0.4 && n <= 0.96) setOpacity(n);
      }
    };
    window.addEventListener('storage', onStorage);

    return () => {
      cancelled = true;
      if (levelTimerRef.current) window.clearTimeout(levelTimerRef.current);
      window.removeEventListener('storage', onStorage);
      unsub();
    };
  }, []);

  const vitals = useMemo(
    () => computeGearVitals(snapshot?.equipped_items ?? {}, snapshot?.socketed_jewels),
    [snapshot?.equipped_items, snapshot?.socketed_jewels],
  );
  const englishNames = status?.english_game_names !== false;
  const nextPassive =
    ledger?.passive_roadmap.find((p) => !p.completed && p.kind !== 'ascendancy') ??
    ledger?.passive_roadmap.find((p) => !p.completed) ??
    null;
  const nextPassiveDisplay = nextPassive
    ? (() => {
        const base = displayPassiveName(nextPassive, lang, englishNames);
        const steps = nextPassive.path_steps ?? [];
        return steps.length > 1 ? `${steps[0]} → ${base}` : base;
      })()
    : t.overlay.noPassive;
  const latestDrop: EvaluatedDrop | null = ledger?.triage_items[0] ?? null;
  const pendingCount = status?.pending_triage?.length ?? 0;
  const ctrlCOn = Boolean(status?.clipboard_watcher_enabled);

  const handleOpacityChange = (val: number) => {
    setOpacity(val);
    writeOverlayOpacity(val);
  };

  const handleScan = async () => {
    setBusy(true);
    setErrorMsg(null);
    setEvaluatingName('Scan');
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
    setErrorMsg(null);
    const snSeq = snapSeqRef.current;
    const lSeq = ledgerSeqRef.current;
    try {
      const res = await equipTriageDrop(id);
      if (snapSeqRef.current === snSeq) {
        snapSeqRef.current += 1;
        setSnapshot(res.snapshot);
      }
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(res.ledger);
      }
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleHold = async (id: string) => {
    setBusy(true);
    setErrorMsg(null);
    const lSeq = ledgerSeqRef.current;
    try {
      const next = await holdTriageDrop(id);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(next);
      }
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDismiss = async (id: string) => {
    setBusy(true);
    setErrorMsg(null);
    const lSeq = ledgerSeqRef.current;
    try {
      const next = await deleteTriageDrop(id);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(next);
      }
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="ov-root"
      style={{ '--hud-alpha': opacity } as React.CSSProperties}
    >
      <div className="ov-plate">
        <span className="altar-corner tl" aria-hidden="true" />
        <span className="altar-corner tr" aria-hidden="true" />
        <span className="altar-corner bl" aria-hidden="true" />
        <span className="altar-corner br" aria-hidden="true" />

        {/* Slim Draggable Crest */}
        <header className="ov-head" data-tauri-drag-region>
          <div className="ov-brand">
            <BrandCrest size={16} />
            <span className="ov-char">{snapshot?.character.character_name ?? 'ExileTome'}</span>
            {snapshot?.character.level != null && (
              <span className="ov-lvl">{snapshot.character.level}</span>
            )}
          </div>

          <div className="ov-res-mini">
            <span className="ov-res is-fire">
              <ElementIcon element="fire" size={11} />
              {vitals.fireRes}
            </span>
            <span className="ov-res is-cold">
              <ElementIcon element="cold" size={11} />
              {vitals.coldRes}
            </span>
            <span className="ov-res is-lightning">
              <ElementIcon element="lightning" size={11} />
              {vitals.lightningRes}
            </span>
            <span className="ov-res is-chaos">
              <ElementIcon element="chaos" size={11} />
              {vitals.chaosRes}
            </span>
          </div>

          <div className="ov-head-btns">
            <button
              type="button"
              className={`ov-icon-btn ${showOpacitySlider ? 'is-active' : ''}`}
              title={t.overlay.opacity}
              aria-label={t.overlay.opacity}
              onClick={() => setShowOpacitySlider((v) => !v)}
            >
              <Eye size={12} strokeWidth={2} aria-hidden="true" />
            </button>
            <button
              type="button"
              className="ov-icon-btn"
              aria-label="Close Overlay"
              onClick={() =>
                void closeOverlayWindow().catch((err) =>
                  setErrorMsg(err instanceof Error ? err.message : String(err)),
                )
              }
            >
              <X size={13} strokeWidth={2} aria-hidden="true" />
            </button>
          </div>
        </header>

        {/* Optional Micro Opacity Slider */}
        {showOpacitySlider && (
          <div className="ov-opacity-bar">
            <span className="ov-opacity-lbl">{Math.round(opacity * 100)}%</span>
            <input
              type="range"
              min="0.45"
              max="0.95"
              step="0.05"
              value={opacity}
              onChange={(e) => handleOpacityChange(Number(e.target.value))}
              aria-label={t.overlay.opacity}
              className="rpg-range"
            />
          </div>
        )}

        {/* Next Passive Micro-Strip (Gold Alert on Level-Up) */}
        <div className={`ov-passive-strip ${levelAlert ? 'is-levelup' : ''}`}>
          <PassiveNodeIcon
            isAscendancy={nextPassive?.kind === 'ascendancy'}
            completed={false}
          />
          <div className="ov-passive-text">
            <span className="ov-passive-kicker">
              {levelAlert ? t.overlay.levelUp : t.overlay.nextPassive}
            </span>
            <span className="ov-passive-name">{nextPassiveDisplay}</span>
          </div>
          {nextPassive?.hop_cost != null ? (
            <span className="rpg-chip chip-gold">
              {nextPassive.hop_cost} {t.passives.ptsAway}
            </span>
          ) : nextPassive?.kind === 'ascendancy' ? (
            <span className="rpg-chip chip-gold">ASC</span>
          ) : null}
        </div>

        {/* Parallel Pending Status Banner OR Live Smart Stash Alert */}
        {(evaluatingName || pendingCount > 0) ? (
          <div className="ov-status-line">
            {pendingCount > 1
              ? `${t.char.analyzingCount} (${pendingCount})...`
              : `${t.overlay.evaluating} ${status?.pending_triage?.[0]?.name ?? evaluatingName ?? ''}`}
          </div>
        ) : levelAlert?.unlocked_stash_items && levelAlert.unlocked_stash_items.length > 0 ? (
          <div className="ov-status-line is-ok">
            {t.nav.stash}: {levelAlert.unlocked_stash_items.slice(0, 2).join(', ')}
          </div>
        ) : !latestDrop && (ledger?.smart_stash?.alerts?.length ?? 0) > 0 ? (
          <div className="ov-status-line is-ok">
            {t.nav.stash}: {ledger?.smart_stash?.alerts?.[0]?.title}
          </div>
        ) : null}

        {errorMsg && (
          <div className="ov-error-line" role="alert">
            {errorMsg}
          </div>
        )}

        {/* Ephemeral AI Verdict Plate (Direct-to-the-Point Guided Action) */}
        {latestDrop && (() => {
          const isGem = latestDrop.item.category === 'gem';
          const canEquip = latestDrop.item.slot !== 'Unknown' || isGem;
          const sealText =
            latestDrop.verdict === 'UPGRADE'
              ? isGem
                ? t.char.verdictUse
                : canEquip
                  ? t.char.verdictEquip
                  : t.char.verdictStash
              : latestDrop.verdict === 'CRAFT'
                ? t.char.verdictCraft
                : latestDrop.verdict === 'KEEP'
                  ? t.char.verdictStash
                  : t.char.verdictSkip;
          const rec: 'equip' | 'stash' | 'skip' =
            latestDrop.verdict === 'UPGRADE'
              ? canEquip
                ? 'equip'
                : 'stash'
              : latestDrop.verdict === 'SELL'
                ? 'skip'
                : 'stash';
          return (
            <div className={`ov-verdict ${verdictTone(latestDrop.verdict)}`}>
              <div className="ov-verdict-top">
                <span className={`verdict-seal is-mini ${verdictTone(latestDrop.verdict)}`}>
                  <VerdictIcon verdict={latestDrop.verdict} size={11} />
                  <span>
                    {sealText} · {latestDrop.score}
                    {latestDrop.from_cache ? ' · C' : ''}
                  </span>
                </span>
                <div className="ov-verdict-btns">
                  {canEquip && (
                    <button
                      type="button"
                      className={rec === 'equip' ? 'ov-equip-btn' : 'ov-icon-btn'}
                      disabled={busy}
                      onClick={() => void handleEquip(latestDrop.id)}
                      title={isGem ? t.char.useDrop : t.char.equipDrop}
                      aria-label={isGem ? t.char.useDrop : t.char.equipDrop}
                    >
                      <Check size={12} strokeWidth={2.5} aria-hidden="true" />
                      {rec === 'equip' && <span>{isGem ? t.char.useDrop : t.char.equipDrop}</span>}
                    </button>
                  )}
                  <button
                    type="button"
                    className={rec === 'stash' ? 'ov-stash-btn' : 'ov-icon-btn'}
                    aria-label={t.char.holdDrop}
                    title={t.char.holdDrop}
                    disabled={busy}
                    onClick={() => void handleHold(latestDrop.id)}
                  >
                    <Archive size={12} strokeWidth={2} aria-hidden="true" />
                    {rec === 'stash' && <span>{t.char.holdDrop}</span>}
                  </button>
                  {latestDrop.item.explicits.length > 0 && (
                    <button
                      type="button"
                      className="ov-icon-btn"
                      aria-label={t.overlay.expandMods}
                      onClick={() => setModsOpen((v) => !v)}
                    >
                      <Plus size={12} strokeWidth={2} aria-hidden="true" />
                    </button>
                  )}
                  <button
                    type="button"
                    className={rec === 'skip' ? 'ov-skip-btn' : 'ov-icon-btn'}
                    aria-label={t.char.dismiss}
                    title={t.char.dismiss}
                    disabled={busy}
                    onClick={() => void handleDismiss(latestDrop.id)}
                  >
                    <X size={12} strokeWidth={2} aria-hidden="true" />
                    {rec === 'skip' && <span>{t.char.dismiss}</span>}
                  </button>
                </div>
              </div>

              <div className={`ov-item-name rar-${latestDrop.item.rarity.toLowerCase()}`}>
                {displayItemTitles(latestDrop.item, englishNames).title}
              </div>

              {latestDrop.comparison.length > 0 && (
                <div className="delta-pills">
                  {latestDrop.comparison.slice(0, 3).map((c, i) => (
                    <span
                      key={i}
                      className={`delta-pill ${c.trim().startsWith('+') ? 'is-pos' : c.trim().startsWith('-') ? 'is-neg' : ''}`}
                    >
                      {c}
                    </span>
                  ))}
                </div>
              )}

              {modsOpen && (
                <ul className="ov-mods">
                  {latestDrop.item.explicits.slice(0, 5).map((m, i) => (
                    <li key={i}>{m}</li>
                  ))}
                </ul>
              )}
            </div>
          );
        })()}

        {/* Minimal Bottom Action Micro-Strip */}
        <footer className="ov-foot">
          <span className={`ov-live-pill ${ctrlCOn ? 'is-on' : ''}`}>
            <span className="ov-dot" aria-hidden="true" />
            <span>
              {status?.capture_mode === 'stash'
                ? t.stash.captureCtrlC
                : status?.capture_mode === 'equip'
                  ? t.char.updateGear
                  : t.overlay.readyHint}
            </span>
          </span>
          <button
            type="button"
            className="ov-scan-btn"
            disabled={busy}
            onClick={() => void handleScan()}
          >
            <Camera size={12} strokeWidth={2} aria-hidden="true" />
            <span>{t.char.scan}</span>
          </button>
        </footer>
      </div>
    </div>
  );
}
