import { Check, Plus } from 'lucide-react';
import { COPY, SLOT_LABELS } from '../i18n';
import { EquippedItem, GearSlot, Language } from '../types';
import { displayItemTitles } from '../utils/englishNames';
import {
  detectCharmSlotCapacity,
  isTwoHandedWeapon,
  twoHandedLocksOffhand,
} from '../utils/stats';
import { GiCrystalCluster, SlotRpgIcon } from './RpgIcons';

interface PaperdollAltarProps {
  lang: Language;
  englishNames?: boolean;
  items: Record<string, EquippedItem>;
  socketedJewels?: Record<string, EquippedItem>;
  allocatedJewelSockets?: string[];
  weaponSet: 1 | 2;
  selectedSlot: GearSlot | null;
  selectedJewelSocket?: string | null;
  highlightedSlot?: GearSlot | null;
  highlightedScore?: number | null;
  justCapturedSlots?: Record<string, number>;
  compact?: boolean;
  updateGearMode?: boolean;
  onSelectSlot: (slot: GearSlot) => void;
  onSelectJewelSocket?: (socketId: string) => void;
  onAddCharmSlot?: (slot: 'Charm2' | 'Charm3') => void;
}

export function PaperdollAltar({
  lang,
  englishNames = true,
  items,
  socketedJewels = {},
  allocatedJewelSockets = [],
  weaponSet,
  selectedSlot,
  selectedJewelSocket = null,
  highlightedSlot,
  highlightedScore,
  justCapturedSlots = {},
  compact = false,
  updateGearMode = false,
  onSelectSlot,
  onSelectJewelSocket,
  onAddCharmSlot,
}: PaperdollAltarProps) {
  const t = COPY[lang];
  const wpnSlot: GearSlot = weaponSet === 1 ? 'Weapon1' : 'Weapon2';
  const offSlot: GearSlot = weaponSet === 1 ? 'Offhand1' : 'Offhand2';
  const mainWeapon = items[wpnSlot];
  const mainIs2H = isTwoHandedWeapon(mainWeapon);
  const mainLocksOffhand = twoHandedLocksOffhand(mainWeapon);
  const charmCapacity = detectCharmSlotCapacity(items);
  const charmSlots: GearSlot[] =
    charmCapacity >= 3
      ? ['Charm', 'Charm2', 'Charm3']
      : charmCapacity === 2
        ? ['Charm', 'Charm2']
        : ['Charm'];
  const nextCharmSlot: 'Charm2' | 'Charm3' | null =
    charmCapacity < 2 ? 'Charm2' : charmCapacity < 3 ? 'Charm3' : null;

  const jewelIds = Array.from(
    new Set([...allocatedJewelSockets, ...Object.keys(socketedJewels)]),
  ).sort();

  const renderSlot = (slot: GearSlot, areaClass: string, iconSize: number) => {
    const rawItem: EquippedItem | undefined = items[slot];
    const isOffhandMirror = slot === offSlot && !rawItem && Boolean(mainWeapon && mainLocksOffhand);
    const item: EquippedItem | undefined = isOffhandMirror ? mainWeapon : rawItem;
    const isMainWeaponSlot = slot === wpnSlot;
    const meta = SLOT_LABELS[slot];
    const isSelected = isOffhandMirror ? selectedSlot === wpnSlot : selectedSlot === slot;
    const isUpgraded =
      !isOffhandMirror &&
      (highlightedSlot === slot ||
        (highlightedSlot === 'Charm' && (slot === 'Charm2' || slot === 'Charm3')));
    const isJustCaptured = Boolean(
      justCapturedSlots[slot] || (isOffhandMirror && justCapturedSlots[wpnSlot]),
    );
    const rarityClass = item ? `rar-${item.rarity.toLowerCase()}` : 'rar-empty';
    const fullLabel = lang === 'en' ? meta.shortEn : meta.shortPt;
    const compactLabelMap: Partial<Record<GearSlot, string>> =
      lang === 'en'
        ? {
            Ring1: 'Ring L',
            Ring2: 'Ring R',
            Amulet: 'Amul',
            Offhand1: 'Off I',
            Offhand2: 'Off II',
            Charm: 'Chm 1',
            Charm2: 'Chm 2',
            Charm3: 'Chm 3',
          }
        : {
            Ring1: 'An.E',
            Ring2: 'An.D',
            Amulet: 'Amul',
            Offhand1: 'Foco',
            Offhand2: 'Foco II',
            Charm: 'Pat.1',
            Charm2: 'Pat.2',
            Charm3: 'Pat.3',
          };
    const label = compact ? (compactLabelMap[slot] ?? fullLabel) : fullLabel;
    const titles = item ? displayItemTitles(item, englishNames) : null;
    const displayTitle = titles ? titles.title : lang === 'en' ? 'Empty' : 'Vazio';
    const displaySub = titles?.base ?? '';
    const showBaseSub =
      !compact &&
      Boolean(displaySub) &&
      (areaClass === 'area-wpn' || areaClass === 'area-off' || areaClass === 'area-body');

    return (
      <button
        key={slot}
        type="button"
        aria-pressed={isSelected}
        title={
          item
            ? isOffhandMirror
              ? `${displayTitle}${displaySub ? ` (${displaySub})` : ''} — ${t.char.twoHandMirror}`
              : `${displayTitle} (${displaySub || fullLabel})`
            : fullLabel
        }
        className={`altar-slot ${areaClass} ${rarityClass} ${isSelected ? 'is-selected' : ''} ${isUpgraded ? 'is-upgrade-target' : ''} ${isOffhandMirror ? 'is-twohand-mirror' : ''} ${isJustCaptured ? 'is-just-captured' : ''}`}
        onClick={() => onSelectSlot(isOffhandMirror ? wpnSlot : slot)}
      >
        <span className="altar-corner tl" aria-hidden="true" />
        <span className="altar-corner tr" aria-hidden="true" />
        <span className="altar-corner bl" aria-hidden="true" />
        <span className="altar-corner br" aria-hidden="true" />

        <div className="altar-slot-top">
          <span className="altar-slot-tag">{label}</span>
          <span className="altar-slot-top-right">
            {isJustCaptured ? (
              <span className="altar-saved-pip">
                <Check size={9} strokeWidth={3} aria-hidden="true" />
                <span>{t.char.savedFlash}</span>
              </span>
            ) : isOffhandMirror ? (
              <span className="altar-hand-pill is-2h">{t.char.twoHandMirror}</span>
            ) : (
              <>
                {isMainWeaponSlot && item && (
                  <span className={`altar-hand-pill ${mainIs2H ? 'is-2h' : 'is-1h'}`}>
                    {mainIs2H ? t.char.twoHandTag : t.char.oneHandTag}
                  </span>
                )}
                {isUpgraded && highlightedScore != null ? (
                  <span className="altar-upgrade-pip">{highlightedScore}</span>
                ) : item?.item_level != null ? (
                  <span className="altar-ilvl">{item.item_level}</span>
                ) : null}
              </>
            )}
          </span>
        </div>

        <div className="altar-slot-icon">
          <SlotRpgIcon
            slot={isOffhandMirror ? wpnSlot : slot}
            itemClass={item?.item_class}
            size={iconSize}
          />
        </div>

        <div className="altar-slot-name">
          <span>{displayTitle}</span>
          {showBaseSub && <span className="altar-slot-base">{displaySub}</span>}
        </div>
      </button>
    );
  };

  const tallIcon = compact ? 30 : 40;
  const medIcon = compact ? 24 : 32;
  const smIcon = compact ? 18 : 24;

  return (
    <div className={`altar-shell ${compact ? 'is-compact' : ''}`}>
      {/* Vertically centered authentic PoE 2 anatomical silhouette with subtle astrolabe geometry */}
      <div className="altar-stage">
        <div className="altar-astrolabe" aria-hidden="true" />
        <div className="altar-grid">
          {renderSlot(wpnSlot, 'area-wpn', tallIcon)}
          {renderSlot('Helmet', 'area-helm', medIcon)}
          {renderSlot('Amulet', 'area-amulet', smIcon)}
          {renderSlot(offSlot, 'area-off', tallIcon)}

          {renderSlot('Ring1', 'area-ring1', smIcon)}
          {renderSlot('BodyArmour', 'area-body', tallIcon)}
          {renderSlot('Ring2', 'area-ring2', smIcon)}

          {renderSlot('Gloves', 'area-gloves', medIcon)}
          {renderSlot('Belt', 'area-belt', smIcon)}
          {renderSlot('Boots', 'area-boots', medIcon)}
        </div>
      </div>

      {/* Dynamic Flasks & Multi-Charm Tray (1..3+ Charms supported!) */}
      <div className="altar-flask-row">
        {renderSlot('LifeFlask', 'area-flask flask-life', smIcon)}
        {charmSlots.map((cSlot) => renderSlot(cSlot, 'area-flask flask-charm', smIcon))}
        {updateGearMode && nextCharmSlot && onAddCharmSlot && (
          <button
            type="button"
            className="altar-add-charm"
            onClick={() => onAddCharmSlot(nextCharmSlot)}
            title={t.char.addCharm}
          >
            <Plus size={14} strokeWidth={2} aria-hidden="true" />
            <span>{t.char.addCharm}</span>
          </button>
        )}
        {renderSlot('ManaFlask', 'area-flask flask-mana', smIcon)}
      </div>

      {/* Allocated Passive Tree Jewel Sockets strip */}
      {jewelIds.length > 0 && onSelectJewelSocket && (
        <div className="altar-jewels-bar" aria-label={t.char.jewelSocketsLabel}>
          <span className="altar-jewels-kicker">
            <GiCrystalCluster size={12} aria-hidden="true" />
            <span>{t.char.jewelSocketsLabel}</span>
          </span>
          <div className="altar-jewels-chips">
            {jewelIds.map((sid, idx) => {
              const j = socketedJewels[sid];
              const active = selectedJewelSocket === sid;
              const jFlashed = Boolean(justCapturedSlots[`Jewel:${sid}`]);
              const jTitles = j ? displayItemTitles(j, englishNames) : null;
              return (
                <button
                  key={sid}
                  type="button"
                  className={`jewel-chip ${j ? `rar-${j.rarity.toLowerCase()}` : 'is-empty'} ${active ? 'is-selected' : ''} ${jFlashed ? 'is-just-captured' : ''}`}
                  onClick={() => onSelectJewelSocket(sid)}
                  title={jTitles ? `${jTitles.title} (${sid})` : sid}
                >
                  <span className="jewel-chip-idx">#{idx + 1}</span>
                  <span className="jewel-chip-name">{jTitles ? jTitles.title : t.char.emptySlot}</span>
                  {jFlashed && (
                    <span className="altar-saved-pip">
                      <Check size={8} strokeWidth={3} aria-hidden="true" />
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}
