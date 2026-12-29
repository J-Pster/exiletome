import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  Activity,
  BookOpen,
  CheckCircle2,
  ClipboardCopy,
  Copy,
  FileCode2,
  GitBranch,
  KeyRound,
  RefreshCw,
  Server,
  ShieldCheck,
  Swords,
  Trash2,
  Upload,
} from 'lucide-react';
import {
  captureClipboardItem,
  checkApiHealth,
  copyToClipboard,
  exportBuildPlanner,
  fetchOAuthTemplate,
  fetchSnapshot,
  fetchStatus,
  importPob2,
  listBuildPlannerFiles,
  LOCAL_API_BASE,
  probeApiHealth,
  removeEquippedItem,
  saveOAuthConfig,
  setClipboardWatcher,
  startOAuthFlow,
  subscribeLiveEvents,
  syncClientLogNow,
  syncViaGggOAuth,
} from './api';
import { SLOT_LABELS, UI_COPY } from './i18n';
import {
  BuildPlannerFileEntry,
  GearSlot,
  Language,
  LiveCharacterSnapshot,
  RuntimeStatus,
} from './types';

type TabId = 'overview' | 'loadout' | 'passives' | 'sync' | 'api';

const DISPLAY_SLOTS: GearSlot[] = [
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
  const [tab, setTab] = useState<TabId>('overview');
  const [snapshot, setSnapshot] = useState<LiveCharacterSnapshot>(EMPTY_SNAPSHOT);
  const [status, setStatus] = useState<RuntimeStatus | null>(null);
  const [apiOnline, setApiOnline] = useState(false);
  const [busy, setBusy] = useState(false);
  const [toast, setToast] = useState<{ text: string; isError?: boolean } | null>(null);

  // Loadout clipboard form state
  const [pasteText, setPasteText] = useState('');
  const [slotOverride, setSlotOverride] = useState('');

  // Passive search state
  const [passiveQuery, setPassiveQuery] = useState('');

  // Sync Hub state
  const [pobInput, setPobInput] = useState('');
  const [bpName, setBpName] = useState('');
  const [bpFiles, setBpFiles] = useState<BuildPlannerFileEntry[]>([]);
  const [oauthClientId, setOAuthClientId] = useState('');
  const [oauthEmail, setOAuthEmail] = useState('');
  const [oauthCharName, setOAuthCharName] = useState('');

  const latestApiErrorRef = useRef<string | null>(null);
  const statusEventSeqRef = useRef(0);
  const snapshotEventSeqRef = useRef(0);
  const healthProbeSeqRef = useRef(0);

  const t = UI_COPY[lang];

  const showToast = useCallback((text: string, isError = false) => {
    setToast({ text, isError });
    window.setTimeout(() => {
      setToast((prev) => (prev?.text === text ? null : prev));
    }, 4500);
  }, []);

  const loadBuildPlannerFiles = useCallback(async (isCancelled?: () => boolean) => {
    try {
      const bp = await listBuildPlannerFiles();
      if (!isCancelled?.()) {
        setBpFiles(bp.files);
      }
    } catch {
      // Optional when BuildPlanner folder not yet created
    }
  }, []);

  const refreshStatusAndHealth = useCallback(
    async (withStartupRetry = false, notifyError = false, isCancelled?: () => boolean) => {
      const statusSeqAtStart = statusEventSeqRef.current;
      try {
        const st = await fetchStatus();
        if (isCancelled?.() || statusEventSeqRef.current !== statusSeqAtStart) {
          return;
        }
        latestApiErrorRef.current = st.api_error ?? null;
        setStatus(st);
        if (st.oauth.client_id) {
          setOAuthClientId((prev) => prev || st.oauth.client_id || '');
        }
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
        if (healthy) {
          await loadBuildPlannerFiles(isCancelled);
        }
      } catch {
        if (!isCancelled?.() && statusEventSeqRef.current === statusSeqAtStart) {
          setApiOnline(false);
        }
      }
    },
    [loadBuildPlannerFiles, showToast],
  );

  const refreshAll = useCallback(
    async (isCancelled?: () => boolean) => {
      const statusSeqAtStart = statusEventSeqRef.current;
      const snapshotSeqAtStart = snapshotEventSeqRef.current;
      try {
        const [st, snap] = await Promise.all([fetchStatus(), fetchSnapshot()]);
        if (isCancelled?.()) {
          return;
        }
        if (snapshotEventSeqRef.current === snapshotSeqAtStart) {
          setSnapshot(snap);
          if (snap.character.character_name) {
            setOAuthCharName((prev) => prev || snap.character.character_name || '');
          }
        }
        if (statusEventSeqRef.current !== statusSeqAtStart) {
          return;
        }
        latestApiErrorRef.current = st.api_error ?? null;
        setStatus(st);
        if (st.oauth.client_id) {
          setOAuthClientId((prev) => prev || st.oauth.client_id || '');
        }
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
        if (healthy) {
          await loadBuildPlannerFiles(isCancelled);
        }
      } catch {
        if (!isCancelled?.() && statusEventSeqRef.current === statusSeqAtStart) {
          setApiOnline(false);
        }
      }
    },
    [loadBuildPlannerFiles, showToast],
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
        if (nextSnap.character.character_name) {
          setOAuthCharName((prev) => prev || nextSnap.character.character_name || '');
        }
      },
      (info) => {
        if (cancelled) return;
        showToast(`Captured ${info.name} -> ${info.slot}`);
      },
      (nextStatus) => {
        if (cancelled) return;
        statusEventSeqRef.current += 1;
        latestApiErrorRef.current = nextStatus.api_error ?? null;
        setStatus(nextStatus);
        if (nextStatus.oauth.client_id) {
          setOAuthClientId((prev) => prev || nextStatus.oauth.client_id || '');
        }
        if (nextStatus.api_error) {
          healthProbeSeqRef.current += 1;
          setApiOnline(false);
          showToast(nextStatus.api_error, true);
        } else if (nextStatus.api_listening) {
          const probeSeq = ++healthProbeSeqRef.current;
          checkApiHealth().then((healthy) => {
            if (
              cancelled ||
              latestApiErrorRef.current ||
              healthProbeSeqRef.current !== probeSeq
            ) {
              return;
            }
            setApiOnline(healthy);
            if (healthy) {
              loadBuildPlannerFiles(isCancelled);
            }
          });
        } else {
          healthProbeSeqRef.current += 1;
          setApiOnline(false);
        }
      },
    );

    const onFocus = () => {
      refreshStatusAndHealth(false, false, isCancelled);
    };
    window.addEventListener('focus', onFocus);

    return () => {
      cancelled = true;
      unsub();
      window.removeEventListener('focus', onFocus);
    };
  }, [loadBuildPlannerFiles, refreshAll, refreshStatusAndHealth, showToast]);

  const handleSyncLog = async () => {
    setBusy(true);
    try {
      const next = await syncClientLogNow();
      setSnapshot(next);
      showToast(
        lang === 'en'
          ? `Synced Client.txt (${Object.keys(next.allocated_passives).length} passives)`
          : `Client.txt sincronizado (${Object.keys(next.allocated_passives).length} passivas)`,
      );
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleCopyAiSnapshot = async () => {
    try {
      await copyToClipboard(JSON.stringify(snapshot, null, 2));
      showToast(
        lang === 'en'
          ? 'Full live character JSON copied to clipboard!'
          : 'JSON completo do personagem copiado!',
      );
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleToggleClipboardWatch = async () => {
    if (!status) return;
    try {
      const next = await setClipboardWatcher(!status.clipboard_watcher_enabled);
      setStatus((prev) => (prev ? { ...prev, clipboard_watcher_enabled: next } : prev));
      showToast(
        next
          ? lang === 'en'
            ? 'Auto Ctrl+C watcher enabled'
            : 'Auto-captura Ctrl+C ativada'
          : lang === 'en'
            ? 'Auto Ctrl+C watcher paused'
            : 'Auto-captura Ctrl+C pausada',
      );
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleManualCapture = async () => {
    if (!pasteText.trim()) return;
    setBusy(true);
    try {
      const res = await captureClipboardItem(pasteText, slotOverride || undefined);
      setPasteText('');
      const snap = await fetchSnapshot();
      setSnapshot(snap);
      showToast(`Captured ${res.item.name} -> ${res.slot}`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleRemoveItem = async (slot: string) => {
    try {
      await removeEquippedItem(slot);
      const snap = await fetchSnapshot();
      setSnapshot(snap);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleImportPob2 = async () => {
    if (!pobInput.trim()) return;
    setBusy(true);
    try {
      const res = await importPob2(pobInput);
      setSnapshot(res.snapshot);
      setPobInput('');
      showToast(
        `PoB2 imported: ${res.items_imported} items, ${res.skill_groups_imported} skill groups`,
      );
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleExportBuildPlanner = async () => {
    setBusy(true);
    try {
      const res = await exportBuildPlanner(bpName.trim() || undefined);
      const bp = await listBuildPlannerFiles();
      setBpFiles(bp.files);
      showToast(`Exported ${res.build_name} (${res.passives_count} passives) -> ${res.exported_path}`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleSaveOAuth = async () => {
    try {
      const oauth = await saveOAuthConfig(oauthClientId, oauthEmail);
      setStatus((prev) => (prev ? { ...prev, oauth } : prev));
      showToast('GGG OAuth config saved');
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const handleStartOAuth = async () => {
    if (!oauthClientId.trim()) return;
    setBusy(true);
    try {
      const oauth = await saveOAuthConfig(oauthClientId, oauthEmail);
      setStatus((prev) => (prev ? { ...prev, oauth } : prev));
      await startOAuthFlow();
      showToast('Opened official Path of Exile OAuth authorization in browser');
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleSyncOAuthChar = async () => {
    if (!oauthCharName.trim()) return;
    setBusy(true);
    try {
      const res = await syncViaGggOAuth(oauthCharName.trim());
      setSnapshot(res.snapshot);
      showToast(`Synced ${res.items_synced} items from official GGG API`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    } finally {
      setBusy(false);
    }
  };

  const handleCopyRegistrationEmail = async () => {
    try {
      const { template } = await fetchOAuthTemplate();
      await copyToClipboard(template);
      showToast('Copied GGG OAuth registration email template for oauth@grindinggear.com');
    } catch (err) {
      showToast(err instanceof Error ? err.message : String(err), true);
    }
  };

  const passiveList = useMemo(() => {
    const logNodes = Object.values(snapshot.allocated_passives);
    const oauthHashes = snapshot.oauth_passive_hashes ?? [];
    const all =
      logNodes.length > 0
        ? logNodes
        : oauthHashes.map((hash) => ({
            id: String(hash),
            name: `Node #${hash}`,
            is_ascendancy: false,
            allocated_at: null,
          }));
    const q = passiveQuery.trim().toLowerCase();
    const filtered = q
      ? all.filter(
          (n) => n.name.toLowerCase().includes(q) || n.id.toLowerCase().includes(q),
        )
      : all;
    return {
      ascendancy: filtered.filter((n) => n.is_ascendancy),
      regular: filtered.filter((n) => !n.is_ascendancy),
      total: all.length,
    };
  }, [snapshot.allocated_passives, snapshot.oauth_passive_hashes, passiveQuery]);

  const equippedCount = DISPLAY_SLOTS.filter((slot) => Boolean(snapshot.equipped_items[slot])).length;

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand-block">
          <div className="brand-row">
            <BookOpen size={18} />
            <span>ExileTome</span>
          </div>
          <div className="brand-sub">PoE 2 Desktop · Rust Core</div>
        </div>

        <nav className="nav-list">
          <button
            className={`nav-btn ${tab === 'overview' ? 'active' : ''}`}
            onClick={() => setTab('overview')}
          >
            <Activity size={16} />
            <span>{t.nav.overview}</span>
          </button>
          <button
            className={`nav-btn ${tab === 'loadout' ? 'active' : ''}`}
            onClick={() => setTab('loadout')}
          >
            <Swords size={16} />
            <span>{t.nav.loadout}</span>
          </button>
          <button
            className={`nav-btn ${tab === 'passives' ? 'active' : ''}`}
            onClick={() => setTab('passives')}
          >
            <GitBranch size={16} />
            <span>{t.nav.passives}</span>
          </button>
          <button
            className={`nav-btn ${tab === 'sync' ? 'active' : ''}`}
            onClick={() => setTab('sync')}
          >
            <Upload size={16} />
            <span>{t.nav.sync}</span>
          </button>
          <button
            className={`nav-btn ${tab === 'api' ? 'active' : ''}`}
            onClick={() => setTab('api')}
          >
            <ShieldCheck size={16} />
            <span>{t.nav.api}</span>
          </button>
        </nav>

        <div className="sidebar-footer">
          <div className={`status-pill ${apiOnline ? 'ok' : 'warn'}`}>
            <Server size={14} />
            <span>{apiOnline ? t.topbar.apiOnline : t.topbar.apiOffline}</span>
          </div>
          <div className="lang-switch" role="tablist">
            <button
              className={lang === 'en' ? 'active' : ''}
              onClick={() => setLang('en')}
            >
              EN
            </button>
            <button
              className={lang === 'pt-BR' ? 'active' : ''}
              onClick={() => setLang('pt-BR')}
            >
              PT
            </button>
          </div>
        </div>
      </aside>

      <div className="main-col">
        <header className="topbar">
          <div className="topbar-title">{t.nav[tab]}</div>
          <div className="topbar-actions">
            <button className="btn" onClick={handleCopyAiSnapshot}>
              <Copy size={14} />
              <span>{t.topbar.copyAiJson}</span>
            </button>
            <button
              className="btn btn-primary"
              disabled={busy}
              onClick={handleSyncLog}
            >
              <RefreshCw size={14} />
              <span>{t.topbar.syncNow}</span>
            </button>
          </div>
        </header>

        <main className="content-scroll">
          {toast && (
            <div className={`toast ${toast.isError ? 'error' : ''}`}>
              <span>{toast.text}</span>
            </div>
          )}

          {tab === 'overview' && (
            <>
              <section className="hero-card">
                <div className="hero-top">
                  <div>
                    <div className="hero-name">
                      {snapshot.character.character_name ?? 'ExileTome'}
                    </div>
                    <div className="hero-class">
                      {snapshot.character.class_or_ascendancy ?? t.overview.noCharacter}
                    </div>
                  </div>
                  <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                    {snapshot.active_sources.map((src) => (
                      <span key={src} className="badge plant">
                        {src}
                      </span>
                    ))}
                    <span className="badge gold">100% ToS Safe</span>
                  </div>
                </div>

                <div className="stat-grid">
                  <div className="stat-box">
                    <div className="stat-val">{snapshot.character.level ?? '—'}</div>
                    <div className="stat-lbl">{t.overview.level}</div>
                  </div>
                  <div className="stat-box">
                    <div className="stat-val">
                      {snapshot.character.estimated_act
                        ? `${t.overview.act} ${snapshot.character.estimated_act}`
                        : '—'}
                    </div>
                    <div className="stat-lbl">
                      {snapshot.character.current_scene_name ?? t.overview.zone}
                    </div>
                  </div>
                  <div className="stat-box">
                    <div className="stat-val plant">{passiveList.total}</div>
                    <div className="stat-lbl">{t.overview.passivesCount}</div>
                  </div>
                  <div className="stat-box">
                    <div className="stat-val azure">{equippedCount}</div>
                    <div className="stat-lbl">{t.overview.gearCount}</div>
                  </div>
                  <div className="stat-box">
                    <div className="stat-val">{snapshot.skill_groups.length}</div>
                    <div className="stat-lbl">{t.overview.skillGroups}</div>
                  </div>
                  <div className="stat-box">
                    <div className="stat-val">
                      +{snapshot.character.quest_passive_rewards}
                    </div>
                    <div className="stat-lbl">{t.overview.questPassives}</div>
                  </div>
                </div>
              </section>

              <section className="card">
                <div className="card-title">
                  <Activity size={16} color="#d6a954" />
                  <span>{t.overview.recentEvents}</span>
                </div>
                {snapshot.recent_events.length === 0 ? (
                  <p className="card-desc">{t.overview.noEvents}</p>
                ) : (
                  <div className="event-list">
                    {snapshot.recent_events.slice(0, 14).map((ev, idx) => (
                      <div key={`${ev.timestamp}-${idx}`} className="event-row">
                        <span className="event-ts">{ev.timestamp || '—'}</span>
                        <span className={`badge ${ev.kind === 'ascendancy' ? 'gold' : ev.kind === 'level' ? 'plant' : ev.kind === 'death' ? 'crimson' : 'azure'}`}>
                          {ev.kind}
                        </span>
                        <span>{ev.message}</span>
                      </div>
                    ))}
                  </div>
                )}
              </section>
            </>
          )}

          {tab === 'loadout' && (
            <>
              <section className="card">
                <div className="toggle-row">
                  <div>
                    <div className="card-title">
                      <ClipboardCopy size={16} color="#d6a954" />
                      <span>{t.loadout.autoWatch}</span>
                    </div>
                    <p className="card-desc" style={{ marginBottom: 0 }}>
                      {t.loadout.autoWatchDesc}
                    </p>
                  </div>
                  <button
                    className={`toggle-btn ${status?.clipboard_watcher_enabled ? 'on' : ''}`}
                    onClick={handleToggleClipboardWatch}
                  >
                    {status?.clipboard_watcher_enabled ? 'ON' : 'OFF'}
                  </button>
                </div>
              </section>

              <section className="card">
                <div className="card-title">{t.loadout.pasteTitle}</div>
                <textarea
                  className="textarea"
                  value={pasteText}
                  onChange={(e) => setPasteText(e.target.value)}
                  placeholder={t.loadout.pastePlaceholder}
                />
                <div className="form-row">
                  <select
                    className="select"
                    style={{ maxWidth: 240 }}
                    value={slotOverride}
                    onChange={(e) => setSlotOverride(e.target.value)}
                  >
                    <option value="">{t.loadout.slotAuto}</option>
                    {DISPLAY_SLOTS.map((slot) => (
                      <option key={slot} value={slot}>
                        {lang === 'en'
                          ? SLOT_LABELS[slot].en
                          : `${SLOT_LABELS[slot].pt} (${SLOT_LABELS[slot].en})`}
                      </option>
                    ))}
                  </select>
                  <button
                    className="btn btn-primary"
                    disabled={busy || !pasteText.trim()}
                    onClick={handleManualCapture}
                  >
                    {t.loadout.captureBtn}
                  </button>
                </div>
              </section>

              <div className="gear-grid">
                {DISPLAY_SLOTS.map((slot) => {
                  const item = snapshot.equipped_items[slot];
                  const slotMeta = SLOT_LABELS[slot];
                  return (
                    <div
                      key={slot}
                      className={`gear-slot-card ${item ? 'filled' : ''}`}
                    >
                      <div className="slot-head">
                        <div>
                          <div className="slot-name-primary">
                            {lang === 'en' ? slotMeta.en : slotMeta.pt}
                          </div>
                          {lang !== 'en' && (
                            <div className="slot-name-en">{slotMeta.en}</div>
                          )}
                        </div>
                        {item && (
                          <button
                            className="btn btn-danger"
                            style={{ padding: '4px 8px', fontSize: 11 }}
                            onClick={() => handleRemoveItem(slot)}
                          >
                            <Trash2 size={12} />
                            <span>{t.loadout.clearSlot}</span>
                          </button>
                        )}
                      </div>

                      {item ? (
                        <>
                          <div>
                            <div className={`item-title ${item.rarity}`}>{item.name}</div>
                            <div className="item-base">{item.base_type}</div>
                          </div>
                          <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                            {item.item_level !== null && (
                              <span className="badge">
                                {t.loadout.ilvl} {item.item_level}
                              </span>
                            )}
                            {item.quality !== null && (
                              <span className="badge gold">
                                {t.loadout.quality} +{item.quality}%
                              </span>
                            )}
                            {item.sockets && (
                              <span className="badge azure">
                                {t.loadout.sockets}: {item.sockets}
                              </span>
                            )}
                            <span className="badge plant">{item.source}</span>
                          </div>
                          <ul className="mod-list">
                            {item.implicits.map((m, i) => (
                              <li key={`imp-${i}`} className="implicit">
                                {m}
                              </li>
                            ))}
                            {item.explicits.map((m, i) => (
                              <li key={`exp-${i}`}>{m}</li>
                            ))}
                            {item.runes_and_enchants.map((m, i) => (
                              <li key={`rn-${i}`} className="rune">
                                {m}
                              </li>
                            ))}
                          </ul>
                        </>
                      ) : (
                        <div className="item-base" style={{ opacity: 0.65 }}>
                          {t.loadout.emptySlot}
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>

              <section className="card" style={{ marginTop: 18 }}>
                <div className="card-title">{t.loadout.skillsTitle}</div>
                {snapshot.skill_groups.length === 0 ? (
                  <p className="card-desc" style={{ marginBottom: 0 }}>
                    {t.loadout.noSkills}
                  </p>
                ) : (
                  <div className="gear-grid">
                    {snapshot.skill_groups.map((grp, idx) => (
                      <div key={`${grp.active_gem}-${idx}`} className="gear-slot-card filled">
                        <div className="slot-head">
                          <div className="item-title Rare">{grp.active_gem}</div>
                          {grp.level && <span className="badge plant">Lv. {grp.level}</span>}
                        </div>
                        <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                          {grp.supports.map((s, si) => (
                            <span key={`${s}-${si}`} className="badge azure">
                              {s}
                            </span>
                          ))}
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </section>
            </>
          )}

          {tab === 'passives' && (
            <>
              <section className="card">
                <div className="card-title">
                  <GitBranch size={16} color="#d6a954" />
                  <span>{t.passives.title}</span>
                  <span className="badge plant">{passiveList.total}</span>
                  <span className="badge">
                    {t.passives.respecLabel}: {snapshot.character.respec_unallocations}
                  </span>
                </div>
                <p className="card-desc">{t.passives.subtitle}</p>
                <input
                  className="input"
                  value={passiveQuery}
                  onChange={(e) => setPassiveQuery(e.target.value)}
                  placeholder={t.passives.searchPlaceholder}
                />
              </section>

              {passiveList.ascendancy.length > 0 && (
                <section className="card">
                  <div className="card-title">
                    <span>{t.passives.ascendancyTitle}</span>
                    <span className="badge gold">{passiveList.ascendancy.length}</span>
                  </div>
                  <div className="passive-grid">
                    {passiveList.ascendancy.map((n) => (
                      <div key={n.id} className="passive-chip asc">
                        <span className="passive-name">{n.name}</span>
                        <span className="passive-id">{n.id}</span>
                      </div>
                    ))}
                  </div>
                </section>
              )}

              <section className="card">
                <div className="card-title">
                  <span>{t.passives.regularTitle}</span>
                  <span className="badge plant">{passiveList.regular.length}</span>
                </div>
                {passiveList.regular.length === 0 ? (
                  <p className="card-desc" style={{ marginBottom: 0 }}>
                    {t.passives.empty}
                  </p>
                ) : (
                  <div className="passive-grid">
                    {passiveList.regular.map((n) => (
                      <div key={n.id} className="passive-chip">
                        <span className="passive-name">{n.name}</span>
                        <span className="passive-id">{n.id}</span>
                      </div>
                    ))}
                  </div>
                )}
              </section>
            </>
          )}

          {tab === 'sync' && (
            <div className="two-col">
              <section className="card">
                <div className="card-title">
                  <Upload size={16} color="#d6a954" />
                  <span>{t.sync.pobTitle}</span>
                </div>
                <p className="card-desc">{t.sync.pobDesc}</p>
                <textarea
                  className="textarea"
                  value={pobInput}
                  onChange={(e) => setPobInput(e.target.value)}
                  placeholder={t.sync.pobPlaceholder}
                />
                <div className="form-row">
                  <button
                    className="btn btn-primary"
                    disabled={busy || !pobInput.trim()}
                    onClick={handleImportPob2}
                  >
                    {t.sync.pobBtn}
                  </button>
                </div>
              </section>

              <section className="card">
                <div className="card-title">
                  <FileCode2 size={16} color="#5db075" />
                  <span>{t.sync.bpTitle}</span>
                </div>
                <p className="card-desc">{t.sync.bpDesc}</p>
                <input
                  className="input"
                  value={bpName}
                  onChange={(e) => setBpName(e.target.value)}
                  placeholder={t.sync.bpNamePlaceholder}
                />
                <div className="form-row">
                  <button
                    className="btn btn-primary"
                    disabled={busy}
                    onClick={handleExportBuildPlanner}
                  >
                    {t.sync.bpExportBtn}
                  </button>
                </div>
                <div style={{ marginTop: 16 }}>
                  <div className="slot-name-primary" style={{ marginBottom: 8 }}>
                    {t.sync.bpFilesTitle}
                  </div>
                  {bpFiles.length === 0 ? (
                    <div className="item-base">{t.sync.bpEmpty}</div>
                  ) : (
                    <div className="event-list">
                      {bpFiles.map((f) => (
                        <div key={f.filename} className="event-row">
                          <span className="badge plant">{f.filename}</span>
                          <span>{f.build_name ?? f.filename}</span>
                          <span className="event-ts">
                            {f.passives_count} passives · {f.skills_count} skills
                          </span>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              </section>

              <section className="card" style={{ gridColumn: '1 / -1' }}>
                <div className="card-title">
                  <KeyRound size={16} color="#68abe0" />
                  <span>{t.sync.oauthTitle}</span>
                  <span className={`badge ${status?.oauth.has_access_token ? 'plant' : 'gold'}`}>
                    {status?.oauth.has_access_token ? 'Authorized' : 'PKCE S256 Ready'}
                  </span>
                </div>
                <p className="card-desc">{t.sync.oauthDesc}</p>
                <div className="form-row">
                  <input
                    className="input"
                    style={{ flex: 1, minWidth: 220 }}
                    value={oauthClientId}
                    onChange={(e) => setOAuthClientId(e.target.value)}
                    placeholder={t.sync.clientIdPlaceholder}
                  />
                  <input
                    className="input"
                    style={{ flex: 1, minWidth: 220 }}
                    value={oauthEmail}
                    onChange={(e) => setOAuthEmail(e.target.value)}
                    placeholder={t.sync.emailPlaceholder}
                  />
                  <button className="btn" onClick={handleSaveOAuth}>
                    {t.sync.saveOAuth}
                  </button>
                  <button
                    className="btn btn-primary"
                    disabled={busy || !oauthClientId.trim()}
                    onClick={handleStartOAuth}
                  >
                    {t.sync.authorizeBtn}
                  </button>
                </div>
                <div className="form-row" style={{ marginTop: 12 }}>
                  <input
                    className="input"
                    style={{ maxWidth: 280 }}
                    value={oauthCharName}
                    onChange={(e) => setOAuthCharName(e.target.value)}
                    placeholder={t.sync.charNamePlaceholder}
                  />
                  <button
                    className="btn"
                    disabled={busy || !status?.oauth.has_access_token || !oauthCharName.trim()}
                    onClick={handleSyncOAuthChar}
                  >
                    {t.sync.syncOAuthBtn}
                  </button>
                  <button className="btn" onClick={handleCopyRegistrationEmail}>
                    <Copy size={14} />
                    <span>{t.sync.copyTemplateBtn}</span>
                  </button>
                </div>
              </section>
            </div>
          )}

          {tab === 'api' && (
            <>
              <section className="card">
                <div className="card-title">
                  <ShieldCheck size={16} color="#5db075" />
                  <span>{t.api.antiBanTitle}</span>
                </div>
                <div className="event-list">
                  {t.api.antiBanRules.map((rule, idx) => (
                    <div key={idx} className="event-row">
                      <CheckCircle2 size={15} color="#5db075" />
                      <span>{rule}</span>
                    </div>
                  ))}
                </div>
              </section>

              <section className="card">
                <div className="card-title">{t.api.pathsTitle}</div>
                <div className="path-table">
                  <div className="path-row">
                    <span className="path-key">PoE 2 Client.txt (Read-Only)</span>
                    <span className="path-val">
                      {status?.paths.client_log_path ?? 'Not found'}
                    </span>
                  </div>
                  <div className="path-row">
                    <span className="path-key">PoE 2 BuildPlanner (.build)</span>
                    <span className="path-val">
                      {status?.paths.build_planner_dir ?? 'Not found'}
                    </span>
                  </div>
                  <div className="path-row">
                    <span className="path-key">ExileTome Live Snapshot JSON</span>
                    <span className="path-val">
                      {status?.paths.snapshot_file_path ?? '~/.exiletome/live-character.json'}
                    </span>
                  </div>
                </div>
              </section>

              <section className="card">
                <div className="card-title">
                  <Server size={16} color="#d6a954" />
                  <span>{t.api.endpointsTitle}</span>
                  <span className="badge gold">{status?.api_url ?? LOCAL_API_BASE}</span>
                  {status?.api_error && (
                    <span className="badge crimson">{status.api_error}</span>
                  )}
                </div>
                <div className="event-list">
                  {[
                    ['GET', '/health', 'Service liveness & ToS compliance flag'],
                    ['GET', '/api/status', 'Discovered paths, watcher states, OAuth config'],
                    ['GET', '/api/snapshot', 'Full live character JSON (passives, gear, gems, events)'],
                    ['POST', '/api/sync/client-log', 'Trigger immediate Client.txt re-parse'],
                    ['POST', '/api/capture/clipboard', 'Parse & store official Ctrl+C PoE 2 item text'],
                    ['POST', '/api/import/pob2', 'Import pobb.in URL, base64 code, or PoB2 XML'],
                    ['POST', '/api/build-planner/export', 'Export native .build JSON into PoE 2 BuildPlanner/'],
                    ['POST', '/api/oauth/authorize-url', 'Generate GGG OAuth 2.1 PKCE S256 login URL'],
                  ].map(([method, ep, desc]) => (
                    <div key={ep} className="event-row">
                      <span className={`badge ${method === 'GET' ? 'plant' : 'gold'}`}>
                        {method}
                      </span>
                      <span className="event-ts" style={{ color: '#f3efe6' }}>
                        {ep}
                      </span>
                      <span style={{ color: '#b8ad99' }}>{desc}</span>
                    </div>
                  ))}
                </div>
              </section>
            </>
          )}
        </main>
      </div>
    </div>
  );
}
