import { ChangeEvent, FormEvent, useEffect, useMemo, useRef, useState } from 'react';
import {
  Camera,
  Check,
  ChevronDown,
  ChevronUp,
  ImageUp,
  Loader2,
  Minus,
  Plus,
  Tag,
  X,
} from 'lucide-react';
import { COPY, SLOT_LABELS } from '../i18n';
import { displayItemTitles } from '../utils/englishNames';
import { MarkdownBody } from './MarkdownBody';
import {
  CaptureMode,
  CharacterLedger,
  EvaluatedDrop,
  Language,
  LiveCharacterSnapshot,
  RuntimeStatus,
  StashActionableAlert,
  StashAuditAction,
  StashDrawer,
  StashStackItem,
} from '../types';
import {
  GemOrb,
  GiCoins,
  GiCrestedHelmet,
  GiFireGem,
  GiRuneStone,
  GiScales,
  SlotRpgIcon,
} from './RpgIcons';

const MAX_SCAN_IMAGE_BYTES = 8 * 1024 * 1024;

interface StashViewProps {
  lang: Language;
  englishNames?: boolean;
  snapshot: LiveCharacterSnapshot;
  ledger: CharacterLedger | null;
  status: RuntimeStatus | null;
  busy: boolean;
  aiBusy: boolean;
  onChangeCaptureMode: (mode: CaptureMode) => void;
  onScanStashTab: (drawerHint?: string) => Promise<void>;
  onScanStashImage: (b64: string, mime: string, drawerHint?: string) => Promise<void>;
  onUpsertStashItem: (payload: {
    drawer: StashDrawer;
    name: string;
    quantity: number;
    level?: number | null;
  }) => Promise<void>;
  onAdjustQuantity: (itemId: string, delta: number) => Promise<void>;
  onDeleteStackItem: (itemId: string) => Promise<void>;
  onEquipHeld: (evalId: string) => Promise<void>;
  onDeleteHeld: (evalId: string) => Promise<void>;
  onTagHeld: (evalId: string, tag: string | null) => Promise<void>;
  onRunAudit: (focus: 'all' | 'gear' | 'gems') => Promise<void>;
}

function readBlobAsDataUrl(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(typeof reader.result === 'string' ? reader.result : '');
    reader.onerror = () => reject(new Error('Failed reading image file.'));
    reader.readAsDataURL(file);
  });
}

function auditBadgeInfo(
  action: StashAuditAction | null | undefined,
  t: (typeof COPY)['en'],
): { label: string; cls: string } | null {
  switch (action) {
    case 'equip_now':
      return { label: t.stash.auditEquipNow, cls: 'chip-ok' };
    case 'craft_base':
      return { label: t.stash.auditCraftBase, cls: 'chip-gold' };
    case 'keep_later':
      return { label: t.stash.auditKeepLater, cls: 'chip-magic' };
    case 'sell_disenchant':
      return { label: t.stash.auditSell, cls: 'chip-danger' };
    default:
      return null;
  }
}

function stackGemColor(item: StashStackItem): string {
  if (item.kind === 'uncut_spirit') return 'gem-spirit';
  if (item.kind === 'uncut_support') return 'gem-support';
  if (item.kind === 'uncut_skill') return 'gem-int';
  return 'gem-dex';
}

function stackGemKindLabel(item: StashStackItem, lang: Language): string {
  switch (item.kind) {
    case 'uncut_skill':
      return lang === 'en' ? 'Uncut Skill' : 'Habilidade Bruta';
    case 'uncut_support':
      return lang === 'en' ? 'Uncut Support' : 'Suporte Bruta';
    case 'uncut_spirit':
      return lang === 'en' ? 'Uncut Spirit' : 'Espírito Bruta';
    default:
      return lang === 'en' ? 'Gem' : 'Gema';
  }
}

/**
 * Hybrid Smart Stash ("Baú Inteligente") — The Quartermaster's Ledger.
 * - Zero fake 12x12 stash grid boxes; auto-organizes into 4 build-actionable drawers:
 *   1. Equipment & Bases (unified with `Segurados` from Triage)
 *   2. Gems (Uncut Skill/Support/Spirit + spare cut gems)
 *   3. Runes, Socketables & Spare Jewels
 *   4. Currency & Craft (Orbs, Essences, Omens)
 * - Hybrid input: 1-Click Vision `Scan Aba` (or Ctrl+V screenshot) for Currency/Runes/Gems
 *   + `Capturar Ctrl+C` (`CaptureMode::Stash`) for Gear/Jewels + inline `- / +` steppers.
 * - Signature Move: Live zero-AI Action Alerts at top (Level-Up Unlocks + Empty Socket Rune Matches).
 */
export function StashView({
  lang,
  englishNames = true,
  snapshot,
  ledger,
  status,
  busy,
  aiBusy,
  onChangeCaptureMode,
  onScanStashTab,
  onScanStashImage,
  onUpsertStashItem,
  onAdjustQuantity,
  onDeleteStackItem,
  onEquipHeld,
  onDeleteHeld,
  onTagHeld,
  onRunAudit,
}: StashViewProps) {
  const t = COPY[lang];
  const [drawer, setDrawer] = useState<StashDrawer>('gear');
  const [scanning, setScanning] = useState(false);
  const [expandedGearId, setExpandedGearId] = useState<string | null>(null);
  const [editingTagId, setEditingTagId] = useState<string | null>(null);
  const [tagDraft, setTagDraft] = useState('');
  const [showAddForm, setShowAddForm] = useState(false);
  const [addName, setAddName] = useState('');
  const [addQty, setAddQty] = useState('1');
  const [addLevel, setAddLevel] = useState('');
  const [localError, setLocalError] = useState<string | null>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  const scanInFlightRef = useRef(false);

  const stashModeActive = status?.capture_mode === 'stash';
  const charLevel = snapshot.character.level;
  const heldGear = ledger?.held_items ?? [];
  const smartStash = ledger?.smart_stash;
  const allStacks = smartStash?.items ?? [];
  const alerts = smartStash?.alerts ?? [];

  const gemStacks = useMemo(() => allStacks.filter((i) => i.drawer === 'gems'), [allStacks]);
  const socketableStacks = useMemo(
    () => allStacks.filter((i) => i.drawer === 'socketables'),
    [allStacks],
  );
  const currencyStacks = useMemo(
    () => allStacks.filter((i) => i.drawer === 'currency'),
    [allStacks],
  );
  const spareJewels = useMemo(
    () => heldGear.filter((h) => h.item.slot === 'Jewel'),
    [heldGear],
  );

  const totalCount = heldGear.length + allStacks.length;

  // Support direct Ctrl+V screenshot paste while viewing Smart Stash (Wayland / browser friendly!)
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      if (
        e.defaultPrevented ||
        scanning ||
        busy ||
        scanInFlightRef.current ||
        document.querySelector('[role="dialog"]')
      ) {
        return;
      }
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable)
      ) {
        return;
      }
      const items = e.clipboardData?.items;
      if (!items) return;
      for (const it of Array.from(items)) {
        if (it.type.startsWith('image/')) {
          const blob = it.getAsFile();
          if (!blob) continue;
          if (blob.size > MAX_SCAN_IMAGE_BYTES) {
            setLocalError(
              lang === 'en'
                ? 'Screenshot exceeds 8 MB limit.'
                : 'O print excede o limite de 8 MB.',
            );
            return;
          }
          e.preventDefault();
          scanInFlightRef.current = true;
          setLocalError(null);
          setScanning(true);
          const hint = drawer === 'gear' ? 'auto' : drawer;
          void readBlobAsDataUrl(blob)
            .then((dataUrl) => onScanStashImage(dataUrl, blob.type || 'image/png', hint))
            .catch((err) => setLocalError(err instanceof Error ? err.message : String(err)))
            .finally(() => {
              scanInFlightRef.current = false;
              setScanning(false);
            });
          return;
        }
      }
    };
    window.addEventListener('paste', onPaste);
    return () => window.removeEventListener('paste', onPaste);
  }, [busy, drawer, lang, onScanStashImage, scanning]);

  const handleScanClick = async () => {
    if (scanInFlightRef.current || busy || scanning) return;
    scanInFlightRef.current = true;
    setLocalError(null);
    setScanning(true);
    try {
      const hint = drawer === 'gear' ? 'auto' : drawer;
      await onScanStashTab(hint);
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : String(err));
    } finally {
      scanInFlightRef.current = false;
      setScanning(false);
    }
  };

  const handleFileChange = async (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file || scanInFlightRef.current || busy || scanning) return;
    if (file.size > MAX_SCAN_IMAGE_BYTES) {
      setLocalError(
        lang === 'en' ? 'Image exceeds 8 MB limit.' : 'A imagem excede o limite de 8 MB.',
      );
      return;
    }
    scanInFlightRef.current = true;
    setLocalError(null);
    setScanning(true);
    try {
      const dataUrl = await readBlobAsDataUrl(file);
      const hint = drawer === 'gear' ? 'auto' : drawer;
      await onScanStashImage(dataUrl, file.type || 'image/png', hint);
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : String(err));
    } finally {
      scanInFlightRef.current = false;
      setScanning(false);
    }
  };

  const handleAddSubmit = async (e: FormEvent) => {
    e.preventDefault();
    const trimmed = addName.trim();
    if (!trimmed) {
      setLocalError(
        lang === 'en' ? 'Enter an item name first.' : 'Digite o nome do item primeiro.',
      );
      return;
    }
    const qty = Math.max(1, Math.min(999999, Number.parseInt(addQty, 10) || 1));
    const lvlNum = addLevel.trim() ? Number.parseInt(addLevel, 10) : null;
    const targetDrawer: StashDrawer = drawer === 'gear' ? 'currency' : drawer;
    setLocalError(null);
    try {
      await onUpsertStashItem({
        drawer: targetDrawer,
        name: trimmed,
        quantity: qty,
        level: lvlNum && Number.isFinite(lvlNum) ? lvlNum : null,
      });
      setAddName('');
      setAddQty('1');
      setAddLevel('');
      setShowAddForm(false);
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveTag = async (evalId: string) => {
    const cleaned = tagDraft.trim() || null;
    setEditingTagId(null);
    await onTagHeld(evalId, cleaned);
  };

  const handleAlertAction = async (alert: StashActionableAlert) => {
    if (alert.action_kind === 'equip_held' && alert.item_id) {
      await onEquipHeld(alert.item_id);
    } else if (alert.action_kind === 'consume_stack' && alert.item_id) {
      await onAdjustQuantity(alert.item_id, -1);
    } else if (alert.action_kind === 'open_gems') {
      setDrawer('gems');
    } else {
      setDrawer('gear');
    }
  };

  const renderGearCard = (drop: EvaluatedDrop) => {
    const slotKey = drop.item.slot ?? 'Unknown';
    const slotMeta = SLOT_LABELS[slotKey] ?? SLOT_LABELS.Unknown;
    const slotLabel = lang === 'en' ? slotMeta.en : slotMeta.pt;
    const reqLvl = drop.required_level ?? null;
    const hasUnlockAlert = alerts.some(
      (a) => a.kind === 'level_unlocked' && a.item_id === drop.id,
    );
    const levelJump = smartStash?.last_level_jump ?? null;
    const unlockedByJump =
      reqLvl != null &&
      charLevel != null &&
      levelJump != null &&
      levelJump[1] === charLevel &&
      levelJump[0] < reqLvl &&
      charLevel >= reqLvl;
    const unlockedNow =
      hasUnlockAlert ||
      unlockedByJump ||
      (reqLvl != null && charLevel != null && charLevel === reqLvl);
    const lockedByLvl =
      !unlockedNow && reqLvl != null && charLevel != null && charLevel < reqLvl;
    const isExpanded = expandedGearId === drop.id;
    const auditBadge = auditBadgeInfo(drop.audit_action, t);
    const mods = [
      ...drop.item.implicits,
      ...drop.item.explicits,
      ...drop.item.runes_and_enchants,
    ];
    const canEquip = slotKey !== 'Unknown' || drop.item.category === 'gem';
    const gearTitles = displayItemTitles(drop.item, englishNames);

    return (
      <article
        key={drop.id}
        className={`stash-gear-card ${unlockedNow ? 'is-unlocked' : lockedByLvl ? 'is-locked' : ''}`}
      >
        <div className="stash-gear-top">
          <span className={`verdict-item-icon rar-${drop.item.rarity.toLowerCase()}`}>
            <SlotRpgIcon slot={slotKey} itemClass={drop.item.item_class} size={20} />
          </span>

          <div className="stash-gear-titles">
            <div className="stash-gear-name-row">
              <span className={`stash-gear-name rar-${drop.item.rarity.toLowerCase()}`}>
                {gearTitles.title}
              </span>
              {unlockedNow ? (
                <span className="rpg-chip chip-ok">{t.stash.unlockedNow}</span>
              ) : reqLvl != null ? (
                <span className={`rpg-chip ${lockedByLvl ? '' : 'chip-ok'}`}>
                  {t.stash.reqLvl} {reqLvl}
                </span>
              ) : null}
              {auditBadge && <span className={`rpg-chip ${auditBadge.cls}`}>{auditBadge.label}</span>}
              {drop.verdict === 'UPGRADE' && !auditBadge && (
                <span className="rpg-chip chip-ok">
                  {drop.verdict} · {drop.score}
                </span>
              )}
            </div>
            <div className="stash-gear-sub">
              <span>{slotLabel}</span>
              {gearTitles.base && <span>· {gearTitles.base}</span>}
              {drop.item.item_level != null && (
                <span>
                  · {t.char.ilvl} {drop.item.item_level}
                </span>
              )}
            </div>
          </div>

          <div className="stash-gear-actions">
            {canEquip && (
              <button
                type="button"
                className={`btn-rpg btn-xs ${unlockedNow || drop.audit_action === 'equip_now' ? 'btn-gold' : ''}`}
                disabled={busy}
                onClick={() => void onEquipHeld(drop.id)}
              >
                <Check size={12} strokeWidth={2.25} aria-hidden="true" />
                <span>{t.char.equipDrop}</span>
              </button>
            )}
            <button
              type="button"
              className="btn-icon-quiet"
              aria-label={t.char.remove}
              disabled={busy}
              onClick={() => void onDeleteHeld(drop.id)}
            >
              <X size={13} strokeWidth={2} aria-hidden="true" />
            </button>
          </div>
        </div>

        {(drop.audit_note || drop.headline) && (
          <div className="stash-gear-note">{drop.audit_note || drop.headline}</div>
        )}

        {drop.comparison.length > 0 && (
          <div className="delta-pills">
            {drop.comparison.slice(0, 4).map((c, idx) => (
              <span
                key={idx}
                className={`delta-pill ${c.trim().startsWith('+') ? 'is-pos' : c.trim().startsWith('-') ? 'is-neg' : ''}`}
              >
                {c}
              </span>
            ))}
          </div>
        )}

        <div className="stash-gear-foot">
          {editingTagId === drop.id ? (
            <form
              className="stash-tag-form"
              onSubmit={(e) => {
                e.preventDefault();
                void handleSaveTag(drop.id);
              }}
            >
              <input
                type="text"
                className="rpg-input stash-tag-input"
                maxLength={32}
                placeholder={t.stash.tagPlaceholder}
                value={tagDraft}
                autoFocus
                onChange={(e) => setTagDraft(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Escape') setEditingTagId(null);
                }}
              />
              <button type="submit" className="btn-rpg btn-gold btn-xs">
                <Check size={11} aria-hidden="true" />
              </button>
              <button
                type="button"
                className="btn-icon-quiet"
                onClick={() => setEditingTagId(null)}
                aria-label={t.strat.cancel}
              >
                <X size={11} aria-hidden="true" />
              </button>
            </form>
          ) : (
            <button
              type="button"
              className={`stash-tag-pill ${drop.stash_tag ? 'has-tag' : ''}`}
              onClick={() => {
                setEditingTagId(drop.id);
                setTagDraft(drop.stash_tag ?? '');
              }}
            >
              <Tag size={10} strokeWidth={2} aria-hidden="true" />
              <span>{drop.stash_tag || t.stash.addTag}</span>
            </button>
          )}

          {mods.length > 0 && (
            <button
              type="button"
              className="btn-inline"
              onClick={() => setExpandedGearId(isExpanded ? null : drop.id)}
            >
              {isExpanded ? <ChevronUp size={12} aria-hidden="true" /> : <ChevronDown size={12} aria-hidden="true" />}
              <span>{isExpanded ? t.char.hideMods : t.char.showMods}</span>
            </button>
          )}
        </div>

        {isExpanded && mods.length > 0 && (
          <ul className="stash-gear-mods">
            {mods.map((m, i) => (
              <li key={i}>{m}</li>
            ))}
          </ul>
        )}
      </article>
    );
  };

  const renderStackRow = (item: StashStackItem) => {
    const isGem = item.drawer === 'gems';
    const isRune = item.drawer === 'socketables';
    return (
      <div key={item.id} className="stash-stack-row">
        <div className="stash-stack-icon">
          {isGem ? (
            <GemOrb
              colorClass={stackGemColor(item)}
              kind={item.kind === 'uncut_spirit' ? 'spirit' : item.kind === 'uncut_support' ? 'support' : 'active'}
              size={26}
            />
          ) : isRune ? (
            <span className="stash-orb-badge is-rune">
              <GiRuneStone size={15} aria-hidden="true" />
            </span>
          ) : (
            <span className="stash-orb-badge is-curr">
              <GiCoins size={15} aria-hidden="true" />
            </span>
          )}
        </div>

        <div className="stash-stack-body">
          <div className="stash-stack-top">
            <span className="stash-stack-name">
              {englishNames && item.canonical_en ? item.canonical_en : item.name}
            </span>
            {item.level != null && isGem && (
              <span className="rpg-chip chip-ok">
                {t.char.lvl} {item.level}
              </span>
            )}
            {isGem && <span className="rpg-chip">{stackGemKindLabel(item, lang)}</span>}
            {!isGem && item.kind === 'essence' && <span className="rpg-chip chip-magic">Essence</span>}
            {!isGem && item.kind === 'omen' && <span className="rpg-chip chip-gold">Omen</span>}
            {!isGem && item.kind === 'soul_core' && <span className="rpg-chip chip-gold">Soul Core</span>}
          </div>
          {item.effect && <div className="stash-stack-effect">{item.effect}</div>}
        </div>

        <div className="stash-qty-stepper" aria-label={`Quantity for ${item.name}`}>
          <button
            type="button"
            className="qty-step-btn"
            aria-label={`Decrease ${item.name}`}
            disabled={busy}
            onClick={() => void onAdjustQuantity(item.id, -1)}
          >
            <Minus size={11} strokeWidth={2.25} aria-hidden="true" />
          </button>
          <span className="qty-step-val">{item.quantity}</span>
          <button
            type="button"
            className="qty-step-btn"
            aria-label={`Increase ${item.name}`}
            disabled={busy}
            onClick={() => void onAdjustQuantity(item.id, 1)}
          >
            <Plus size={11} strokeWidth={2.25} aria-hidden="true" />
          </button>
          <button
            type="button"
            className="btn-icon-quiet"
            aria-label={t.char.remove}
            disabled={busy}
            onClick={() => void onDeleteStackItem(item.id)}
          >
            <X size={12} strokeWidth={2} aria-hidden="true" />
          </button>
        </div>
      </div>
    );
  };

  return (
    <div className="stash-screen">
      {/* Slim Top Command Strip */}
      <header className="stash-head-bar">
        <div className="stash-head-left">
          <h1 className="stash-title">{t.stash.title}</h1>
          <span className="folio-counter">
            {totalCount} {t.stash.itemsCount}
          </span>
        </div>

        <div className="stash-head-actions">
          <button
            type="button"
            className="btn-rpg btn-gold btn-sm"
            disabled={busy || scanning}
            onClick={() => void handleScanClick()}
          >
            {scanning ? (
              <Loader2 size={13} className="spin-icon" aria-hidden="true" />
            ) : (
              <Camera size={13} strokeWidth={1.75} aria-hidden="true" />
            )}
            <span>{scanning ? t.stash.scanningTab : t.stash.scanTab}</span>
          </button>

          <button
            type="button"
            className="btn-rpg btn-ghost btn-sm"
            disabled={busy || scanning}
            onClick={() => fileRef.current?.click()}
            title={t.stash.uploadScan}
          >
            <ImageUp size={13} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.stash.uploadScan}</span>
          </button>
          <input
            ref={fileRef}
            type="file"
            accept="image/png,image/jpeg,image/webp"
            style={{ display: 'none' }}
            onChange={(e) => void handleFileChange(e)}
          />

          <button
            type="button"
            className={`btn-rpg btn-sm ${stashModeActive ? 'btn-gold' : ''}`}
            aria-pressed={stashModeActive}
            onClick={() => onChangeCaptureMode(stashModeActive ? 'evaluate' : 'stash')}
          >
            {stashModeActive ? (
              <Check size={13} strokeWidth={2.25} aria-hidden="true" />
            ) : (
              <Plus size={13} strokeWidth={2} aria-hidden="true" />
            )}
            <span>{stashModeActive ? t.stash.captureDone : t.stash.captureCtrlC}</span>
          </button>

          <button
            type="button"
            className="btn-rpg btn-sm"
            disabled={aiBusy || totalCount === 0}
            onClick={() => void onRunAudit('all')}
          >
            {aiBusy ? (
              <Loader2 size={13} className="spin-icon" aria-hidden="true" />
            ) : (
              <GiScales size={14} aria-hidden="true" />
            )}
            <span>{aiBusy ? t.stash.auditing : t.stash.auditBtn}</span>
          </button>
        </div>
      </header>

      {/* Active Ctrl+C Stash Capture Banner */}
      {stashModeActive && (
        <div className="update-gear-banner" role="status">
          <span>{t.stash.captureBanner}</span>
          <button
            type="button"
            className="btn-rpg btn-gold btn-xs"
            onClick={() => onChangeCaptureMode('evaluate')}
          >
            <Check size={12} strokeWidth={2.5} aria-hidden="true" />
            <span>{t.stash.captureDone}</span>
          </button>
        </div>
      )}

      {localError && (
        <div className="stash-error-bar" role="alert">
          <span>{localError}</span>
          <button
            type="button"
            className="btn-icon-quiet"
            aria-label="Dismiss"
            onClick={() => setLocalError(null)}
          >
            <X size={12} aria-hidden="true" />
          </button>
        </div>
      )}

      {/* Signature Move: Live Zero-AI Deterministic Action Strip (Level-Up Unlocks & Empty-Socket Rune Matches) */}
      {alerts.length > 0 && (
        <section className="stash-alerts-strip" aria-label={t.stash.alertsHeading}>
          {alerts.slice(0, 3).map((al) => {
            const tone =
              al.kind === 'level_unlocked' || al.kind === 'ready_upgrade'
                ? 'is-ok'
                : al.kind === 'empty_socket_rune'
                  ? 'is-gold'
                  : 'is-magic';
            const btnLabel =
              al.action_kind === 'equip_held'
                ? t.char.equipDrop
                : al.action_kind === 'consume_stack'
                  ? t.stash.useOne
                  : al.action_kind === 'open_gems'
                    ? t.stash.viewGems
                    : t.stash.drawerGear;
            return (
              <div key={al.id} className={`stash-alert-card ${tone}`}>
                <div className="stash-alert-text">
                  <div className="stash-alert-title">{al.title}</div>
                  <div className="stash-alert-detail">{al.detail}</div>
                </div>
                <button
                  type="button"
                  className={`btn-rpg btn-xs ${tone === 'is-ok' ? 'btn-gold' : ''}`}
                  disabled={busy}
                  onClick={() => void handleAlertAction(al)}
                >
                  <span>{btnLabel}</span>
                </button>
              </div>
            );
          })}
        </section>
      )}

      {/* Two-Column Zero-Scroll Stage: 4 Auto-Organized Drawers + Quartermaster Audit Column */}
      <div className="stash-split">
        <section className="stash-main-col" aria-label="Auto-Organized Drawers">
          <div className="stash-drawer-bar">
            <div className="drawer-tabs" role="tablist">
              <button
                type="button"
                role="tab"
                aria-selected={drawer === 'gear'}
                className={`drawer-tab ${drawer === 'gear' ? 'is-active' : ''}`}
                onClick={() => {
                  setDrawer('gear');
                  setShowAddForm(false);
                }}
              >
                <GiCrestedHelmet size={13} aria-hidden="true" />
                <span>{t.stash.drawerGear}</span>
                {heldGear.length > 0 && <span className="tab-badge">{heldGear.length}</span>}
              </button>

              <button
                type="button"
                role="tab"
                aria-selected={drawer === 'gems'}
                className={`drawer-tab ${drawer === 'gems' ? 'is-active' : ''}`}
                onClick={() => setDrawer('gems')}
              >
                <GiFireGem size={13} aria-hidden="true" />
                <span>{t.stash.drawerGems}</span>
                {gemStacks.length > 0 && <span className="tab-badge">{gemStacks.length}</span>}
              </button>

              <button
                type="button"
                role="tab"
                aria-selected={drawer === 'socketables'}
                className={`drawer-tab ${drawer === 'socketables' ? 'is-active' : ''}`}
                onClick={() => setDrawer('socketables')}
              >
                <GiRuneStone size={13} aria-hidden="true" />
                <span>{t.stash.drawerSocketables}</span>
                {socketableStacks.length + spareJewels.length > 0 && (
                  <span className="tab-badge">{socketableStacks.length + spareJewels.length}</span>
                )}
              </button>

              <button
                type="button"
                role="tab"
                aria-selected={drawer === 'currency'}
                className={`drawer-tab ${drawer === 'currency' ? 'is-active' : ''}`}
                onClick={() => setDrawer('currency')}
              >
                <GiCoins size={13} aria-hidden="true" />
                <span>{t.stash.drawerCurrency}</span>
                {currencyStacks.length > 0 && (
                  <span className="tab-badge">{currencyStacks.length}</span>
                )}
              </button>
            </div>

            <div className="stash-drawer-tools">
              {drawer === 'gems' && gemStacks.length > 0 && (
                <button
                  type="button"
                  className="btn-rpg btn-xs"
                  disabled={aiBusy}
                  onClick={() => void onRunAudit('gems')}
                >
                  <GiScales size={12} aria-hidden="true" />
                  <span>{t.stash.askGemsBtn}</span>
                </button>
              )}
              {drawer !== 'gear' && (
                <button
                  type="button"
                  className="btn-rpg btn-ghost btn-xs"
                  onClick={() => setShowAddForm((v) => !v)}
                >
                  <Plus size={11} aria-hidden="true" />
                  <span>{t.stash.addManual}</span>
                </button>
              )}
            </div>
          </div>

          {/* Optional Compact Manual Quick-Add Row (Gems / Runes / Currency) */}
          {showAddForm && drawer !== 'gear' && (
            <form className="stash-add-bar" onSubmit={(e) => void handleAddSubmit(e)}>
              <input
                type="text"
                className="rpg-input stash-add-name"
                placeholder={t.stash.addNamePlaceholder}
                value={addName}
                onChange={(e) => setAddName(e.target.value)}
              />
              {drawer === 'gems' && (
                <input
                  type="number"
                  min={1}
                  max={20}
                  className="rpg-input stash-add-num"
                  placeholder={t.stash.addLvlPlaceholder}
                  value={addLevel}
                  onChange={(e) => setAddLevel(e.target.value)}
                />
              )}
              <input
                type="number"
                min={1}
                max={999999}
                className="rpg-input stash-add-num"
                placeholder={t.stash.addQtyPlaceholder}
                value={addQty}
                onChange={(e) => setAddQty(e.target.value)}
              />
              <button type="submit" className="btn-rpg btn-gold btn-xs" disabled={busy}>
                <Check size={12} aria-hidden="true" />
                <span>{t.stash.addSave}</span>
              </button>
            </form>
          )}

          <div className="stash-drawer-scroll">
            {drawer === 'gear' &&
              (heldGear.length === 0 ? (
                <div className="stash-empty-box">
                  <p>{t.stash.emptyGear}</p>
                </div>
              ) : (
                <div className="stash-gear-list">{heldGear.map(renderGearCard)}</div>
              ))}

            {drawer === 'gems' &&
              (gemStacks.length === 0 ? (
                <div className="stash-empty-box">
                  <p>{t.stash.emptyGems}</p>
                </div>
              ) : (
                <div className="stash-stack-list">{gemStacks.map(renderStackRow)}</div>
              ))}

            {drawer === 'socketables' && (
              <>
                {socketableStacks.length === 0 && spareJewels.length === 0 ? (
                  <div className="stash-empty-box">
                    <p>{t.stash.emptySocketables}</p>
                  </div>
                ) : (
                  <div className="stash-stack-list">
                    {socketableStacks.map(renderStackRow)}
                    {spareJewels.length > 0 && (
                      <>
                        <div className="stash-section-label">{t.stash.spareJewelsHeading}</div>
                        {spareJewels.map(renderGearCard)}
                      </>
                    )}
                  </div>
                )}
              </>
            )}

            {drawer === 'currency' &&
              (currencyStacks.length === 0 ? (
                <div className="stash-empty-box">
                  <p>{t.stash.emptyCurrency}</p>
                </div>
              ) : (
                <div className="stash-currency-grid">{currencyStacks.map(renderStackRow)}</div>
              ))}
          </div>
        </section>

        {/* Right Folio (36%): Quartermaster Audit & Budget Summary */}
        <aside className="stash-intel-col" aria-label={t.stash.auditPanelTitle}>
          <div className="folio-subhead">
            <span className="folio-kicker">{t.stash.auditPanelTitle}</span>
            <button
              type="button"
              className="btn-rpg btn-xs"
              disabled={aiBusy || totalCount === 0}
              onClick={() => void onRunAudit('all')}
            >
              {aiBusy ? (
                <Loader2 size={11} className="spin-icon" aria-hidden="true" />
              ) : (
                <GiScales size={12} aria-hidden="true" />
              )}
              <span>{t.stash.auditBtn}</span>
            </button>
          </div>

          <div className="stash-intel-scroll">
            {smartStash?.last_audit_summary ? (
              <div className="stash-audit-md">
                <MarkdownBody content={smartStash.last_audit_summary} />
              </div>
            ) : (
              <div className="stash-guide-card">
                <p className="stash-guide-lead">{t.stash.auditEmptyHint}</p>
                <ol className="stash-guide-steps">
                  <li>{t.stash.hybridTip1}</li>
                  <li>{t.stash.hybridTip2}</li>
                  <li>{t.stash.hybridTip3}</li>
                </ol>
              </div>
            )}
          </div>
        </aside>
      </div>
    </div>
  );
}
