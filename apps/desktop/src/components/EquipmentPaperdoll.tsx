import { useMemo, useState } from 'react';
import {
  ClipboardCopy,
  KeyRound,
  RefreshCw,
  Swords,
  Trash2,
  Upload,
} from 'lucide-react';
import { SLOT_LABELS, UI_COPY } from '../i18n';
import {
  EquippedItem,
  GearSlot,
  Language,
  LiveCharacterSnapshot,
  RuntimeStatus,
} from '../types';

interface EquipmentPaperdollProps {
  lang: Language;
  snapshot: LiveCharacterSnapshot;
  status: RuntimeStatus | null;
  busy: boolean;
  showCtrlCFallback: boolean;
  onEnableCtrlCFallback: () => void;
  onHideCtrlCFallback: () => void;
  onToggleCtrlCWatcher: () => void;
  onOpenOAuth: () => void;
  onQuickOAuthSync: () => void;
  onOpenPob2: () => void;
  onOpenManualPaste: (slot?: GearSlot) => void;
  onRemoveItem: (slot: GearSlot) => void;
}

const LOWER_SLOTS: GearSlot[] = ['Boots', 'LifeFlask', 'ManaFlask', 'Charm'];

export function EquipmentPaperdoll({
  lang,
  snapshot,
  status,
  busy,
  showCtrlCFallback,
  onEnableCtrlCFallback,
  onHideCtrlCFallback,
  onToggleCtrlCWatcher,
  onOpenOAuth,
  onQuickOAuthSync,
  onOpenPob2,
  onOpenManualPaste,
  onRemoveItem,
}: EquipmentPaperdollProps) {
  const t = UI_COPY[lang];
  const [weaponSet, setWeaponSet] = useState<1 | 2>(1);
  const [selectedSlot, setSelectedSlot] = useState<GearSlot | null>(null);

  const mainGridSlots: GearSlot[] = useMemo(
    () => [
      weaponSet === 1 ? 'Weapon1' : 'Weapon2',
      'Helmet',
      weaponSet === 1 ? 'Offhand1' : 'Offhand2',
      'Amulet',
      'BodyArmour',
      'Ring1',
      'Gloves',
      'Belt',
      'Ring2',
    ],
    [weaponSet],
  );

  const oauthConnected = Boolean(status?.oauth.has_access_token);
  const ctrlCActive = Boolean(status?.clipboard_watcher_enabled);
  const showFallbackBar = ctrlCActive || (!oauthConnected && showCtrlCFallback);
  const equippedCount = [...mainGridSlots, ...LOWER_SLOTS].filter((s) =>
    Boolean(snapshot.equipped_items[s]),
  ).length;

  const handleWeaponSetChange = (nextSet: 1 | 2) => {
    setWeaponSet(nextSet);
    setSelectedSlot((prev) => {
      if (nextSet === 1) {
        if (prev === 'Weapon2') return 'Weapon1';
        if (prev === 'Offhand2') return 'Offhand1';
      } else {
        if (prev === 'Weapon1') return 'Weapon2';
        if (prev === 'Offhand1') return 'Offhand2';
      }
      return prev;
    });
  };

  // Auto-select first populated item for immediate inspection if user hasn't picked a slot
  const activeSlot: GearSlot | null = useMemo(() => {
    if (selectedSlot) return selectedSlot;
    const firstFilled = [...mainGridSlots, ...LOWER_SLOTS, 'Jewel' as GearSlot].find(
      (s) => Boolean(snapshot.equipped_items[s]),
    );
    return firstFilled ?? null;
  }, [selectedSlot, mainGridSlots, snapshot.equipped_items]);

  const activeItem: EquippedItem | undefined = activeSlot
    ? snapshot.equipped_items[activeSlot]
    : undefined;

  const renderSlotTile = (slot: GearSlot, tall = false) => {
    const item = snapshot.equipped_items[slot];
    const meta = SLOT_LABELS[slot];
    const isSelected = activeSlot === slot;

    return (
      <button
        key={slot}
        type="button"
        aria-pressed={isSelected}
        className={`slot-tile ${item ? 'filled' : ''} ${isSelected ? 'selected' : ''} ${tall ? 'tall' : ''}`}
        onClick={() => setSelectedSlot(slot)}
      >
        <div className="slot-label-row">
          <div>
            <span className="slot-label">{lang === 'en' ? meta.en : meta.pt}</span>
            {lang !== 'en' && <span className="slot-sub-en">{meta.en}</span>}
          </div>
          {item?.item_level != null && (
            <span className="slot-ilvl">
              {t.gear.ilvl} {item.item_level}
            </span>
          )}
        </div>

        {item ? (
          <div>
            <div className={`slot-item-name rarity-${item.rarity}`}>{item.name}</div>
            {item.base_type && item.base_type !== item.name && (
              <div className="slot-item-base">{item.base_type}</div>
            )}
          </div>
        ) : (
          <div className="slot-empty-label">{t.gear.emptySlot}</div>
        )}
      </button>
    );
  };

  return (
    <div className="sheet-grid">
      {/* Left: Spatial PoE 2 Equipment Paperdoll */}
      <section className="panel" aria-label={t.nav.character}>
        <div className="panel-head">
          <div className="panel-title">
            <Swords size={16} strokeWidth={1.75} aria-hidden="true" />
            <span>{lang === 'en' ? 'Equipment' : 'Equipamentos'}</span>
            <span className="count-muted">{equippedCount}/13</span>
          </div>

          <div className="lang-toggle" role="group" aria-label="Weapon Set">
            <button
              type="button"
              className={weaponSet === 1 ? 'active' : ''}
              onClick={() => handleWeaponSetChange(1)}
            >
              {t.character.weaponSet1}
            </button>
            <button
              type="button"
              className={weaponSet === 2 ? 'active' : ''}
              onClick={() => handleWeaponSetChange(2)}
            >
              {t.character.weaponSet2}
            </button>
          </div>
        </div>

        {/* Automatic sync first; Ctrl+C surfaced when user opts in or enables it in Settings */}
        <div className="sync-bar">
          <div className="sync-bar-primary">
            {oauthConnected ? (
              <button
                type="button"
                className="btn btn-primary btn-sm"
                disabled={busy}
                onClick={onQuickOAuthSync}
              >
                <RefreshCw size={14} strokeWidth={1.75} aria-hidden="true" />
                <span>{t.gear.syncGear}</span>
              </button>
            ) : (
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={onOpenOAuth}
              >
                <KeyRound size={14} strokeWidth={1.75} aria-hidden="true" />
                <span>{t.gear.connectPoe}</span>
              </button>
            )}

            <button type="button" className="btn btn-sm" onClick={onOpenPob2}>
              <Upload size={14} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.gear.importPob}</span>
            </button>
          </div>

          {(!oauthConnected || ctrlCActive) && (
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={showFallbackBar ? onHideCtrlCFallback : onEnableCtrlCFallback}
            >
              <ClipboardCopy size={14} strokeWidth={1.75} aria-hidden="true" />
              <span>{showFallbackBar ? t.gear.hideCtrlC : t.gear.useCtrlC}</span>
            </button>
          )}
        </div>

        {/* Optional Ctrl+C fallback strip — hidden by default until user opts in or enables it in Settings */}
        {showFallbackBar && (
          <div className="fallback-bar">
            <div className="fallback-left">
              <button
                type="button"
                className={`pill-toggle ${ctrlCActive ? 'on' : ''}`}
                aria-pressed={ctrlCActive}
                onClick={onToggleCtrlCWatcher}
              >
                <span>{ctrlCActive ? t.gear.ctrlCActive : t.gear.ctrlCPaused}</span>
              </button>
              <span className="fallback-hint">{t.gear.ctrlCHint}</span>
            </div>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => onOpenManualPaste(undefined)}
            >
              <span>{t.gear.pasteManual}</span>
            </button>
          </div>
        )}

        <div className="paperdoll">
          {renderSlotTile(weaponSet === 1 ? 'Weapon1' : 'Weapon2', true)}
          {renderSlotTile('Helmet')}
          {renderSlotTile(weaponSet === 1 ? 'Offhand1' : 'Offhand2', true)}

          {renderSlotTile('Amulet')}
          {renderSlotTile('BodyArmour', true)}
          {renderSlotTile('Ring1')}

          {renderSlotTile('Gloves')}
          {renderSlotTile('Belt')}
          {renderSlotTile('Ring2')}
        </div>

        <div className="paperdoll-row-flasks">
          {LOWER_SLOTS.map((slot) => renderSlotTile(slot))}
        </div>

        {snapshot.equipped_items.Jewel && (
          <div style={{ display: 'grid', gridTemplateColumns: 'minmax(0, 1fr)' }}>
            {renderSlotTile('Jewel')}
          </div>
        )}
      </section>

      {/* Right: Docked Item Inspector + Skill Links */}
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        <section className="panel inspector-card" aria-label="Item Inspector">
          {activeItem && activeSlot ? (
            <>
              <div className="inspector-head">
                <div>
                  <div className="slot-label">
                    {lang === 'en' ? SLOT_LABELS[activeSlot].en : SLOT_LABELS[activeSlot].pt}
                  </div>
                  <div className={`inspector-name rarity-${activeItem.rarity}`}>
                    {activeItem.name}
                  </div>
                  {activeItem.base_type && activeItem.base_type !== activeItem.name && (
                    <div className="inspector-base">{activeItem.base_type}</div>
                  )}
                </div>
                <button
                  type="button"
                  className="btn btn-danger btn-sm"
                  disabled={busy}
                  onClick={() => onRemoveItem(activeSlot)}
                >
                  <Trash2 size={13} strokeWidth={1.75} aria-hidden="true" />
                  <span>{t.gear.remove}</span>
                </button>
              </div>

              <div className="meta-chips">
                {activeItem.item_level != null && (
                  <span className="chip">
                    {t.gear.ilvl} {activeItem.item_level}
                  </span>
                )}
                {activeItem.quality != null && (
                  <span className="chip accent">
                    {t.gear.quality} +{activeItem.quality}%
                  </span>
                )}
                {activeItem.sockets && (
                  <span className="chip">
                    {t.gear.sockets}: {activeItem.sockets}
                  </span>
                )}
                <span className="chip ok">{activeItem.source}</span>
              </div>

              {(activeItem.implicits.length > 0 ||
                activeItem.explicits.length > 0 ||
                activeItem.runes_and_enchants.length > 0) && (
                <ul className="mod-list">
                  {activeItem.implicits.map((mod, idx) => (
                    <li key={`imp-${idx}`} className="mod-implicit">
                      {mod}
                    </li>
                  ))}
                  {activeItem.explicits.map((mod, idx) => (
                    <li key={`exp-${idx}`}>{mod}</li>
                  ))}
                  {activeItem.runes_and_enchants.map((mod, idx) => (
                    <li key={`rune-${idx}`} className="mod-rune">
                      {mod}
                    </li>
                  ))}
                </ul>
              )}
            </>
          ) : (
            <div className="inspector-empty">
              {activeSlot
                ? `${lang === 'en' ? SLOT_LABELS[activeSlot].en : SLOT_LABELS[activeSlot].pt} — ${t.gear.emptySlot}`
                : t.gear.selectSlotHint}
            </div>
          )}
        </section>

        {/* Active Skills */}
        <section className="panel" aria-label={t.character.skills}>
          <div className="panel-head">
            <div className="panel-title">
              <span>{t.character.skills}</span>
              <span className="count-muted">{snapshot.skill_groups.length}</span>
            </div>
          </div>
          {snapshot.skill_groups.length === 0 ? (
            <div className="inspector-empty" style={{ padding: '10px 4px' }}>
              {t.character.noSkills}
            </div>
          ) : (
            <div className="skill-list">
              {snapshot.skill_groups.map((grp, idx) => (
                <div key={`${grp.active_gem}-${idx}`} className="skill-row">
                  <div className="skill-row-top">
                    <span className="skill-name">{grp.active_gem}</span>
                    {grp.level != null && (
                      <span className="chip ok">
                        {t.character.levelShort} {grp.level}
                      </span>
                    )}
                  </div>
                  {grp.supports.length > 0 && (
                    <div className="meta-chips">
                      {grp.supports.map((sup, si) => (
                        <span key={`${sup}-${si}`} className="chip">
                          {sup}
                        </span>
                      ))}
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
