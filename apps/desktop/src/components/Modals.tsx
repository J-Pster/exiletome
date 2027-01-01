import { ChangeEvent, ClipboardEvent, FormEvent, RefObject, useEffect, useRef, useState } from 'react';
import {
  CheckCircle2,
  Copy,
  Database,
  Download,
  ImageUp,
  KeyRound,
  Layers,
  LogIn,
  Monitor,
  RefreshCw,
  ShieldCheck,
  Terminal,
  Trash2,
  X,
} from 'lucide-react';
import { LOCAL_API_BASE } from '../api';
import { COPY, SLOT_LABELS } from '../i18n';
import {
  AiConfigUpdate,
  AiProviderKind,
  AiPublicStatus,
  AiTestResult,
  CaptureMode,
  GearSlot,
  Language,
  RuntimeStatus,
} from '../types';
import {
  GamepadGlyphStyle,
  readGamepadStyle,
  readOverlayOpacity,
  writeGamepadStyle,
  writeOverlayOpacity,
} from '../utils/stats';
import { GiGamepad, GiKeyboard } from './RpgIcons';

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
  'Charm2',
  'Charm3',
  'Jewel',
];

const SUB_PROVIDERS: Array<{ id: AiProviderKind; label: string; cli: 'agy' | 'claude' | 'codex' }> = [
  { id: 'antigravity_cli', label: 'Antigravity', cli: 'agy' },
  { id: 'claude_cli', label: 'Claude Code', cli: 'claude' },
  { id: 'codex_cli', label: 'Codex', cli: 'codex' },
];

const API_PROVIDERS: Array<{ id: AiProviderKind; label: string }> = [
  { id: 'gemini_api', label: 'Gemini API' },
  { id: 'anthropic_api', label: 'Claude API' },
  { id: 'openai_api', label: 'OpenAI API' },
];

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

function useModalFocus(
  open: boolean,
  onClose: () => void,
  containerRef: RefObject<HTMLElement | null>,
  initialRef?: RefObject<HTMLElement | null>,
) {
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  useEffect(() => {
    if (!open) return;
    const prev = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const container = containerRef.current;

    if (initialRef?.current && container?.contains(initialRef.current)) {
      initialRef.current.focus();
    } else if (container) {
      const first = container.querySelector<HTMLElement>(FOCUSABLE);
      (first ?? container).focus();
    }

    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopImmediatePropagation();
        onCloseRef.current();
        return;
      }
      if (e.key !== 'Tab' || !containerRef.current) return;
      const nodes = Array.from(containerRef.current.querySelectorAll<HTMLElement>(FOCUSABLE));
      if (nodes.length === 0) return;
      const first = nodes[0];
      const last = nodes[nodes.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    };

    window.addEventListener('keydown', onKey, true);
    return () => {
      window.removeEventListener('keydown', onKey, true);
      if (prev && document.contains(prev)) prev.focus();
    };
  }, [open, containerRef, initialRef]);
}

function readBlobAsDataUrl(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(typeof reader.result === 'string' ? reader.result : '');
    reader.onerror = () => reject(new Error('Failed reading image file.'));
    reader.readAsDataURL(file);
  });
}

/* ==================== Universal Paste / Screenshot Vision Modal ==================== */
interface PasteModalProps {
  open: boolean;
  lang: Language;
  defaultSlot?: string;
  captureMode: CaptureMode;
  busy: boolean;
  onClose: () => void;
  onCapture: (rawText: string, slotOverride?: string, mode?: CaptureMode) => Promise<void>;
  onEvaluateImage: (imageBase64: string, mimeType: string) => Promise<void>;
  onScanStashImage?: (imageBase64: string, mimeType: string) => Promise<void>;
}

export function PasteModal({
  open,
  lang,
  defaultSlot,
  captureMode,
  busy,
  onClose,
  onCapture,
  onEvaluateImage,
  onScanStashImage,
}: PasteModalProps) {
  const t = COPY[lang];
  const [text, setText] = useState('');
  const [slot, setSlot] = useState(defaultSlot ?? '');
  const [mode, setMode] = useState<CaptureMode>(defaultSlot ? 'equip' : captureMode);
  const [error, setError] = useState<string | null>(null);
  const [readingImage, setReadingImage] = useState(false);

  const dialogRef = useRef<HTMLDivElement>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  const openRef = useRef(open);
  openRef.current = open;
  const defaultSlotRef = useRef(defaultSlot);
  defaultSlotRef.current = defaultSlot;
  const captureModeRef = useRef(captureMode);
  captureModeRef.current = captureMode;
  const sessionRef = useRef(0);

  useModalFocus(open, onClose, dialogRef, textareaRef);

  useEffect(() => {
    sessionRef.current += 1;
    setError(null);
    setReadingImage(false);
    if (open) {
      const initialSlot = defaultSlotRef.current;
      setSlot(initialSlot ?? '');
      setMode(initialSlot ? 'equip' : captureModeRef.current);
    }
    return () => {
      sessionRef.current += 1;
    };
  }, [open]);

  if (!open) return null;

  const canProcessImage = mode !== 'stash' || Boolean(onScanStashImage);

  const processImage = async (file: File) => {
    if (busy || readingImage || !canProcessImage) return;
    if (file.size === 0 || file.size > MAX_SCREENSHOT_BYTES) {
      setError('Image must be smaller than 8 MB.');
      return;
    }
    const targetMode = mode;
    setError(null);
    setReadingImage(true);
    const sid = sessionRef.current;
    try {
      const dataUrl = await readBlobAsDataUrl(file);
      if (!openRef.current || sessionRef.current !== sid) return;
      if (targetMode === 'stash') {
        if (!onScanStashImage) return;
        await onScanStashImage(dataUrl, file.type || 'image/png');
      } else {
        await onEvaluateImage(dataUrl, file.type || 'image/png');
      }
      if (openRef.current && sessionRef.current === sid) onClose();
    } catch (err) {
      if (openRef.current && sessionRef.current === sid) {
        setError(err instanceof Error ? err.message : String(err));
      }
    } finally {
      if (openRef.current && sessionRef.current === sid) setReadingImage(false);
    }
  };

  const handlePaste = (e: ClipboardEvent<HTMLTextAreaElement>) => {
    const imgItem = Array.from(e.clipboardData.items).find((i) => i.type.startsWith('image/'));
    if (imgItem) {
      e.preventDefault();
      if (!canProcessImage) return;
      const file = imgItem.getAsFile();
      if (file) {
        void processImage(file);
      }
    }
  };

  const handleFileChange = (e: ChangeEvent<HTMLInputElement>) => {
    const f = e.target.files?.[0];
    e.target.value = '';
    if (f) void processImage(f);
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (readingImage) return;
    const trimmed = text.trim();
    if (!trimmed) {
      setError(t.paste.emptyErr);
      textareaRef.current?.focus();
      return;
    }
    setError(null);
    const sid = sessionRef.current;
    try {
      const effectiveSlot = mode === 'equip' ? slot || undefined : undefined;
      await onCapture(trimmed, effectiveSlot, mode);
      if (openRef.current && sessionRef.current === sid) {
        setText('');
        onClose();
      }
    } catch (err) {
      if (openRef.current && sessionRef.current === sid) {
        setError(err instanceof Error ? err.message : String(err));
      }
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        ref={dialogRef}
        className="rpg-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="paste-modal-title"
        tabIndex={-1}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-head">
          <h2 id="paste-modal-title" className="modal-title">
            {t.paste.title}
          </h2>
          <button type="button" className="btn-icon-quiet" aria-label="Close" onClick={onClose}>
            <X size={16} strokeWidth={2} aria-hidden="true" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="modal-form">
          <div className="modal-row-split">
            <div className="seg-pill" role="group" aria-label="Capture Mode">
              <button
                type="button"
                className={mode === 'equip' ? 'is-active' : ''}
                onClick={() => setMode('equip')}
              >
                {t.char.modeEquip}
              </button>
              <button
                type="button"
                className={mode === 'evaluate' ? 'is-active' : ''}
                onClick={() => setMode('evaluate')}
              >
                {t.char.modeEval}
              </button>
              <button
                type="button"
                className={mode === 'stash' ? 'is-active' : ''}
                onClick={() => setMode('stash')}
              >
                {t.nav.stash}
              </button>
            </div>

            {canProcessImage && (
              <>
                <button
                  type="button"
                  className="btn-rpg btn-sm"
                  disabled={busy || readingImage}
                  onClick={() => fileRef.current?.click()}
                >
                  <ImageUp size={13} strokeWidth={1.75} aria-hidden="true" />
                  <span>{mode === 'stash' ? t.stash.uploadScan : t.paste.uploadImage}</span>
                </button>
                <input
                  ref={fileRef}
                  type="file"
                  accept="image/png,image/jpeg,image/webp"
                  style={{ display: 'none' }}
                  onChange={handleFileChange}
                />
              </>
            )}
          </div>

          <textarea
            ref={textareaRef}
            className="rpg-textarea"
            value={text}
            onPaste={handlePaste}
            onChange={(e) => {
              setText(e.target.value);
              if (error) setError(null);
            }}
            placeholder={t.paste.placeholder}
            aria-label={t.paste.title}
          />
          {error && (
            <div className="setup-feedback is-err" role="alert">
              {error}
            </div>
          )}

          {mode === 'equip' && (
            <select
              className="rpg-select"
              value={slot}
              onChange={(e) => setSlot(e.target.value)}
              aria-label={t.paste.slotAuto}
            >
              <option value="">{t.paste.slotAuto}</option>
              {slot.startsWith('jewel_slot') && (
                <option value={slot}>
                  {lang === 'en' ? `Jewel Socket (${slot})` : `Encaixe de Joia (${slot})`}
                </option>
              )}
              {MANUAL_SLOTS.map((s) => (
                <option key={s} value={s}>
                  {lang === 'en' ? SLOT_LABELS[s].en : `${SLOT_LABELS[s].pt} (${SLOT_LABELS[s].en})`}
                </option>
              ))}
            </select>
          )}

          <div className="modal-foot">
            <button type="button" className="btn-rpg btn-ghost btn-sm" onClick={onClose}>
              {t.strat.cancel}
            </button>
            <button type="submit" className="btn-rpg btn-gold btn-sm" disabled={busy || readingImage}>
              {mode === 'evaluate'
                ? t.paste.submitEval
                : mode === 'stash'
                  ? t.stash.addSave
                  : t.paste.submitEquip}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

/* ==================== Purposeful Commands & Settings Modal ==================== */
export type SettingsTab = 'commands' | 'ai' | 'hud';

interface SettingsModalProps {
  open: boolean;
  initialTab?: SettingsTab;
  lang: Language;
  status: RuntimeStatus | null;
  aiStatus: AiPublicStatus | null;
  apiOnline: boolean;
  gamepadActive: boolean;
  busy: boolean;
  onClose: () => void;
  onSetLang: (lang: Language) => void;
  onSaveAiConfig: (update: AiConfigUpdate) => Promise<AiPublicStatus | void>;
  onLaunchCliLogin: (provider: AiProviderKind) => Promise<void>;
  onTestAi: () => Promise<AiTestResult>;
  onToggleOverlay: () => void;
  onToggleSecondScreen: () => void;
  onToggleCtrlC: () => void;
  onToggleEnglishNames: () => void;
  onInstallGnomeBridge: () => void;
  onClearEvalCache: () => void;
  onRefreshSkillTree: () => void;
  onExportBuild: () => void;
  onCopyJson: () => void;
}

export function SettingsModal({
  open,
  initialTab = 'commands',
  lang,
  status,
  aiStatus,
  apiOnline,
  gamepadActive,
  busy,
  onClose,
  onSetLang,
  onSaveAiConfig,
  onLaunchCliLogin,
  onTestAi,
  onToggleOverlay,
  onToggleSecondScreen,
  onToggleCtrlC,
  onToggleEnglishNames,
  onInstallGnomeBridge,
  onClearEvalCache,
  onRefreshSkillTree,
  onExportBuild,
  onCopyJson,
}: SettingsModalProps) {
  const t = COPY[lang];
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const [glyphStyle, setGlyphStyle] = useState<GamepadGlyphStyle>(readGamepadStyle);
  const [opacity, setOpacity] = useState<number>(readOverlayOpacity);

  // AI provider local state
  const [provider, setProvider] = useState<AiProviderKind>(aiStatus?.provider ?? 'antigravity_cli');
  const [apiKey, setApiKey] = useState('');
  const [model, setModel] = useState(aiStatus?.model ?? '');
  const [triageModel, setTriageModel] = useState(aiStatus?.triage_model ?? '');
  const [testRes, setTestRes] = useState<AiTestResult | null>(null);
  const [testErr, setTestErr] = useState<string | null>(null);
  const [testing, setTesting] = useState(false);

  const modalRef = useRef<HTMLDivElement>(null);
  const aiStatusRef = useRef(aiStatus);
  aiStatusRef.current = aiStatus;
  const syncedAiOnOpenRef = useRef(false);
  useModalFocus(open, onClose, modalRef);

  useEffect(() => {
    if (open) {
      setTab(initialTab);
      setOpacity(readOverlayOpacity());
      setApiKey('');
      setTestRes(null);
      setTestErr(null);
      if (aiStatusRef.current) {
        setProvider(aiStatusRef.current.provider);
        setModel(aiStatusRef.current.model);
        setTriageModel(aiStatusRef.current.triage_model ?? '');
        syncedAiOnOpenRef.current = true;
      } else {
        syncedAiOnOpenRef.current = false;
      }
    } else {
      setApiKey('');
      syncedAiOnOpenRef.current = false;
    }
  }, [open, initialTab]);

  useEffect(() => {
    if (open && aiStatus && !syncedAiOnOpenRef.current) {
      setProvider(aiStatus.provider);
      setModel(aiStatus.model);
      setTriageModel(aiStatus.triage_model ?? '');
      syncedAiOnOpenRef.current = true;
    }
  }, [open, aiStatus]);

  if (!open) return null;

  const isApiKey =
    provider === 'gemini_api' || provider === 'anthropic_api' || provider === 'openai_api';
  const hasSavedKey =
    (provider === 'gemini_api' && Boolean(aiStatus?.has_gemini_key)) ||
    (provider === 'anthropic_api' && Boolean(aiStatus?.has_anthropic_key)) ||
    (provider === 'openai_api' && Boolean(aiStatus?.has_openai_key));
  const cliInstalled =
    (provider === 'antigravity_cli' && Boolean(aiStatus?.agy_cli.installed)) ||
    (provider === 'claude_cli' && Boolean(aiStatus?.claude_cli.installed)) ||
    (provider === 'codex_cli' && Boolean(aiStatus?.codex_cli.installed));

  const persistProvider = async (): Promise<void> => {
    const update: AiConfigUpdate = {
      provider,
      model: model.trim(),
      triage_model: triageModel.trim(),
      response_language: lang,
    };
    const trimmed = apiKey.trim();
    if (trimmed) {
      if (provider === 'gemini_api') update.gemini_api_key = trimmed;
      if (provider === 'anthropic_api') update.anthropic_api_key = trimmed;
      if (provider === 'openai_api') update.openai_api_key = trimmed;
    }
    await onSaveAiConfig(update);
    setApiKey('');
  };

  const saveProvider = async (e: FormEvent) => {
    e.preventDefault();
    setTestErr(null);
    setTestRes(null);
    try {
      await persistProvider();
    } catch (err) {
      setTestErr(err instanceof Error ? err.message : String(err));
    }
  };

  const runTest = async () => {
    setTesting(true);
    setTestErr(null);
    setTestRes(null);
    try {
      await persistProvider();
      const res = await onTestAi();
      setTestRes(res);
    } catch (err) {
      setTestErr(err instanceof Error ? err.message : String(err));
    } finally {
      setTesting(false);
    }
  };

  const padBtn = (xbox: string, ps: string) => (glyphStyle === 'playstation' ? ps : xbox);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        ref={modalRef}
        className="rpg-modal is-wide"
        role="dialog"
        aria-modal="true"
        aria-labelledby="settings-modal-title"
        tabIndex={-1}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-head">
          <h2 id="settings-modal-title" className="modal-title">
            {t.settings.title}
          </h2>
          <button type="button" className="btn-icon-quiet" aria-label="Close" onClick={onClose}>
            <X size={16} strokeWidth={2} aria-hidden="true" />
          </button>
        </div>

        {/* 3 Clean Modal Tabs: Comandos | Provedor IA | HUD & Sistema */}
        <div className="drawer-tabs" role="tablist">
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'commands'}
            className={`drawer-tab ${tab === 'commands' ? 'is-active' : ''}`}
            onClick={() => setTab('commands')}
          >
            <GiGamepad size={14} aria-hidden="true" />
            <span>{t.settings.tabCommands}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'ai'}
            className={`drawer-tab ${tab === 'ai' ? 'is-active' : ''}`}
            onClick={() => setTab('ai')}
          >
            <Terminal size={13} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.settings.tabAi}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'hud'}
            className={`drawer-tab ${tab === 'hud' ? 'is-active' : ''}`}
            onClick={() => setTab('hud')}
          >
            <Layers size={13} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.settings.tabHud}</span>
          </button>
        </div>

        {/* TAB 1: COMANDOS (Keyboard + Controller Bindings) */}
        {tab === 'commands' && (
          <div className="modal-body-grid">
            {/* Keyboard Column */}
            <div className="cmd-group">
              <div className="cmd-group-head">
                <span className="cmd-group-title">
                  <GiKeyboard size={16} className="gold-icon" aria-hidden="true" />
                  <span>{t.settings.keyboardGroup}</span>
                </span>
              </div>

              <div className="cmd-list">
                <div className="cmd-row">
                  <div className="cmd-info">
                    <span className="cmd-label">{t.settings.cmdCapture}</span>
                    <span className="cmd-desc">{t.settings.cmdCaptureDesc}</span>
                  </div>
                  <div className="keycap-seq">
                    <kbd className="keycap">Ctrl</kbd>
                    <kbd className="keycap">C</kbd>
                  </div>
                </div>

                <div className="cmd-row">
                  <div className="cmd-info">
                    <span className="cmd-label">{t.settings.cmdAdvanced}</span>
                    <span className="cmd-desc">{t.settings.cmdAdvancedDesc}</span>
                  </div>
                  <div className="keycap-seq">
                    <kbd className="keycap">Ctrl</kbd>
                    <kbd className="keycap">Alt</kbd>
                    <kbd className="keycap">C</kbd>
                  </div>
                </div>

                <div className="cmd-row">
                  <div className="cmd-info">
                    <span className="cmd-label">{t.settings.cmdClose}</span>
                    <span className="cmd-desc">{t.settings.cmdCloseDesc}</span>
                  </div>
                  <div className="keycap-seq">
                    <kbd className="keycap">Esc</kbd>
                  </div>
                </div>
              </div>
            </div>

            {/* Controller Column */}
            <div className="cmd-group">
              <div className="cmd-group-head">
                <span className="cmd-group-title">
                  <GiGamepad size={16} className="gold-icon" aria-hidden="true" />
                  <span>{t.settings.controllerGroup}</span>
                </span>

                <div className="cmd-group-right">
                  <span className={`rpg-chip ${gamepadActive ? 'chip-ok' : ''}`}>
                    {gamepadActive ? t.settings.connected : t.settings.disconnected}
                  </span>
                  <div className="seg-pill" role="group" aria-label="Controller Glyphs">
                    <button
                      type="button"
                      className={glyphStyle === 'xbox' ? 'is-active' : ''}
                      onClick={() => {
                        setGlyphStyle('xbox');
                        writeGamepadStyle('xbox');
                      }}
                    >
                      Xbox
                    </button>
                    <button
                      type="button"
                      className={glyphStyle === 'playstation' ? 'is-active' : ''}
                      onClick={() => {
                        setGlyphStyle('playstation');
                        writeGamepadStyle('playstation');
                      }}
                    >
                      PS
                    </button>
                  </div>
                </div>
              </div>

              <div className="cmd-list">
                <div className="cmd-row">
                  <div className="cmd-info">
                    <span className="cmd-label">{t.settings.cmdScan}</span>
                    <span className="cmd-desc">{t.settings.cmdScanDesc}</span>
                  </div>
                  <div className="keycap-seq">
                    <kbd className="keycap is-pad">{padBtn('LB', 'L1')}</kbd>
                    <kbd className="keycap is-pad">{padBtn('RB', 'R1')}</kbd>
                    <kbd className="keycap is-pad is-y">{padBtn('Y', '△')}</kbd>
                  </div>
                </div>

                <div className="cmd-row">
                  <div className="cmd-info">
                    <span className="cmd-label">{t.settings.cmdOverlay}</span>
                    <span className="cmd-desc">{t.settings.cmdOverlayDesc}</span>
                  </div>
                  <div className="keycap-seq">
                    <kbd className="keycap is-pad">{padBtn('LB', 'L1')}</kbd>
                    <kbd className="keycap is-pad">{padBtn('RB', 'R1')}</kbd>
                    <kbd className="keycap is-pad is-x">{padBtn('X', '□')}</kbd>
                  </div>
                </div>

                <div className="cmd-row">
                  <div className="cmd-info">
                    <span className="cmd-label">{t.settings.cmdSecondScreen}</span>
                    <span className="cmd-desc">{t.settings.cmdSecondScreenDesc}</span>
                  </div>
                  <div className="keycap-seq">
                    <kbd className="keycap is-pad">{padBtn('LB', 'L1')}</kbd>
                    <kbd className="keycap is-pad">{padBtn('RB', 'R1')}</kbd>
                    <kbd className="keycap is-pad is-b">{padBtn('B', '○')}</kbd>
                  </div>
                </div>
              </div>
            </div>
          </div>
        )}

        {/* TAB 2: AI PROVIDER & LANGUAGE */}
        {tab === 'ai' && (
          <form onSubmit={saveProvider} className="modal-ai-body">
            <div className="provider-cards-row">
              {SUB_PROVIDERS.map((p) => {
                const info =
                  p.cli === 'agy'
                    ? aiStatus?.agy_cli
                    : p.cli === 'claude'
                      ? aiStatus?.claude_cli
                      : aiStatus?.codex_cli;
                const active = provider === p.id;
                return (
                  <button
                    key={p.id}
                    type="button"
                    className={`rpg-provider-card ${active ? 'is-selected' : ''}`}
                    aria-pressed={active}
                    onClick={() => {
                      syncedAiOnOpenRef.current = true;
                      setProvider(p.id);
                      setModel('');
                      setTriageModel('');
                      setTestRes(null);
                      setTestErr(null);
                    }}
                  >
                    <Terminal size={14} strokeWidth={1.75} aria-hidden="true" />
                    <span className="rpg-provider-name">{p.label}</span>
                    <span className={`rpg-chip ${info?.installed ? 'chip-ok' : ''}`}>
                      {info?.installed ? t.settings.cliReady : t.settings.cliMissing}
                    </span>
                  </button>
                );
              })}
            </div>

            <div className="provider-cards-row">
              {API_PROVIDERS.map((p) => {
                const saved =
                  (p.id === 'gemini_api' && aiStatus?.has_gemini_key) ||
                  (p.id === 'anthropic_api' && aiStatus?.has_anthropic_key) ||
                  (p.id === 'openai_api' && aiStatus?.has_openai_key);
                const active = provider === p.id;
                return (
                  <button
                    key={p.id}
                    type="button"
                    className={`rpg-provider-card ${active ? 'is-selected' : ''}`}
                    aria-pressed={active}
                    onClick={() => {
                      syncedAiOnOpenRef.current = true;
                      setProvider(p.id);
                      setModel('');
                      setTriageModel('');
                      setTestRes(null);
                      setTestErr(null);
                    }}
                  >
                    <KeyRound size={14} strokeWidth={1.75} aria-hidden="true" />
                    <span className="rpg-provider-name">{p.label}</span>
                    <span className={`rpg-chip ${saved ? 'chip-ok' : ''}`}>
                      {saved ? t.settings.keySaved : 'API Key'}
                    </span>
                  </button>
                );
              })}
            </div>

            <div className="provider-config-bar">
              {isApiKey && (
                <input
                  type="password"
                  className="rpg-input"
                  value={apiKey}
                  onChange={(e) => {
                    syncedAiOnOpenRef.current = true;
                    setApiKey(e.target.value);
                  }}
                  placeholder={hasSavedKey ? t.settings.apiKeySaved : t.settings.apiKeyLabel}
                  aria-label={t.settings.apiKeyLabel}
                />
              )}
              <input
                className="rpg-input"
                value={model}
                onChange={(e) => {
                  syncedAiOnOpenRef.current = true;
                  setModel(e.target.value);
                }}
                placeholder={t.settings.modelPlaceholder}
                aria-label={t.settings.modelLabel}
              />
              <input
                className="rpg-input"
                value={triageModel}
                onChange={(e) => {
                  syncedAiOnOpenRef.current = true;
                  setTriageModel(e.target.value);
                }}
                placeholder={t.settings.triageModelPlaceholder}
                aria-label={t.settings.triageModelPlaceholder}
              />
              {!isApiKey && (
                <button
                  type="button"
                  className="btn-rpg btn-sm"
                  disabled={!cliInstalled}
                  onClick={() =>
                    void onLaunchCliLogin(provider).catch((err) =>
                      setTestErr(err instanceof Error ? err.message : String(err)),
                    )
                  }
                >
                  <LogIn size={13} strokeWidth={1.75} aria-hidden="true" />
                  <span>{t.settings.signIn}</span>
                </button>
              )}
              <button type="submit" className="btn-rpg btn-gold btn-sm" disabled={busy}>
                {t.settings.save}
              </button>
              <button
                type="button"
                className="btn-rpg btn-sm"
                disabled={testing}
                onClick={() => void runTest()}
              >
                {testing ? t.settings.testing : t.settings.test}
              </button>
            </div>

            {testRes && (
              <div className="setup-feedback is-ok">
                {testRes.message} ({testRes.latency_ms}ms)
              </div>
            )}
            {testErr && (
              <div className="setup-feedback is-err" role="alert">
                {testErr}
              </div>
            )}

            <div className="modal-row-split modal-lang-row">
              <span className="cmd-label">{t.settings.language}</span>
              <div className="seg-pill" role="group" aria-label={t.settings.language}>
                <button
                  type="button"
                  className={lang === 'pt-BR' ? 'is-active' : ''}
                  onClick={() => onSetLang('pt-BR')}
                >
                  Português
                </button>
                <button
                  type="button"
                  className={lang === 'en' ? 'is-active' : ''}
                  onClick={() => onSetLang('en')}
                >
                  English
                </button>
              </div>
            </div>
          </form>
        )}

        {/* TAB 3: HUD, OVERLAY OPACITY & SYSTEM */}
        {tab === 'hud' && (
          <div className="modal-hud-body">
            <div className="hud-setting-card">
              <div className="modal-row-split">
                <span className="cmd-label">{t.settings.opacityLabel}</span>
                <span className="rpg-chip chip-gold">{Math.round(opacity * 100)}%</span>
              </div>
              <input
                type="range"
                min="0.45"
                max="0.95"
                step="0.05"
                value={opacity}
                onChange={(e) => {
                  const v = Number(e.target.value);
                  setOpacity(v);
                  writeOverlayOpacity(v);
                }}
                aria-label={t.settings.opacityLabel}
                className="rpg-range"
              />
              <div className="hud-btn-pair">
                <button
                  type="button"
                  className={`btn-rpg btn-sm ${status?.overlay_open ? 'btn-ok' : 'btn-gold'}`}
                  onClick={onToggleOverlay}
                >
                  <Layers size={13} strokeWidth={1.75} aria-hidden="true" />
                  <span>{status?.overlay_open ? t.settings.closeOverlay : t.settings.openOverlay}</span>
                </button>
                <button
                  type="button"
                  className={`btn-rpg btn-sm ${status?.second_screen_open ? 'btn-ok' : ''}`}
                  onClick={onToggleSecondScreen}
                >
                  <Monitor size={13} strokeWidth={1.75} aria-hidden="true" />
                  <span>
                    {status?.second_screen_open ? t.settings.closeSecond : t.settings.openSecond}
                  </span>
                </button>
              </div>
            </div>

            {status?.gnome_bridge?.is_gnome_wayland && (
              <div className="hud-setting-card">
                <div className="modal-row-split">
                  <span className="cmd-label">{t.settings.gnomeBridgeTitle}</span>
                  <span
                    className={`rpg-chip ${status.gnome_bridge.active ? 'chip-ok' : status.gnome_bridge.needs_relogin ? 'chip-gold' : ''}`}
                  >
                    {status.gnome_bridge.active
                      ? t.settings.gnomeBridgeActive
                      : status.gnome_bridge.needs_relogin
                        ? t.settings.gnomeBridgeRelogin
                        : t.settings.missing}
                  </span>
                </div>
                <div className="hud-btn-pair">
                  <button
                    type="button"
                    className="btn-rpg btn-gold btn-sm"
                    disabled={busy}
                    onClick={onInstallGnomeBridge}
                  >
                    <Layers size={13} strokeWidth={1.75} aria-hidden="true" />
                    <span>{t.settings.gnomeBridgeInstall}</span>
                  </button>
                </div>
              </div>
            )}

            <div className="hud-setting-card">
              <div className="modal-row-split">
                <span className="cmd-label">{t.settings.cacheTitle}</span>
                <span className="rpg-chip chip-ok">
                  <Database size={11} strokeWidth={2} aria-hidden="true" />
                  <span>
                    {status?.eval_cache_entries ?? 0}/500 ({status?.eval_cache_hits ?? 0} hits)
                  </span>
                </span>
              </div>
              <div className="modal-row-split">
                <span className="cmd-label">{t.settings.treeTitle}</span>
                <span className="rpg-chip chip-gold">{status?.skilltree_nodes ?? 4999} nós</span>
              </div>
              <div className="modal-row-split">
                <span className="cmd-label">{t.settings.ctrlCListenerLabel}</span>
                <button
                  type="button"
                  className={`btn-rpg btn-xs ${status?.clipboard_watcher_enabled ? 'btn-ok' : ''}`}
                  onClick={onToggleCtrlC}
                >
                  {status?.clipboard_watcher_enabled ? t.char.ctrlCOn : t.char.ctrlCOff}
                </button>
              </div>
              <div className="modal-row-split">
                <span className="cmd-label">{t.settings.englishNamesLabel}</span>
                <button
                  type="button"
                  className={`btn-rpg btn-xs ${(aiStatus?.english_game_names ?? status?.english_game_names ?? true) ? 'btn-ok' : ''}`}
                  disabled={busy}
                  onClick={onToggleEnglishNames}
                >
                  {(aiStatus?.english_game_names ?? status?.english_game_names ?? true)
                    ? t.settings.englishNamesOn
                    : t.settings.englishNamesOff}
                </button>
              </div>
              <div className="hud-btn-pair">
                <button type="button" className="btn-rpg btn-sm" disabled={busy} onClick={onRefreshSkillTree}>
                  <RefreshCw size={13} strokeWidth={1.75} aria-hidden="true" />
                  <span>{t.settings.treeRefresh}</span>
                </button>
                <button type="button" className="btn-rpg btn-sm" disabled={busy} onClick={onClearEvalCache}>
                  <Trash2 size={13} strokeWidth={1.75} aria-hidden="true" />
                  <span>{t.settings.cacheClear}</span>
                </button>
                <button type="button" className="btn-rpg btn-sm" disabled={busy} onClick={onExportBuild}>
                  <Download size={13} strokeWidth={1.75} aria-hidden="true" />
                  <span>{t.settings.exportBuild}</span>
                </button>
                <button type="button" className="btn-rpg btn-sm" onClick={onCopyJson}>
                  <Copy size={13} strokeWidth={1.75} aria-hidden="true" />
                  <span>{t.settings.copyJson}</span>
                </button>
              </div>

              <div className="sys-pills-row">
                <span className="rpg-chip chip-ok">
                  <ShieldCheck size={12} strokeWidth={2} aria-hidden="true" />
                  <span>{t.settings.tosBadge}</span>
                </span>
                <span
                  className={`rpg-chip ${status?.paths?.client_log_path ? 'chip-ok' : ''}`}
                  title={status?.paths?.client_log_path ?? ''}
                >
                  {t.settings.clientLog}: {status?.paths?.client_log_path ? t.settings.detected : t.settings.missing}
                </span>
                <span
                  className={`rpg-chip ${status?.paths.build_planner_dir ? 'chip-ok' : ''}`}
                  title={status?.paths.build_planner_dir ?? ''}
                >
                  {t.settings.buildDir}: {status?.paths.build_planner_dir ? t.settings.detected : t.settings.missing}
                </span>
                <span className={`rpg-chip ${apiOnline ? 'chip-ok' : 'chip-danger'}`}>
                  {apiOnline && <CheckCircle2 size={11} strokeWidth={2} aria-hidden="true" />}
                  <span>{status?.api_url ?? LOCAL_API_BASE}</span>
                </span>
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
