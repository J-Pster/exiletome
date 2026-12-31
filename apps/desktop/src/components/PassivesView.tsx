import { useMemo, useState } from 'react';
import { Check, Compass, Download, GitBranch, Search } from 'lucide-react';
import { UI_COPY } from '../i18n';
import { CharacterLedger, Language, LiveCharacterSnapshot } from '../types';

interface PassivesViewProps {
  lang: Language;
  snapshot: LiveCharacterSnapshot;
  ledger: CharacterLedger | null;
  busy: boolean;
  onExportBuild: () => void;
  onToggleRoadmapPassive: (id: string) => void;
  onOpenStrategist: () => void;
}

export function PassivesView({
  lang,
  snapshot,
  ledger,
  busy,
  onExportBuild,
  onToggleRoadmapPassive,
  onOpenStrategist,
}: PassivesViewProps) {
  const t = UI_COPY[lang];
  const [query, setQuery] = useState('');

  const { ascendancy, regular, total } = useMemo(() => {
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
    const q = query.trim().toLowerCase();
    const filtered = q
      ? all.filter((n) => n.name.toLowerCase().includes(q) || n.id.toLowerCase().includes(q))
      : all;
    return {
      ascendancy: filtered.filter((n) => n.is_ascendancy),
      regular: filtered.filter((n) => !n.is_ascendancy),
      total: all.length,
    };
  }, [snapshot.allocated_passives, snapshot.oauth_passive_hashes, query]);

  const roadmap = ledger?.passive_roadmap ?? [];

  return (
    <>
      <div className="passives-toolbar">
        <div className="search-wrap">
          <Search size={15} strokeWidth={1.75} className="search-icon" aria-hidden="true" />
          <input
            type="search"
            className="input with-icon"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t.passives.search}
            aria-label={t.passives.search}
          />
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
          <span className="chip">
            +{snapshot.character.quest_passive_rewards} {t.passives.quest}
          </span>
          <span className="chip">
            {snapshot.character.respec_unallocations} {t.passives.respecs}
          </span>
          <button
            type="button"
            className="btn btn-primary"
            disabled={busy || total === 0}
            onClick={onExportBuild}
          >
            <Download size={15} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.status.exportBuild}</span>
          </button>
        </div>
      </div>

      {/* AI Recommended Next Passives from Persistent Ledger */}
      <section className="panel" aria-label={t.passives.nextRecommended}>
        <div className="panel-head">
          <div className="panel-title">
            <Compass size={15} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.passives.nextRecommended}</span>
            {roadmap.length > 0 && (
              <span className="count-muted">
                {roadmap.filter((r) => r.completed).length}/{roadmap.length}
              </span>
            )}
          </div>
          {roadmap.length === 0 && (
            <button type="button" className="btn btn-sm" onClick={onOpenStrategist}>
              <span>{t.passives.openStrategist}</span>
            </button>
          )}
        </div>

        {roadmap.length === 0 ? (
          <div className="inspector-empty" style={{ padding: '10px 6px' }}>
            {t.passives.noRoadmap}
          </div>
        ) : (
          <div className="roadmap-grid">
            {roadmap.map((rec, idx) => (
              <button
                key={rec.id}
                type="button"
                className={`roadmap-tile ${rec.completed ? 'done' : ''} ${rec.kind === 'ascendancy' ? 'asc' : ''}`}
                aria-pressed={rec.completed}
                onClick={() => onToggleRoadmapPassive(rec.id)}
              >
                <div className="roadmap-tile-top">
                  <span className="roadmap-badge">
                    {rec.completed ? <Check size={12} strokeWidth={2.5} aria-hidden="true" /> : idx + 1}
                  </span>
                  <span className="roadmap-name">
                    {lang === 'pt-BR' ? rec.name_pt || rec.name_en : rec.name_en || rec.name_pt}
                  </span>
                  {rec.kind === 'ascendancy' && <span className="chip accent">ASC</span>}
                </div>
                {rec.name_pt && rec.name_en && rec.name_pt !== rec.name_en && (
                  <div className="roadmap-sub">
                    {lang === 'pt-BR' ? rec.name_en : rec.name_pt}
                  </div>
                )}
                <div className="roadmap-reason">{rec.reason}</div>
              </button>
            ))}
          </div>
        )}
      </section>

      {ascendancy.length > 0 && (
        <section className="panel" aria-label={t.passives.ascendancy}>
          <div className="panel-head">
            <div className="panel-title">
              <span>{t.passives.ascendancy}</span>
              <span className="count-muted">{ascendancy.length}</span>
            </div>
          </div>
          <div className="passive-grid">
            {ascendancy.map((node) => (
              <div key={node.id} className="passive-tile asc">
                <span className="passive-name">{node.name}</span>
                <span className="passive-meta">{node.id}</span>
              </div>
            ))}
          </div>
        </section>
      )}

      <section className="panel" aria-label={t.passives.allocated}>
        <div className="panel-head">
          <div className="panel-title">
            <GitBranch size={16} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.passives.allocated}</span>
            <span className="count-muted">{regular.length}</span>
          </div>
        </div>

        {total === 0 ? (
          <div className="empty-state">
            <div className="empty-hint">{t.passives.empty}</div>
          </div>
        ) : regular.length === 0 ? (
          <div className="empty-state">
            <div className="empty-hint">{t.passives.noMatches}</div>
          </div>
        ) : (
          <div className="passive-grid">
            {regular.map((node) => (
              <div key={node.id} className="passive-tile">
                <span className="passive-name">{node.name}</span>
                <span className="passive-meta">{node.id}</span>
              </div>
            ))}
          </div>
        )}
      </section>
    </>
  );
}
