import { useCallback, useEffect, useMemo, useState } from 'react';
import { Camera, ClipboardCopy, ClipboardPaste, Radio, X } from 'lucide-react';
import { COPY } from '../i18n';
import {
  CaptureMode,
  CharacterLedger,
  GearSlot,
  Language,
  LiveCharacterSnapshot,
  RuntimeStatus,
} from '../types';
import { computeGearVitals } from '../utils/stats';
import { ItemLens } from './ItemLens';
import { PaperdollAltar } from './PaperdollAltar';
import { ElementIcon, GemOrb, PassiveNodeIcon, gemColorClass } from './RpgIcons';
import { TriagePanel } from './TriagePanel';

type DrawerTab = 'triage' | 'route' | 'gems';

interface CharacterViewProps {
  lang: Language;
  snapshot: LiveCharacterSnapshot;
  ledger: CharacterLedger | null;
  status: RuntimeStatus | null;
  busy: boolean;
  evaluatingLabel: string | null;
  onToggleCtrlC: () => void;
  onChangeCaptureMode: (mode: CaptureMode) => void;
  onScanScreen: () => void;
  onOpenPaste: (slot?: GearSlot) => void;
  onRemoveItem: (slot: GearSlot) => void;
  onRemoveGem: (gemId: string) => void;
  onEquipTriage: (evalId: string) => void;
  onDeleteTriage: (evalId: string) => void;
  onToggleRoadmapPassive: (id: string) => void;
  onGoStrategist: () => void;
}

/**
 * Split Grimoire Main Character Screen — strictly 100dvh, zero vertical page scroll.
 * Top: slim Character Crest + Elemental Resistance micro-bars + Capture controls.
 * Left Folio (60%): Authentic anatomical PoE 2 Paperdoll Altar + Flasks.
 * Right Folio (40%): On-demand PoE Item Lens (when inspecting a slot) OR 3 clean tabs (Triagem / Rota / Gemas).
 */
export function CharacterView({
  lang,
  snapshot,
  ledger,
  status,
  busy,
  evaluatingLabel,
  onToggleCtrlC,
  onChangeCaptureMode,
  onScanScreen,
  onOpenPaste,
  onRemoveItem,
  onRemoveGem,
  onEquipTriage,
  onDeleteTriage,
  onToggleRoadmapPassive,
  onGoStrategist,
}: CharacterViewProps) {
  const t = COPY[lang];
  const [weaponSet, setWeaponSet] = useState<1 | 2>(1);
  const [inspectedSlot, setInspectedSlot] = useState<GearSlot | null>(null);
  const [drawerTab, setDrawerTab] = useState<DrawerTab>('triage');
  const [highlightTarget, setHighlightTarget] = useState<{ slot: GearSlot | null; score: number | null }>({
    slot: null,
    score: null,
  });

  const vitals = useMemo(() => computeGearVitals(snapshot.equipped_items), [snapshot.equipped_items]);
  const drops = ledger?.triage_items ?? [];
  const roadmap = ledger?.passive_roadmap ?? [];
  const gems = snapshot.captured_gems ?? [];
  const char = snapshot.character;
  const ctrlCOn = Boolean(status?.clipboard_watcher_enabled);
  const captureMode: CaptureMode = status?.capture_mode ?? 'equip';

  const handleHighlightSlot = useCallback((slot: GearSlot | null, score: number | null) => {
    setHighlightTarget((prev) =>
      prev.slot === slot && prev.score === score ? prev : { slot, score },
    );
  }, []);

  // Esc dismisses item lens instantly (unless a modal dialog is open)
  useEffect(() => {
    if (!inspectedSlot) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || document.querySelector('[role="dialog"]')) return;
      if (e.key === 'Escape') setInspectedSlot(null);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [inspectedSlot]);

  // If new drop arrives while on another tab, surface triage automatically
  useEffect(() => {
    if (evaluatingLabel) {
      setInspectedSlot(null);
      setDrawerTab('triage');
    }
  }, [evaluatingLabel]);

  const resEntries: Array<{ key: 'fire' | 'cold' | 'lightning' | 'chaos'; label: string; value: number }> = [
    { key: 'fire', label: t.char.fire, value: vitals.fireRes },
    { key: 'cold', label: t.char.cold, value: vitals.coldRes },
    { key: 'lightning', label: t.char.lightning, value: vitals.lightningRes },
    { key: 'chaos', label: t.char.chaos, value: vitals.chaosRes },
  ];

  const handleSelectSlot = (slot: GearSlot) => {
    setInspectedSlot((prev) => (prev === slot ? null : slot));
  };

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
    'Charm',
  ];
  const equippedActiveCount = activeSlots.filter((s) => Boolean(snapshot.equipped_items[s])).length;

  return (
    <div className="grimoire-screen">
      {/* Slim Unified Character Crest + Elemental Resistance Micro-Bars + Capture Controls */}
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
          <div className="seg-pill" role="group" aria-label="Capture Mode">
            <button
              type="button"
              className={captureMode === 'equip' ? 'is-active' : ''}
              onClick={() => onChangeCaptureMode('equip')}
            >
              {t.char.modeEquip}
            </button>
            <button
              type="button"
              className={captureMode === 'evaluate' ? 'is-active' : ''}
              onClick={() => onChangeCaptureMode('evaluate')}
            >
              {t.char.modeEval}
            </button>
          </div>

          <button
            type="button"
            className={`btn-rpg btn-sm btn-ctrlc ${ctrlCOn ? 'btn-ok' : 'btn-gold'}`}
            aria-pressed={ctrlCOn}
            onClick={onToggleCtrlC}
          >
            {ctrlCOn ? (
              <Radio size={13} strokeWidth={2} aria-hidden="true" />
            ) : (
              <ClipboardCopy size={13} strokeWidth={1.75} aria-hidden="true" />
            )}
            <span>{ctrlCOn ? t.char.ctrlCOn : t.char.ctrlCOff}</span>
          </button>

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
        {/* Left Folio (60%): Equipment Paperdoll Altar */}
        <section className="folio-left" aria-label="Equipment Altar">
          <div className="folio-subhead">
            <div className="folio-subhead-left">
              <span className="folio-kicker">
                {lang === 'en' ? 'Equipment' : 'Equipamento'}
              </span>
              <span className="folio-counter">
                {equippedActiveCount}/13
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

          <PaperdollAltar
            lang={lang}
            items={snapshot.equipped_items}
            weaponSet={weaponSet}
            selectedSlot={inspectedSlot}
            highlightedSlot={drawerTab === 'triage' && !inspectedSlot ? highlightTarget.slot : null}
            highlightedScore={drawerTab === 'triage' && !inspectedSlot ? highlightTarget.score : null}
            onSelectSlot={handleSelectSlot}
          />
        </section>

        {/* Right Folio (40%): On-Demand Item Lens OR Tabbed Companion Drawer */}
        <aside className="folio-right" aria-label="Companion Drawer">
          {inspectedSlot ? (
            <ItemLens
              lang={lang}
              slot={inspectedSlot}
              item={snapshot.equipped_items[inspectedSlot]}
              busy={busy}
              onClose={() => setInspectedSlot(null)}
              onPasteIntoSlot={(slot) => onOpenPaste(slot)}
              onRemoveItem={(slot) => {
                onRemoveItem(slot);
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
                  {drops.length > 0 && <span className="tab-badge">{drops.length}</span>}
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={drawerTab === 'route'}
                  className={`drawer-tab ${drawerTab === 'route' ? 'is-active' : ''}`}
                  onClick={() => setDrawerTab('route')}
                >
                  <span>{t.char.tabRoute}</span>
                  {roadmap.length > 0 && (
                    <span className="tab-badge">
                      {roadmap.filter((r) => !r.completed).length}
                    </span>
                  )}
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
                    evaluatingLabel={evaluatingLabel}
                    busy={busy}
                    onEquipDrop={onEquipTriage}
                    onDeleteDrop={onDeleteTriage}
                    onHighlightSlot={handleHighlightSlot}
                  />
                )}

                {drawerTab === 'route' && (
                  <div className="route-drawer">
                    {roadmap.length === 0 ? (
                      <div className="drawer-empty">
                        <span>{t.char.noRoute}</span>
                        <button type="button" className="btn-rpg btn-gold btn-sm" onClick={onGoStrategist}>
                          <span>{t.passives.openStrategist}</span>
                        </button>
                      </div>
                    ) : (
                      <div className="route-list">
                        {roadmap.map((node, idx) => {
                          const primary =
                            lang === 'pt-BR' ? node.name_pt || node.name_en : node.name_en || node.name_pt;
                          const secondary =
                            node.name_pt && node.name_en && node.name_pt !== node.name_en
                              ? lang === 'pt-BR'
                                ? node.name_en
                                : node.name_pt
                              : null;
                          return (
                            <button
                              key={node.id}
                              type="button"
                              className={`route-row ${node.completed ? 'is-done' : ''} ${node.kind === 'ascendancy' ? 'is-asc' : ''}`}
                              onClick={() => onToggleRoadmapPassive(node.id)}
                            >
                              <PassiveNodeIcon
                                isAscendancy={node.kind === 'ascendancy'}
                                completed={node.completed}
                                index={idx + 1}
                              />
                              <div className="route-row-text">
                                <div className="route-row-head">
                                  <span className="route-row-name">{primary}</span>
                                  {node.kind === 'ascendancy' && (
                                    <span className="rpg-chip chip-gold">ASC</span>
                                  )}
                                </div>
                                <div className="route-row-sub">
                                  {secondary ? `${secondary} · ` : ''}
                                  {node.reason}
                                </div>
                              </div>
                            </button>
                          );
                        })}
                      </div>
                    )}
                  </div>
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
