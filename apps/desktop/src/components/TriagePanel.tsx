import { useEffect, useRef, useState } from 'react';
import { Check, ChevronDown, ChevronUp, X } from 'lucide-react';
import { COPY, SLOT_LABELS } from '../i18n';
import { DropVerdict, EvaluatedDrop, GearSlot, Language } from '../types';
import { SlotRpgIcon, VerdictIcon } from './RpgIcons';

interface TriagePanelProps {
  lang: Language;
  drops: EvaluatedDrop[];
  evaluatingLabel: string | null;
  busy: boolean;
  onEquipDrop: (evalId: string) => void;
  onDeleteDrop: (evalId: string) => void;
  onHighlightSlot?: (slot: GearSlot | null, score: number | null) => void;
}

function verdictTone(verdict: DropVerdict): string {
  switch (verdict) {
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
 * Single-Expanded AI Drop Triage Accordion.
 * Only ONE drop expands at a time with compact delta chips & collapsible affixes;
 * queued drops stay as crisp 1-line verdict chips so 5+ drops fit with zero page scroll.
 */
export function TriagePanel({
  lang,
  drops,
  evaluatingLabel,
  busy,
  onEquipDrop,
  onDeleteDrop,
  onHighlightSlot,
}: TriagePanelProps) {
  const t = COPY[lang];
  const topDropId = drops[0]?.id ?? null;
  const [activeId, setActiveId] = useState<string | null>(topDropId);
  const [modsOpen, setModsOpen] = useState(false);
  const prevTopIdRef = useRef<string | null>(topDropId);

  useEffect(() => {
    if (topDropId && topDropId !== prevTopIdRef.current) {
      setActiveId(topDropId);
      setModsOpen(false);
    }
    prevTopIdRef.current = topDropId;
  }, [topDropId]);

  const activeDrop = drops.find((d) => d.id === activeId) ?? drops[0] ?? null;

  useEffect(() => {
    const nextId = activeDrop?.id ?? null;
    if (nextId !== activeId) {
      setActiveId(nextId);
      setModsOpen(false);
    }
  }, [activeDrop?.id, activeId]);

  useEffect(() => {
    if (!onHighlightSlot) return;
    if (activeDrop && activeDrop.verdict === 'UPGRADE' && activeDrop.item.slot !== 'Unknown') {
      onHighlightSlot(activeDrop.item.slot, activeDrop.score);
    } else {
      onHighlightSlot(null, null);
    }
    return () => onHighlightSlot(null, null);
  }, [activeDrop?.id, activeDrop?.verdict, activeDrop?.item.slot, activeDrop?.score, onHighlightSlot]);

  if (evaluatingLabel && drops.length === 0) {
    return (
      <div className="triage-empty-stage">
        <div className="triage-scanning-pill">{t.overlay.evaluating} ({evaluatingLabel})</div>
      </div>
    );
  }

  if (!activeDrop) {
    return (
      <div className="triage-empty-stage">
        <div className="triage-empty-hint">{t.char.noTriage}</div>
      </div>
    );
  }

  const slotKey = activeDrop.item.slot;
  const slotMeta = SLOT_LABELS[slotKey] ?? SLOT_LABELS.Unknown;
  const slotLabel = lang === 'en' ? slotMeta.en : slotMeta.pt;
  const canEquip = slotKey !== 'Unknown' || activeDrop.item.category === 'gem';
  const rawMods = [
    ...activeDrop.item.implicits,
    ...activeDrop.item.explicits,
    ...activeDrop.item.runes_and_enchants,
  ];
  const otherDrops = drops.filter((d) => d.id !== activeDrop.id).slice(0, 5);

  return (
    <div className="triage-stage">
      {evaluatingLabel && (
        <div className="triage-scanning-bar">{t.overlay.evaluating} ({evaluatingLabel})</div>
      )}

      {/* Primary Expanded Verdict Card */}
      <article className={`verdict-card ${verdictTone(activeDrop.verdict)}`}>
        <div className="verdict-top">
          <span className={`verdict-seal ${verdictTone(activeDrop.verdict)}`}>
            <VerdictIcon verdict={activeDrop.verdict} size={13} />
            <span>
              {activeDrop.verdict} · {activeDrop.score}
            </span>
          </span>
          <span className="verdict-slot-meta">
            {slotLabel}
            {activeDrop.item.item_level != null ? ` · ${t.char.ilvl} ${activeDrop.item.item_level}` : ''}
          </span>
        </div>

        <div className="verdict-item-head">
          <span className={`verdict-item-icon rar-${activeDrop.item.rarity.toLowerCase()}`}>
            <SlotRpgIcon slot={slotKey} itemClass={activeDrop.item.item_class} size={22} />
          </span>
          <div className="verdict-item-titles">
            <div className={`verdict-item-name rar-${activeDrop.item.rarity.toLowerCase()}`}>
              {activeDrop.item.name}
            </div>
            <div className="verdict-item-sub">
              {activeDrop.item.base_type || activeDrop.item.item_class}
              {activeDrop.equipped_item_name
                ? ` · ${t.char.vsEquipped} ${activeDrop.equipped_item_name}`
                : ''}
            </div>
          </div>
        </div>

        {/* Stat Delta Chips */}
        {activeDrop.comparison.length > 0 && (
          <div className="delta-pills">
            {activeDrop.comparison.slice(0, 4).map((delta, i) => {
              const neg = delta.trim().startsWith('-');
              const pos = delta.trim().startsWith('+');
              return (
                <span
                  key={i}
                  className={`delta-pill ${pos ? 'is-pos' : neg ? 'is-neg' : ''}`}
                >
                  {delta}
                </span>
              );
            })}
          </div>
        )}

        <div className="verdict-headline">{activeDrop.headline}</div>

        {/* Collapsible Full Item Affixes & Reasoning */}
        {(rawMods.length > 0 || activeDrop.reasoning) && (
          <div className="verdict-collapse-wrap">
            <button
              type="button"
              className="btn-inline"
              aria-expanded={modsOpen}
              onClick={() => setModsOpen((v) => !v)}
            >
              {modsOpen ? (
                <ChevronUp size={13} strokeWidth={2} aria-hidden="true" />
              ) : (
                <ChevronDown size={13} strokeWidth={2} aria-hidden="true" />
              )}
              <span>{modsOpen ? t.char.hideMods : t.char.showMods}</span>
            </button>
            {modsOpen && (
              <div className="verdict-mods-drawer">
                {activeDrop.reasoning && <p className="verdict-reason-line">{activeDrop.reasoning}</p>}
                {rawMods.length > 0 && (
                  <ul className="verdict-mods-list">
                    {rawMods.slice(0, 8).map((m, idx) => (
                      <li key={idx}>{m}</li>
                    ))}
                  </ul>
                )}
              </div>
            )}
          </div>
        )}

        <div className="verdict-actions">
          {canEquip && (
            <button
              type="button"
              className="btn-rpg btn-gold btn-sm"
              disabled={busy}
              onClick={() => onEquipDrop(activeDrop.id)}
            >
              <Check size={14} strokeWidth={2.25} aria-hidden="true" />
              <span>{t.char.equipDrop}</span>
            </button>
          )}
          <button
            type="button"
            className="btn-rpg btn-ghost btn-sm"
            disabled={busy}
            onClick={() => onDeleteDrop(activeDrop.id)}
          >
            <X size={13} strokeWidth={2} aria-hidden="true" />
            <span>{t.char.dismiss}</span>
          </button>
        </div>
      </article>

      {/* Queued Collapsed Drops (1-line clickable pills) */}
      {otherDrops.length > 0 && (
        <div className="triage-queue">
          {otherDrops.map((d) => (
            <button
              key={d.id}
              type="button"
              className={`triage-pill-row ${verdictTone(d.verdict)}`}
              onClick={() => {
                setActiveId(d.id);
                setModsOpen(false);
              }}
            >
              <span className={`verdict-seal is-mini ${verdictTone(d.verdict)}`}>
                {d.verdict} · {d.score}
              </span>
              <span className={`triage-pill-name rar-${d.item.rarity.toLowerCase()}`}>
                {d.item.name}
              </span>
              <span className="triage-pill-slot">
                {lang === 'en'
                  ? (SLOT_LABELS[d.item.slot] ?? SLOT_LABELS.Unknown).shortEn
                  : (SLOT_LABELS[d.item.slot] ?? SLOT_LABELS.Unknown).shortPt}
              </span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
