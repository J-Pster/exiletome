import { ArrowLeft, ClipboardPaste, Trash2, X } from 'lucide-react';
import { COPY, SLOT_LABELS } from '../i18n';
import { EquippedItem, GearSlot, Language } from '../types';
import { displayItemClass, displayItemTitles } from '../utils/englishNames';
import { isTwoHandedWeapon } from '../utils/stats';
import { SlotRpgIcon } from './RpgIcons';

interface ItemLensProps {
  lang: Language;
  englishNames?: boolean;
  slot: GearSlot;
  customTitle?: string;
  item?: EquippedItem;
  busy: boolean;
  asPopover?: boolean;
  onClose: () => void;
  onPasteIntoSlot: (slot: GearSlot) => void;
  onRemoveItem: (slot: GearSlot) => void;
}

/**
 * On-demand PoE 2 styled dark-slate inspection plate.
 * Keeps equipment mods 100% collapsed on the paperdoll until the player clicks a slot.
 */
export function ItemLens({
  lang,
  englishNames = true,
  slot,
  customTitle,
  item,
  busy,
  asPopover = false,
  onClose,
  onPasteIntoSlot,
  onRemoveItem,
}: ItemLensProps) {
  const t = COPY[lang];
  const meta = SLOT_LABELS[slot];
  const slotTitle = customTitle ?? (lang === 'en' ? meta.en : meta.pt);
  const rarClass = item ? `rar-${item.rarity.toLowerCase()}` : 'rar-empty';
  const titles = item ? displayItemTitles(item, englishNames) : null;
  const itemClassLabel = item ? displayItemClass(item.item_class, englishNames) : '';
  const isWeaponSlot = slot === 'Weapon1' || slot === 'Weapon2';
  const is2H = isWeaponSlot && isTwoHandedWeapon(item);
  const socketCount = item?.sockets
    ? item.sockets
        .trim()
        .split(/[\s-]+/)
        .filter(Boolean).length
    : 0;
  const sourceLabel = item
    ? item.source === 'Clipboard'
      ? 'Ctrl+C'
      : item.source === 'ScreenVision'
        ? 'Vision'
        : item.source === 'ClientLog'
          ? 'Log'
          : item.source
    : '';

  return (
    <div className={`lens-panel ${rarClass} ${asPopover ? 'is-popover' : ''}`} role="region" aria-label={slotTitle}>
      <div className="lens-topbar">
        <button type="button" className="btn-inline" onClick={onClose}>
          {asPopover ? (
            <X size={14} strokeWidth={2} aria-hidden="true" />
          ) : (
            <ArrowLeft size={14} strokeWidth={2} aria-hidden="true" />
          )}
          <span>{asPopover ? t.strat.cancel : t.char.inspectBack}</span>
        </button>
        <span className="lens-slot-kicker">{slotTitle}</span>
      </div>

      {item ? (
        <>
          <div className={`lens-banner ${rarClass}`}>
            <div className="lens-banner-icon">
              <SlotRpgIcon slot={slot} itemClass={item.item_class} size={26} />
            </div>
            <div className="lens-banner-text">
              <div className="lens-item-name">{titles?.title ?? item.name}</div>
              {(titles?.base || itemClassLabel) && (
                <div className="lens-item-base">
                  {titles?.base || itemClassLabel}
                </div>
              )}
            </div>
          </div>

          <div className="lens-stats-bar">
            {isWeaponSlot && (
              <span className={`rpg-chip ${is2H ? 'chip-gold' : ''}`}>
                {is2H ? t.char.twoHandMirror : t.char.oneHandTag}
              </span>
            )}
            {item.item_level != null && (
              <span className="rpg-chip">
                {t.char.ilvl} {item.item_level}
              </span>
            )}
            {item.quality != null && (
              <span className="rpg-chip chip-gold">
                {t.char.qual} +{item.quality}%
              </span>
            )}
            {socketCount > 0 && (
              <span className="rpg-chip">
                {t.char.sockets}: {socketCount}
              </span>
            )}
            <span className="rpg-chip chip-ok">{sourceLabel}</span>
          </div>

          <div className="lens-mods-scroll">
            {item.implicits.length > 0 && (
              <ul className="lens-mod-group is-implicit">
                {item.implicits.map((mod, idx) => (
                  <li key={`imp-${idx}`}>{mod}</li>
                ))}
              </ul>
            )}

            {item.explicits.length > 0 && (
              <ul className="lens-mod-group">
                {item.explicits.map((mod, idx) => (
                  <li key={`exp-${idx}`}>{mod}</li>
                ))}
              </ul>
            )}

            {item.runes_and_enchants.length > 0 && (
              <ul className="lens-mod-group is-rune">
                {item.runes_and_enchants.map((mod, idx) => (
                  <li key={`rune-${idx}`}>{mod}</li>
                ))}
              </ul>
            )}
          </div>

          <div className="lens-footer">
            <button
              type="button"
              className="btn-rpg btn-sm"
              onClick={() => onPasteIntoSlot(slot)}
            >
              <ClipboardPaste size={13} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.char.pasteSlot}</span>
            </button>
            <button
              type="button"
              className="btn-rpg btn-danger btn-sm"
              disabled={busy}
              onClick={() => onRemoveItem(slot)}
            >
              <Trash2 size={13} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.char.remove}</span>
            </button>
          </div>
        </>
      ) : (
        <div className="lens-empty">
          <div className="lens-empty-icon">
            <SlotRpgIcon slot={slot} size={36} />
          </div>
          <div className="lens-empty-title">
            {slotTitle} · {t.char.emptySlot}
          </div>
          <button
            type="button"
            className="btn-rpg btn-gold btn-sm"
            onClick={() => onPasteIntoSlot(slot)}
          >
            <ClipboardPaste size={14} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.char.pasteSlot}</span>
          </button>
        </div>
      )}
    </div>
  );
}
