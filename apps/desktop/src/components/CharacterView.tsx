import { useCallback, useEffect, useMemo, useState } from 'react';
import { Camera, Check, ClipboardPaste, RefreshCw, X } from 'lucide-react';
import { COPY } from '../i18n';
import {
  CaptureMode,
  CharacterLedger,
  GearSlot,
  Language,
  LiveCharacterSnapshot,
  RuntimeStatus,
} from '../types';
import { computeGearVitals, detectCharmSlotCapacity } from '../utils/stats';
import { ItemLens } from './ItemLens';
import { PaperdollAltar } from './PaperdollAltar';
import { ElementIcon, GemOrb, gemColorClass } from './RpgIcons';
import { TriagePanel } from './TriagePanel';

type DrawerTab = 'triage' | 'held' | 'gems';

interface CharacterViewProps {
  lang: Language;
  snapshot: LiveCharacterSnapshot;
  ledger: CharacterLedger | null;
  status: RuntimeStatus | null;
  busy: boolean;
  evaluatingLabel: string | null;
  onChangeCaptureMode: (mode: CaptureMode) => void;
  onScanScreen: () => void;
  onOpenPaste: (slot?: string) => void;
  onRemoveItem: (slot: GearSlot) => void;
  onRemoveJewel: (socketId: string) => void;
  onRemoveGem: (gemId: string) => void;
  onEquipTriage: (evalId: string) => void;
  onHoldTriage: (evalId: string) => void;
  onDeleteTriage: (evalId: string) => void;
  onEquipHeld: (evalId: string) => void;
  onDeleteHeld: (evalId: string) => void;
}

/**
 * Split Grimoire Main Character Screen — strictly 100dvh, zero vertical page scroll.
 * - No confusing topbar Ctrl+C or Equip/Evaluate toggles: Ctrl+C listens natively in Triage mode.
 * - Single clear "Atualizar Equipamentos" button lives inside the Equipment panel itself!
 * - Supports dynamic Multi-Charms (1..3+), allocated Jewel Sockets, parallel Triage, & Holding (`Segurados`).
 */
export function CharacterView({
  lang,
  snapshot,
  ledger,
  status,
  busy,
  evaluatingLabel,
  onChangeCaptureMode,
  onScanScreen,
  onOpenPaste,
  onRemoveItem,
  onRemoveJewel,
  onRemoveGem,
  onEquipTriage,
  onHoldTriage,
  onDeleteTriage,
  onEquipHeld,
  onDeleteHeld,
}: CharacterViewProps) {
  const t = COPY[lang];
  const [weaponSet, setWeaponSet] = useState<1 | 2>(1);
  const [inspectedSlot, setInspectedSlot] = useState<GearSlot | null>(null);
  const [inspectedJewelSocket, setInspectedJewelSocket] = useState<string | null>(null);
  const [drawerTab, setDrawerTab] = useState<DrawerTab>('triage');
  const [highlightTarget, setHighlightTarget] = useState<{ slot: GearSlot | null; score: number | null }>({
    slot: null,
    score: null,
  });

  const socketedJewels = snapshot.socketed_jewels ?? {};
  const vitals = useMemo(
    () => computeGearVitals(snapshot.equipped_items, socketedJewels),
    [snapshot.equipped_items, socketedJewels],
  );
  const drops = ledger?.triage_items ?? [];
  const heldDrops = ledger?.held_items ?? [];
  const pendingItems = status?.pending_triage ?? [];
  const gems = snapshot.captured_gems ?? [];
  const char = snapshot.character;
  const updateGearMode = status?.capture_mode === 'equip';

  const allocatedJewelSockets = useMemo(
    () =>
      Object.keys(snapshot.allocated_passives)
        .filter((id) => id.toLowerCase().includes('jewel_slot'))
        .sort(),
    [snapshot.allocated_passives],
  );

  const handleHighlightSlot = useCallback((slot: GearSlot | null, score: number | null) => {
    setHighlightTarget((prev) =>
      prev.slot === slot && prev.score === score ? prev : { slot, score },
    );
  }, []);

  // Esc dismisses item lens instantly (unless a modal dialog is open)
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

  // If new drop arrives while on another tab, surface triage automatically
  useEffect(() => {
    if (evaluatingLabel || pendingItems.length > 0) {
      setInspectedSlot(null);
      setInspectedJewelSocket(null);
      setDrawerTab('triage');
    }
  }, [evaluatingLabel, pendingItems.length]);

  const resEntries: Array<{ key: 'fire' | 'cold' | 'lightning' | 'chaos'; label: string; value: number }> = [
    { key: 'fire', label: t.char.fire, value: vitals.fireRes },
    { key: 'cold', label: t.char.cold, value: vitals.coldRes },
    { key: 'lightning', label: t.char.lightning, value: vitals.lightningRes },
    { key: 'chaos', label: t.char.chaos, value: vitals.chaosRes },
  ];

  const handleSelectSlot = (slot: GearSlot) => {
    setInspectedJewelSocket(null);
    setInspectedSlot((prev) => (prev === slot ? null : slot));
  };

  const handleSelectJewelSocket = (socketId: string) => {
    setInspectedSlot(null);
    setInspectedJewelSocket((prev) => (prev === socketId ? null : socketId));
  };

  const charmCap = detectCharmSlotCapacity(snapshot.equipped_items);
  const charmSlots: GearSlot[] =
    charmCap >= 3 ? ['Charm', 'Charm2', 'Charm3'] : charmCap === 2 ? ['Charm', 'Charm2'] : ['Charm'];

  const activeSlots: GearSlot[] = [
    weaponSet === 1 ? 'Weapon1' : 'Weapon2',
    weaponSet === 1 ? 'Offhand1' : 'Offhand2',
    'Helmet',
    'BodyArmour',
    'Gloves',
    'Boots',
    'Amulet',
    'Ring1',
    'Ring2',
    'Belt',
    'LifeFlask',
    'ManaFlask',
    ...charmSlots,
  ];
  const equippedActiveCount = activeSlots.filter((s) => Boolean(snapshot.equipped_items[s])).length;

  return (
    <div className="grimoire-screen">
      {/* Slim Unified Character Crest + Elemental Resistances + Quick Scan/Paste (NO confusing switches!) */}
      <section className="crest-strip" aria-label="Character Telemetry">
        <div className="crest-identity">
          <h1 className="crest-name">{char.character_name ?? t.char.noChar}</h1>
          <div className="crest-meta">
            {char.level != null && (
              <span className="crest-lvl">
                {t.char.lvl} {char.level}
              </span>
            )}
            {char.class_or_ascendancy && <span className="crest-asc">{char.class_or_ascendancy}</span>}
            {char.estimated_act != null && (
              <span className="crest-act">
                {t.char.act} {char.estimated_act}
              </span>
            )}
            {char.current_scene_name && (
              <span className="crest-scene">{char.current_scene_name}</span>
            )}
          </div>
        </div>

        <div className="res-strip" aria-label="Elemental Resistances from Equipped Gear">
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

        <div className="capture-controls">
          <button
            type="button"
            className="btn-rpg btn-sm"
            disabled={busy}
            onClick={onScanScreen}
            title="AI Screen Scan (LB+RB+Y)"
          >
            <Camera size={13} strokeWidth={1.75} aria-hidden="true" />
            <span>{evaluatingLabel === 'Screen Scan' ? t.char.scanning : t.char.scan}</span>
          </button>

          <button
            type="button"
            className="btn-rpg btn-ghost btn-sm"
            onClick={() => onOpenPaste(undefined)}
            title={t.paste.title}
          >
            <ClipboardPaste size={13} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.char.paste}</span>
          </button>
        </div>
      </section>

      {/* Two-Folio Zero-Scroll Split Grimoire */}
      <div className="grimoire-split">
        {/* Left Folio (60%): Equipment Paperdoll Altar + Inline "Atualizar Equipamentos" Trigger */}
        <section className="folio-left" aria-label="Equipment Altar">
          <div className="folio-subhead">
            <div className="folio-subhead-left">
              <span className="folio-kicker">
                {lang === 'en' ? 'Equipment' : 'Equipamento'}
              </span>
              <span className="folio-counter">
                {equippedActiveCount}/{activeSlots.length}
              </span>
              {vitals.flatLife > 0 && (
                <span className="vital-tag vital-life">
                  +{vitals.flatLife} {t.char.life}
                </span>
              )}
              {vitals.flatEs > 0 && (
                <span className="vital-tag vital-es">
                  +{vitals.flatEs} {t.char.es}
                </span>
              )}
            </div>

            <div className="folio-subhead-right">
              <button
                type="button"
                className={`btn-rpg btn-sm ${updateGearMode ? 'btn-gold' : ''}`}
                aria-pressed={updateGearMode}
                onClick={() => onChangeCaptureMode(updateGearMode ? 'evaluate' : 'equip')}
              >
                {updateGearMode ? (
                  <Check size={13} strokeWidth={2.25} aria-hidden="true" />
                ) : (
                  <RefreshCw size={13} strokeWidth={1.75} aria-hidden="true" />
                )}
                <span>{updateGearMode ? t.char.updateGearDone : t.char.updateGear}</span>
              </button>

              <div className="seg-pill" role="group" aria-label="Weapon Set">
                <button
                  type="button"
                  className={weaponSet === 1 ? 'is-active' : ''}
                  onClick={() => {
                    setWeaponSet(1);
                    setInspectedSlot((prev) =>
                      prev === 'Weapon2' ? 'Weapon1' : prev === 'Offhand2' ? 'Offhand1' : prev,
                    );
                  }}
                >
                  {t.char.set1}
                </button>
                <button
                  type="button"
                  className={weaponSet === 2 ? 'is-active' : ''}
                  onClick={() => {
                    setWeaponSet(2);
                    setInspectedSlot((prev) =>
                      prev === 'Weapon1' ? 'Weapon2' : prev === 'Offhand1' ? 'Offhand2' : prev,
                    );
                  }}
                >
                  {t.char.set2}
                </button>
              </div>
            </div>
          </div>

          {updateGearMode && (
            <div className="update-gear-banner" role="status">
              <span>{t.char.updateGearBanner}</span>
              <button
                type="button"
                className="btn-rpg btn-gold btn-xs"
                onClick={() => onChangeCaptureMode('evaluate')}
              >
                <Check size={12} strokeWidth={2.5} aria-hidden="true" />
                <span>{t.char.updateGearDone}</span>
              </button>
            </div>
          )}

          <PaperdollAltar
            lang={lang}
            items={snapshot.equipped_items}
            socketedJewels={socketedJewels}
            allocatedJewelSockets={allocatedJewelSockets}
            weaponSet={weaponSet}
            selectedSlot={inspectedSlot}
            selectedJewelSocket={inspectedJewelSocket}
            highlightedSlot={
              (drawerTab === 'triage' || drawerTab === 'held') && !inspectedSlot && !inspectedJewelSocket
                ? highlightTarget.slot
                : null
            }
            highlightedScore={
              (drawerTab === 'triage' || drawerTab === 'held') && !inspectedSlot && !inspectedJewelSocket
                ? highlightTarget.score
                : null
            }
            updateGearMode={updateGearMode}
            onSelectSlot={handleSelectSlot}
            onSelectJewelSocket={handleSelectJewelSocket}
            onAddCharmSlot={(slot) => onOpenPaste(slot)}
          />
        </section>

        {/* Right Folio (40%): On-Demand Item Lens OR Triagem / Segurados / Gemas */}
        <aside className="folio-right" aria-label="Companion Drawer">
          {inspectedSlot ? (
            <ItemLens
              lang={lang}
              slot={inspectedSlot}
              item={snapshot.equipped_items[inspectedSlot]}
              busy={busy}
              onClose={() => setInspectedSlot(null)}
              onPasteIntoSlot={(slot) => onOpenPaste(slot)}
              onRemoveItem={(slot) => onRemoveItem(slot)}
            />
          ) : inspectedJewelSocket ? (
            <ItemLens
              lang={lang}
              slot="Jewel"
              customTitle={`${lang === 'en' ? 'Jewel Socket' : 'Encaixe de Joia'} · ${inspectedJewelSocket}`}
              item={socketedJewels[inspectedJewelSocket]}
              busy={busy}
              onClose={() => setInspectedJewelSocket(null)}
              onPasteIntoSlot={() => onOpenPaste(inspectedJewelSocket)}
              onRemoveItem={() => {
                onRemoveJewel(inspectedJewelSocket);
                setInspectedJewelSocket(null);
              }}
            />
          ) : (
            <>
              <div className="drawer-tabs" role="tablist">
                <button
                  type="button"
                  role="tab"
                  aria-selected={drawerTab === 'triage'}
                  className={`drawer-tab ${drawerTab === 'triage' ? 'is-active' : ''}`}
                  onClick={() => setDrawerTab('triage')}
                >
                  <span>{t.char.tabTriage}</span>
                  {(drops.length > 0 || pendingItems.length > 0) && (
                    <span className="tab-badge">{drops.length + pendingItems.length}</span>
                  )}
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={drawerTab === 'held'}
                  className={`drawer-tab ${drawerTab === 'held' ? 'is-active' : ''}`}
                  onClick={() => setDrawerTab('held')}
                >
                  <span>{t.char.tabHeld}</span>
                  {heldDrops.length > 0 && <span className="tab-badge">{heldDrops.length}</span>}
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={drawerTab === 'gems'}
                  className={`drawer-tab ${drawerTab === 'gems' ? 'is-active' : ''}`}
                  onClick={() => setDrawerTab('gems')}
                >
                  <span>{t.char.tabGems}</span>
                  {gems.length > 0 && <span className="tab-badge">{gems.length}</span>}
                </button>
              </div>

              <div className="drawer-body">
                {drawerTab === 'triage' && (
                  <TriagePanel
                    lang={lang}
                    drops={drops}
                    pendingItems={pendingItems}
                    evaluatingLabel={evaluatingLabel}
                    busy={busy}
                    onEquipDrop={onEquipTriage}
                    onHoldDrop={onHoldTriage}
                    onDeleteDrop={onDeleteTriage}
                    onHighlightSlot={handleHighlightSlot}
                  />
                )}

                {drawerTab === 'held' && (
                  <TriagePanel
                    lang={lang}
                    drops={heldDrops}
                    isHeldList
                    busy={busy}
                    onEquipDrop={onEquipHeld}
                    onDeleteDrop={onDeleteHeld}
                    onHighlightSlot={handleHighlightSlot}
                  />
                )}

                {drawerTab === 'gems' && (
                  <div className="gems-drawer">
                    {gems.length === 0 ? (
                      <div className="drawer-empty">
                        <span>{t.char.noGems}</span>
                      </div>
                    ) : (
                      <div className="gem-list">
                        {gems.map((gem) => {
                          const color = gemColorClass(gem);
                          return (
                            <div key={gem.id} className="gem-row">
                              <GemOrb colorClass={color} kind={gem.kind} size={28} />
                              <div className="gem-row-body">
                                <div className="gem-row-top">
                                  <span className="gem-row-name">{gem.name}</span>
                                  {gem.level != null && (
                                    <span className="rpg-chip chip-ok">
                                      {t.char.lvl} {gem.level}
                                    </span>
                                  )}
                                  <span className="rpg-chip">{gem.kind}</span>
                                </div>
                                {gem.tags.length > 0 && (
                                  <div className="gem-row-tags">{gem.tags.slice(0, 4).join(' · ')}</div>
                                )}
                              </div>
                              <button
                                type="button"
                                className="btn-icon-quiet"
                                aria-label={t.char.remove}
                                disabled={busy}
                                onClick={() => onRemoveGem(gem.id)}
                              >
                                <X size={13} strokeWidth={2} aria-hidden="true" />
                              </button>
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>
                )}
              </div>
            </>
          )}
        </aside>
      </div>
    </div>
  );
}
