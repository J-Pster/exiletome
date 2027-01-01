import { ChangeEvent, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  Archive,
  Camera,
  Check,
  ClipboardPaste,
  ImageUp,
  Loader2,
  Minus,
  Plus,
  RefreshCw,
  X,
} from 'lucide-react';
import { COPY, SLOT_LABELS } from '../i18n';
import {
  CaptureMode,
  CharacterLedger,
  GearSlot,
  Language,
  LiveCharacterSnapshot,
  RuntimeStatus,
} from '../types';
import { displayGameName } from '../utils/englishNames';
import { computeGearVitals, detectCharmSlotCapacity, twoHandedLocksOffhand } from '../utils/stats';
import { ItemLens } from './ItemLens';
import { PaperdollAltar } from './PaperdollAltar';
import { ElementIcon, GemOrb, gemColorClass } from './RpgIcons';
import { TriagePanel } from './TriagePanel';

type DrawerTab = 'triage' | 'gems';

const MAX_SKILLS_IMAGE_BYTES = 8 * 1024 * 1024;

function readBlobAsDataUrl(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(typeof reader.result === 'string' ? reader.result : '');
    reader.onerror = () => reject(new Error('Failed reading image file.'));
    reader.readAsDataURL(file);
  });
}

interface CharacterViewProps {
  lang: Language;
  englishNames?: boolean;
  snapshot: LiveCharacterSnapshot;
  ledger: CharacterLedger | null;
  status: RuntimeStatus | null;
  busy: boolean;
  evaluatingLabel: string | null;
  justCapturedSlots?: Record<string, number>;
  lastCapturedInfo?: { slot: string; name: string; at: number } | null;
  onChangeCaptureMode: (mode: CaptureMode) => void;
  onChangeWeaponSet: (set: 1 | 2) => void;
  onSelectActiveSkill: (activeGem: string | null) => void;
  onUpsertSkillGroup: (payload: {
    active_gem: string;
    level?: number | null;
    supports?: string[];
  }) => Promise<void>;
  onDeleteSkillGroup: (activeGem: string) => Promise<void>;
  onScanSkillsScreen: () => Promise<void>;
  onScanSkillsImage: (b64: string, mime: string) => Promise<void>;
  onScanScreen: () => void;
  onOpenPaste: (slot?: string) => void;
  onOpenStash: () => void;
  onRemoveItem: (slot: GearSlot) => void;
  onRemoveJewel: (socketId: string) => void;
  onRemoveGem: (gemId: string) => void;
  onEquipTriage: (evalId: string) => void;
  onHoldTriage: (evalId: string) => void;
  onDeleteTriage: (evalId: string) => void;
}

/**
 * Split Grimoire Main Character Screen — strictly 100dvh, zero vertical page scroll.
 * - No confusing topbar Ctrl+C or Equip/Evaluate toggles: Ctrl+C listens natively in Triage mode.
 * - Single clear "Atualizar Equipamentos" button lives inside the Equipment panel itself!
 * - Supports dynamic Multi-Charms (1..3+), allocated Jewel Sockets, parallel Triage, & Holding (`Segurados`).
 */
export function CharacterView({
  lang,
  englishNames = true,
  snapshot,
  ledger,
  status,
  busy,
  evaluatingLabel,
  justCapturedSlots = {},
  lastCapturedInfo = null,
  onChangeCaptureMode,
  onChangeWeaponSet,
  onSelectActiveSkill,
  onUpsertSkillGroup,
  onDeleteSkillGroup,
  onScanSkillsScreen,
  onScanSkillsImage,
  onScanScreen,
  onOpenPaste,
  onOpenStash,
  onRemoveItem,
  onRemoveJewel,
  onRemoveGem,
  onEquipTriage,
  onHoldTriage,
  onDeleteTriage,
}: CharacterViewProps) {
  const t = COPY[lang];
  const [weaponSet, setWeaponSet] = useState<1 | 2>(status?.active_weapon_set ?? 1);
  const [inspectedSlot, setInspectedSlot] = useState<GearSlot | null>(null);
  const [inspectedJewelSocket, setInspectedJewelSocket] = useState<string | null>(null);
  const [drawerTab, setDrawerTab] = useState<DrawerTab>('triage');
  const [scanningSkills, setScanningSkills] = useState(false);
  const skillsFileRef = useRef<HTMLInputElement>(null);
  const [highlightTarget, setHighlightTarget] = useState<{ slot: GearSlot | null; score: number | null }>({
    slot: null,
    score: null,
  });

  useEffect(() => {
    if (status?.active_weapon_set === 1 || status?.active_weapon_set === 2) {
      setWeaponSet(status.active_weapon_set);
    }
  }, [status?.active_weapon_set]);

  const socketedJewels = snapshot.socketed_jewels ?? {};
  const vitals = useMemo(
    () => computeGearVitals(snapshot.equipped_items, socketedJewels),
    [snapshot.equipped_items, socketedJewels],
  );
  const drops = ledger?.triage_items ?? [];
  const stashTotal = (ledger?.held_items?.length ?? 0) + (ledger?.smart_stash?.items?.length ?? 0);
  const stashAlertCount = ledger?.smart_stash?.alerts?.length ?? 0;
  const pendingItems = status?.pending_triage ?? [];
  const skillGroups = snapshot.skill_groups ?? [];
  const gems = snapshot.captured_gems ?? [];
  const unlinkedGems = useMemo(() => {
    if (skillGroups.length === 0) return gems;
    const linkedKeys = new Set<string>();
    const addKey = (raw: string) => {
      const trimmed = raw.trim();
      if (!trimmed) return;
      linkedKeys.add(trimmed.toLowerCase());
      linkedKeys.add(displayGameName(trimmed, true).trim().toLowerCase());
    };
    for (const group of skillGroups) {
      addKey(group.active_gem);
      for (const sup of group.supports) {
        addKey(sup);
      }
    }
    return gems.filter((gem) => {
      const rawKey = gem.name.trim().toLowerCase();
      const enKey = displayGameName(gem.name, true).trim().toLowerCase();
      return !linkedKeys.has(rawKey) && !linkedKeys.has(enKey);
    });
  }, [skillGroups, gems]);
  const activeSkillGroup = status?.active_skill_group ?? null;
  const char = snapshot.character;
  const updateGearMode = status?.capture_mode === 'equip';

  const handleSelectWeaponSet = (nextSet: 1 | 2) => {
    setWeaponSet(nextSet);
    onChangeWeaponSet(nextSet);
    setInspectedSlot((prev) => {
      if (nextSet === 1) {
        return prev === 'Weapon2' ? 'Weapon1' : prev === 'Offhand2' ? 'Offhand1' : prev;
      }
      return prev === 'Weapon1' ? 'Weapon2' : prev === 'Offhand1' ? 'Offhand2' : prev;
    });
  };

  const handleScanSkillsClick = async () => {
    if (scanningSkills || busy) return;
    setScanningSkills(true);
    try {
      await onScanSkillsScreen();
    } catch {
      // handled by toast
    } finally {
      setScanningSkills(false);
    }
  };

  const handleSkillsFileChange = async (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file || scanningSkills || busy) return;
    if (file.size > MAX_SKILLS_IMAGE_BYTES) return;
    setScanningSkills(true);
    try {
      const b64 = await readBlobAsDataUrl(file);
      await onScanSkillsImage(b64, file.type || 'image/png');
    } catch {
      // handled by toast
    } finally {
      setScanningSkills(false);
    }
  };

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

  const activeWpnSlot: GearSlot = weaponSet === 1 ? 'Weapon1' : 'Weapon2';
  const activeOffSlot: GearSlot = weaponSet === 1 ? 'Offhand1' : 'Offhand2';
  const active2HLocksOffhand = twoHandedLocksOffhand(snapshot.equipped_items[activeWpnSlot]);
  const activeSlots: GearSlot[] = [
    activeWpnSlot,
    ...(active2HLocksOffhand ? [] : [activeOffSlot]),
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

  const lastSavedSlotLabel = useMemo(() => {
    if (!lastCapturedInfo) return null;
    const rawSlot = lastCapturedInfo.slot;
    const meta = SLOT_LABELS[rawSlot as GearSlot];
    const slotText = meta
      ? lang === 'en'
        ? meta.en
        : meta.pt
      : rawSlot.startsWith('Jewel:')
        ? lang === 'en'
          ? 'Jewel'
          : 'Joia'
        : rawSlot;
    return `${slotText} — ${displayGameName(lastCapturedInfo.name, englishNames)}`;
  }, [lastCapturedInfo, lang, englishNames]);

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
                  onClick={() => handleSelectWeaponSet(1)}
                >
                  {t.char.set1}
                </button>
                <button
                  type="button"
                  className={weaponSet === 2 ? 'is-active' : ''}
                  onClick={() => handleSelectWeaponSet(2)}
                >
                  {t.char.set2}
                </button>
              </div>
            </div>
          </div>

          {updateGearMode && (
            <div className="update-gear-banner" role="status">
              <div className="update-gear-banner-text">
                <span>{t.char.updateGearBanner}</span>
                {lastSavedSlotLabel && (
                  <span className="update-gear-last-saved">
                    <Check size={11} strokeWidth={2.75} aria-hidden="true" />
                    <span>
                      {t.char.lastUpdated}: {lastSavedSlotLabel}
                    </span>
                  </span>
                )}
              </div>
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
            englishNames={englishNames}
            items={snapshot.equipped_items}
            socketedJewels={socketedJewels}
            allocatedJewelSockets={allocatedJewelSockets}
            weaponSet={weaponSet}
            selectedSlot={inspectedSlot}
            selectedJewelSocket={inspectedJewelSocket}
            highlightedSlot={
              drawerTab === 'triage' && !inspectedSlot && !inspectedJewelSocket
                ? highlightTarget.slot
                : null
            }
            highlightedScore={
              drawerTab === 'triage' && !inspectedSlot && !inspectedJewelSocket
                ? highlightTarget.score
                : null
            }
            justCapturedSlots={justCapturedSlots}
            updateGearMode={updateGearMode}
            onSelectSlot={handleSelectSlot}
            onSelectJewelSocket={handleSelectJewelSocket}
            onAddCharmSlot={(slot) => onOpenPaste(slot)}
          />
        </section>

        {/* Right Folio (40%): On-Demand Item Lens OR Triagem / Gemas & Links */}
        <aside className="folio-right" aria-label="Companion Drawer">
          {inspectedSlot ? (
            <ItemLens
              lang={lang}
              englishNames={englishNames}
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
              englishNames={englishNames}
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
                  aria-selected={drawerTab === 'gems'}
                  className={`drawer-tab ${drawerTab === 'gems' ? 'is-active' : ''}`}
                  onClick={() => setDrawerTab('gems')}
                >
                  <span>{t.char.tabGems}</span>
                  {(skillGroups.length > 0 || gems.length > 0) && (
                    <span className="tab-badge">{skillGroups.length || gems.length}</span>
                  )}
                </button>
                <button
                  type="button"
                  className={`drawer-stash-jump ${stashAlertCount > 0 ? 'has-alert' : ''}`}
                  onClick={onOpenStash}
                >
                  <Archive size={12} strokeWidth={2} aria-hidden="true" />
                  <span>{t.stash.openStashPill}</span>
                  {stashTotal > 0 && <span className="tab-badge">{stashTotal}</span>}
                </button>
              </div>

              <div className="drawer-body">
                {drawerTab === 'triage' && (
                  <TriagePanel
                    lang={lang}
                    englishNames={englishNames}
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

                {drawerTab === 'gems' && (
                  <div className="gems-drawer">
                    <div className="skills-drawer-toolbar">
                      <span className="folio-kicker">{t.char.equippedSkills}</span>
                      <div className="skills-drawer-actions">
                        <button
                          type="button"
                          className="btn-rpg btn-gold btn-xs"
                          disabled={busy || scanningSkills}
                          onClick={() => void handleScanSkillsClick()}
                        >
                          {scanningSkills ? (
                            <Loader2 size={11} className="spin-icon" aria-hidden="true" />
                          ) : (
                            <Camera size={11} strokeWidth={1.9} aria-hidden="true" />
                          )}
                          <span>{scanningSkills ? t.char.scanningSkills : t.char.scanSkillsBtn}</span>
                        </button>
                        <button
                          type="button"
                          className="btn-rpg btn-ghost btn-xs"
                          disabled={busy || scanningSkills}
                          onClick={() => skillsFileRef.current?.click()}
                          title={t.stash.uploadScan}
                          aria-label={t.stash.uploadScan}
                        >
                          <ImageUp size={11} strokeWidth={1.9} aria-hidden="true" />
                        </button>
                        <input
                          ref={skillsFileRef}
                          type="file"
                          accept="image/png,image/jpeg,image/webp"
                          style={{ display: 'none' }}
                          onChange={(e) => void handleSkillsFileChange(e)}
                        />
                      </div>
                    </div>

                    {(updateGearMode || skillGroups.length === 0) && (
                      <div className="skills-hint-line">{t.char.updateSkillsHint}</div>
                    )}

                    {skillGroups.length > 0 && (
                      <div className="skill-group-list">
                        {skillGroups.map((group) => {
                          const isTarget =
                            activeSkillGroup != null &&
                            activeSkillGroup.toLowerCase() === group.active_gem.toLowerCase();
                          const isFlashed = Boolean(
                            justCapturedSlots[`Skill:${group.active_gem}`] ||
                              justCapturedSlots[`Support:${group.active_gem}`],
                          );
                          const displaySkill = displayGameName(group.active_gem, englishNames);
                          const curLvl = group.level ?? 1;
                          return (
                            <article
                              key={group.active_gem}
                              className={`skill-group-card ${isTarget ? 'is-target' : ''} ${isFlashed ? 'is-just-captured' : ''}`}
                              onClick={() => onSelectActiveSkill(group.active_gem)}
                            >
                              <div className="skill-group-top">
                                <GemOrb
                                  colorClass={group.slot === 'spirit' ? 'gem-spirit' : 'gem-int'}
                                  kind={group.slot === 'spirit' ? 'spirit' : 'active'}
                                  size={22}
                                />
                                <div className="skill-group-title-wrap">
                                  <span className="skill-group-name">{displaySkill}</span>
                                  <div className="skill-group-badges">
                                    {group.slot === 'spirit' && (
                                      <span className="rpg-chip chip-gold">Spirit</span>
                                    )}
                                    {group.slot === 'weapon2' && (
                                      <span className="rpg-chip">Set II</span>
                                    )}
                                    {isTarget && (
                                      <span className="rpg-chip chip-ok">
                                        {t.char.activeLinkTarget}
                                      </span>
                                    )}
                                    {isFlashed && (
                                      <span className="altar-saved-pip">
                                        <Check size={8} strokeWidth={3} aria-hidden="true" />
                                        <span>{t.char.savedFlash}</span>
                                      </span>
                                    )}
                                  </div>
                                </div>

                                <div
                                  className="skill-lvl-stepper"
                                  onClick={(e) => e.stopPropagation()}
                                >
                                  <button
                                    type="button"
                                    className="qty-step-btn"
                                    aria-label={`Decrease ${displaySkill} level`}
                                    disabled={busy || curLvl <= 1}
                                    onClick={() =>
                                      void onUpsertSkillGroup({
                                        active_gem: group.active_gem,
                                        level: Math.max(1, curLvl - 1),
                                      })
                                    }
                                  >
                                    <Minus size={10} strokeWidth={2.25} aria-hidden="true" />
                                  </button>
                                  <span className="skill-lvl-val">
                                    {t.char.lvl} {group.level ?? '?'}
                                  </span>
                                  <button
                                    type="button"
                                    className="qty-step-btn"
                                    aria-label={`Increase ${displaySkill} level`}
                                    disabled={busy || curLvl >= 40}
                                    onClick={() =>
                                      void onUpsertSkillGroup({
                                        active_gem: group.active_gem,
                                        level: Math.min(40, curLvl + 1),
                                      })
                                    }
                                  >
                                    <Plus size={10} strokeWidth={2.25} aria-hidden="true" />
                                  </button>
                                  <button
                                    type="button"
                                    className="btn-icon-quiet"
                                    aria-label={t.char.remove}
                                    disabled={busy}
                                    onClick={() => void onDeleteSkillGroup(group.active_gem)}
                                  >
                                    <X size={12} strokeWidth={2} aria-hidden="true" />
                                  </button>
                                </div>
                              </div>

                              <div
                                className="skill-supports-row"
                                onClick={(e) => e.stopPropagation()}
                              >
                                {group.supports.length > 0 ? (
                                  group.supports.map((sup) => {
                                    const supLabel = displayGameName(sup, englishNames);
                                    return (
                                      <span key={sup} className="support-link-chip">
                                        <span>{supLabel}</span>
                                        <button
                                          type="button"
                                          className="support-chip-rm"
                                          aria-label={`Remove ${supLabel}`}
                                          disabled={busy}
                                          onClick={() =>
                                            void onUpsertSkillGroup({
                                              active_gem: group.active_gem,
                                              supports: group.supports.filter((s) => s !== sup),
                                            })
                                          }
                                        >
                                          <X size={9} strokeWidth={2.25} aria-hidden="true" />
                                        </button>
                                      </span>
                                    );
                                  })
                                ) : (
                                  <span className="support-empty-hint">
                                    {lang === 'en'
                                      ? '0 supports linked — select & Ctrl+C supports in PoE 2'
                                      : '0 reforços — clique aqui e dê Ctrl+C nos reforços'}
                                  </span>
                                )}
                              </div>
                            </article>
                          );
                        })}
                      </div>
                    )}

                    {unlinkedGems.length > 0 && (
                      <>
                        {skillGroups.length > 0 && (
                          <div className="folio-kicker skills-sub-kicker">{t.char.unlinkedGems}</div>
                        )}
                        <div className="gem-list">
                          {unlinkedGems.map((gem) => {
                            const color = gemColorClass(gem);
                            return (
                              <div key={gem.id} className="gem-row">
                                <GemOrb colorClass={color} kind={gem.kind} size={26} />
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
                                    <span className="rpg-chip">{gem.kind}</span>
                                  </div>
                                  {gem.tags.length > 0 && (
                                    <div className="gem-row-tags">
                                      {gem.tags.slice(0, 4).join(' · ')}
                                    </div>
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
                      </>
                    )}

                    {skillGroups.length === 0 && unlinkedGems.length === 0 && (
                      <div className="drawer-empty">
                        <span>{t.char.noGems}</span>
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
