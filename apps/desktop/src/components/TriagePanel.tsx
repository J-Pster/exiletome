import { useEffect, useRef, useState } from 'react';
import { Archive, Check, ChevronDown, ChevronUp, Clock, Database, Loader2, X } from 'lucide-react';
import { COPY, SLOT_LABELS } from '../i18n';
import { DropVerdict, EvaluatedDrop, GearSlot, Language, PendingTriageItem } from '../types';
import { displayGameName, displayItemClass, displayItemTitles } from '../utils/englishNames';
import { SlotRpgIcon, VerdictIcon } from './RpgIcons';

interface TriagePanelProps {
  lang: Language;
  englishNames?: boolean;
  drops: EvaluatedDrop[];
  pendingItems?: PendingTriageItem[];
  evaluatingLabel?: string | null;
  isHeldList?: boolean;
  busy: boolean;
  onEquipDrop: (evalId: string) => void;
  onHoldDrop?: (evalId: string) => void;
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

function verdictLabel(
  verdict: DropVerdict,
  isGem: boolean,
  canEquip: boolean,
  t: (typeof COPY)['en'],
): string {
  switch (verdict) {
    case 'UPGRADE':
      if (isGem) return t.char.verdictUse;
      return canEquip ? t.char.verdictEquip : t.char.verdictStash;
    case 'CRAFT':
      return t.char.verdictCraft;
    case 'KEEP':
      return t.char.verdictStash;
    case 'SELL':
      return t.char.verdictSkip;
  }
}

function recommendationCue(
  verdict: DropVerdict,
  isGem: boolean,
  canEquip: boolean,
  t: (typeof COPY)['en'],
): string {
  switch (verdict) {
    case 'UPGRADE':
      if (isGem) return t.char.recUse;
      return canEquip ? t.char.recEquip : t.char.recStash;
    case 'CRAFT':
      return t.char.recCraft;
    case 'KEEP':
      return t.char.recStash;
    case 'SELL':
      return t.char.recSkip;
  }
}

function remainingMinutesLabel(evaluatedAt: string): string | null {
  const ts = Date.parse(evaluatedAt);
  if (!Number.isFinite(ts)) return null;
  const elapsedSec = Math.max(0, Math.floor((Date.now() - ts) / 1000));
  const remSec = Math.max(0, 300 - elapsedSec);
  if (remSec <= 0) return '<1m';
  const mins = Math.ceil(remSec / 60);
  return `${mins}m`;
}

/**
 * Single-Expanded AI Drop Triage / Holding Accordion.
 * - Supports live parallel pending cards (`Ctrl+C, Ctrl+C, Ctrl+C`)
 * - Shows `Cache` pill for instant 500-item disk LRU hits
 * - Provides Equip / Hold (`Segurar`) / Dismiss actions + 5-min auto-hide countdown in Triage
 */
export function TriagePanel({
  lang,
  englishNames = true,
  drops,
  pendingItems = [],
  evaluatingLabel,
  isHeldList = false,
  busy,
  onEquipDrop,
  onHoldDrop,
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

  const hasPending = !isHeldList && (pendingItems.length > 0 || Boolean(evaluatingLabel));

  if (!activeDrop && !hasPending) {
    return (
      <div className="triage-empty-stage">
        <div className="triage-empty-hint">{isHeldList ? t.char.noHeld : t.char.noTriage}</div>
      </div>
    );
  }

  const slotKey = activeDrop?.item.slot ?? 'Unknown';
  const slotMeta = SLOT_LABELS[slotKey] ?? SLOT_LABELS.Unknown;
  const slotLabel = lang === 'en' ? slotMeta.en : slotMeta.pt;
  const isGem = activeDrop?.item.category === 'gem';
  const canEquip = activeDrop ? slotKey !== 'Unknown' || isGem : false;
  const equipActionLabel = isGem ? t.char.useDrop : t.char.equipDrop;
  const recommendedAction: 'equip' | 'stash' | 'skip' = !activeDrop
    ? 'stash'
    : activeDrop.verdict === 'UPGRADE'
      ? canEquip
        ? 'equip'
        : 'stash'
      : activeDrop.verdict === 'SELL'
        ? 'skip'
        : 'stash';
  const rawMods = activeDrop
    ? [
        ...activeDrop.item.implicits,
        ...activeDrop.item.explicits,
        ...activeDrop.item.runes_and_enchants,
      ]
    : [];
  const otherDrops = activeDrop ? drops.filter((d) => d.id !== activeDrop.id).slice(0, 6) : [];
  const ttlBadge = activeDrop && !isHeldList ? remainingMinutesLabel(activeDrop.evaluated_at) : null;

  return (
    <div className="triage-stage">
      {/* Live Parallel Pending Queue Strip */}
      {hasPending && (
        <div className="triage-pending-stack" role="status" aria-live="polite">
          {pendingItems.length > 0 ? (
            pendingItems.slice(0, 4).map((p) => (
              <div key={p.id} className="triage-scanning-bar">
                <Loader2 size={13} className="spin-icon" aria-hidden="true" />
                <span className="triage-scanning-name">{p.name}</span>
                <span className="triage-scanning-tag">{t.overlay.evaluating}</span>
              </div>
            ))
          ) : (
            <div className="triage-scanning-bar">
              <Loader2 size={13} className="spin-icon" aria-hidden="true" />
              <span className="triage-scanning-name">{evaluatingLabel}</span>
              <span className="triage-scanning-tag">{t.overlay.evaluating}</span>
            </div>
          )}
        </div>
      )}

      {/* Primary Expanded Verdict Card */}
      {activeDrop && (
        <article className={`verdict-card ${verdictTone(activeDrop.verdict)}`}>
          <div className="verdict-top">
            <div className="verdict-top-badges">
              <span className={`verdict-seal ${verdictTone(activeDrop.verdict)}`}>
                <VerdictIcon verdict={activeDrop.verdict} size={13} />
                <span>
                  {verdictLabel(activeDrop.verdict, isGem, canEquip, t)} · {activeDrop.score}
                </span>
              </span>
              {activeDrop.from_cache && (
                <span className="rpg-chip chip-ok" title="Instant 500-item LRU cache hit">
                  <Database size={10} strokeWidth={2} aria-hidden="true" />
                  <span>{t.char.cacheHit}</span>
                </span>
              )}
            </div>
            <span className="verdict-slot-meta">
              {slotLabel}
              {activeDrop.item.item_level != null ? ` · ${t.char.ilvl} ${activeDrop.item.item_level}` : ''}
              {ttlBadge && (
                <span className="ttl-pip" title={t.char.autoHideNote}>
                  <Clock size={10} strokeWidth={2} aria-hidden="true" />
                  {ttlBadge}
                </span>
              )}
            </span>
          </div>

          <div className="verdict-item-head">
            <span className={`verdict-item-icon rar-${activeDrop.item.rarity.toLowerCase()}`}>
              <SlotRpgIcon slot={slotKey} itemClass={activeDrop.item.item_class} size={22} />
            </span>
            <div className="verdict-item-titles">
              {(() => {
                const titles = displayItemTitles(activeDrop.item, englishNames);
                const subBase =
                  titles.base || displayItemClass(activeDrop.item.item_class, englishNames);
                const eqName = activeDrop.equipped_item_name
                  ? activeDrop.equipped_item_name
                      .split(' / ')
                      .map((part) => displayGameName(part, englishNames))
                      .join(' / ')
                  : null;
                return (
                  <>
                    <div className={`verdict-item-name rar-${activeDrop.item.rarity.toLowerCase()}`}>
                      {titles.title}
                    </div>
                    <div className="verdict-item-sub">
                      {subBase}
                      {eqName ? ` · ${t.char.vsEquipped} ${eqName}` : ''}
                    </div>
                  </>
                );
              })()}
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

          {!isHeldList && (
            <div className={`verdict-rec-cue ${verdictTone(activeDrop.verdict)}`}>
              {recommendationCue(activeDrop.verdict, isGem, canEquip, t)}
            </div>
          )}

          <div className="verdict-actions">
            {canEquip && (
              <button
                type="button"
                className={`btn-rpg btn-sm ${
                  isHeldList || recommendedAction === 'equip'
                    ? 'btn-gold'
                    : recommendedAction === 'skip'
                      ? 'btn-ghost'
                      : ''
                }`}
                disabled={busy}
                onClick={() => onEquipDrop(activeDrop.id)}
              >
                <Check size={14} strokeWidth={2.25} aria-hidden="true" />
                <span>{equipActionLabel}</span>
              </button>
            )}
            {!isHeldList && onHoldDrop && (
              <button
                type="button"
                className={`btn-rpg btn-sm ${
                  recommendedAction === 'stash'
                    ? 'btn-gold'
                    : recommendedAction === 'skip'
                      ? 'btn-ghost'
                      : ''
                }`}
                disabled={busy}
                onClick={() => onHoldDrop(activeDrop.id)}
              >
                <Archive size={13} strokeWidth={2} aria-hidden="true" />
                <span>{t.char.holdDrop}</span>
              </button>
            )}
            <button
              type="button"
              className={`btn-rpg btn-sm ${
                !isHeldList && recommendedAction === 'skip' ? 'btn-skip-rec' : 'btn-ghost'
              }`}
              disabled={busy}
              onClick={() => onDeleteDrop(activeDrop.id)}
            >
              <X size={13} strokeWidth={2} aria-hidden="true" />
              <span>{isHeldList ? t.char.remove : t.char.dismiss}</span>
            </button>
          </div>
        </article>
      )}

      {/* Queued Collapsed Drops (1-line clickable pills) */}
      {otherDrops.length > 0 && (
        <div className="triage-queue">
          {otherDrops.map((d) => {
            const dGem = d.item.category === 'gem';
            const dCanEquip = d.item.slot !== 'Unknown' || dGem;
            return (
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
                  {verdictLabel(d.verdict, dGem, dCanEquip, t)} · {d.score}
                </span>
                <span className={`triage-pill-name rar-${d.item.rarity.toLowerCase()}`}>
                  {displayItemTitles(d.item, englishNames).title}
                </span>
                <span className="triage-pill-slot">
                  {d.from_cache
                    ? t.char.cacheHit
                    : lang === 'en'
                      ? (SLOT_LABELS[d.item.slot] ?? SLOT_LABELS.Unknown).shortEn
                      : (SLOT_LABELS[d.item.slot] ?? SLOT_LABELS.Unknown).shortPt}
                </span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
