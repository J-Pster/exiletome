import { ChangeEvent, ClipboardEvent, FormEvent, RefObject, useEffect, useRef, useState } from 'react';
import {
  CheckCircle2,
  Compass,
  Copy,
  Download,
  Gamepad2,
  ImageUp,
  Layers,
  Monitor,
  ShieldCheck,
  X,
} from 'lucide-react';
import { LOCAL_API_BASE } from '../api';
import { SLOT_LABELS, UI_COPY } from '../i18n';
import {
  AiPublicStatus,
  CaptureMode,
  GearSlot,
  Language,
  OverlayMode,
  RuntimeStatus,
} from '../types';

const MAX_SCREENSHOT_BYTES = 8 * 1024 * 1024;

const MANUAL_SLOTS: GearSlot[] = [
  'Weapon1',
  'Offhand1',
  'Weapon2',
  'Offhand2',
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
  'Jewel',
];

const FOCUSABLE_SELECTOR = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled]):not([type="hidden"])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(', ');

function getFocusableElements(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter((el) => {
    if (el.hidden || el.hasAttribute('disabled') || el.getAttribute('aria-hidden') === 'true') {
      return false;
    }
    const style = window.getComputedStyle(el);
    return style.display !== 'none' && style.visibility !== 'hidden';
  });
}

interface UseDialogFocusOptions {
  open: boolean;
  onClose: () => void;
  containerRef: RefObject<HTMLElement | null>;
  initialFocusRef?: RefObject<HTMLElement | null>;
  shouldRestoreFocusRef?: RefObject<boolean>;
  returnFocusRef?: RefObject<HTMLElement | null>;
}

function useDialogFocus({
  open,
  onClose,
  containerRef,
  initialFocusRef,
  shouldRestoreFocusRef,
  returnFocusRef,
}: UseDialogFocusOptions) {
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  useEffect(() => {
    if (!open) return;

    if (shouldRestoreFocusRef) {
      shouldRestoreFocusRef.current = true;
    }

    const container = containerRef.current;
    const activeEl = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const explicitReturn = returnFocusRef?.current ?? null;
    const previousFocus =
      explicitReturn && document.contains(explicitReturn)
        ? explicitReturn
        : activeEl &&
            activeEl !== document.body &&
            (!container || !container.contains(activeEl)) &&
            document.contains(activeEl)
          ? activeEl
          : null;

    if (container) {
      const preferred = initialFocusRef?.current;
      if (preferred && container.contains(preferred) && !preferred.hasAttribute('disabled')) {
        preferred.focus();
      } else {
        const focusables = getFocusableElements(container);
        if (focusables.length > 0) {
          focusables[0].focus();
        } else {
          container.focus();
        }
      }
    }

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onCloseRef.current();
        return;
      }
      if (e.key !== 'Tab') return;

      const currentContainer = containerRef.current;
      if (!currentContainer) return;

      const focusables = getFocusableElements(currentContainer);
      if (focusables.length === 0) {
        e.preventDefault();
        currentContainer.focus();
        return;
      }

      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      const currentActive = document.activeElement instanceof HTMLElement ? document.activeElement : null;

      if (!currentActive || !currentContainer.contains(currentActive)) {
        e.preventDefault();
        (e.shiftKey ? last : first).focus();
        return;
      }

      if (e.shiftKey) {
        if (currentActive === first || currentActive === currentContainer) {
          e.preventDefault();
          last.focus();
        }
      } else if (currentActive === last) {
        e.preventDefault();
        first.focus();
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      const shouldRestore = shouldRestoreFocusRef ? shouldRestoreFocusRef.current : true;
      if (shouldRestore && previousFocus && document.contains(previousFocus)) {
        previousFocus.focus();
      }
    };
  }, [open, containerRef, initialFocusRef, shouldRestoreFocusRef, returnFocusRef]);
}

function readBlobAsBase64(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const res = typeof reader.result === 'string' ? reader.result : '';
      resolve(res);
    };
    reader.onerror = () => reject(new Error('Failed reading image file.'));
    reader.readAsDataURL(file);
  });
}

/* ==================== Universal Paste Item / Gem / Screenshot Modal ==================== */
interface PasteItemDialogProps {
  open: boolean;
  lang: Language;
  defaultSlot?: GearSlot;
  captureMode: CaptureMode;
  busy: boolean;
  onClose: () => void;
  onCapture: (rawText: string, slotOverride?: string, mode?: CaptureMode) => Promise<void>;
  onEvaluateImage: (imageBase64: string, mimeType: string) => Promise<void>;
}

export function PasteItemDialog({
  open,
  lang,
  defaultSlot,
  captureMode,
  busy,
  onClose,
  onCapture,
  onEvaluateImage,
}: PasteItemDialogProps) {
  const t = UI_COPY[lang];
  const [text, setText] = useState('');
  const [slot, setSlot] = useState(defaultSlot ?? '');
  const [mode, setMode] = useState<CaptureMode>(captureMode);
  const [error, setError] = useState<string | null>(null);
  const [readingImage, setReadingImage] = useState(false);

  const dialogRef = useRef<HTMLDivElement>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const isOpenRef = useRef(open);
  isOpenRef.current = open;
  const openSessionRef = useRef(0);

  useDialogFocus({
    open,
    onClose,
    containerRef: dialogRef,
    initialFocusRef: textareaRef,
  });

  useEffect(() => {
    openSessionRef.current += 1;
    setError(null);
    if (!open) {
      setReadingImage(false);
    }
    return () => {
      openSessionRef.current += 1;
    };
  }, [open]);

  useEffect(() => {
    if (open) {
      setSlot(defaultSlot ?? '');
      setMode(defaultSlot ? 'equip' : captureMode);
    }
  }, [open, defaultSlot, captureMode]);

  if (!open) return null;

  const processImageFile = async (file: File) => {
    if (busy || readingImage) return;
    if (file.size === 0 || file.size > MAX_SCREENSHOT_BYTES) {
      setError('Image must be smaller than 8 MB.');
      return;
    }
    setError(null);
    setReadingImage(true);
    const session = openSessionRef.current;
    try {
      const dataUrl = await readBlobAsBase64(file);
      if (!isOpenRef.current || openSessionRef.current !== session) return;
      await onEvaluateImage(dataUrl, file.type || 'image/png');
      if (isOpenRef.current && openSessionRef.current === session) {
        onClose();
      }
    } catch (err) {
      if (isOpenRef.current && openSessionRef.current === session) {
        setError(err instanceof Error ? err.message : String(err));
      }
    } finally {
      if (isOpenRef.current && openSessionRef.current === session) {
        setReadingImage(false);
      }
    }
  };

  const handlePaste = (e: ClipboardEvent<HTMLTextAreaElement>) => {
    const items = Array.from(e.clipboardData.items);
    const imgItem = items.find((i) => i.type.startsWith('image/'));
    if (imgItem) {
      const file = imgItem.getAsFile();
      if (file) {
        e.preventDefault();
        void processImageFile(file);
      }
    }
  };

  const handleImageSelect = (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (file) {
      void processImageFile(file);
    }
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (readingImage) return;
    const trimmed = text.trim();
    if (!trimmed) {
      setError(t.paste.validationEmpty);
      textareaRef.current?.focus();
      return;
    }
    setError(null);
    const submitSession = openSessionRef.current;
    try {
      await onCapture(trimmed, mode === 'equip' ? slot || undefined : undefined, mode);
      if (isOpenRef.current && openSessionRef.current === submitSession) {
        setText('');
        onClose();
      }
    } catch (err) {
      if (isOpenRef.current && openSessionRef.current === submitSession) {
        setError(err instanceof Error ? err.message : String(err));
      }
    }
  };

  return (
    <div className="backdrop" onClick={onClose}>
      <div
        ref={dialogRef}
        className="dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="paste-dialog-title"
        tabIndex={-1}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="dialog-head">
          <h2 id="paste-dialog-title" className="dialog-title">
            {t.paste.title}
          </h2>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            aria-label="Close"
            onClick={onClose}
          >
            <X size={16} strokeWidth={1.75} aria-hidden="true" />
          </button>
        </div>

        <form onSubmit={handleSubmit} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div className="field-label-row">
            <div className="lang-toggle" role="group" aria-label="Capture mode">
              <button
                type="button"
                className={mode === 'equip' ? 'active' : ''}
                onClick={() => setMode('equip')}
              >
                {t.gear.modeEquip}
              </button>
              <button
                type="button"
                className={mode === 'evaluate' ? 'active' : ''}
                onClick={() => setMode('evaluate')}
              >
                {t.gear.modeEvaluate}
              </button>
            </div>

            <button
              type="button"
              className="btn btn-sm"
              disabled={busy || readingImage}
              onClick={() => fileInputRef.current?.click()}
            >
              <ImageUp size={13} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.paste.uploadImage}</span>
            </button>
            <input
              ref={fileInputRef}
              type="file"
              accept="image/png,image/jpeg,image/webp"
              style={{ display: 'none' }}
              onChange={handleImageSelect}
            />
          </div>

          <div className="field-group">
            <textarea
              ref={textareaRef}
              className="textarea"
              value={text}
              onPaste={handlePaste}
              onChange={(e) => {
                setText(e.target.value);
                if (error) setError(null);
              }}
              placeholder={t.paste.placeholder}
              aria-label={t.paste.title}
              aria-describedby={error ? 'paste-err' : undefined}
            />
            {error && (
              <span id="paste-err" className="field-error">
                {error}
              </span>
            )}
          </div>

          {mode === 'equip' && (
            <select
              className="select"
              value={slot}
              onChange={(e) => setSlot(e.target.value)}
              aria-label={t.paste.slotAuto}
            >
              <option value="">{t.paste.slotAuto}</option>
              {MANUAL_SLOTS.map((s) => (
                <option key={s} value={s}>
                  {lang === 'en' ? SLOT_LABELS[s].en : `${SLOT_LABELS[s].pt} (${SLOT_LABELS[s].en})`}
                </option>
              ))}
            </select>
          )}

          <div className="dialog-actions">
            <button type="button" className="btn btn-ghost" onClick={onClose}>
              {t.paste.cancel}
            </button>
            <button type="submit" className="btn btn-primary" disabled={busy || readingImage}>
              <span>{mode === 'evaluate' ? t.paste.submitEval : t.paste.submit}</span>
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

/* ==================== Settings Slide-Over Sheet ==================== */
interface SettingsSheetProps {
  open: boolean;
  lang: Language;
  status: RuntimeStatus | null;
  aiStatus: AiPublicStatus | null;
  apiOnline: boolean;
  gamepadActive: boolean;
  busy: boolean;
  onClose: () => void;
  onSetLang: (lang: Language) => void;
  onConfigureAi: () => void;
  onOpenOverlay: (mode: OverlayMode) => void;
  onCloseOverlay: () => void;
  onExportBuild: () => void;
  onToggleCtrlC: () => void;
  onCopyJson: () => void;
}

export function SettingsSheet({
  open,
  lang,
  status,
  aiStatus,
  apiOnline,
  gamepadActive,
  busy,
  onClose,
  onSetLang,
  onConfigureAi,
  onOpenOverlay,
  onCloseOverlay,
  onExportBuild,
  onToggleCtrlC,
  onCopyJson,
}: SettingsSheetProps) {
  const t = UI_COPY[lang];
  const sheetRef = useRef<HTMLElement>(null);
  const restoreFocusOnCloseRef = useRef(true);

  useDialogFocus({
    open,
    onClose,
    containerRef: sheetRef,
    shouldRestoreFocusRef: restoreFocusOnCloseRef,
  });

  if (!open) return null;

  const ctrlCOn = Boolean(status?.clipboard_watcher_enabled);
  const overlayOpen = Boolean(status?.overlay_open);
  const overlayMode: OverlayMode = status?.overlay_mode === 'dock' ? 'dock' : 'overlay';

  return (
    <div className="backdrop sheet-align" onClick={onClose}>
      <aside
        ref={sheetRef}
        className="sheet"
        role="dialog"
        aria-modal="true"
        aria-labelledby="settings-sheet-title"
        tabIndex={-1}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="dialog-head">
          <h2 id="settings-sheet-title" className="dialog-title">
            {t.settings.title}
          </h2>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            aria-label="Close"
            onClick={onClose}
          >
            <X size={16} strokeWidth={1.75} aria-hidden="true" />
          </button>
        </div>

        {/* AI Strategist Section */}
        <div className="sheet-section">
          <div className="sheet-heading">{t.settings.aiSection}</div>
          <div className="setting-row">
            <div>
              <div className="setting-label">{t.settings.aiRow}</div>
              <div className="setting-sub">
                {aiStatus?.provider_label ?? 'Antigravity (Gemini)'}
              </div>
            </div>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => {
                restoreFocusOnCloseRef.current = false;
                onClose();
                onConfigureAi();
              }}
            >
              <Compass size={13} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.settings.aiConfigure}</span>
            </button>
          </div>
        </div>

        {/* Overlay & Controller Section */}
        <div className="sheet-section">
          <div className="sheet-heading">{t.settings.overlaySection}</div>

          <div className="setting-row-block">
            <div className="setting-label">{t.settings.overlayModeRow}</div>
            <div className="wizard-btn-row">
              <button
                type="button"
                className={`btn btn-sm ${overlayOpen && overlayMode === 'overlay' ? 'btn-ok' : ''}`}
                onClick={() => onOpenOverlay('overlay')}
              >
                <Layers size={13} strokeWidth={1.75} aria-hidden="true" />
                <span>{t.overlay.modeOverlay}</span>
              </button>
              <button
                type="button"
                className={`btn btn-sm ${overlayOpen && overlayMode === 'dock' ? 'btn-ok' : ''}`}
                onClick={() => onOpenOverlay('dock')}
              >
                <Monitor size={13} strokeWidth={1.75} aria-hidden="true" />
                <span>{t.overlay.modeDock}</span>
              </button>
              {overlayOpen && (
                <button type="button" className="btn btn-ghost btn-sm" onClick={onCloseOverlay}>
                  <span>{t.settings.closeHud}</span>
                </button>
              )}
            </div>
          </div>

          <div className="setting-row-block">
            <div className="setting-row">
              <span className="setting-label" style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                <Gamepad2 size={15} strokeWidth={1.75} aria-hidden="true" />
                {t.settings.gamepadRow}
              </span>
              <span className={`kv-val ${gamepadActive ? 'ok' : ''}`}>
                {gamepadActive ? t.settings.gamepadConnected : t.settings.gamepadDisconnected}
              </span>
            </div>
            <div className="setting-sub">{t.settings.gamepadChordsSub}</div>
          </div>
        </div>

        {/* Capture & Export */}
        <div className="sheet-section">
          <div className="sheet-heading">{t.settings.accountSection}</div>

          <div className="setting-row">
            <div>
              <div className="setting-label">{t.settings.ctrlCRow}</div>
              <div className="setting-sub">{t.settings.ctrlCSub}</div>
            </div>
            <button
              type="button"
              className={`pill-toggle ${ctrlCOn ? 'on' : ''}`}
              aria-pressed={ctrlCOn}
              onClick={onToggleCtrlC}
            >
              <span>{ctrlCOn ? 'ON' : 'OFF'}</span>
            </button>
          </div>

          <div className="setting-row">
            <div className="setting-label">{t.settings.buildPlannerRow}</div>
            <button type="button" className="btn btn-sm" disabled={busy} onClick={onExportBuild}>
              <Download size={13} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.status.exportBuild}</span>
            </button>
          </div>
        </div>

        {/* Language */}
        <div className="sheet-section">
          <div className="sheet-heading">{t.settings.languageSection}</div>
          <div className="setting-row">
            <div className="lang-toggle" role="group" aria-label={t.settings.languageSection}>
              <button
                type="button"
                className={lang === 'en' ? 'active' : ''}
                onClick={() => onSetLang('en')}
              >
                English
              </button>
              <button
                type="button"
                className={lang === 'pt-BR' ? 'active' : ''}
                onClick={() => onSetLang('pt-BR')}
              >
                Português
              </button>
            </div>
          </div>
        </div>

        {/* System & Safety */}
        <div className="sheet-section">
          <div className="sheet-heading">{t.settings.systemSection}</div>
          <div className="setting-row">
            <span
              className="setting-label"
              style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}
            >
              <ShieldCheck
                size={15}
                strokeWidth={1.75}
                style={{ color: 'var(--ok)' }}
                aria-hidden="true"
              />
              {t.settings.tosRow}
            </span>
            <span className="kv-val ok">{t.settings.tosVal}</span>
          </div>

          <div className="setting-row" title={status?.paths.client_log_path ?? ''}>
            <span className="setting-label">{t.settings.clientLogRow}</span>
            <span className={`kv-val ${status?.paths.client_log_path ? 'ok' : ''}`}>
              {status?.paths.client_log_path ? t.settings.detected : t.settings.notFound}
            </span>
          </div>

          <div className="setting-row" title={status?.paths.build_planner_dir ?? ''}>
            <span className="setting-label">{t.settings.buildDirRow}</span>
            <span className={`kv-val ${status?.paths.build_planner_dir ? 'ok' : ''}`}>
              {status?.paths.build_planner_dir ? t.settings.detected : t.settings.notFound}
            </span>
          </div>

          <div className="setting-row-block">
            <div className="setting-row">
              <span className="setting-label">{t.settings.localApiRow}</span>
              <span className="kv-mono" style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
                {apiOnline && (
                  <CheckCircle2
                    size={13}
                    strokeWidth={1.75}
                    style={{ color: 'var(--ok)' }}
                    aria-hidden="true"
                  />
                )}
                {status?.api_url ?? LOCAL_API_BASE}
              </span>
            </div>
            {status?.api_error && (
              <div className="setting-error" role="alert">
                {status.api_error}
              </div>
            )}
          </div>

          <div className="setting-row" style={{ marginTop: 4 }}>
            <button type="button" className="btn btn-sm" style={{ width: '100%' }} onClick={onCopyJson}>
              <Copy size={13} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.status.copyJson}</span>
            </button>
          </div>
        </div>
      </aside>
    </div>
  );
}
