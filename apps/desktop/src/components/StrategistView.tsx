import { FormEvent, useEffect, useMemo, useRef, useState } from 'react';
import {
  ArrowLeft,
  Check,
  ChevronDown,
  ChevronUp,
  ClipboardCopy,
  KeyRound,
  LogIn,
  Radio,
  RotateCcw,
  Send,
  Terminal,
} from 'lucide-react';
import { COPY, SLOT_LABELS } from '../i18n';
import {
  AiConfigUpdate,
  AiProviderKind,
  AiPublicStatus,
  AiTestResult,
  BuildPathOption,
  CharacterLedger,
  GearSlot,
  Language,
  LiveCharacterSnapshot,
  RuntimeStatus,
} from '../types';
import { SetupPhase } from '../utils/stats';
import { MarkdownBody } from './MarkdownBody';
import {
  GemOrb,
  GiBookAura,
  GiCompass,
  GiScrollQuill,
  PassiveNodeIcon,
  SlotRpgIcon,
} from './RpgIcons';

type BlueprintTab = 'passives' | 'priorities' | 'gems' | 'decisions';

interface StrategistViewProps {
  lang: Language;
  snapshot: LiveCharacterSnapshot;
  status: RuntimeStatus | null;
  aiStatus: AiPublicStatus | null;
  ledger: CharacterLedger | null;
  busy: boolean;
  aiBusy: boolean;
  setupPhase: SetupPhase;
  reconfiguring: boolean;
  onSetSetupPhase: (phase: SetupPhase) => void;
  onSetReconfiguring: (v: boolean) => void;
  onSaveAiConfig: (update: AiConfigUpdate) => Promise<AiPublicStatus>;
  onLaunchCliLogin: (provider: AiProviderKind) => Promise<void>;
  onTestAi: () => Promise<AiTestResult>;
  onToggleCtrlC: () => void;
  onEnsureEquipMode: () => void;
  onSendChat: (message: string, isInitialSetup?: boolean) => Promise<void>;
  onToggleRoadmapPassive: (id: string) => void;
  onResetLedger: () => Promise<void>;
}

const SUB_PROVIDERS: Array<{ id: AiProviderKind; label: string; cli: 'agy' | 'claude' | 'codex' }> = [
  { id: 'antigravity_cli', label: 'Antigravity (Gemini)', cli: 'agy' },
  { id: 'claude_cli', label: 'Claude Code', cli: 'claude' },
  { id: 'codex_cli', label: 'Codex (ChatGPT)', cli: 'codex' },
];

const API_PROVIDERS: Array<{ id: AiProviderKind; label: string }> = [
  { id: 'gemini_api', label: 'Gemini API' },
  { id: 'anthropic_api', label: 'Claude API' },
  { id: 'openai_api', label: 'OpenAI API' },
];

/**
 * Strategist & Persistent Build Blueprint — strictly zero outer page scroll.
 * - Setup state (`setupPhase` + `reconfiguring`) lives in App.tsx & sessionStorage so switching tabs
 *   NEVER resets the player back to "Read Character".
 * - Setup shows: (1) AI Provider (only if unconfigured or explicitly switched), then
 *   (2) Build Picker: 3 AI-proposed build paths OR "Personalizar com IA" chat -> Save -> Done!
 * - Active Mode: Formatted Markdown AI Chat (left 56%) + Tabbed Visual RPG Blueprint (right 44%).
 */
export function StrategistView({
  lang,
  snapshot,
  status,
  aiStatus,
  ledger,
  busy,
  aiBusy,
  setupPhase,
  reconfiguring,
  onSetSetupPhase,
  onSetReconfiguring,
  onSaveAiConfig,
  onLaunchCliLogin,
  onTestAi,
  onToggleCtrlC,
  onEnsureEquipMode,
  onSendChat,
  onToggleRoadmapPassive,
  onResetLedger,
}: StrategistViewProps) {
  const t = COPY[lang];
  const setupCompleted = Boolean(ledger?.setup_completed);
  const showSetup = !setupCompleted || reconfiguring;

  // AI provider form state
  const [selectedProvider, setSelectedProvider] = useState<AiProviderKind>(
    aiStatus?.provider ?? 'antigravity_cli',
  );
  const [apiKeyInput, setApiKeyInput] = useState('');
  const [modelInput, setModelInput] = useState(aiStatus?.model ?? '');
  const [testResult, setTestResult] = useState<AiTestResult | null>(null);
  const [testError, setTestError] = useState<string | null>(null);
  const [testing, setTesting] = useState(false);

  // Active Strategist & Blueprint state
  const [blueprintTab, setBlueprintTab] = useState<BlueprintTab>('passives');
  const [summaryOpen, setSummaryOpen] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);
  const [chatInput, setChatInput] = useState('');
  const [chatError, setChatError] = useState<string | null>(null);
  const chatInputRef = useRef<HTMLInputElement>(null);
  const chatEndRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (aiStatus) {
      setSelectedProvider(aiStatus.provider);
      setModelInput(aiStatus.model);
    }
  }, [aiStatus?.provider, aiStatus?.model]);

  useEffect(() => {
    chatEndRef.current?.scrollIntoView({ behavior: 'smooth', block: 'end' });
  }, [ledger?.chat_history.length, aiBusy]);

  const chatTurns = ledger?.chat_history ?? [];

  // Extract latest 3 AI-proposed build paths from chat history
  const latestSuggestedPaths: BuildPathOption[] = useMemo(() => {
    for (let i = chatTurns.length - 1; i >= 0; i--) {
      const paths = chatTurns[i].suggested_paths;
      if (paths && paths.length > 0) return paths.slice(0, 3);
    }
    return [];
  }, [chatTurns]);

  const isApiKeyProvider =
    selectedProvider === 'gemini_api' ||
    selectedProvider === 'anthropic_api' ||
    selectedProvider === 'openai_api';

  const hasSavedKey =
    (selectedProvider === 'gemini_api' && Boolean(aiStatus?.has_gemini_key)) ||
    (selectedProvider === 'anthropic_api' && Boolean(aiStatus?.has_anthropic_key)) ||
    (selectedProvider === 'openai_api' && Boolean(aiStatus?.has_openai_key));

  const cliReady =
    (selectedProvider === 'antigravity_cli' && Boolean(aiStatus?.agy_cli.installed)) ||
    (selectedProvider === 'claude_cli' && Boolean(aiStatus?.claude_cli.installed)) ||
    (selectedProvider === 'codex_cli' && Boolean(aiStatus?.codex_cli.installed));

  const persistProvider = async (): Promise<AiPublicStatus> => {
    const update: AiConfigUpdate = {
      provider: selectedProvider,
      model: modelInput.trim(),
      response_language: lang,
    };
    const key = apiKeyInput.trim();
    if (key) {
      if (selectedProvider === 'gemini_api') update.gemini_api_key = key;
      if (selectedProvider === 'anthropic_api') update.anthropic_api_key = key;
      if (selectedProvider === 'openai_api') update.openai_api_key = key;
    }
    const saved = await onSaveAiConfig(update);
    setApiKeyInput('');
    return saved;
  };

  const handleSaveProvider = async (e?: FormEvent) => {
    e?.preventDefault();
    setTestError(null);
    setTestResult(null);
    try {
      await persistProvider();
    } catch (err) {
      setTestError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleTest = async () => {
    setTesting(true);
    setTestError(null);
    setTestResult(null);
    try {
      await persistProvider();
      const res = await onTestAi();
      setTestResult(res);
    } catch (err) {
      setTestError(err instanceof Error ? err.message : String(err));
    } finally {
      setTesting(false);
    }
  };

  const handleContinueToPaths = async () => {
    setTestError(null);
    setTestResult(null);
    try {
      const saved = await persistProvider();
      if (saved.configured) {
        onSetSetupPhase('paths');
      } else {
        setTestError(
          isApiKeyProvider
            ? lang === 'pt-BR'
              ? 'Informe uma chave de API válida para continuar.'
              : 'Enter a valid API key to continue.'
            : lang === 'pt-BR'
              ? 'Instale ou faça login na CLI selecionada para continuar.'
              : 'Install or sign in to the selected CLI to continue.',
        );
      }
    } catch (err) {
      setTestError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleQuickPrompt = async (prompt: string) => {
    setChatError(null);
    try {
      await onSendChat(prompt, false);
    } catch (err) {
      setChatError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleGeneratePaths = async () => {
    setChatError(null);
    const prompt =
      lang === 'pt-BR'
        ? 'Analise meu personagem atual (classe/ascendência, passivas, equipamentos e gemas) e proponha exatamente 3 caminhos de build bem distintos no campo `suggested_paths` para eu escolher. Seja direto e objetivo.'
        : 'Analyze my current character (class/ascendancy, passives, gear, and gems) and propose exactly 3 distinct build paths in `suggested_paths` for me to pick. Be concise and actionable.';
    try {
      await onSendChat(prompt, true);
    } catch (err) {
      setChatError(err instanceof Error ? err.message : String(err));
    }
  };

  const handlePickPath = async (title: string) => {
    setChatError(null);
    const msg =
      lang === 'pt-BR'
        ? `Escolho o caminho "${title}". Trave este plano no meu Ledger (setup_completed: true) com as próximas 6 passivas/ascendências em ordem, prioridades de upgrade por slot e plano de gemas.`
        : `I choose the "${title}" path. Lock this plan into my Ledger (setup_completed: true) with the next 6 passives/ascendancies in order, slot upgrade priorities, and target gem plan.`;
    try {
      await onSendChat(msg, false);
      onSetReconfiguring(false);
    } catch (err) {
      setChatError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleLockCustomBuild = async () => {
    setChatError(null);
    const msg =
      lang === 'pt-BR'
        ? 'Perfeito, salve agora a build personalizada que definimos no meu Ledger (setup_completed: true) com arquétipo, objetivo, próximas 6 passivas/ascendências, prioridades por slot e plano de gemas.'
        : 'Great, lock our custom build into my Ledger now (setup_completed: true) with archetype, goal, next 6 passives/ascendancies, slot priorities, and gem plan.';
    try {
      await onSendChat(msg, false);
      onSetReconfiguring(false);
    } catch (err) {
      setChatError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleChatSubmit = async (e: FormEvent) => {
    e.preventDefault();
    const trimmed = chatInput.trim();
    if (!trimmed) {
      setChatError(lang === 'pt-BR' ? 'Digite uma mensagem.' : 'Enter a message.');
      chatInputRef.current?.focus();
      return;
    }
    setChatError(null);
    setChatInput('');
    try {
      await onSendChat(trimmed, false);
    } catch (err) {
      setChatError(err instanceof Error ? err.message : String(err));
    }
  };

  const passiveCount = Object.keys(snapshot.allocated_passives).length;
  const activeGearSlots: GearSlot[] = [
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
    'LifeFlask',
    'ManaFlask',
    'Charm',
  ];
  const gearCount = activeGearSlots.filter((s) => Boolean(snapshot.equipped_items[s])).length;
  const gemCount = (snapshot.captured_gems ?? []).length;
  const ctrlCOn = Boolean(status?.clipboard_watcher_enabled);

  /* ==================== SETUP MODE (Persisted Phase: Provider | 3 Paths | Custom Chat) ==================== */
  if (showSetup) {
    const effectivePhase: SetupPhase =
      !aiStatus?.configured && setupPhase !== 'provider' ? 'provider' : setupPhase;

    return (
      <div className="setup-screen">
        {/* Top Slim Setup Bar */}
        <div className="setup-header">
          <div className="setup-title-group">
            <GiCompass size={18} className="gold-icon" aria-hidden="true" />
            <h1 className="setup-title">
              {effectivePhase === 'provider'
                ? t.strat.aiRequired
                : effectivePhase === 'custom'
                  ? t.strat.customBuildTitle
                  : t.strat.chooseBuildTitle}
            </h1>
          </div>

          <div className="setup-header-actions">
            {effectivePhase !== 'provider' && (
              <button
                type="button"
                className="btn-rpg btn-ghost btn-sm"
                onClick={() => onSetSetupPhase('provider')}
              >
                <Terminal size={13} strokeWidth={1.75} aria-hidden="true" />
                <span>{aiStatus?.provider_label ?? t.strat.providerSwitch}</span>
              </button>
            )}
            {setupCompleted && (
              <button
                type="button"
                className="btn-rpg btn-ghost btn-sm"
                onClick={() => onSetReconfiguring(false)}
              >
                <span>{t.strat.cancel}</span>
              </button>
            )}
          </div>
        </div>

        {/* PHASE A: AI Provider Connector */}
        {effectivePhase === 'provider' && (
          <form onSubmit={handleSaveProvider} className="setup-provider-body">
            <div className="provider-cols">
              <div className="provider-group">
                <div className="folio-kicker">{t.settings.subGroup}</div>
                <div className="provider-cards-row">
                  {SUB_PROVIDERS.map((p) => {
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
                        className={`rpg-provider-card ${active ? 'is-selected' : ''}`}
                        aria-pressed={active}
                        onClick={() => {
                          setSelectedProvider(p.id);
                          setModelInput('');
                          setTestResult(null);
                          setTestError(null);
                        }}
                      >
                        <Terminal size={15} strokeWidth={1.75} aria-hidden="true" />
                        <span className="rpg-provider-name">{p.label}</span>
                        <span className={`rpg-chip ${info?.installed ? 'chip-ok' : ''}`}>
                          {info?.installed ? t.settings.cliReady : t.settings.cliMissing}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="provider-group">
                <div className="folio-kicker">{t.settings.apiGroup}</div>
                <div className="provider-cards-row">
                  {API_PROVIDERS.map((p) => {
                    const saved =
                      (p.id === 'gemini_api' && aiStatus?.has_gemini_key) ||
                      (p.id === 'anthropic_api' && aiStatus?.has_anthropic_key) ||
                      (p.id === 'openai_api' && aiStatus?.has_openai_key);
                    const active = selectedProvider === p.id;
                    return (
                      <button
                        key={p.id}
                        type="button"
                        className={`rpg-provider-card ${active ? 'is-selected' : ''}`}
                        aria-pressed={active}
                        onClick={() => {
                          setSelectedProvider(p.id);
                          setModelInput('');
                          setTestResult(null);
                          setTestError(null);
                        }}
                      >
                        <KeyRound size={15} strokeWidth={1.75} aria-hidden="true" />
                        <span className="rpg-provider-name">{p.label}</span>
                        <span className={`rpg-chip ${saved ? 'chip-ok' : ''}`}>
                          {saved ? t.settings.keySaved : 'API Key'}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>
            </div>

            <div className="provider-config-bar">
              {isApiKeyProvider ? (
                <>
                  <input
                    type="password"
                    className="rpg-input"
                    value={apiKeyInput}
                    onChange={(e) => setApiKeyInput(e.target.value)}
                    placeholder={hasSavedKey ? t.settings.apiKeySaved : t.settings.apiKeyLabel}
                    aria-label={t.settings.apiKeyLabel}
                  />
                  <input
                    className="rpg-input"
                    value={modelInput}
                    onChange={(e) => setModelInput(e.target.value)}
                    placeholder={t.settings.modelPlaceholder}
                    aria-label={t.settings.modelLabel}
                  />
                </>
              ) : (
                <>
                  <input
                    className="rpg-input"
                    value={modelInput}
                    onChange={(e) => setModelInput(e.target.value)}
                    placeholder={t.settings.modelPlaceholder}
                    aria-label={t.settings.modelLabel}
                  />
                  <button
                    type="button"
                    className="btn-rpg btn-sm"
                    disabled={!cliReady}
                    onClick={() =>
                      void onLaunchCliLogin(selectedProvider).catch((err) =>
                        setTestError(err instanceof Error ? err.message : String(err)),
                      )
                    }
                  >
                    <LogIn size={13} strokeWidth={1.75} aria-hidden="true" />
                    <span>{t.settings.signIn}</span>
                  </button>
                </>
              )}

              <button type="submit" className="btn-rpg btn-sm" disabled={busy}>
                <span>{t.settings.save}</span>
              </button>
              <button
                type="button"
                className="btn-rpg btn-sm"
                disabled={testing}
                onClick={() => void handleTest()}
              >
                <span>{testing ? t.settings.testing : t.settings.test}</span>
              </button>
              <button
                type="button"
                className="btn-rpg btn-gold btn-sm"
                disabled={busy}
                onClick={() => void handleContinueToPaths()}
              >
                <span>{t.strat.chooseBuildTitle}</span>
              </button>
            </div>

            {testResult && (
              <div className="setup-feedback is-ok">
                {testResult.message} ({testResult.latency_ms}ms)
              </div>
            )}
            {testError && (
              <div className="setup-feedback is-err" role="alert">
                {testError}
              </div>
            )}
          </form>
        )}

        {/* PHASE B: Direct 3 Build Paths Picker + Custom Build Card */}
        {effectivePhase === 'paths' && (
          <div className="setup-paths-body">
            {/* Compact 1-line character telemetry readiness bar */}
            <div className="readiness-strip">
              <div className="readiness-chips">
                <span className="rpg-chip chip-gold">
                  {snapshot.character.character_name ?? 'Exile'} · {t.char.lvl}{' '}
                  {snapshot.character.level ?? '?'}
                </span>
                {snapshot.character.class_or_ascendancy && (
                  <span className="rpg-chip chip-ok">{snapshot.character.class_or_ascendancy}</span>
                )}
                <span className="rpg-chip">
                  {passiveCount} {t.strat.passivesLabel}
                </span>
                <span className="rpg-chip">
                  {gearCount}/13 {t.strat.gearLabel}
                </span>
                <span className="rpg-chip">
                  {gemCount} {t.strat.gemsLabel}
                </span>
              </div>

              <div className="readiness-actions">
                <button
                  type="button"
                  className={`btn-rpg btn-sm ${ctrlCOn ? 'btn-ok' : ''}`}
                  onClick={() => {
                    if (!ctrlCOn) onEnsureEquipMode();
                    onToggleCtrlC();
                  }}
                >
                  {ctrlCOn ? (
                    <Radio size={13} strokeWidth={2} aria-hidden="true" />
                  ) : (
                    <ClipboardCopy size={13} strokeWidth={1.75} aria-hidden="true" />
                  )}
                  <span>{ctrlCOn ? t.char.ctrlCOn : t.char.ctrlCOff}</span>
                </button>
                <button
                  type="button"
                  className={`btn-rpg btn-sm ${latestSuggestedPaths.length === 0 ? 'btn-gold' : ''}`}
                  disabled={aiBusy}
                  onClick={() => void handleGeneratePaths()}
                >
                  <GiCompass size={14} aria-hidden="true" />
                  <span>{aiBusy ? t.strat.generatingPaths : t.strat.generate3Paths}</span>
                </button>
              </div>
            </div>

            {chatError && (
              <div className="setup-feedback is-err" role="alert">
                {chatError}
              </div>
            )}

            {/* 3 AI Build Paths + 4th Custom Option */}
            <div className="build-paths-grid">
              {latestSuggestedPaths.map((opt, idx) => (
                <article key={opt.id || idx} className="build-path-card">
                  <div className="build-path-content">
                    <div className="build-path-top">
                      <span className="build-path-idx">{idx + 1}</span>
                      <h2 className="build-path-title">{opt.title}</h2>
                      {idx === 0 && (
                        <span className="rpg-chip chip-gold">
                          {lang === 'en' ? 'Recommended' : 'Recomendado'}
                        </span>
                      )}
                    </div>
                    <p className="build-path-summary">{opt.summary}</p>
                    {(opt.pros?.length > 0 || opt.cons?.length > 0) && (
                      <div className="build-path-tags">
                        {(opt.pros ?? []).slice(0, 2).map((pro, i) => (
                          <span key={`p-${i}`} className="delta-pill is-pos">
                            + {pro}
                          </span>
                        ))}
                        {(opt.cons ?? []).slice(0, 1).map((con, i) => (
                          <span key={`c-${i}`} className="delta-pill is-neg">
                            - {con}
                          </span>
                        ))}
                      </div>
                    )}
                  </div>
                  <button
                    type="button"
                    className={`btn-rpg btn-sm ${idx === 0 ? 'btn-gold' : ''}`}
                    disabled={aiBusy}
                    onClick={() => void handlePickPath(opt.title)}
                  >
                    <Check size={14} strokeWidth={2.25} aria-hidden="true" />
                    <span>{aiBusy ? t.strat.savingBuild : t.strat.pickPath}</span>
                  </button>
                </article>
              ))}

              {/* Always-available Custom Build Card */}
              <article className="build-path-card is-custom">
                <div className="build-path-content">
                  <div className="build-path-top">
                    <GiScrollQuill size={18} className="gold-icon" aria-hidden="true" />
                    <h2 className="build-path-title">{t.strat.customBuildTitle}</h2>
                  </div>
                  <p className="build-path-summary">{t.strat.customBuildSub}</p>
                </div>
                <button
                  type="button"
                  className="btn-rpg btn-sm"
                  disabled={aiBusy}
                  onClick={() => onSetSetupPhase('custom')}
                >
                  <span>{t.strat.openCustomChat}</span>
                </button>
              </article>
            </div>
          </div>
        )}

        {/* PHASE C: Custom Build Conversation with AI -> Save & Lock */}
        {effectivePhase === 'custom' && (
          <div className="setup-custom-body">
            <div className="custom-toolbar">
              <button
                type="button"
                className="btn-inline"
                onClick={() => onSetSetupPhase('paths')}
              >
                <ArrowLeft size={14} strokeWidth={2} aria-hidden="true" />
                <span>{t.strat.backToPaths}</span>
              </button>

              <button
                type="button"
                className="btn-rpg btn-gold btn-sm"
                disabled={aiBusy}
                onClick={() => void handleLockCustomBuild()}
              >
                <Check size={14} strokeWidth={2.25} aria-hidden="true" />
                <span>{aiBusy ? t.strat.savingBuild : t.strat.lockCustomBuild}</span>
              </button>
            </div>

            <div className="chat-stream">
              {chatTurns.map((turn) => (
                <div key={turn.id} className={`chat-msg ${turn.role === 'user' ? 'is-user' : 'is-ai'}`}>
                  {turn.role === 'user' ? (
                    <div className="chat-user-text">{turn.content}</div>
                  ) : (
                    <MarkdownBody content={turn.content} />
                  )}
                </div>
              ))}
              {aiBusy && <div className="chat-thinking-line">{t.strat.thinking}</div>}
              <div ref={chatEndRef} />
            </div>

            {chatError && (
              <div className="setup-feedback is-err" role="alert">
                {chatError}
              </div>
            )}

            <form onSubmit={handleChatSubmit} className="chat-bar">
              <input
                ref={chatInputRef}
                className="rpg-input"
                value={chatInput}
                onChange={(e) => {
                  setChatInput(e.target.value);
                  if (chatError) setChatError(null);
                }}
                placeholder={t.strat.chatPlaceholder}
                aria-label={t.strat.chatPlaceholder}
              />
              <button type="submit" className="btn-rpg btn-gold" disabled={aiBusy}>
                <Send size={14} strokeWidth={1.75} aria-hidden="true" />
                <span>{t.strat.send}</span>
              </button>
            </form>
          </div>
        )}
      </div>
    );
  }

  /* ==================== ACTIVE BUILD MODE (Formatted Chat + Visual RPG Blueprint) ==================== */
  const roadmap = ledger?.passive_roadmap ?? [];
  const priorities = ledger?.slot_priorities ?? [];
  const gemPlan = ledger?.gem_plan ?? [];
  const decisions = ledger?.decisions ?? [];

  return (
    <div className="strategist-split">
      {/* Left (56%): Formatted Markdown AI Strategist Chat */}
      <section className="strat-chat-col" aria-label="AI Strategist Chat">
        <div className="strat-col-head">
          <div className="strat-head-left">
            <GiCompass size={16} className="gold-icon" aria-hidden="true" />
            <span className="folio-kicker">{t.nav.strategist}</span>
            {aiStatus?.provider_label && <span className="rpg-chip">{aiStatus.provider_label}</span>}
          </div>

          <div className="quick-chip-row">
            {[t.strat.quickUpgrade, t.strat.quickNext5, t.strat.quickGems].map((q) => (
              <button
                key={q}
                type="button"
                className="quick-pill"
                disabled={aiBusy}
                onClick={() => void handleQuickPrompt(q)}
              >
                {q}
              </button>
            ))}
          </div>
        </div>

        <div className="chat-stream">
          {chatTurns.map((turn) => (
            <div key={turn.id} className={`chat-msg ${turn.role === 'user' ? 'is-user' : 'is-ai'}`}>
              {turn.role === 'user' ? (
                <div className="chat-user-text">{turn.content}</div>
              ) : (
                <MarkdownBody content={turn.content} />
              )}
              {turn.suggested_paths && turn.suggested_paths.length > 0 && (
                <div className="inline-paths-row">
                  {turn.suggested_paths.map((opt, idx) => (
                    <button
                      key={opt.id || idx}
                      type="button"
                      className="btn-rpg btn-gold btn-sm"
                      disabled={aiBusy}
                      onClick={() => void handlePickPath(opt.title)}
                    >
                      <Check size={13} strokeWidth={2.25} aria-hidden="true" />
                      <span>{opt.title}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          ))}
          {aiBusy && <div className="chat-thinking-line">{t.strat.thinking}</div>}
          <div ref={chatEndRef} />
        </div>

        {chatError && (
          <div className="setup-feedback is-err" role="alert">
            {chatError}
          </div>
        )}

        <form onSubmit={handleChatSubmit} className="chat-bar">
          <input
            ref={chatInputRef}
            className="rpg-input"
            value={chatInput}
            onChange={(e) => {
              setChatInput(e.target.value);
              if (chatError) setChatError(null);
            }}
            placeholder={t.strat.chatPlaceholder}
            aria-label={t.strat.chatPlaceholder}
          />
          <button type="submit" className="btn-rpg btn-gold" disabled={aiBusy}>
            <Send size={14} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.strat.send}</span>
          </button>
        </form>
      </section>

      {/* Right (44%): Visual Tabbed RPG Build Blueprint (Zero Text Wall!) */}
      <aside className="strat-blueprint-col" aria-label="Build Blueprint">
        {/* Archetype Crest + Collapsible Summary */}
        <div className="blueprint-crest">
          <div className="blueprint-crest-top">
            <div className="blueprint-crest-title-wrap">
              <GiBookAura size={17} className="gold-icon" aria-hidden="true" />
              <h2 className="blueprint-archetype">{ledger?.archetype || 'Exile Build'}</h2>
            </div>

            <div className="blueprint-crest-actions">
              <button
                type="button"
                className="btn-inline"
                onClick={() => {
                  onSetSetupPhase('paths');
                  onSetReconfiguring(true);
                }}
              >
                <span>{t.strat.changeBuild}</span>
              </button>
              {confirmReset ? (
                <>
                  <button
                    type="button"
                    className="btn-rpg btn-danger btn-xs"
                    disabled={busy}
                    onClick={async () => {
                      setConfirmReset(false);
                      await onResetLedger();
                    }}
                  >
                    {t.strat.confirm}
                  </button>
                  <button
                    type="button"
                    className="btn-inline"
                    onClick={() => setConfirmReset(false)}
                  >
                    {t.strat.cancel}
                  </button>
                </>
              ) : (
                <button
                  type="button"
                  className="btn-icon-quiet"
                  title={t.strat.resetLedger}
                  aria-label={t.strat.resetLedger}
                  onClick={() => setConfirmReset(true)}
                >
                  <RotateCcw size={13} strokeWidth={1.75} aria-hidden="true" />
                </button>
              )}
            </div>
          </div>

          {ledger?.goal && <div className="blueprint-goal">{ledger.goal}</div>}

          {ledger?.strategy_summary && (
            <div className="blueprint-summary-toggle">
              <button
                type="button"
                className="btn-inline"
                aria-expanded={summaryOpen}
                onClick={() => setSummaryOpen((v) => !v)}
              >
                {summaryOpen ? (
                  <ChevronUp size={13} strokeWidth={2} aria-hidden="true" />
                ) : (
                  <ChevronDown size={13} strokeWidth={2} aria-hidden="true" />
                )}
                <span>{summaryOpen ? t.strat.hideSummary : t.strat.showSummary}</span>
              </button>
              {summaryOpen && <p className="blueprint-summary-text">{ledger.strategy_summary}</p>}
            </div>
          )}
        </div>

        {/* Clean 4-Tab Visual Switcher (No Vertical Pile-Up!) */}
        <div className="drawer-tabs" role="tablist">
          <button
            type="button"
            role="tab"
            aria-selected={blueprintTab === 'passives'}
            className={`drawer-tab ${blueprintTab === 'passives' ? 'is-active' : ''}`}
            onClick={() => setBlueprintTab('passives')}
          >
            <span>{t.strat.tabPassives}</span>
            <span className="tab-badge">{roadmap.length}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={blueprintTab === 'priorities'}
            className={`drawer-tab ${blueprintTab === 'priorities' ? 'is-active' : ''}`}
            onClick={() => setBlueprintTab('priorities')}
          >
            <span>{t.strat.tabPriorities}</span>
            <span className="tab-badge">{priorities.length}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={blueprintTab === 'gems'}
            className={`drawer-tab ${blueprintTab === 'gems' ? 'is-active' : ''}`}
            onClick={() => setBlueprintTab('gems')}
          >
            <span>{t.strat.tabGems}</span>
            <span className="tab-badge">{gemPlan.length}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={blueprintTab === 'decisions'}
            className={`drawer-tab ${blueprintTab === 'decisions' ? 'is-active' : ''}`}
            onClick={() => setBlueprintTab('decisions')}
          >
            <span>{t.strat.tabDecisions}</span>
            <span className="tab-badge">{decisions.length}</span>
          </button>
        </div>

        {/* Tab Body (Self-contained bounded viewport, crisp RPG icons) */}
        <div className="blueprint-body">
          {blueprintTab === 'passives' && (
            <div className="route-list">
              {roadmap.map((node, idx) => {
                const primary =
                  lang === 'pt-BR' ? node.name_pt || node.name_en : node.name_en || node.name_pt;
                return (
                  <button
                    key={node.id}
                    type="button"
                    className={`route-row ${node.completed ? 'is-done' : ''} ${node.kind === 'ascendancy' ? 'is-asc' : ''}`}
                    onClick={() => onToggleRoadmapPassive(node.id)}
                  >
                    <PassiveNodeIcon
                      isAscendancy={node.kind === 'ascendancy'}
                      completed={node.completed}
                      index={idx + 1}
                    />
                    <div className="route-row-text">
                      <div className="route-row-head">
                        <span className="route-row-name">{primary}</span>
                        {node.kind === 'ascendancy' && <span className="rpg-chip chip-gold">ASC</span>}
                      </div>
                      <div className="route-row-sub">{node.reason}</div>
                    </div>
                  </button>
                );
              })}
            </div>
          )}

          {blueprintTab === 'priorities' && (
            <div className="priority-list">
              {priorities.length === 0 ? (
                <div className="drawer-empty">{t.strat.emptyPriorities}</div>
              ) : (
                priorities.map((sp, idx) => {
                  const slotKey = (sp.slot in SLOT_LABELS ? sp.slot : 'Unknown') as GearSlot;
                  const meta = SLOT_LABELS[slotKey];
                  const slotLabel =
                    slotKey !== 'Unknown' ? (lang === 'en' ? meta.en : meta.pt) : sp.slot;
                  const urg = sp.urgency.toLowerCase();
                  const urgLabel =
                    urg === 'high'
                      ? t.strat.urgencyHigh
                      : urg === 'medium'
                        ? t.strat.urgencyMed
                        : t.strat.urgencyLow;
                  return (
                    <div key={`${sp.slot}-${idx}`} className="priority-card">
                      <div className="priority-head">
                        <span className="priority-slot-badge">
                          <SlotRpgIcon slot={slotKey} size={17} />
                          <span>{slotLabel}</span>
                        </span>
                        <span
                          className={`rpg-chip ${urg === 'high' ? 'chip-danger' : urg === 'medium' ? 'chip-gold' : ''}`}
                        >
                          {urgLabel}
                        </span>
                      </div>
                      <div className="delta-pills">
                        {sp.target_mods.slice(0, 4).map((m, i) => (
                          <span key={i} className="delta-pill">
                            {m}
                          </span>
                        ))}
                      </div>
                    </div>
                  );
                })
              )}
            </div>
          )}

          {blueprintTab === 'gems' && (
            <div className="gem-list">
              {gemPlan.length === 0 ? (
                <div className="drawer-empty">{t.strat.emptyGemPlan}</div>
              ) : (
                gemPlan.map((g, idx) => (
                  <div key={`${g.active_gem}-${idx}`} className="gem-plan-card">
                    <div className="gem-plan-top">
                      <GemOrb colorClass="gem-dex" kind="active" size={24} />
                      <span className="gem-row-name">{g.active_gem}</span>
                    </div>
                    {g.supports.length > 0 && (
                      <div className="delta-pills">
                        {g.supports.map((s, i) => (
                          <span key={i} className="delta-pill is-support">
                            {s}
                          </span>
                        ))}
                      </div>
                    )}
                    {g.notes && <div className="gem-row-tags">{g.notes}</div>}
                  </div>
                ))
              )}
            </div>
          )}

          {blueprintTab === 'decisions' && (
            <div className="decisions-list">
              {decisions.length === 0 ? (
                <div className="drawer-empty">{t.strat.emptyDecisions}</div>
              ) : (
                decisions
                  .slice(-8)
                  .reverse()
                  .map((d, idx) => (
                    <div key={`${d.timestamp}-${idx}`} className="decision-item">
                      {d.summary}
                    </div>
                  ))
              )}
            </div>
          )}
        </div>
      </aside>
    </div>
  );
}
