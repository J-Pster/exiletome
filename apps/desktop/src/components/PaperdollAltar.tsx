import { SLOT_LABELS } from '../i18n';
import { EquippedItem, GearSlot, Language } from '../types';
import { SlotRpgIcon } from './RpgIcons';

interface PaperdollAltarProps {
  lang: Language;
  items: Record<string, EquippedItem>;
  weaponSet: 1 | 2;
  selectedSlot: GearSlot | null;
  highlightedSlot?: GearSlot | null;
  highlightedScore?: number | null;
  compact?: boolean;
  onSelectSlot: (slot: GearSlot) => void;
}

export function PaperdollAltar({
  lang,
  items,
  weaponSet,
  selectedSlot,
  highlightedSlot,
  highlightedScore,
  compact = false,
  onSelectSlot,
}: PaperdollAltarProps) {
  const wpnSlot: GearSlot = weaponSet === 1 ? 'Weapon1' : 'Weapon2';
  const offSlot: GearSlot = weaponSet === 1 ? 'Offhand1' : 'Offhand2';

  const renderSlot = (slot: GearSlot, areaClass: string, iconSize: number) => {
    const item: EquippedItem | undefined = items[slot];
    const meta = SLOT_LABELS[slot];
    const isSelected = selectedSlot === slot;
    const isUpgraded = highlightedSlot === slot;
    const rarityClass = item ? `rar-${item.rarity.toLowerCase()}` : 'rar-empty';
    const fullLabel = lang === 'en' ? meta.shortEn : meta.shortPt;
    const compactLabelMap: Partial<Record<GearSlot, string>> =
      lang === 'en'
        ? { Ring1: 'Ring L', Ring2: 'Ring R', Amulet: 'Amul', Offhand1: 'Off I', Offhand2: 'Off II' }
        : { Ring1: 'An.E', Ring2: 'An.D', Amulet: 'Amul', Offhand1: 'Foco', Offhand2: 'Foco II' };
    const label = compact ? (compactLabelMap[slot] ?? fullLabel) : fullLabel;

    return (
      <button
        key={slot}
        type="button"
        aria-pressed={isSelected}
        title={item ? `${item.name} (${item.base_type || fullLabel})` : fullLabel}
        className={`altar-slot ${areaClass} ${rarityClass} ${isSelected ? 'is-selected' : ''} ${isUpgraded ? 'is-upgrade-target' : ''}`}
        onClick={() => onSelectSlot(slot)}
      >
        <span className="altar-corner tl" aria-hidden="true" />
        <span className="altar-corner tr" aria-hidden="true" />
        <span className="altar-corner bl" aria-hidden="true" />
        <span className="altar-corner br" aria-hidden="true" />

        <div className="altar-slot-top">
          <span className="altar-slot-tag">{label}</span>
          {isUpgraded && highlightedScore != null ? (
            <span className="altar-upgrade-pip">{highlightedScore}</span>
          ) : item?.item_level != null ? (
            <span className="altar-ilvl">{item.item_level}</span>
          ) : null}
        </div>

        <div className="altar-slot-icon">
          <SlotRpgIcon slot={slot} itemClass={item?.item_class} size={iconSize} />
        </div>

        <div className="altar-slot-name">
          {item ? item.name : lang === 'en' ? 'Empty' : 'Vazio'}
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

      {/* Tight Flasks & Charm Tray */}
      <div className="altar-flask-row">
        {renderSlot('LifeFlask', 'area-flask flask-life', smIcon)}
        {renderSlot('Charm', 'area-flask flask-charm', smIcon)}
        {renderSlot('ManaFlask', 'area-flask flask-mana', smIcon)}
        {items.Jewel && renderSlot('Jewel', 'area-flask', smIcon)}
      </div>
    </div>
  );
}
