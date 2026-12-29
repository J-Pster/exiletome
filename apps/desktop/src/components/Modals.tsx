import { FormEvent, RefObject, useEffect, useRef, useState } from 'react';
import {
  CheckCircle2,
  Copy,
  Download,
  ExternalLink,
  KeyRound,
  ShieldCheck,
  Upload,
  X,
} from 'lucide-react';
import { LOCAL_API_BASE } from '../api';
import { SLOT_LABELS, UI_COPY } from '../i18n';
import {
  GearSlot,
  GggCharacterSummary,
  Language,
  RuntimeStatus,
} from '../types';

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

/* ==================== OAuth Modal ==================== */
interface OAuthDialogProps {
  open: boolean;
  lang: Language;
  status: RuntimeStatus | null;
  defaultCharName: string;
  characters: GggCharacterSummary[];
  busy: boolean;
  returnFocusRef?: RefObject<HTMLElement | null>;
  onClose: () => void;
  onCopyTemplate: () => void;
  onSaveAndAuthorize: (clientId: string, contactEmail: string) => Promise<void>;
  onSyncCharacter: (charName: string) => Promise<void>;
}

export function OAuthDialog({
  open,
  lang,
  status,
  defaultCharName,
  characters,
  busy,
  returnFocusRef,
  onClose,
  onCopyTemplate,
  onSaveAndAuthorize,
  onSyncCharacter,
}: OAuthDialogProps) {
  const t = UI_COPY[lang];
  const [clientId, setClientId] = useState(status?.oauth.client_id ?? '');
  const [email, setEmail] = useState('');
  const [charName, setCharName] = useState(defaultCharName);
  const [error, setError] = useState<string | null>(null);
  const [editingCredentials, setEditingCredentials] = useState(false);
  const dialogRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const isOpenRef = useRef(open);
  isOpenRef.current = open;
  const openSessionRef = useRef(0);
  const wasOpenRef = useRef(false);

  const connected = Boolean(status?.oauth.has_access_token);
  const showAuthForm = !connected || editingCredentials;
  const showAuthFormRef = useRef(showAuthForm);
  showAuthFormRef.current = showAuthForm;

  useDialogFocus({
    open,
    onClose,
    containerRef: dialogRef,
    initialFocusRef: inputRef,
    returnFocusRef,
  });

  useEffect(() => {
    if (!open) {
      setEditingCredentials(false);
    }
  }, [open]);

  useEffect(() => {
    openSessionRef.current += 1;
    setError(null);
    return () => {
      openSessionRef.current += 1;
    };
  }, [open, showAuthForm]);

  useEffect(() => {
    if (!open) {
      wasOpenRef.current = false;
      return;
    }
    const justOpened = !wasOpenRef.current;
    wasOpenRef.current = true;
    if (status?.oauth.client_id) {
      setClientId((prev) => prev || status.oauth.client_id || '');
    }
    if (justOpened) {
      setCharName(defaultCharName);
    } else if (defaultCharName) {
      setCharName((prev) => prev || defaultCharName);
    }
  }, [open, status?.oauth.client_id, defaultCharName]);

  useEffect(() => {
    if (!open) return;
    inputRef.current?.focus();
  }, [open, showAuthForm]);

  if (!open) return null;

  const handleAuthSubmit = async (e: FormEvent) => {
    e.preventDefault();
    const trimmedId = clientId.trim();
    if (!trimmedId) {
      setError(t.oauth.validationClientId);
      inputRef.current?.focus();
      return;
    }
    setError(null);
    const submitSession = openSessionRef.current;
    try {
      await onSaveAndAuthorize(trimmedId, email.trim());
    } catch (err) {
      if (isOpenRef.current && showAuthFormRef.current && openSessionRef.current === submitSession) {
        setError(err instanceof Error ? err.message : String(err));
      }
    }
  };

  const handleSyncSubmit = async (e: FormEvent) => {
    e.preventDefault();
    const trimmedChar = charName.trim();
    if (!trimmedChar) {
      setError(t.oauth.validationChar);
      inputRef.current?.focus();
      return;
    }
    setError(null);
    const submitSession = openSessionRef.current;
    try {
      await onSyncCharacter(trimmedChar);
      if (isOpenRef.current && !showAuthFormRef.current && openSessionRef.current === submitSession) {
        onClose();
      }
    } catch (err) {
      if (isOpenRef.current && !showAuthFormRef.current && openSessionRef.current === submitSession) {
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
        aria-labelledby="oauth-dialog-title"
        tabIndex={-1}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="dialog-head">
          <div className="panel-title">
            <KeyRound size={16} strokeWidth={1.75} aria-hidden="true" />
            <h2 id="oauth-dialog-title" className="dialog-title">
              {t.oauth.title}
            </h2>
            {connected && <span className="chip ok">{t.oauth.connected}</span>}
          </div>
          <button type="button" className="btn btn-ghost btn-icon" aria-label="Close" onClick={onClose}>
            <X size={16} strokeWidth={1.75} aria-hidden="true" />
          </button>
        </div>

        {!showAuthForm ? (
          <form onSubmit={handleSyncSubmit} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            {characters.length > 0 && (
              <div className="field-group">
                <span className="field-label">{t.oauth.chooseChar}</span>
                <div className="char-picker-list">
                  {characters.map((ch) => (
                    <button
                      key={ch.id ?? ch.name}
                      type="button"
                      className={`char-pick-btn ${charName === ch.name ? 'selected' : ''}`}
                      onClick={() => {
                        setCharName(ch.name);
                        setError(null);
                      }}
                    >
                      <span style={{ fontWeight: 600 }}>{ch.name}</span>
                      <span className="count-muted">
                        {ch.class} · {t.character.levelShort} {ch.level}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            )}

            <div className="field-group">
              <label htmlFor="oauth-char-input" className="field-label">
                {t.oauth.charPlaceholder}
              </label>
              <input
                ref={inputRef}
                id="oauth-char-input"
                className="input"
                value={charName}
                onChange={(e) => {
                  setCharName(e.target.value);
                  if (error) setError(null);
                }}
                placeholder={t.oauth.charPlaceholder}
                aria-describedby={error ? 'oauth-err' : undefined}
              />
              {error && (
                <span id="oauth-err" className="field-error">
                  {error}
                </span>
              )}
            </div>

            <div className="dialog-actions dialog-actions-split">
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={() => {
                  setEditingCredentials(true);
                  setError(null);
                }}
              >
                <span>{t.oauth.reauthorize}</span>
              </button>
              <div className="dialog-actions-end">
                <button type="button" className="btn btn-ghost" onClick={onClose}>
                  {lang === 'en' ? 'Cancel' : 'Cancelar'}
                </button>
                <button type="submit" className="btn btn-primary" disabled={busy}>
                  <span>{t.oauth.syncBtn}</span>
                </button>
              </div>
            </div>
          </form>
        ) : (
          <form onSubmit={handleAuthSubmit} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div className="step-row">
              <span>{t.oauth.step1}</span>
              <button type="button" className="btn btn-sm" onClick={onCopyTemplate}>
                <Copy size={13} strokeWidth={1.75} aria-hidden="true" />
                <span>{t.oauth.copyEmail}</span>
              </button>
            </div>

            <div className="field-group">
              <label htmlFor="oauth-client-id" className="field-label">
                {t.oauth.step2}
              </label>
              <input
                ref={inputRef}
                id="oauth-client-id"
                className="input"
                value={clientId}
                onChange={(e) => {
                  setClientId(e.target.value);
                  if (error) setError(null);
                }}
                placeholder={t.oauth.clientId}
                aria-describedby={error ? 'oauth-err' : undefined}
              />
              <input
                type="email"
                className="input"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                placeholder={t.oauth.contactEmail}
                aria-label={t.oauth.contactEmail}
              />
              {error && (
                <span id="oauth-err" className="field-error">
                  {error}
                </span>
              )}
            </div>

            <div className={`dialog-actions ${connected ? 'dialog-actions-split' : ''}`}>
              {connected && (
                <button
                  type="button"
                  className="btn btn-ghost btn-sm"
                  onClick={() => {
                    setEditingCredentials(false);
                    setError(null);
                  }}
                >
                  <span>{t.oauth.backToSync}</span>
                </button>
              )}
              <div className="dialog-actions-end">
                <button type="button" className="btn btn-ghost" onClick={onClose}>
                  {lang === 'en' ? 'Cancel' : 'Cancelar'}
                </button>
                <button type="submit" className="btn btn-primary" disabled={busy}>
                  <ExternalLink size={14} strokeWidth={1.75} aria-hidden="true" />
                  <span>{connected ? t.oauth.authorize : t.oauth.saveAndAuthorize}</span>
                </button>
              </div>
            </div>
          </form>
        )}
      </div>
    </div>
  );
}

/* ==================== PoB2 Import Modal ==================== */
interface Pob2DialogProps {
  open: boolean;
  lang: Language;
  busy: boolean;
  returnFocusRef?: RefObject<HTMLElement | null>;
  onClose: () => void;
  onImport: (input: string) => Promise<void>;
}

export function Pob2Dialog({ open, lang, busy, returnFocusRef, onClose, onImport }: Pob2DialogProps) {
  const t = UI_COPY[lang];
  const [value, setValue] = useState('');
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
    returnFocusRef,
  });

  useEffect(() => {
    openSessionRef.current += 1;
    setError(null);
    return () => {
      openSessionRef.current += 1;
    };
  }, [open]);

  if (!open) return null;

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    const trimmed = value.trim();
    if (!trimmed) {
      setError(t.pob.validationEmpty);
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
          <button type="button" className="btn btn-ghost btn-icon" aria-label="Close" onClick={onClose}>
            <X size={16} strokeWidth={1.75} aria-hidden="true" />
          </button>
        </div>

        <form onSubmit={handleSubmit} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div className="field-group">
            <textarea
              ref={textareaRef}
              className="textarea"
              value={value}
              onChange={(e) => {
                setValue(e.target.value);
                if (error) setError(null);
              }}
              placeholder={t.pob.placeholder}
              aria-label={t.pob.title}
              aria-describedby={error ? 'pob-err' : undefined}
            />
            {error && (
              <span id="pob-err" className="field-error">
                {error}
              </span>
            )}
          </div>

          <div className="dialog-actions">
            <button type="button" className="btn btn-ghost" onClick={onClose}>
              {lang === 'en' ? 'Cancel' : 'Cancelar'}
            </button>
            <button type="submit" className="btn btn-primary" disabled={busy}>
              <span>{t.pob.submit}</span>
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

/* ==================== Manual Paste Fallback Modal ==================== */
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
          <button type="button" className="btn btn-ghost btn-icon" aria-label="Close" onClick={onClose}>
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
              {lang === 'en' ? 'Cancel' : 'Cancelar'}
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
  onOpenOAuth: () => void;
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
  onOpenOAuth,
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

  const oauthReady = Boolean(status?.oauth.has_access_token);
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
          <button type="button" className="btn btn-ghost btn-icon" aria-label="Close" onClick={onClose}>
            <X size={16} strokeWidth={1.75} aria-hidden="true" />
          </button>
        </div>

        <div className="sheet-section">
          <div className="sheet-heading">{t.settings.accountSection}</div>
          <div className="setting-row">
            <div>
              <div className="setting-label">{t.settings.oauthRow}</div>
              <div className="setting-sub">
                {oauthReady ? t.settings.oauthReady : t.settings.oauthNotSet}
              </div>
            </div>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => {
                restoreFocusOnCloseRef.current = false;
                onClose();
                onOpenOAuth();
              }}
            >
              <span>{t.settings.configure}</span>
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
          <div className="sheet-heading">{t.settings.fallbackSection}</div>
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
            <span className="setting-label" style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
              <ShieldCheck size={15} strokeWidth={1.75} color="#71c588" aria-hidden="true" />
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
                {apiOnline && <CheckCircle2 size={13} strokeWidth={1.75} color="#71c588" aria-hidden="true" />}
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
