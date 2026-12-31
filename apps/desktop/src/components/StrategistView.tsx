import { FormEvent, useEffect, useRef, useState } from 'react';
import {
  ArrowLeft,
  ArrowRight,
  BookOpen,
  Camera,
  Check,
  ClipboardCopy,
  Compass,
  KeyRound,
  LogIn,
  Radio,
  RotateCcw,
  Send,
  Terminal,
} from 'lucide-react';
import { SLOT_LABELS, UI_COPY } from '../i18n';
import {
  AiConfigUpdate,
  AiProviderKind,
  AiPublicStatus,
  AiTestResult,
  CharacterLedger,
  GearSlot,
  Language,
  LiveCharacterSnapshot,
  RuntimeStatus,
} from '../types';

interface StrategistViewProps {
  lang: Language;
  snapshot: LiveCharacterSnapshot;
  status: RuntimeStatus | null;
  aiStatus: AiPublicStatus | null;
  ledger: CharacterLedger | null;
  busy: boolean;
  aiBusy: boolean;
  forceSetupStep?: 1 | 2 | 3 | null;
  onClearForceSetupStep: () => void;
  onSaveAiConfig: (update: AiConfigUpdate) => Promise<void>;
  onLaunchCliLogin: (provider: AiProviderKind) => Promise<void>;
  onTestAi: () => Promise<AiTestResult>;
  onToggleCtrlCWatcher: () => void;
  onEnsureEquipMode: () => void;
  onScanScreen: () => void;
  onSendChat: (message: string, isInitialSetup?: boolean) => Promise<void>;
  onToggleRoadmapPassive: (id: string) => void;
  onResetLedger: () => Promise<void>;
}

const CHECKLIST_SLOTS: GearSlot[] = [
  'Weapon1',
  'Offhand1',
  'Helmet',
  'BodyArmour',
  'Gloves',
  'Boots',
  'Amulet',
  'Ring1',
  'Ring2',
  'Belt',
];

const SUBSCRIPTION_PROVIDERS: Array<{ id: AiProviderKind; label: string; cli: 'agy' | 'claude' | 'codex' }> = [
  { id: 'antigravity_cli', label: 'Antigravity (Gemini)', cli: 'agy' },
  { id: 'claude_cli', label: 'Claude Code', cli: 'claude' },
  { id: 'codex_cli', label: 'Codex (ChatGPT)', cli: 'codex' },
];

const API_KEY_PROVIDERS: Array<{ id: AiProviderKind; label: string }> = [
  { id: 'gemini_api', label: 'Gemini API' },
  { id: 'anthropic_api', label: 'Claude API' },
  { id: 'openai_api', label: 'OpenAI API' },
];

const PROVIDER_DEFAULT_MODELS: Record<AiProviderKind, string> = {
  antigravity_cli: '',
  gemini_api: 'gemini-2.5-flash',
  claude_cli: '',
  anthropic_api: 'claude-sonnet-4-6',
  codex_cli: '',
  openai_api: 'gpt-4.1-mini',
};

export function StrategistView({
  lang,
  snapshot,
  status,
  aiStatus,
  ledger,
  busy,
  aiBusy,
  forceSetupStep,
  onClearForceSetupStep,
  onSaveAiConfig,
  onLaunchCliLogin,
  onTestAi,
  onToggleCtrlCWatcher,
  onEnsureEquipMode,
  onScanScreen,
  onSendChat,
  onToggleRoadmapPassive,
  onResetLedger,
}: StrategistViewProps) {
  const t = UI_COPY[lang];
  const setupCompleted = Boolean(ledger?.setup_completed);

  const [setupStep, setSetupStep] = useState<1 | 2 | 3>(() => (aiStatus?.configured ? 2 : 1));
  const [selectedProvider, setSelectedProvider] = useState<AiProviderKind>(
    aiStatus?.provider ?? 'antigravity_cli',
  );
  const [apiKeyInput, setApiKeyInput] = useState('');
  const [modelInput, setModelInput] = useState(aiStatus?.model ?? '');
  const [testResult, setTestResult] = useState<AiTestResult | null>(null);
  const [testError, setTestError] = useState<string | null>(null);
  const [testing, setTesting] = useState(false);

  const [chatInput, setChatInput] = useState('');
  const [chatError, setChatError] = useState<string | null>(null);
  const [reconfiguring, setReconfiguring] = useState(false);
  const [confirmingReset, setConfirmingReset] = useState(false);
  const prevSetupCompletedRef = useRef(setupCompleted);
  const apiKeyInputRef = useRef<HTMLInputElement>(null);
  const chatInputRef = useRef<HTMLInputElement>(null);
  const chatBottomRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (aiStatus) {
      setSelectedProvider(aiStatus.provider);
      setModelInput(aiStatus.model);
    }
  }, [aiStatus?.provider, aiStatus?.model]);

  useEffect(() => {
    if (forceSetupStep) {
      setReconfiguring(true);
      setSetupStep(forceSetupStep);
      onClearForceSetupStep();
    }
  }, [forceSetupStep, onClearForceSetupStep]);

  useEffect(() => {
    const prevSetupCompleted = prevSetupCompletedRef.current;
    prevSetupCompletedRef.current = setupCompleted;
    if (!prevSetupCompleted && setupCompleted && reconfiguring && setupStep === 3) {
      setReconfiguring(false);
    }
  }, [setupCompleted, reconfiguring, setupStep]);

  useEffect(() => {
    chatBottomRef.current?.scrollIntoView({ behavior: 'smooth', block: 'end' });
  }, [ledger?.chat_history.length]);

  const showWizard = !setupCompleted || reconfiguring;
  const isApiKeyProvider =
    selectedProvider === 'gemini_api' ||
    selectedProvider === 'anthropic_api' ||
    selectedProvider === 'openai_api';

  const hasSavedKeyForSelected =
    (selectedProvider === 'gemini_api' && Boolean(aiStatus?.has_gemini_key)) ||
    (selectedProvider === 'anthropic_api' && Boolean(aiStatus?.has_anthropic_key)) ||
    (selectedProvider === 'openai_api' && Boolean(aiStatus?.has_openai_key));

  const cliDetectedForSelected =
    (selectedProvider === 'antigravity_cli' && Boolean(aiStatus?.agy_cli.installed)) ||
    (selectedProvider === 'claude_cli' && Boolean(aiStatus?.claude_cli.installed)) ||
    (selectedProvider === 'codex_cli' && Boolean(aiStatus?.codex_cli.installed));

  const selectedDefaultModel =
    (selectedProvider === aiStatus?.provider
      ? aiStatus.default_model
      : PROVIDER_DEFAULT_MODELS[selectedProvider]) || t.strategist.modelPlaceholder;

  const handleSelectProvider = (provider: AiProviderKind) => {
    if (provider !== selectedProvider) {
      setSelectedProvider(provider);
      setModelInput('');
      setApiKeyInput('');
    }
    setTestResult(null);
    setTestError(null);
  };

  const handleSaveProvider = async (e?: FormEvent): Promise<boolean> => {
    e?.preventDefault();
    setTestError(null);
    const trimmedKey = apiKeyInput.trim();
    if (isApiKeyProvider && !hasSavedKeyForSelected && !trimmedKey) {
      setTestError(
        lang === 'pt-BR'
          ? 'Cole uma chave de API antes de continuar.'
          : 'Paste an API key before continuing.',
      );
      apiKeyInputRef.current?.focus();
      return false;
    }

    const update: AiConfigUpdate = {
      provider: selectedProvider,
      model: modelInput.trim(),
      response_language: lang,
    };
    if (trimmedKey) {
      if (selectedProvider === 'gemini_api') update.gemini_api_key = trimmedKey;
      if (selectedProvider === 'anthropic_api') update.anthropic_api_key = trimmedKey;
      if (selectedProvider === 'openai_api') update.openai_api_key = trimmedKey;
    }
    try {
      await onSaveAiConfig(update);
      setApiKeyInput('');
      return true;
    } catch (err) {
      setTestError(err instanceof Error ? err.message : String(err));
      return false;
    }
  };

  const handleTest = async () => {
    setTesting(true);
    setTestError(null);
    setTestResult(null);
    try {
      const saved = await handleSaveProvider();
      if (!saved) return;
      const res = await onTestAi();
      setTestResult(res);
    } catch (err) {
      setTestError(err instanceof Error ? err.message : String(err));
    } finally {
      setTesting(false);
    }
  };

  const handleChatSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (aiBusy) return;
    const trimmed = chatInput.trim();
    if (!trimmed) {
      setChatError(lang === 'pt-BR' ? 'Digite uma mensagem primeiro.' : 'Enter a message first.');
      chatInputRef.current?.focus();
      return;
    }
    setChatError(null);
    try {
      await onSendChat(trimmed, false);
      setChatInput((curr) => (curr.trim() === trimmed ? '' : curr));
    } catch (err) {
      setChatError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleQuickPrompt = async (prompt: string) => {
    if (aiBusy) return;
    setChatError(null);
    try {
      await onSendChat(prompt, false);
    } catch (err) {
      setChatError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleStartInitialAnalysis = async () => {
    if (aiBusy) return;
    setChatError(null);
    const prompt =
      lang === 'pt-BR'
        ? 'Analise meu personagem atual (passivas, ascendência, equipamentos e gemas), diga quais são os pontos fortes e gargalos, e sugira 2 ou 3 caminhos estratégicos de build para eu escolher.'
        : 'Analyze my current character (passives, ascendancy, gear, and gems), point out strengths and bottlenecks, and propose 2-3 strategic build paths for me to pick.';
    try {
      await onSendChat(prompt, true);
    } catch (err) {
      setChatError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleChoosePath = async (title: string) => {
    if (aiBusy) return;
    setChatError(null);
    const msg =
      lang === 'pt-BR'
        ? `Quero seguir o caminho "${title}". Firme este plano no meu Ledger com as próximas 6 passivas/ascendências em ordem, prioridades de upgrade por slot e plano de gemas.`
        : `I choose the "${title}" path. Lock this plan into my Ledger with the next 6 passives/ascendancies in order, slot upgrade priorities, and target gem plan.`;
    try {
      await onSendChat(msg, false);
      setReconfiguring(false);
    } catch (err) {
      setChatError(err instanceof Error ? err.message : String(err));
    }
  };

  const passiveCount = Object.keys(snapshot.allocated_passives).length;
  const ctrlCActive = Boolean(status?.clipboard_watcher_enabled);
  const chatTurns = ledger?.chat_history ?? [];

  if (showWizard) {
    return (
      <section className="panel" aria-label={t.strategist.setupTitle}>
        <div className="panel-head">
          <div className="panel-title">
            <Compass size={16} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.strategist.setupTitle}</span>
          </div>
          {setupCompleted && (
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={() => setReconfiguring(false)}
            >
              <span>{t.paste.cancel}</span>
            </button>
          )}
        </div>

        {/* 3-Step Setup Stepper */}
        <nav className="wizard-stepper-3" aria-label="AI Setup Steps">
          {[
            { num: 1 as const, label: t.strategist.step1 },
            { num: 2 as const, label: t.strategist.step2 },
            { num: 3 as const, label: t.strategist.step3 },
          ].map((s) => (
            <button
              key={s.num}
              type="button"
              className={`wizard-step ${setupStep === s.num ? 'active' : ''} ${s.num < setupStep ? 'done' : ''}`}
              aria-current={setupStep === s.num ? 'step' : undefined}
              onClick={() => setSetupStep(s.num)}
            >
              <span className="wizard-step-num" aria-hidden="true">
                {s.num < setupStep ? <Check size={11} strokeWidth={2.5} /> : s.num}
              </span>
              <span>{s.label}</span>
            </button>
          ))}
        </nav>

        {/* STEP 1: Connect AI Provider (Subscription CLIs + API Keys) */}
        {setupStep === 1 && (
          <form
            onSubmit={(e) => {
              void handleSaveProvider(e);
            }}
            className="wizard-body"
          >
            <div>
              <div className="section-subhead">{t.strategist.aiSectionTitle}</div>
              <p className="wizard-lead">{t.strategist.aiSectionHint}</p>
            </div>

            <div className="provider-group">
              <div className="sheet-heading">{t.strategist.subGroup}</div>
              <div className="provider-grid">
                {SUBSCRIPTION_PROVIDERS.map((p) => {
                  const info =
                    p.cli === 'agy'
                      ? aiStatus?.agy_cli
                      : p.cli === 'claude'
                        ? aiStatus?.claude_cli
                        : aiStatus?.codex_cli;
                  const active = selectedProvider === p.id;
                  return (
                    <button
                      key={p.id}
                      type="button"
                      className={`provider-card ${active ? 'selected' : ''}`}
                      aria-pressed={active}
                      onClick={() => handleSelectProvider(p.id)}
                    >
                      <div className="provider-card-top">
                        <Terminal size={15} strokeWidth={1.75} aria-hidden="true" />
                        <span className="provider-card-name">{p.label}</span>
                      </div>
                      <span className={`provider-badge ${info?.installed ? 'ok' : ''}`}>
                        {info?.installed ? t.strategist.cliInstalled : t.strategist.cliMissing}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="provider-group">
              <div className="sheet-heading">{t.strategist.apiGroup}</div>
              <div className="provider-grid">
                {API_KEY_PROVIDERS.map((p) => {
                  const saved =
                    (p.id === 'gemini_api' && aiStatus?.has_gemini_key) ||
                    (p.id === 'anthropic_api' && aiStatus?.has_anthropic_key) ||
                    (p.id === 'openai_api' && aiStatus?.has_openai_key);
                  const active = selectedProvider === p.id;
                  return (
                    <button
                      key={p.id}
                      type="button"
                      className={`provider-card ${active ? 'selected' : ''}`}
                      aria-pressed={active}
                      onClick={() => handleSelectProvider(p.id)}
                    >
                      <div className="provider-card-top">
                        <KeyRound size={15} strokeWidth={1.75} aria-hidden="true" />
                        <span className="provider-card-name">{p.label}</span>
                      </div>
                      <span className={`provider-badge ${saved ? 'ok' : ''}`}>
                        {saved ? (lang === 'pt-BR' ? 'Salva' : 'Saved') : 'API Key'}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="wizard-card">
              {isApiKeyProvider ? (
                <div className="field-row-2">
                  <div className="field-group">
                    <label htmlFor="ai-api-key" className="field-label">
                      {hasSavedKeyForSelected ? t.strategist.apiKeySaved : t.strategist.apiKeyLabel}
                    </label>
                    <input
                      ref={apiKeyInputRef}
                      id="ai-api-key"
                      type="password"
                      className="input"
                      value={apiKeyInput}
                      onChange={(e) => {
                        setApiKeyInput(e.target.value);
                        if (testError) setTestError(null);
                      }}
                      placeholder={t.strategist.apiKeyPlaceholder}
                    />
                  </div>
                  <div className="field-group">
                    <label htmlFor="ai-model" className="field-label">
                      {t.strategist.modelLabel}
                    </label>
                    <input
                      id="ai-model"
                      className="input"
                      value={modelInput}
                      onChange={(e) => {
                        setModelInput(e.target.value);
                        if (testError) setTestError(null);
                      }}
                      placeholder={selectedDefaultModel}
                    />
                  </div>
                </div>
              ) : (
                <div className="cli-auth-row">
                  <div className="field-group" style={{ flex: 1 }}>
                    <label htmlFor="ai-cli-model" className="field-label">
                      {t.strategist.modelLabel}
                    </label>
                    <input
                      id="ai-cli-model"
                      className="input"
                      value={modelInput}
                      onChange={(e) => {
                        setModelInput(e.target.value);
                        if (testError) setTestError(null);
                      }}
                      placeholder={selectedDefaultModel}
                    />
                  </div>
                  <button
                    type="button"
                    className="btn"
                    disabled={!cliDetectedForSelected}
                    onClick={() => void onLaunchCliLogin(selectedProvider)}
                  >
                    <LogIn size={14} strokeWidth={1.75} aria-hidden="true" />
                    <span>{t.strategist.signInCli}</span>
                  </button>
                </div>
              )}

              <div className="wizard-btn-row">
                <button type="submit" className="btn btn-sm" disabled={busy}>
                  <span>{t.strategist.saveProvider}</span>
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={testing}
                  onClick={() => void handleTest()}
                >
                  <span>{testing ? t.strategist.testing : t.strategist.testConnection}</span>
                </button>
                {testResult && (
                  <span className="chip ok">
                    {testResult.message} ({testResult.latency_ms}ms)
                  </span>
                )}
              </div>
              {testError && (
                <div className="field-error" role="alert">
                  {testError}
                </div>
              )}
            </div>

            <div className="dialog-actions">
              <button
                type="button"
                className="btn btn-primary"
                disabled={busy}
                onClick={async () => {
                  const saved = await handleSaveProvider();
                  if (!saved) return;
                  onEnsureEquipMode();
                  setSetupStep(2);
                }}
              >
                <span>{t.strategist.nextStep}</span>
                <ArrowRight size={14} strokeWidth={1.75} aria-hidden="true" />
              </button>
            </div>
          </form>
        )}

        {/* STEP 2: Scan Character (Client.txt + Ctrl+C Equipment & Gems Checklist) */}
        {setupStep === 2 && (
          <div className="wizard-body">
            <div>
              <div className="section-subhead">{t.strategist.scanTitle}</div>
              <p className="wizard-lead">{t.strategist.scanHint}</p>
            </div>

            <div className="scan-summary-bar">
              <div className="meta-chips">
                <span className="chip ok">
                  {snapshot.character.character_name ?? 'Exile'} · {t.character.levelShort}{' '}
                  {snapshot.character.level ?? '?'}
                </span>
                {snapshot.character.class_or_ascendancy && (
                  <span className="chip accent">{snapshot.character.class_or_ascendancy}</span>
                )}
                <span className="chip">
                  {passiveCount} {t.character.passives}
                </span>
                <span className="chip">
                  {t.strategist.gemsCapturedLabel}: {(snapshot.captured_gems ?? []).length}
                </span>
              </div>

              <div className="wizard-btn-row">
                <button
                  type="button"
                  className={`btn btn-sm ${ctrlCActive ? 'btn-ok' : 'btn-primary'}`}
                  onClick={() => {
                    onEnsureEquipMode();
                    onToggleCtrlCWatcher();
                  }}
                >
                  {ctrlCActive ? (
                    <Radio size={14} strokeWidth={1.75} aria-hidden="true" />
                  ) : (
                    <ClipboardCopy size={14} strokeWidth={1.75} aria-hidden="true" />
                  )}
                  <span>{ctrlCActive ? t.gear.listeningCtrlC : t.gear.captureCtrlC}</span>
                </button>
                <button type="button" className="btn btn-sm" disabled={busy} onClick={onScanScreen}>
                  <Camera size={14} strokeWidth={1.75} aria-hidden="true" />
                  <span>{t.gear.scanScreen}</span>
                </button>
              </div>
            </div>

            <div className="checklist-grid">
              {CHECKLIST_SLOTS.map((slot) => {
                const it = snapshot.equipped_items[slot];
                const label = lang === 'en' ? SLOT_LABELS[slot].en : SLOT_LABELS[slot].pt;
                return (
                  <div key={slot} className={`check-slot ${it ? 'done' : ''}`}>
                    <span className="check-slot-icon" aria-hidden="true">
                      {it ? <Check size={12} strokeWidth={2.5} /> : null}
                    </span>
                    <div style={{ minWidth: 0 }}>
                      <div className="slot-label">{label}</div>
                      <div className="check-slot-val">{it ? it.name : t.gear.emptySlot}</div>
                    </div>
                  </div>
                );
              })}
            </div>

            <div className="dialog-actions dialog-actions-split">
              <button type="button" className="btn btn-ghost" onClick={() => setSetupStep(1)}>
                <ArrowLeft size={14} strokeWidth={1.75} aria-hidden="true" />
                <span>{t.strategist.backStep}</span>
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => {
                  setSetupStep(3);
                  if (chatTurns.length === 0) {
                    void handleStartInitialAnalysis();
                  }
                }}
              >
                <Compass size={14} strokeWidth={1.75} aria-hidden="true" />
                <span>{t.strategist.startConsultation}</span>
              </button>
            </div>
          </div>
        )}

        {/* STEP 3: Build Strategy Consultation & Locking into Ledger */}
        {setupStep === 3 && (
          <div className="wizard-body">
            <div className="chat-scroll">
              {chatTurns.length === 0 && !aiBusy && (
                <div className="empty-state" style={{ padding: '20px 12px' }}>
                  <button
                    type="button"
                    className="btn btn-primary"
                    onClick={() => void handleStartInitialAnalysis()}
                  >
                    <Compass size={14} strokeWidth={1.75} aria-hidden="true" />
                    <span>{t.strategist.startConsultation}</span>
                  </button>
                </div>
              )}

              {chatTurns.map((turn) => (
                <div key={turn.id} className={`chat-bubble ${turn.role}`}>
                  <div className="chat-text">{turn.content}</div>
                  {turn.suggested_paths && turn.suggested_paths.length > 0 && (
                    <div className="path-options-grid">
                      {turn.suggested_paths.map((opt) => (
                        <div key={opt.id} className="path-card">
                          <div className="path-card-title">{opt.title}</div>
                          <p className="path-card-summary">{opt.summary}</p>
                          <button
                            type="button"
                            className="btn btn-primary btn-sm"
                            disabled={aiBusy}
                            onClick={() => void handleChoosePath(opt.title)}
                          >
                            <span>{t.strategist.choosePathBtn}</span>
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              ))}

              {aiBusy && <div className="chat-thinking">{t.strategist.analyzing}</div>}
              <div ref={chatBottomRef} />
            </div>

            {chatError && (
              <div className="field-error" role="alert">
                {chatError}
              </div>
            )}

            <form onSubmit={handleChatSubmit} className="chat-composer">
              <input
                ref={chatInputRef}
                className="input"
                value={chatInput}
                onChange={(e) => {
                  setChatInput(e.target.value);
                  if (chatError) setChatError(null);
                }}
                placeholder={t.strategist.chatPlaceholder}
                aria-label={t.strategist.chatPlaceholder}
              />
              <button type="submit" className="btn btn-primary" disabled={aiBusy}>
                <Send size={14} strokeWidth={1.75} aria-hidden="true" />
                <span>{t.strategist.send}</span>
              </button>
            </form>

            <div className="dialog-actions dialog-actions-split">
              <button type="button" className="btn btn-ghost" onClick={() => setSetupStep(2)}>
                <ArrowLeft size={14} strokeWidth={1.75} aria-hidden="true" />
                <span>{t.strategist.backStep}</span>
              </button>
            </div>
          </div>
        )}
      </section>
    );
  }

  /* ==================== Active AI Strategist + Persistent Ledger Split View ==================== */
  return (
    <div className="strategist-grid">
      {/* Left: Live AI Strategist Chat */}
      <section className="panel chat-panel" aria-label={t.strategist.chatTitle}>
        <div className="panel-head">
          <div className="panel-title">
            <Compass size={15} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.strategist.chatTitle}</span>
            {aiStatus?.provider_label && <span className="chip">{aiStatus.provider_label}</span>}
          </div>
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={() => {
              setReconfiguring(true);
              setSetupStep(1);
            }}
          >
            <span>{t.strategist.rerunSetup}</span>
          </button>
        </div>

        <div className="quick-prompts">
          {[t.strategist.quickUpgrade, t.strategist.quickPassives, t.strategist.quickGems].map(
            (prompt) => (
              <button
                key={prompt}
                type="button"
                className="btn btn-sm"
                disabled={aiBusy}
                onClick={() => void handleQuickPrompt(prompt)}
              >
                <span>{prompt}</span>
              </button>
            ),
          )}
        </div>

        <div className="chat-scroll">
          {chatTurns.map((turn) => (
            <div key={turn.id} className={`chat-bubble ${turn.role}`}>
              <div className="chat-text">{turn.content}</div>
              {turn.suggested_paths && turn.suggested_paths.length > 0 && (
                <div className="path-options-grid">
                  {turn.suggested_paths.map((opt) => (
                    <div key={opt.id} className="path-card">
                      <div className="path-card-title">{opt.title}</div>
                      <p className="path-card-summary">{opt.summary}</p>
                      <button
                        type="button"
                        className="btn btn-primary btn-sm"
                        disabled={aiBusy}
                        onClick={() => void handleChoosePath(opt.title)}
                      >
                        <span>{t.strategist.choosePathBtn}</span>
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>
          ))}
          {aiBusy && <div className="chat-thinking">{t.strategist.analyzing}</div>}
          <div ref={chatBottomRef} />
        </div>

        {chatError && (
          <div className="field-error" role="alert">
            {chatError}
          </div>
        )}

        <form onSubmit={handleChatSubmit} className="chat-composer">
          <input
            ref={chatInputRef}
            className="input"
            value={chatInput}
            onChange={(e) => {
              setChatInput(e.target.value);
              if (chatError) setChatError(null);
            }}
            placeholder={t.strategist.chatPlaceholder}
            aria-label={t.strategist.chatPlaceholder}
          />
          <button type="submit" className="btn btn-primary" disabled={aiBusy}>
            <Send size={14} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.strategist.send}</span>
          </button>
        </form>
      </section>

      {/* Right: Persistent Build Ledger (Long-Term AI Memory) */}
      <section className="panel ledger-panel" aria-label={t.strategist.ledgerTitle}>
        <div className="panel-head">
          <div className="panel-title">
            <BookOpen size={15} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.strategist.ledgerTitle}</span>
          </div>
          {confirmingReset ? (
            <div className="triage-actions">
              <button
                type="button"
                className="btn btn-danger btn-sm"
                disabled={busy}
                onClick={async () => {
                  setConfirmingReset(false);
                  await onResetLedger();
                }}
              >
                <span>{lang === 'pt-BR' ? 'Confirmar' : 'Confirm'}</span>
              </button>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={() => setConfirmingReset(false)}
              >
                <span>{t.paste.cancel}</span>
              </button>
            </div>
          ) : (
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={() => setConfirmingReset(true)}
            >
              <RotateCcw size={13} strokeWidth={1.75} aria-hidden="true" />
              <span>{t.strategist.resetLedger}</span>
            </button>
          )}
        </div>

        {ledger && (
          <>
            <div className="ledger-block">
              <div className="ledger-archetype">{ledger.archetype || 'Exile Build'}</div>
              {ledger.goal && <div className="ledger-goal">{ledger.goal}</div>}
              {ledger.strategy_summary && <p className="ledger-summary">{ledger.strategy_summary}</p>}
            </div>

            {ledger.passive_roadmap.length > 0 && (
              <div className="ledger-section">
                <div className="sheet-heading">{t.strategist.roadmapLabel}</div>
                <div className="ledger-roadmap-list">
                  {ledger.passive_roadmap.map((rec, idx) => (
                    <button
                      key={rec.id}
                      type="button"
                      className={`ledger-passive-row ${rec.completed ? 'done' : ''}`}
                      onClick={() => onToggleRoadmapPassive(rec.id)}
                    >
                      <span className="roadmap-badge">
                        {rec.completed ? <Check size={11} strokeWidth={2.5} /> : idx + 1}
                      </span>
                      <div style={{ minWidth: 0, textAlign: 'left' }}>
                        <div className="roadmap-name">
                          {lang === 'pt-BR' ? rec.name_pt || rec.name_en : rec.name_en || rec.name_pt}
                        </div>
                        <div className="roadmap-reason">{rec.reason}</div>
                      </div>
                    </button>
                  ))}
                </div>
              </div>
            )}

            {ledger.slot_priorities.length > 0 && (
              <div className="ledger-section">
                <div className="sheet-heading">{t.strategist.prioritiesLabel}</div>
                <div className="ledger-list">
                  {ledger.slot_priorities.map((sp, idx) => {
                    const knownMeta = SLOT_LABELS[sp.slot as GearSlot];
                    const slotTitle = knownMeta
                      ? lang === 'en'
                        ? knownMeta.en
                        : `${knownMeta.pt} (${knownMeta.en})`
                      : sp.slot;
                    const urgencyLower = sp.urgency.toLowerCase();
                    const urgencyLabel =
                      lang === 'pt-BR'
                        ? urgencyLower === 'high'
                          ? 'Alta'
                          : urgencyLower === 'medium'
                            ? 'Média'
                            : urgencyLower === 'low'
                              ? 'Baixa'
                              : sp.urgency
                        : sp.urgency;
                    return (
                      <div key={`${sp.slot}-${idx}`} className="ledger-row">
                        <div className="ledger-row-top">
                          <strong>{slotTitle}</strong>
                          <span className={`chip ${urgencyLower === 'high' ? 'accent' : ''}`}>
                            {urgencyLabel}
                          </span>
                        </div>
                        <div className="roadmap-reason">{sp.target_mods.join(' · ')}</div>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}

            {ledger.gem_plan.length > 0 && (
              <div className="ledger-section">
                <div className="sheet-heading">{t.strategist.gemPlanLabel}</div>
                <div className="ledger-list">
                  {ledger.gem_plan.map((gp, idx) => (
                    <div key={`${gp.active_gem}-${idx}`} className="ledger-row">
                      <div className="ledger-row-top">
                        <strong>{gp.active_gem}</strong>
                      </div>
                      {gp.supports.length > 0 && (
                        <div className="roadmap-reason">{gp.supports.join(' · ')}</div>
                      )}
                      {gp.notes && <div className="roadmap-sub">{gp.notes}</div>}
                    </div>
                  ))}
                </div>
              </div>
            )}

            {ledger.decisions.length > 0 && (
              <div className="ledger-section">
                <div className="sheet-heading">{t.strategist.decisionsLabel}</div>
                <ul className="ledger-decisions">
                  {ledger.decisions
                    .slice(-5)
                    .reverse()
                    .map((d, idx) => (
                      <li key={`${d.timestamp}-${idx}`}>{d.summary}</li>
                    ))}
                </ul>
              </div>
            )}
          </>
        )}
      </section>
    </div>
  );
}
