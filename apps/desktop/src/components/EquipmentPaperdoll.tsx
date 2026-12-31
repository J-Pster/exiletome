import { useMemo, useState } from 'react';
import {
  Camera,
  Check,
  ClipboardCopy,
  ClipboardPaste,
  Gem,
  Radio,
  Scale,
  Swords,
  Trash2,
  X,
} from 'lucide-react';
import { SLOT_LABELS, UI_COPY } from '../i18n';
import {
  CaptureMode,
  CharacterLedger,
  DropVerdict,
  EquippedItem,
  GearSlot,
  Language,
  LiveCharacterSnapshot,
  RuntimeStatus,
} from '../types';

interface EquipmentPaperdollProps {
  lang: Language;
  snapshot: LiveCharacterSnapshot;
  ledger: CharacterLedger | null;
  status: RuntimeStatus | null;
  busy: boolean;
  evaluatingLabel: string | null;
  onToggleCtrlCWatcher: () => void;
  onChangeCaptureMode: (mode: CaptureMode) => void;
  onScanScreen: () => void;
  onOpenManualPaste: (slot?: GearSlot) => void;
  onRemoveItem: (slot: GearSlot) => void;
  onRemoveGem: (gemId: string) => void;
  onEquipTriage: (evalId: string) => void;
  onDeleteTriage: (evalId: string) => void;
}

const LOWER_SLOTS: GearSlot[] = ['Boots', 'LifeFlask', 'ManaFlask', 'Charm'];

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

export function EquipmentPaperdoll({
  lang,
  snapshot,
  ledger,
  status,
  busy,
  evaluatingLabel,
  onToggleCtrlCWatcher,
  onChangeCaptureMode,
  onScanScreen,
  onOpenManualPaste,
  onRemoveItem,
  onRemoveGem,
  onEquipTriage,
  onDeleteTriage,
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

  const ctrlCActive = Boolean(status?.clipboard_watcher_enabled);
  const captureMode: CaptureMode = status?.capture_mode ?? 'equip';
  const equippedCount = [...mainGridSlots, ...LOWER_SLOTS].filter((s) =>
    Boolean(snapshot.equipped_items[s]),
  ).length;
  const gems = snapshot.captured_gems ?? [];
  const triageItems = ledger?.triage_items ?? [];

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

  const activeSlot: GearSlot | null = useMemo(() => {
    if (selectedSlot) return selectedSlot;
    const firstFilled = [...mainGridSlots, ...LOWER_SLOTS, 'Jewel' as GearSlot].find((s) =>
      Boolean(snapshot.equipped_items[s]),
    );
    return firstFilled ?? null;
  }, [selectedSlot, mainGridSlots, snapshot.equipped_items]);

  const activeItem: EquippedItem | undefined = activeSlot
    ? snapshot.equipped_items[activeSlot]
    : undefined;

  const activeSlotLabel = activeSlot
    ? lang === 'en'
      ? SLOT_LABELS[activeSlot].en
      : SLOT_LABELS[activeSlot].pt
    : '';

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

  const cueText = evaluatingLabel
    ? `${t.toasts.evaluating} (${evaluatingLabel})`
    : captureMode === 'evaluate'
      ? t.gear.ctrlCHintEvaluate
      : t.gear.ctrlCHintEquip;

  return (
    <div className="sheet-grid">
      {/* Left: Spatial PoE 2 Equipment Paperdoll + AI Drop Triage */}
      <div className="sheet-col">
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

          {/* Universal Ctrl+C Capture Bar + Equip / Evaluate Mode Switch */}
          <div className="sync-bar">
            <div className="sync-bar-primary">
              <div className="lang-toggle" role="group" aria-label="Capture mode">
                <button
                  type="button"
                  className={captureMode === 'equip' ? 'active' : ''}
                  onClick={() => onChangeCaptureMode('equip')}
                >
                  {t.gear.modeEquip}
                </button>
                <button
                  type="button"
                  className={captureMode === 'evaluate' ? 'active' : ''}
                  onClick={() => onChangeCaptureMode('evaluate')}
                >
                  {t.gear.modeEvaluate}
                </button>
              </div>

              <button
                type="button"
                className={`btn btn-sm btn-capture-toggle ${ctrlCActive ? 'btn-ok' : 'btn-primary'}`}
                aria-pressed={ctrlCActive}
                onClick={onToggleCtrlCWatcher}
              >
                <span className="btn-stack">
                  <span
                    className={`btn-stack-layer ${ctrlCActive ? 'is-hidden' : ''}`}
                    aria-hidden={ctrlCActive || undefined}
                  >
                    <ClipboardCopy size={14} strokeWidth={1.75} aria-hidden="true" />
                    <span>{t.gear.captureCtrlC}</span>
                  </span>
                  <span
                    className={`btn-stack-layer ${ctrlCActive ? '' : 'is-hidden'}`}
                    aria-hidden={!ctrlCActive || undefined}
                  >
                    <Radio size={14} strokeWidth={1.75} aria-hidden="true" />
                    <span>{t.gear.listeningCtrlC}</span>
                  </span>
                </span>
              </button>

              <button
                type="button"
                className="btn btn-sm"
                disabled={busy}
                onClick={onScanScreen}
              >
                <Camera size={14} strokeWidth={1.75} aria-hidden="true" />
                <span>{evaluatingLabel === 'Screen Scan' ? t.gear.scanning : t.gear.scanScreen}</span>
              </button>
            </div>

            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={() => onOpenManualPaste(undefined)}
            >
              <ClipboardPaste size={14} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.gear.pasteManual}</span>
            </button>
          </div>

          <div
            className={`capture-cue ${ctrlCActive || Boolean(evaluatingLabel) ? 'active' : ''}`}
            aria-live="polite"
          >
            <span className="capture-cue-text" title={cueText}>
              {cueText}
            </span>
          </div>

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

        {/* AI Drop & Stash Triage Queue */}
        <section className="panel" aria-label={t.character.triage}>
          <div className="panel-head">
            <div className="panel-title">
              <Scale size={15} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.character.triage}</span>
              <span className="count-muted">{triageItems.length}</span>
            </div>
          </div>

          {triageItems.length === 0 ? (
            <div className="inspector-empty" style={{ padding: '12px 6px' }}>
              {t.character.noTriage}
            </div>
          ) : (
            <div className="triage-list">
              {triageItems.slice(0, 6).map((drop) => (
                <article key={drop.id} className="triage-card">
                  <div className="triage-head">
                    <div className="triage-title-group">
                      <span className={`verdict-badge ${verdictClass(drop.verdict)}`}>
                        {drop.verdict} · {drop.score}
                      </span>
                      <span className={`slot-item-name rarity-${drop.item.rarity}`}>
                        {drop.item.name}
                      </span>
                      {drop.equipped_item_name && (
                        <span className="count-muted">
                          {t.gear.vsEquipped} {drop.equipped_item_name}
                        </span>
                      )}
                    </div>
                    <div className="triage-actions">
                      {(drop.item.slot !== 'Unknown' || drop.item.category === 'gem') && (
                        <button
                          type="button"
                          className="btn btn-sm btn-ok"
                          disabled={busy}
                          onClick={() => onEquipTriage(drop.id)}
                        >
                          <Check size={13} strokeWidth={2} aria-hidden="true" />
                          <span>{t.gear.equipDrop}</span>
                        </button>
                      )}
                      <button
                        type="button"
                        className="btn btn-ghost btn-icon"
                        aria-label={t.gear.dismiss}
                        onClick={() => onDeleteTriage(drop.id)}
                      >
                        <X size={14} strokeWidth={1.75} aria-hidden="true" />
                      </button>
                    </div>
                  </div>
                  <div className="triage-headline">{drop.headline}</div>
                  {drop.comparison.length > 0 && (
                    <ul className="triage-deltas">
                      {drop.comparison.slice(0, 3).map((delta, idx) => (
                        <li key={idx}>{delta}</li>
                      ))}
                    </ul>
                  )}
                  <p className="triage-reason">{drop.reasoning}</p>
                </article>
              ))}
            </div>
          )}
        </section>
      </div>

      {/* Right: Docked Item Inspector + Captured Gems */}
      <div className="sheet-col">
        <section className="panel inspector-card" aria-label="Item Inspector">
          {activeItem && activeSlot ? (
            <>
              <div className="inspector-head">
                <div>
                  <div className="slot-label">{activeSlotLabel}</div>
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
          ) : activeSlot ? (
            <div className="inspector-empty-box">
              <span>
                {activeSlotLabel} — {t.gear.emptySlot}
              </span>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => onOpenManualPaste(activeSlot)}
              >
                <ClipboardCopy size={13} strokeWidth={1.75} aria-hidden="true" />
                <span>
                  {t.gear.pasteIntoSlot} {activeSlotLabel}
                </span>
              </button>
            </div>
          ) : (
            <div className="inspector-empty">{t.gear.selectSlotHint}</div>
          )}
        </section>

        {/* Captured Skill / Spirit / Support / Uncut Gems */}
        <section className="panel" aria-label={t.character.gems}>
          <div className="panel-head">
            <div className="panel-title">
              <Gem size={15} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.character.gems}</span>
              <span className="count-muted">{gems.length}</span>
            </div>
          </div>
          {gems.length === 0 ? (
            <div className="inspector-empty" style={{ padding: '10px 4px' }}>
              {t.character.noGems}
            </div>
          ) : (
            <div className="skill-list">
              {gems.map((gem) => (
                <div key={gem.id} className="skill-row">
                  <div className="skill-row-top">
                    <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
                      <span className="skill-name">{gem.name}</span>
                      <span className="chip">{gem.kind}</span>
                      {gem.level != null && (
                        <span className="chip ok">
                          {t.character.levelShort} {gem.level}
                        </span>
                      )}
                    </div>
                    <button
                      type="button"
                      className="btn btn-ghost btn-icon"
                      aria-label={t.gear.remove}
                      disabled={busy}
                      onClick={() => onRemoveGem(gem.id)}
                    >
                      <X size={13} strokeWidth={1.75} aria-hidden="true" />
                    </button>
                  </div>
                  {gem.tags.length > 0 && (
                    <div className="meta-chips">
                      {gem.tags.slice(0, 5).map((tag, idx) => (
                        <span key={`${tag}-${idx}`} className="chip">
                          {tag}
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
