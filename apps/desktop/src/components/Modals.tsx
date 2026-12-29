import { ChangeEvent, FormEvent, RefObject, useEffect, useRef, useState } from 'react';
import {
  CheckCircle2,
  Copy,
  Download,
  ExternalLink,
  FileUp,
  ShieldCheck,
  Upload,
  X,
} from 'lucide-react';
import { LOCAL_API_BASE } from '../api';
import { SLOT_LABELS, UI_COPY } from '../i18n';
import { GearSlot, Language, RuntimeStatus } from '../types';

const MAX_LOCAL_XML_BYTES = 1_500_000;
const XML_ROOT_SCAN_LIMIT = 4096;

function hasPobRootTag(raw: string): boolean {
  if (!raw || !raw.startsWith('<')) return false;
  const head = raw.slice(0, XML_ROOT_SCAN_LIMIT);
  let i = 0;
  while (i < head.length) {
    while (i < head.length && /\s/.test(head[i])) i += 1;
    if (head.startsWith('<?', i)) {
      const end = head.indexOf('?>', i + 2);
      if (end === -1) return false;
      i = end + 2;
    } else if (head.startsWith('<!--', i)) {
      const end = head.indexOf('-->', i + 4);
      if (end === -1) return false;
      i = end + 3;
    } else {
      break;
    }
  }
  return /^<PathOfBuilding2?(?=[\s/>])/i.test(head.slice(i));
}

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

/* ==================== Self-Explanatory PoB2 Import Modal ==================== */
interface Pob2DialogProps {
  open: boolean;
  lang: Language;
  busy: boolean;
  returnFocusRef?: RefObject<HTMLElement | null>;
  onClose: () => void;
  onImport: (input: string) => Promise<void>;
  onOpenPob2Website: () => void;
}

export function Pob2Dialog({
  open,
  lang,
  busy,
  returnFocusRef,
  onClose,
  onImport,
  onOpenPob2Website,
}: Pob2DialogProps) {
  const t = UI_COPY[lang];
  const [value, setValue] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [readingFile, setReadingFile] = useState(false);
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
    returnFocusRef,
  });

  useEffect(() => {
    openSessionRef.current += 1;
    setError(null);
    if (!open) {
      setReadingFile(false);
    }
    return () => {
      openSessionRef.current += 1;
    };
  }, [open]);

  if (!open) return null;

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (readingFile) return;
    const trimmed = value.trim();
    if (!trimmed) {
      setError(t.pob.validationEmpty);
      textareaRef.current?.focus();
      return;
    }
    if (trimmed.startsWith('<') && !hasPobRootTag(trimmed)) {
      setError(t.pob.validationXmlInvalid);
      textareaRef.current?.focus();
      return;
    }
    setError(null);
    const submitSession = openSessionRef.current;
    try {
      await onImport(trimmed);
      if (isOpenRef.current && openSessionRef.current === submitSession) {
        setValue('');
        onClose();
      }
    } catch (err) {
      if (isOpenRef.current && openSessionRef.current === submitSession) {
        setError(err instanceof Error ? err.message : String(err));
      }
    }
  };

  const handleXmlFileChange = async (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file || busy || readingFile) return;

    if (file.size > MAX_LOCAL_XML_BYTES) {
      setError(t.pob.validationFileSize);
      textareaRef.current?.focus();
      return;
    }

    setError(null);
    setReadingFile(true);
    const readSession = openSessionRef.current;

    try {
      const raw = (await file.text()).trim();
      if (!isOpenRef.current || openSessionRef.current !== readSession) return;

      if (!hasPobRootTag(raw)) {
        setError(t.pob.validationXmlInvalid);
        textareaRef.current?.focus();
        return;
      }

      await onImport(raw);
      if (isOpenRef.current && openSessionRef.current === readSession) {
        setValue('');
        onClose();
      }
    } catch (err) {
      if (isOpenRef.current && openSessionRef.current === readSession) {
        setError(err instanceof Error ? err.message : String(err));
      }
    } finally {
      if (isOpenRef.current && openSessionRef.current === readSession) {
        setReadingFile(false);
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
        aria-labelledby="pob-dialog-title"
        tabIndex={-1}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="dialog-head">
          <div className="panel-title">
            <Upload size={16} strokeWidth={1.75} aria-hidden="true" />
            <h2 id="pob-dialog-title" className="dialog-title">
              {t.pob.title}
            </h2>
          </div>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            aria-label="Close"
            onClick={onClose}
          >
            <X size={16} strokeWidth={1.75} aria-hidden="true" />
          </button>
        </div>

        <ol className="guide-steps">
          <li className="guide-step">
            <span className="guide-step-num" aria-hidden="true">1</span>
            <span>{t.pob.step1}</span>
          </li>
          <li className="guide-step">
            <span className="guide-step-num" aria-hidden="true">2</span>
            <span>{t.pob.step2}</span>
          </li>
          <li className="guide-step">
            <span className="guide-step-num" aria-hidden="true">3</span>
            <span>{t.pob.step3}</span>
          </li>
        </ol>

        <form onSubmit={handleSubmit} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div className="field-group">
            <div className="field-label-row">
              <label htmlFor="pob-input" className="field-label">
                {t.pob.inputLabel}
              </label>
              <button
                type="button"
                className="btn btn-sm"
                disabled={busy || readingFile}
                onClick={() => fileInputRef.current?.click()}
              >
                <FileUp size={13} strokeWidth={1.75} aria-hidden="true" />
                <span>{readingFile ? t.pob.loadingXml : t.pob.loadXml}</span>
              </button>
              <input
                ref={fileInputRef}
                type="file"
                accept=".xml,text/xml,application/xml"
                style={{ display: 'none' }}
                onChange={(ev) => void handleXmlFileChange(ev)}
              />
            </div>

            <textarea
              ref={textareaRef}
              id="pob-input"
              className="textarea"
              value={value}
              onChange={(e) => {
                setValue(e.target.value);
                if (error) setError(null);
              }}
              placeholder={t.pob.placeholder}
              aria-describedby={error ? 'pob-err' : undefined}
            />
            {error && (
              <span id="pob-err" className="field-error">
                {error}
              </span>
            )}
          </div>

          <div className="dialog-actions dialog-actions-split">
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={onOpenPob2Website}
            >
              <ExternalLink size={13} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.pob.getPob2}</span>
            </button>
            <div className="dialog-actions-end">
              <button type="button" className="btn btn-ghost" onClick={onClose}>
                {t.pob.cancel}
              </button>
              <button type="submit" className="btn btn-primary" disabled={busy || readingFile}>
                <span>{t.pob.submit}</span>
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
}

/* ==================== Manual Paste Modal ==================== */
interface PasteItemDialogProps {
  open: boolean;
  lang: Language;
  defaultSlot?: GearSlot;
  busy: boolean;
  onClose: () => void;
  onCapture: (rawText: string, slotOverride?: string) => Promise<void>;
}

export function PasteItemDialog({
  open,
  lang,
  defaultSlot,
  busy,
  onClose,
  onCapture,
}: PasteItemDialogProps) {
  const t = UI_COPY[lang];
  const [text, setText] = useState('');
  const [slot, setSlot] = useState(defaultSlot ?? '');
  const [error, setError] = useState<string | null>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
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
    return () => {
      openSessionRef.current += 1;
    };
  }, [open]);

  useEffect(() => {
    if (open) {
      setSlot(defaultSlot ?? '');
    }
  }, [open, defaultSlot]);

  if (!open) return null;

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    const trimmed = text.trim();
    if (!trimmed) {
      setError(t.paste.validationEmpty);
      textareaRef.current?.focus();
      return;
    }
    setError(null);
    const submitSession = openSessionRef.current;
    try {
      await onCapture(trimmed, slot || undefined);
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
          <div className="field-group">
            <textarea
              ref={textareaRef}
              className="textarea"
              value={text}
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

          <div className="dialog-actions">
            <button type="button" className="btn btn-ghost" onClick={onClose}>
              {t.paste.cancel}
            </button>
            <button type="submit" className="btn btn-primary" disabled={busy}>
              <span>{t.paste.submit}</span>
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
  apiOnline: boolean;
  busy: boolean;
  onClose: () => void;
  onSetLang: (lang: Language) => void;
  onOpenPob2: () => void;
  onExportBuild: () => void;
  onToggleCtrlC: () => void;
  onCopyJson: () => void;
}

export function SettingsSheet({
  open,
  lang,
  status,
  apiOnline,
  busy,
  onClose,
  onSetLang,
  onOpenPob2,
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
            <div className="setting-label">{t.settings.pobRow}</div>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => {
                restoreFocusOnCloseRef.current = false;
                onClose();
                onOpenPob2();
              }}
            >
              <Upload size={13} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.gear.importPob}</span>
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
