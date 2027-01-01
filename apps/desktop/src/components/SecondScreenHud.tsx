import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Camera, Check, Layers, RefreshCw, X } from 'lucide-react';
import {
  adjustStashQuantity,
  captureClipboardItem,
  choosePassiveOption,
  deleteHeldDrop,
  deleteTriageDrop,
  equipHeldDrop,
  equipTriageDrop,
  evaluateVisionImageBase64,
  fetchLedger,
  fetchSnapshot,
  fetchStatus,
  holdTriageDrop,
  openOverlayWindow,
  removeEquippedItem,
  removeSocketedJewel,
  scanScreenNow,
  scanStashImageBase64,
  setActiveWeaponSet,
  setCaptureMode,
  subscribeLiveEvents,
  updateAiConfig,
} from '../api';
import { COPY } from '../i18n';
import {
  CaptureMode,
  CharacterLedger,
  GearSlot,
  Language,
  LiveCharacterSnapshot,
  RuntimeStatus,
} from '../types';
import {
  LANG_STORAGE_KEY,
  computeGearVitals,
  readStoredLang,
  writeStoredLang,
} from '../utils/stats';
import { displayGameName, displayPassiveName } from '../utils/englishNames';
import { ItemLens } from './ItemLens';
import { PasteModal } from './Modals';
import { PaperdollAltar } from './PaperdollAltar';
import { BrandCrest, ElementIcon, GemOrb, PassiveNodeIcon, gemColorClass } from './RpgIcons';
import { TriagePanel } from './TriagePanel';

/**
 * Dedicated Resizable 2nd-Screen Monitor Companion Cockpit (`?view=second-screen`).
 * 3-column zero-scroll live-mapping board:
 * - Col 1: Paperdoll + Multi-Charm + Jewels + inline "Atualizar Equipamentos"
 * - Col 2: Interactive Next Passives (with real GGG hop cost & click to choose/reanalyze) + Gems
 * - Col 3: Parallel AI Drop Triage + Holding (`Segurados`) mini-tabs
 */
export function SecondScreenHud() {
  const [lang, setLang] = useState<Language>(readStoredLang);
  const [status, setStatus] = useState<RuntimeStatus | null>(null);
  const [snapshot, setSnapshot] = useState<LiveCharacterSnapshot | null>(null);
  const [ledger, setLedger] = useState<CharacterLedger | null>(null);
  const [weaponSet, setWeaponSet] = useState<1 | 2>(1);
  const [inspectedSlot, setInspectedSlot] = useState<GearSlot | null>(null);
  const [inspectedJewelSocket, setInspectedJewelSocket] = useState<string | null>(null);
  const [triageTab, setTriageTab] = useState<'triage' | 'held'>('triage');
  const [evaluatingLabel, setEvaluatingLabel] = useState<string | null>(null);
  const [highlightTarget, setHighlightTarget] = useState<{ slot: GearSlot | null; score: number | null }>({
    slot: null,
    score: null,
  });
  const [busy, setBusy] = useState(false);
  const [pasteOpen, setPasteOpen] = useState(false);
  const [pasteSlot, setPasteSlot] = useState<string | undefined>(undefined);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [justCapturedSlots, setJustCapturedSlots] = useState<Record<string, number>>({});

  const statusSeqRef = useRef(0);
  const snapSeqRef = useRef(0);
  const ledgerSeqRef = useRef(0);
  const aiStatusSeqRef = useRef(0);
  const errorTimerRef = useRef<number | null>(null);
  const flashTimersRef = useRef<Record<string, number>>({});

  const triggerSlotFlash = useCallback((slotKey: string) => {
    const now = Date.now();
    setJustCapturedSlots((prev) => ({ ...prev, [slotKey]: now }));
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

  const showError = useCallback((msg: string) => {
    setErrorMsg(msg);
    if (errorTimerRef.current) window.clearTimeout(errorTimerRef.current);
    errorTimerRef.current = window.setTimeout(() => {
      setErrorMsg((prev) => (prev === msg ? null : prev));
    }, 5000);
  }, []);

  useEffect(() => {
    let cancelled = false;
    const sSeq = statusSeqRef.current;
    const snSeq = snapSeqRef.current;
    const lSeq = ledgerSeqRef.current;

    void fetchStatus()
      .then((st) => {
        if (!cancelled && statusSeqRef.current === sSeq) {
          setStatus(st);
          if (st.active_weapon_set === 1 || st.active_weapon_set === 2) {
            setWeaponSet(st.active_weapon_set);
          }
        }
      })
      .catch((err) => {
        if (!cancelled) showError(err instanceof Error ? err.message : String(err));
      });
    void fetchSnapshot()
      .then((snap) => {
        if (!cancelled && snapSeqRef.current === snSeq) setSnapshot(snap);
      })
      .catch((err) => {
        if (!cancelled) showError(err instanceof Error ? err.message : String(err));
      });
    void fetchLedger()
      .then((led) => {
        if (!cancelled && ledgerSeqRef.current === lSeq) setLedger(led);
      })
      .catch((err) => {
        if (!cancelled) showError(err instanceof Error ? err.message : String(err));
      });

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
        if (st.active_weapon_set === 1 || st.active_weapon_set === 2) {
          setWeaponSet(st.active_weapon_set);
        }
      },
      onClipboardCaptured: (info) => {
        if (cancelled) return;
        if (info.slot !== 'Stash') {
          triggerSlotFlash(info.slot);
        }
      },
      onLedger: (led) => {
        if (cancelled) return;
        ledgerSeqRef.current += 1;
        setLedger(led);
      },
      onEvaluatingDrop: (info) => {
        if (cancelled) return;
        setEvaluatingLabel(info.name);
        setTriageTab('triage');
      },
      onDropEvaluated: () => {
        if (cancelled) return;
        setEvaluatingLabel(null);
      },
      onAiError: (info) => {
        if (cancelled) return;
        setEvaluatingLabel(null);
        showError(info.error);
      },
    });

    const onStorage = (e: StorageEvent) => {
      if (e.key === LANG_STORAGE_KEY && (e.newValue === 'en' || e.newValue === 'pt-BR')) {
        setLang(e.newValue);
      }
    };
    window.addEventListener('storage', onStorage);

    return () => {
      cancelled = true;
      if (errorTimerRef.current) window.clearTimeout(errorTimerRef.current);
      for (const timer of Object.values(flashTimersRef.current)) {
        window.clearTimeout(timer);
      }
      flashTimersRef.current = {};
      window.removeEventListener('storage', onStorage);
      unsub();
    };
  }, [showError, triggerSlotFlash]);

  useEffect(() => {
    if (!inspectedSlot && !inspectedJewelSocket) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || document.querySelector('[role="dialog"]')) return;
      if (e.key === 'Escape') {
        setInspectedSlot(null);
        setInspectedJewelSocket(null);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [inspectedSlot, inspectedJewelSocket]);

  const handleHighlightSlot = useCallback((slot: GearSlot | null, score: number | null) => {
    setHighlightTarget((prev) =>
      prev.slot === slot && prev.score === score ? prev : { slot, score },
    );
  }, []);

  const socketedJewels = snapshot?.socketed_jewels ?? {};
  const vitals = useMemo(
    () => computeGearVitals(snapshot?.equipped_items ?? {}, socketedJewels),
    [snapshot?.equipped_items, socketedJewels],
  );
  const allocatedJewelSockets = useMemo(
    () =>
      Object.keys(snapshot?.allocated_passives ?? {})
        .filter((id) => id.toLowerCase().includes('jewel_slot'))
        .sort(),
    [snapshot?.allocated_passives],
  );
  const char = snapshot?.character;
  const englishNames = status?.english_game_names !== false;
  const roadmap = (ledger?.passive_roadmap ?? []).filter((r) => !r.completed);
  const skillGroups = snapshot?.skill_groups ?? [];
  const gems = snapshot?.captured_gems ?? [];
  const drops = ledger?.triage_items ?? [];
  const heldDrops = ledger?.held_items ?? [];
  const stashAlerts = ledger?.smart_stash?.alerts ?? [];
  const pendingItems = status?.pending_triage ?? [];
  const updateGearMode = status?.capture_mode === 'equip';

  const resEntries: Array<{ key: 'fire' | 'cold' | 'lightning' | 'chaos'; label: string; value: number }> = [
    { key: 'fire', label: t.char.fire, value: vitals.fireRes },
    { key: 'cold', label: t.char.cold, value: vitals.coldRes },
    { key: 'lightning', label: t.char.lightning, value: vitals.lightningRes },
    { key: 'chaos', label: t.char.chaos, value: vitals.chaosRes },
  ];

  const handleModeChange = async (mode: CaptureMode) => {
    try {
      const next = await setCaptureMode(mode);
      statusSeqRef.current += 1;
      setStatus((prev) => (prev ? { ...prev, capture_mode: next } : prev));
    } catch (err) {
      showError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleScan = async () => {
    setBusy(true);
    setEvaluatingLabel('Screen Scan');
    try {
      await scanScreenNow();
    } catch (err) {
      showError(err instanceof Error ? err.message : String(err));
    } finally {
      setEvaluatingLabel(null);
      setBusy(false);
    }
  };

  const handleEquip = async (id: string) => {
    setBusy(true);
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
      showError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleHold = async (id: string) => {
    setBusy(true);
    const lSeq = ledgerSeqRef.current;
    try {
      const next = await holdTriageDrop(id);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(next);
      }
    } catch (err) {
      showError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDismiss = async (id: string) => {
    setBusy(true);
    const lSeq = ledgerSeqRef.current;
    try {
      const next = await deleteTriageDrop(id);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(next);
      }
    } catch (err) {
      showError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleEquipHeld = async (id: string) => {
    setBusy(true);
    const snSeq = snapSeqRef.current;
    const lSeq = ledgerSeqRef.current;
    try {
      const res = await equipHeldDrop(id);
      if (snapSeqRef.current === snSeq) {
        snapSeqRef.current += 1;
        setSnapshot(res.snapshot);
      }
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(res.ledger);
      }
    } catch (err) {
      showError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteHeld = async (id: string) => {
    setBusy(true);
    const lSeq = ledgerSeqRef.current;
    try {
      const next = await deleteHeldDrop(id);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(next);
      }
    } catch (err) {
      showError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleChoosePassive = async (id: string) => {
    setBusy(true);
    const lSeq = ledgerSeqRef.current;
    try {
      const res = await choosePassiveOption(id, true);
      if (ledgerSeqRef.current === lSeq) {
        ledgerSeqRef.current += 1;
        setLedger(res.ledger);
      }
    } catch (err) {
      showError(err instanceof Error ? err.message : String(err));
    } finally {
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
      setInspectedSlot(null);
    } catch (err) {
      showError(err instanceof Error ? err.message : String(err));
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
      setInspectedJewelSocket(null);
    } catch (err) {
      showError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleOpenOverlay = async () => {
    try {
      await openOverlayWindow('overlay');
    } catch (err) {
      showError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleToggleLang = () => {
    const next: Language = lang === 'pt-BR' ? 'en' : 'pt-BR';
    setLang(next);
    writeStoredLang(next);
    const aiSeq = ++aiStatusSeqRef.current;
    void updateAiConfig({ response_language: next }).catch((err) => {
      if (aiStatusSeqRef.current === aiSeq) {
        showError(err instanceof Error ? err.message : String(err));
      }
    });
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
      } else if ((res.kind === 'stash_gear' || res.kind === 'stash_stack') && res.ledger) {
        if (ledgerSeqRef.current === lSeq) {
          ledgerSeqRef.current += 1;
          setLedger(res.ledger);
        }
      } else {
        const snap = await fetchSnapshot();
        if (snapSeqRef.current === snSeq) {
          snapSeqRef.current += 1;
          setSnapshot(snap);
        }
        triggerSlotFlash(res.slot ?? 'Gem');
      }
    } catch (err) {
      showError(err instanceof Error ? err.message : String(err));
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
    } catch (err) {
      showError(err instanceof Error ? err.message : String(err));
      throw err;
    } finally {
      setEvaluatingLabel(null);
      setBusy(false);
    }
  };

  const handleScanStashImage = async (b64: string, mime: string) => {
    setBusy(true);
    const reqSeq = ++ledgerSeqRef.current;
    try {
      const res = await scanStashImageBase64(b64, mime, 'auto');
      if (ledgerSeqRef.current === reqSeq) {
        setLedger(res.ledger);
      }
    } catch (err) {
      showError(err instanceof Error ? err.message : String(err));
      throw err;
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="ss-root">
      {/* Unified 2nd-Screen Live Header (Zero confusing mode switches!) */}
      <header className="ss-header">
        <div className="ss-brand">
          <BrandCrest size={20} />
          <span className="ss-char-name">{char?.character_name ?? 'ExileTome'}</span>
          {char?.level != null && (
            <span className="crest-lvl">
              {t.char.lvl} {char.level}
            </span>
          )}
          {char?.class_or_ascendancy && <span className="crest-asc">{char.class_or_ascendancy}</span>}
          {char?.current_scene_name && (
            <span className="crest-scene">{char.current_scene_name}</span>
          )}
        </div>

        <div className="res-strip">
          {resEntries.map((r) => (
            <div key={r.key} className={`res-pill res-${r.key}`} title={`${r.label}: ${r.value}%`}>
              <span className="res-pill-top">
                <ElementIcon element={r.key} size={12} />
                <span className="res-val">{r.value}%</span>
              </span>
              <span className="res-bar-track" aria-hidden="true">
                <span
                  className="res-bar-fill"
                  style={{ width: `${Math.min(100, Math.max(0, Math.round((r.value / 75) * 100)))}%` }}
                />
              </span>
            </div>
          ))}
        </div>

        <div className="ss-controls">
          <button type="button" className="btn-rpg btn-sm" disabled={busy} onClick={() => void handleScan()}>
            <Camera size={13} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.char.scan}</span>
          </button>

          <button
            type="button"
            className="btn-rpg btn-ghost btn-sm"
            onClick={() => void handleOpenOverlay()}
            title={t.nav.overlay}
          >
            <Layers size={13} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.nav.overlay}</span>
          </button>

          <button
            type="button"
            className="btn-rpg btn-ghost btn-sm"
            onClick={handleToggleLang}
          >
            {lang === 'pt-BR' ? 'PT' : 'EN'}
          </button>
        </div>
      </header>

      {/* 3-Column Zero-Scroll Live Mapping Cockpit */}
      <main className="ss-cockpit">
        {/* Col 1: Equipment Paperdoll + Inline Update Equipment Trigger + On-Demand Item Lens */}
        <section className="ss-col ss-col-gear" aria-label={t.secondScreen.gearCol}>
          <div className="folio-subhead">
            <span className="folio-kicker">{t.secondScreen.gearCol}</span>
            <div className="folio-subhead-right">
              <button
                type="button"
                className={`btn-rpg btn-xs ${updateGearMode ? 'btn-gold' : ''}`}
                onClick={() => void handleModeChange(updateGearMode ? 'evaluate' : 'equip')}
              >
                {updateGearMode ? (
                  <Check size={11} strokeWidth={2.5} aria-hidden="true" />
                ) : (
                  <RefreshCw size={11} strokeWidth={2} aria-hidden="true" />
                )}
                <span>{updateGearMode ? t.char.updateGearDone : t.char.updateGear}</span>
              </button>
              <div className="seg-pill" role="group" aria-label="Weapon Set">
                <button
                  type="button"
                  className={weaponSet === 1 ? 'is-active' : ''}
                  onClick={() => {
                    setWeaponSet(1);
                    void setActiveWeaponSet(1).catch(() => {});
                  }}
                >
                  {t.char.set1}
                </button>
                <button
                  type="button"
                  className={weaponSet === 2 ? 'is-active' : ''}
                  onClick={() => {
                    setWeaponSet(2);
                    void setActiveWeaponSet(2).catch(() => {});
                  }}
                >
                  {t.char.set2}
                </button>
              </div>
            </div>
          </div>

          <div className="ss-gear-stage">
            <PaperdollAltar
              lang={lang}
              englishNames={englishNames}
              items={snapshot?.equipped_items ?? {}}
              socketedJewels={socketedJewels}
              allocatedJewelSockets={allocatedJewelSockets}
              weaponSet={weaponSet}
              selectedSlot={inspectedSlot}
              selectedJewelSocket={inspectedJewelSocket}
              highlightedSlot={highlightTarget.slot}
              highlightedScore={highlightTarget.score}
              justCapturedSlots={justCapturedSlots}
              compact
              updateGearMode={updateGearMode}
              onSelectSlot={(slot) => {
                setInspectedJewelSocket(null);
                setInspectedSlot((prev) => (prev === slot ? null : slot));
              }}
              onSelectJewelSocket={(sid) => {
                setInspectedSlot(null);
                setInspectedJewelSocket((prev) => (prev === sid ? null : sid));
              }}
              onAddCharmSlot={(slot) => {
                setPasteSlot(slot);
                setPasteOpen(true);
              }}
            />

            {inspectedSlot && (
              <div className="ss-lens-overlay">
                <ItemLens
                  lang={lang}
                  englishNames={englishNames}
                  slot={inspectedSlot}
                  item={snapshot?.equipped_items[inspectedSlot]}
                  busy={busy}
                  asPopover
                  onClose={() => setInspectedSlot(null)}
                  onPasteIntoSlot={(slot) => {
                    setInspectedSlot(null);
                    setPasteSlot(slot);
                    setPasteOpen(true);
                  }}
                  onRemoveItem={(slot) => void handleRemoveItem(slot)}
                />
              </div>
            )}

            {inspectedJewelSocket && (
              <div className="ss-lens-overlay">
                <ItemLens
                  lang={lang}
                  englishNames={englishNames}
                  slot="Jewel"
                  customTitle={`${lang === 'en' ? 'Jewel' : 'Joia'} · ${inspectedJewelSocket}`}
                  item={socketedJewels[inspectedJewelSocket]}
                  busy={busy}
                  asPopover
                  onClose={() => setInspectedJewelSocket(null)}
                  onPasteIntoSlot={() => {
                    const sid = inspectedJewelSocket;
                    setInspectedJewelSocket(null);
                    setPasteSlot(sid);
                    setPasteOpen(true);
                  }}
                  onRemoveItem={() => void handleRemoveJewel(inspectedJewelSocket)}
                />
              </div>
            )}
          </div>
        </section>

        {/* Col 2: ALWAYS VISIBLE Real-Graph Passive Options + Equipped Gems */}
        <section className="ss-col ss-col-mid" aria-label={t.secondScreen.routeGemsCol}>
          <div className="ss-mid-half">
            <div className="folio-subhead">
              <span className="folio-kicker">{t.secondScreen.nextPassives}</span>
              <span className="folio-counter">{roadmap.length}</span>
            </div>
            <div className="route-list">
              {roadmap.length === 0 ? (
                <div className="drawer-empty">{t.char.noRoute}</div>
              ) : (
                roadmap.slice(0, 5).map((node, idx) => (
                  <button
                    key={node.id}
                    type="button"
                    disabled={busy}
                    className={`route-row is-compact ${node.kind === 'ascendancy' ? 'is-asc' : ''}`}
                    onClick={() => void handleChoosePassive(node.id)}
                    title={t.passives.chooseNext}
                  >
                    <PassiveNodeIcon
                      isAscendancy={node.kind === 'ascendancy'}
                      completed={false}
                      index={idx + 1}
                    />
                    <div className="route-row-text">
                      <div className="route-row-head">
                        <span className="route-row-name">
                          {displayPassiveName(node, lang, englishNames)}
                        </span>
                        {node.hop_cost != null && (
                          <span className={`rpg-chip ${node.hop_cost === 1 && node.kind !== 'ascendancy' ? 'chip-ok' : 'chip-gold'}`}>
                            {node.hop_cost === 1 && node.kind !== 'ascendancy'
                              ? t.passives.directNow
                              : `${node.hop_cost} ${t.passives.ptsAway}`}
                          </span>
                        )}
                      </div>
                      <div className="route-row-sub">
                        {node.path_steps && node.path_steps.length > 1
                          ? `${t.passives.firstClick}: ${node.path_steps[0]} → ${displayPassiveName(node, lang, englishNames)}`
                          : node.reason}
                      </div>
                    </div>
                  </button>
                ))
              )}
            </div>
          </div>

          <div className="ss-mid-half">
            <div className="folio-subhead">
              <span className="folio-kicker">{t.secondScreen.gemsTitle}</span>
              <span className="folio-counter">{skillGroups.length || gems.length}</span>
            </div>
            <div className="gem-list">
              {skillGroups.length > 0 ? (
                skillGroups.map((g) => (
                  <div key={g.active_gem} className="gem-row is-compact">
                    <GemOrb
                      colorClass={g.slot === 'spirit' ? 'gem-spirit' : 'gem-int'}
                      kind={g.slot === 'spirit' ? 'spirit' : 'active'}
                      size={22}
                    />
                    <div className="gem-row-body">
                      <div className="gem-row-top">
                        <span className="gem-row-name">
                          {displayGameName(g.active_gem, englishNames)}
                        </span>
                        {g.level != null && (
                          <span className="rpg-chip chip-ok">
                            {t.char.lvl} {g.level}
                          </span>
                        )}
                      </div>
                      {g.supports.length > 0 && (
                        <div className="gem-row-tags">
                          {g.supports.map((s) => displayGameName(s, englishNames)).join(' · ')}
                        </div>
                      )}
                    </div>
                  </div>
                ))
              ) : gems.length === 0 ? (
                <div className="drawer-empty">{t.char.noGems}</div>
              ) : (
                gems.map((gem) => (
                  <div key={gem.id} className="gem-row is-compact">
                    <GemOrb colorClass={gemColorClass(gem)} kind={gem.kind} size={24} />
                    <div className="gem-row-body">
                      <div className="gem-row-top">
                        <span className="gem-row-name">
                          {displayGameName(gem.name, englishNames)}
                        </span>
                        {gem.level != null && (
                          <span className="rpg-chip chip-ok">
                            {t.char.lvl} {gem.level}
                          </span>
                        )}
                      </div>
                      {gem.tags.length > 0 && (
                        <div className="gem-row-tags">{gem.tags.slice(0, 3).join(' · ')}</div>
                      )}
                    </div>
                  </div>
                ))
              )}
            </div>
          </div>
        </section>

        {/* Col 3: Live Parallel AI Drop Triage + Holding (`Segurados`) */}
        <section className="ss-col ss-col-triage" aria-label={t.secondScreen.triageCol}>
          <div className="folio-subhead">
            <div className="seg-pill" role="tablist">
              <button
                type="button"
                role="tab"
                aria-selected={triageTab === 'triage'}
                className={triageTab === 'triage' ? 'is-active' : ''}
                onClick={() => setTriageTab('triage')}
              >
                {t.char.tabTriage} ({drops.length + pendingItems.length})
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={triageTab === 'held'}
                className={triageTab === 'held' ? 'is-active' : ''}
                onClick={() => setTriageTab('held')}
              >
                {t.nav.stash} ({heldDrops.length + stashAlerts.length})
              </button>
            </div>
          </div>

          {triageTab === 'triage' ? (
            <TriagePanel
              lang={lang}
              englishNames={englishNames}
              drops={drops}
              pendingItems={pendingItems}
              evaluatingLabel={evaluatingLabel}
              busy={busy}
              onEquipDrop={(id) => void handleEquip(id)}
              onHoldDrop={(id) => void handleHold(id)}
              onDeleteDrop={(id) => void handleDismiss(id)}
              onHighlightSlot={handleHighlightSlot}
            />
          ) : (
            <div className="ss-stash-stack">
              {stashAlerts.length > 0 && (
                <div className="ss-stash-alerts">
                  {stashAlerts.slice(0, 2).map((al) => (
                    <div key={al.id} className="ss-stash-alert-mini">
                      <span className="ss-stash-alert-title">{al.title}</span>
                      {al.action_kind === 'consume_stack' && al.item_id && (
                        <button
                          type="button"
                          className="btn-rpg btn-xs"
                          disabled={busy}
                          onClick={() => {
                            const reqSeq = ++ledgerSeqRef.current;
                            void adjustStashQuantity(al.item_id!, -1)
                              .then((res) => {
                                if (ledgerSeqRef.current === reqSeq) {
                                  setLedger(res.ledger);
                                }
                              })
                              .catch((err) => showError(err instanceof Error ? err.message : String(err)));
                          }}
                        >
                          {t.stash.useOne}
                        </button>
                      )}
                    </div>
                  ))}
                </div>
              )}
              <TriagePanel
                lang={lang}
                englishNames={englishNames}
                drops={heldDrops}
                isHeldList
                busy={busy}
                onEquipDrop={(id) => void handleEquipHeld(id)}
                onDeleteDrop={(id) => void handleDeleteHeld(id)}
                onHighlightSlot={handleHighlightSlot}
              />
            </div>
          )}
        </section>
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
        onScanStashImage={handleScanStashImage}
      />

      {errorMsg && (
        <div className="toast-anchor">
          <div className="rpg-toast is-err" role="alert" aria-live="assertive">
            <span>{errorMsg}</span>
            <button
              type="button"
              className="btn-icon-quiet"
              aria-label="Dismiss"
              onClick={() => setErrorMsg(null)}
            >
              <X size={13} strokeWidth={2} aria-hidden="true" />
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
