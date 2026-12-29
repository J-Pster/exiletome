import { Fragment, ReactNode, useCallback, useEffect, useRef, useState } from 'react';
import {
  ChevronDown,
  ChevronRight,
  Copy,
  RefreshCw,
  Settings,
  X,
} from 'lucide-react';
import {
  captureClipboardItem,
  checkApiHealth,
  copyToClipboard,
  exportBuildPlanner,
  fetchSnapshot,
  fetchStatus,
  importPob2,
  openExternalUrl,
  probeApiHealth,
  removeEquippedItem,
  setClipboardWatcher,
  subscribeLiveEvents,
  syncClientLogNow,
} from './api';
import { BrandMark } from './components/BrandMark';
import { EquipmentPaperdoll } from './components/EquipmentPaperdoll';
import {
  PasteItemDialog,
  Pob2Dialog,
  SettingsSheet,
} from './components/Modals';
import { PassivesView } from './components/PassivesView';
import { UI_COPY } from './i18n';
import {
  GearSlot,
  Language,
  LiveCharacterSnapshot,
  RuntimeStatus,
} from './types';

type TabId = 'character' | 'passives';
type ActiveOverlay = 'pob' | 'paste' | 'settings' | null;

const POB2_COMMUNITY_URL = 'https://pathofbuilding.community/';

const EMPTY_SNAPSHOT: LiveCharacterSnapshot = {
  schema_version: 1,
  updated_at: '',
  character: {
    character_name: null,
    class_or_ascendancy: null,
    level: null,
    current_area_code: null,
    current_scene_name: null,
    current_area_level: null,
    estimated_act: null,
    deaths: 0,
    quest_passive_rewards: 0,
    respec_unallocations: 0,
    last_log_timestamp: null,
  },
  allocated_passives: {},
  oauth_passive_hashes: [],
  equipped_items: {},
  skill_groups: [],
  recent_events: [],
  active_sources: [],
};

export function App() {
  const [lang, setLang] = useState<Language>('en');
  const [tab, setTab] = useState<TabId>('character');
  const [snapshot, setSnapshot] = useState<LiveCharacterSnapshot>(EMPTY_SNAPSHOT);
  const [status, setStatus] = useState<RuntimeStatus | null>(null);
  const [apiOnline, setApiOnline] = useState(false);
  const [busy, setBusy] = useState(false);
  const [toast, setToast] = useState<{ text: string; isError?: boolean } | null>(null);

  const [activeOverlay, setActiveOverlay] = useState<ActiveOverlay>(null);
  const [pasteSlot, setPasteSlot] = useState<GearSlot | undefined>(undefined);
  const [activityExpanded, setActivityExpanded] = useState(false);

  const pobOpen = activeOverlay === 'pob';
  const pasteOpen = activeOverlay === 'paste';
  const settingsOpen = activeOverlay === 'settings';

  // Sequence guards preserving strict concurrency safety across live events + startup probes
  const latestApiErrorRef = useRef<string | null>(null);
  const statusEventSeqRef = useRef(0);
  const snapshotEventSeqRef = useRef(0);
  const healthProbeSeqRef = useRef(0);
  const removingItemRef = useRef(false);
  const togglingCtrlCRef = useRef(false);
  const activeOverlayRef = useRef<ActiveOverlay>(null);
  activeOverlayRef.current = activeOverlay;
  const settingsBtnRef = useRef<HTMLButtonElement>(null);
  const dialogReturnFocusRef = useRef<HTMLElement | null>(null);

  const t = UI_COPY[lang];

  const showToast = useCallback((text: string, isError = false) => {
    setToast({ text, isError });
    window.setTimeout(() => {
      setToast((prev) => (prev?.text === text ? null : prev));
    }, 4200);
  }, []);

  const refreshStatusAndHealth = useCallback(
    async (withStartupRetry = false, notifyError = false, isCancelled?: () => boolean) => {
      const statusSeqAtStart = statusEventSeqRef.current;
      try {
        const st = await fetchStatus();
        if (isCancelled?.() || statusEventSeqRef.current !== statusSeqAtStart) return;
        latestApiErrorRef.current = st.api_error ?? null;
        setStatus(st);
        if (st.api_error) {
          healthProbeSeqRef.current += 1;
          setApiOnline(false);
          if (notifyError) {
            showToast(st.api_error, true);
          }
          return;
        }
        const probeSeq = ++healthProbeSeqRef.current;
        const healthy = withStartupRetry ? await probeApiHealth() : await checkApiHealth();
        if (
          isCancelled?.() ||
          latestApiErrorRef.current ||
          healthProbeSeqRef.current !== probeSeq ||
          statusEventSeqRef.current !== statusSeqAtStart
        ) {
          return;
        }
        setApiOnline(healthy);
      } catch {
        if (!isCancelled?.() && statusEventSeqRef.current === statusSeqAtStart) {
          setApiOnline(false);
        }
      }
    },
    [showToast],
  );

  const refreshAll = useCallback(
    async (isCancelled?: () => boolean) => {
      const statusSeqAtStart = statusEventSeqRef.current;
      const snapshotSeqAtStart = snapshotEventSeqRef.current;
      try {
        const [st, snap] = await Promise.all([fetchStatus(), fetchSnapshot()]);
        if (isCancelled?.()) return;
        if (snapshotEventSeqRef.current === snapshotSeqAtStart) {
          setSnapshot(snap);
        }
        if (statusEventSeqRef.current !== statusSeqAtStart) return;
        latestApiErrorRef.current = st.api_error ?? null;
        setStatus(st);
        if (st.api_error) {
          healthProbeSeqRef.current += 1;
          setApiOnline(false);
          showToast(st.api_error, true);
          return;
        }
        const probeSeq = ++healthProbeSeqRef.current;
        const healthy = await probeApiHealth();
        if (
          isCancelled?.() ||
          latestApiErrorRef.current ||
          healthProbeSeqRef.current !== probeSeq ||
          statusEventSeqRef.current !== statusSeqAtStart
        ) {
          return;
        }
        setApiOnline(healthy);
      } catch {
        if (!isCancelled?.() && statusEventSeqRef.current === statusSeqAtStart) {
          setApiOnline(false);
        }
      }
    },
    [showToast],
  );

  useEffect(() => {
    let cancelled = false;
    const isCancelled = () => cancelled;

    refreshAll(isCancelled);
    const unsub = subscribeLiveEvents(
      (nextSnap) => {
        if (cancelled) return;
        snapshotEventSeqRef.current += 1;
        setSnapshot(nextSnap);
      },
      (info) => {
        if (cancelled) return;
        showToast(`${info.name} (${info.slot})`);
      },
      (nextStatus) => {
        if (cancelled) return;
        statusEventSeqRef.current += 1;
        latestApiErrorRef.current = nextStatus.api_error ?? null;
        setStatus(nextStatus);
        if (nextStatus.api_error) {
          healthProbeSeqRef.current += 1;
          setApiOnline(false);
          showToast(nextStatus.api_error, true);
        } else if (nextStatus.api_listening) {
          const probeSeq = ++healthProbeSeqRef.current;
          checkApiHealth().then((healthy) => {
            if (cancelled || latestApiErrorRef.current || healthProbeSeqRef.current !== probeSeq) {
              return;
            }
            setApiOnline(healthy);
          });
        } else {
          healthProbeSeqRef.current += 1;
          setApiOnline(false);
        }
      },
    );

    const onFocus = () => {
      void refreshStatusAndHealth(false, false, isCancelled);
    };
    window.addEventListener('focus', onFocus);

    return () => {
      cancelled = true;
      window.removeEventListener('focus', onFocus);
      unsub();
    };
  }, [refreshAll, refreshStatusAndHealth, showToast]);

  const handleSyncLog = async () => {
    setBusy(true);
    const snapshotSeqBefore = snapshotEventSeqRef.current;
    try {
      const next = await syncClientLogNow();
      if (snapshotEventSeqRef.current === snapshotSeqBefore) {
        snapshotEventSeqRef.current += 1;
        setSnapshot(next);
      }
      showToast(t.toasts.synced);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleCopyJson = async () => {
    try {
      await copyToClipboard(JSON.stringify(snapshot, null, 2));
      showToast(t.toasts.copiedJson);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleToggleCtrlCWatcher = async () => {
    if (togglingCtrlCRef.current) return;
    if (!status) {
      showToast(t.toasts.serviceUnavailable, true);
      return;
    }
    togglingCtrlCRef.current = true;
    try {
      const next = await setClipboardWatcher(!status.clipboard_watcher_enabled);
      statusEventSeqRef.current += 1;
      setStatus((prev) => (prev ? { ...prev, clipboard_watcher_enabled: next } : prev));
      showToast(next ? t.gear.ctrlCActive : t.gear.ctrlCPaused);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      togglingCtrlCRef.current = false;
    }
  };

  const handleCaptureClipboard = async (rawText: string, slotOverride?: string) => {
    setBusy(true);
    try {
      const res = await captureClipboardItem(rawText, slotOverride);
      const snapshotSeqBeforeFetch = snapshotEventSeqRef.current;
      const snap = await fetchSnapshot();
      if (snapshotEventSeqRef.current === snapshotSeqBeforeFetch) {
        snapshotEventSeqRef.current += 1;
        setSnapshot(snap);
      }
      showToast(`${res.item.name} (${res.slot})`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    } finally {
      setBusy(false);
    }
  };

  const handleRemoveItem = async (slot: GearSlot) => {
    if (busy || removingItemRef.current) return;
    removingItemRef.current = true;
    setBusy(true);
    try {
      await removeEquippedItem(slot);
      const snapshotSeqBeforeFetch = snapshotEventSeqRef.current;
      const snap = await fetchSnapshot();
      if (snapshotEventSeqRef.current === snapshotSeqBeforeFetch) {
        snapshotEventSeqRef.current += 1;
        setSnapshot(snap);
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      removingItemRef.current = false;
      setBusy(false);
    }
  };

  const handleImportPob2 = async (input: string) => {
    setBusy(true);
    const snapshotSeqBefore = snapshotEventSeqRef.current;
    try {
      const res = await importPob2(input);
      if (snapshotEventSeqRef.current === snapshotSeqBefore) {
        snapshotEventSeqRef.current += 1;
        setSnapshot(res.snapshot);
      }
      showToast(t.toasts.pobImported);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
      throw err;
    } finally {
      setBusy(false);
    }
  };

  const handleExportBuild = async () => {
    setBusy(true);
    try {
      const name = snapshot.character.character_name
        ? `${snapshot.character.character_name} ExileTome`
        : undefined;
      await exportBuildPlanner(name);
      showToast(t.toasts.exported);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleOpenPob2Website = () => {
    void openExternalUrl(POB2_COMMUNITY_URL).catch((err) => {
      showToast(err instanceof Error ? err.message : String(err), true);
    });
  };

  const passiveCount =
    Object.keys(snapshot.allocated_passives).length ||
    (snapshot.oauth_passive_hashes?.length ?? 0);
  const char = snapshot.character;
  const hasCharacter = Boolean(
    char.character_name ||
      char.class_or_ascendancy ||
      char.level != null ||
      passiveCount > 0 ||
      Object.keys(snapshot.equipped_items).length > 0 ||
      snapshot.skill_groups.length > 0,
  );
  const charMetaItems: Array<{ key: string; node: ReactNode }> = [];
  if (char.class_or_ascendancy) {
    charMetaItems.push({
      key: 'class',
      node: <span className="char-class">{char.class_or_ascendancy}</span>,
    });
  }
  if (char.estimated_act != null) {
    charMetaItems.push({
      key: 'act',
      node: (
        <span>
          {t.character.act} {char.estimated_act}
        </span>
      ),
    });
  }
  if (char.current_scene_name) {
    charMetaItems.push({
      key: 'scene',
      node: <span>{char.current_scene_name}</span>,
    });
  }

  return (
    <div className="app-root">
      {/* Slim 56px Top Navigation Bar */}
      <header className="topbar">
        <div className="topbar-left">
          <div className="brand-lockup">
            <BrandMark size={24} />
            <span>
              Exile<span className="brand-accent">Tome</span>
            </span>
          </div>

          <nav className="primary-tabs" aria-label="Main navigation">
            <button
              type="button"
              className={`tab-btn ${tab === 'character' ? 'active' : ''}`}
              aria-current={tab === 'character' ? 'page' : undefined}
              onClick={() => setTab('character')}
            >
              <span>{t.nav.character}</span>
            </button>
            <button
              type="button"
              className={`tab-btn ${tab === 'passives' ? 'active' : ''}`}
              aria-current={tab === 'passives' ? 'page' : undefined}
              onClick={() => setTab('passives')}
            >
              <span>{t.nav.passives}</span>
              {passiveCount > 0 && <span className="tab-count">{passiveCount}</span>}
            </button>
          </nav>
        </div>

        <div className="topbar-right">
          <div
            className={`live-indicator ${apiOnline ? 'online' : 'offline'}`}
            title={char.last_log_timestamp ?? undefined}
          >
            <span className="live-dot" aria-hidden="true" />
            <span>{apiOnline ? t.status.live : t.status.offline}</span>
          </div>

          <button
            type="button"
            className="btn btn-sm"
            disabled={busy}
            onClick={handleSyncLog}
          >
            <RefreshCw size={14} strokeWidth={1.75} aria-hidden="true" />
            <span>{busy ? t.status.syncing : t.status.sync}</span>
          </button>

          <div className="lang-toggle" role="group" aria-label="Language">
            <button
              type="button"
              className={lang === 'en' ? 'active' : ''}
              onClick={() => setLang('en')}
            >
              EN
            </button>
            <button
              type="button"
              className={lang === 'pt-BR' ? 'active' : ''}
              onClick={() => setLang('pt-BR')}
            >
              PT
            </button>
          </div>

          <button
            ref={settingsBtnRef}
            type="button"
            className="btn btn-ghost btn-icon"
            aria-label={t.nav.settings}
            aria-expanded={settingsOpen}
            onClick={() => setActiveOverlay('settings')}
          >
            <Settings size={17} strokeWidth={1.75} aria-hidden="true" />
          </button>
        </div>
      </header>

      <main className="workspace">
        <div className="workspace-inner">
          {tab === 'character' && (
            <>
              {/* Compact Character Identity Strip */}
              <section className="char-header" aria-label="Character summary">
                {hasCharacter ? (
                  <>
                    <div className="char-identity">
                      <div className="char-title-row">
                        <h1 className="char-name">{char.character_name ?? 'Exile'}</h1>
                        {char.level != null && (
                          <span className="char-level-pill">
                            {t.character.levelShort} {char.level}
                          </span>
                        )}
                      </div>
                      {charMetaItems.length > 0 && (
                        <div className="char-meta-row">
                          {charMetaItems.map((item, idx) => (
                            <Fragment key={item.key}>
                              {idx > 0 && <span className="meta-sep">·</span>}
                              {item.node}
                            </Fragment>
                          ))}
                        </div>
                      )}
                    </div>

                    <div className="char-actions">
                      <button type="button" className="btn btn-sm" onClick={handleCopyJson}>
                        <Copy size={14} strokeWidth={1.75} aria-hidden="true" />
                        <span>{t.status.copyJson}</span>
                      </button>
                    </div>
                  </>
                ) : (
                  <div className="char-identity">
                    <h1 className="char-name">{t.character.emptyTitle}</h1>
                    <div className="char-meta-row">{t.character.emptyHint}</div>
                  </div>
                )}
              </section>

              {/* Focal Artifact: Interactive PoE 2 Equipment Paperdoll + Inspector */}
              <EquipmentPaperdoll
                lang={lang}
                snapshot={snapshot}
                status={status}
                busy={busy}
                onToggleCtrlCWatcher={handleToggleCtrlCWatcher}
                onOpenPob2={() => {
                  dialogReturnFocusRef.current = null;
                  setActiveOverlay('pob');
                }}
                onOpenManualPaste={(slot) => {
                  setPasteSlot(slot);
                  setActiveOverlay('paste');
                }}
                onRemoveItem={handleRemoveItem}
              />

              {/* Compact Collapsible Live Activity Log (tucked quietly at bottom) */}
              {snapshot.recent_events.length > 0 && (
                <section className="panel" style={{ gap: activityExpanded ? 10 : 0 }}>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    style={{ justifyContent: 'space-between', width: '100%', padding: '0 4px', height: 28 }}
                    aria-expanded={activityExpanded}
                    onClick={() => setActivityExpanded((v) => !v)}
                  >
                    <span className="panel-title">
                      {activityExpanded ? (
                        <ChevronDown size={15} strokeWidth={1.75} aria-hidden="true" />
                      ) : (
                        <ChevronRight size={15} strokeWidth={1.75} aria-hidden="true" />
                      )}
                      <span>{t.character.activity}</span>
                      <span className="count-muted">{snapshot.recent_events.length}</span>
                    </span>
                    <span className="activity-time">
                      {snapshot.recent_events[0]?.message.replace(/\s*\([^)]*\)\s*$/, '')}
                    </span>
                  </button>

                  {activityExpanded && (
                    <div className="activity-list">
                      {snapshot.recent_events.slice(0, 8).map((ev, idx) => (
                        <div key={`${ev.timestamp}-${idx}`} className="activity-row">
                          <span className="activity-time">{ev.timestamp || '--'}</span>
                          <span>{ev.message}</span>
                        </div>
                      ))}
                    </div>
                  )}
                </section>
              )}
            </>
          )}

          {tab === 'passives' && (
            <PassivesView
              lang={lang}
              snapshot={snapshot}
              busy={busy}
              onExportBuild={handleExportBuild}
            />
          )}
        </div>
      </main>

      {/* Focused Modals & Settings Slide-Over */}
      <Pob2Dialog
        open={pobOpen}
        lang={lang}
        busy={busy}
        returnFocusRef={dialogReturnFocusRef}
        onClose={() => {
          setActiveOverlay((prev) => (prev === 'pob' ? null : prev));
          if (activeOverlayRef.current === 'pob') {
            dialogReturnFocusRef.current = null;
          }
        }}
        onImport={handleImportPob2}
        onOpenPob2Website={handleOpenPob2Website}
      />

      <PasteItemDialog
        open={pasteOpen}
        lang={lang}
        defaultSlot={pasteSlot}
        busy={busy}
        onClose={() => setActiveOverlay((prev) => (prev === 'paste' ? null : prev))}
        onCapture={handleCaptureClipboard}
      />

      <SettingsSheet
        open={settingsOpen}
        lang={lang}
        status={status}
        apiOnline={apiOnline}
        busy={busy}
        onClose={() => setActiveOverlay((prev) => (prev === 'settings' ? null : prev))}
        onSetLang={setLang}
        onOpenPob2={() => {
          dialogReturnFocusRef.current = settingsBtnRef.current;
          setActiveOverlay('pob');
        }}
        onExportBuild={handleExportBuild}
        onToggleCtrlC={handleToggleCtrlCWatcher}
        onCopyJson={handleCopyJson}
      />

      {toast && (
        <div className="toast-container">
          <div
            className={`toast-bar ${toast.isError ? 'error' : ''}`}
            role={toast.isError ? 'alert' : 'status'}
            aria-live={toast.isError ? 'assertive' : 'polite'}
            aria-atomic="true"
          >
            <span>{toast.text}</span>
            <button
              type="button"
              className="toast-dismiss"
              aria-label="Dismiss"
              onClick={() => setToast(null)}
            >
              <X size={15} strokeWidth={1.75} aria-hidden="true" />
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
