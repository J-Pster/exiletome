import { useMemo, useState } from 'react';
import { Download, GitBranch, Search } from 'lucide-react';
import { UI_COPY } from '../i18n';
import { Language, LiveCharacterSnapshot } from '../types';

interface PassivesViewProps {
  lang: Language;
  snapshot: LiveCharacterSnapshot;
  busy: boolean;
  onExportBuild: () => void;
}

export function PassivesView({ lang, snapshot, busy, onExportBuild }: PassivesViewProps) {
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
