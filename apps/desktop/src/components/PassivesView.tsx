import { useEffect, useMemo, useState } from 'react';
import { Check, ClipboardPaste, Download, RefreshCw, Search } from 'lucide-react';
import { fetchPassivesFrontier } from '../api';
import { COPY } from '../i18n';
import {
  CharacterLedger,
  Language,
  LiveCharacterSnapshot,
  PassiveFrontierResponse,
  PassiveRecommendation,
} from '../types';
import { displayGameName, displayPassiveName } from '../utils/englishNames';
import {
  GiBeveledStar,
  GiBranchArrow,
  GiCompass,
  GiCrown,
  GiCrystalCluster,
  PassiveNodeIcon,
} from './RpgIcons';

type PassiveFilter = 'all' | 'ascendancy' | 'notables' | 'small';

interface PassivesViewProps {
  lang: Language;
  englishNames?: boolean;
  snapshot: LiveCharacterSnapshot;
  ledger: CharacterLedger | null;
  busy: boolean;
  aiBusy: boolean;
  onExportBuild: () => void;
  onChoosePassive: (id: string) => void;
  onReanalyzePassives: () => void;
  onPasteJewel: (socketId: string) => void;
  onOpenStrategist: () => void;
}

interface AggregatedSmall {
  key: string;
  name: string;
  count: number;
}

/**
 * Interactive PoE 2 Real-Graph Passive Constellation View.
 * Grounded 100% in the official GGG PoE 2 skill tree graph (4,999 allocatable nodes):
 * - Top: Multi-option real reachable next passive choices with exact hop distance (`2 pts`),
 *   real in-game stats, and `Escolher` button that updates the frontier & triggers fast re-analysis.
 * - Middle: Allocated Jewel Sockets with currently socketed Jewels (zero blind spots).
 * - Bottom: Tiered allocated passives (`Ascensão`, `Keystones & Notáveis`, `Nós Menores ×N`).
 */
export function PassivesView({
  lang,
  englishNames = true,
  snapshot,
  ledger,
  busy,
  aiBusy,
  onExportBuild,
  onChoosePassive,
  onReanalyzePassives,
  onPasteJewel,
  onOpenStrategist,
}: PassivesViewProps) {
  const t = COPY[lang];
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<PassiveFilter>('all');
  const [frontierResp, setFrontierResp] = useState<PassiveFrontierResponse | null>(null);

  const allocKey = useMemo(
    () =>
      `${Object.keys(snapshot.allocated_passives).length}:${Object.keys(snapshot.socketed_jewels ?? {}).length}:${snapshot.updated_at}`,
    [snapshot.allocated_passives, snapshot.socketed_jewels, snapshot.updated_at],
  );

  useEffect(() => {
    let cancelled = false;
    void fetchPassivesFrontier()
      .then((res) => {
        if (!cancelled) setFrontierResp(res);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [allocKey, ledger?.updated_at]);

  const frontier = frontierResp?.frontier ?? null;

  // Build real CONNECTED next-passive options: prefer validated Ledger options (Main Tree first!),
  // falling back to live GGG connected frontier (1..6 pts Main + at most 1 Ascendancy Trial option).
  const nextOptions: PassiveRecommendation[] = useMemo(() => {
    const roadmapActive = (ledger?.passive_roadmap ?? []).filter((r) => !r.completed);
    if (roadmapActive.length > 0) return roadmapActive.slice(0, 6);
    if (!frontier) return [];
    const fallback = [
      ...frontier.reachable_main.slice(0, 5),
      ...frontier.reachable_ascendancy.slice(0, 1),
    ];
    return fallback.map((n, idx) => ({
      id: n.node_id,
      name_pt: n.name_en,
      name_en: n.name_en,
      kind: n.kind,
      reason: n.stats.slice(0, 2).join(' · '),
      priority: idx + 1,
      completed: false,
      hop_cost: n.hop_cost,
      path_steps: n.path_names,
      path_ids: n.path_ids,
      stats: n.stats,
    }));
  }, [ledger?.passive_roadmap, frontier]);

  const unspentPoints = frontier?.estimated_unspent_points ?? 0;
  const adjacentOneHop = useMemo(
    () => (frontier?.adjacent_1_hop_main ?? []).slice(0, 12),
    [frontier?.adjacent_1_hop_main],
  );

  const structured = useMemo(() => {
    const q = query.trim().toLowerCase();
    const ascendancy: Array<{ id: string; name: string; kindLabel: string; stats: string[] }> = [];
    const notables: Array<{
      id: string;
      name: string;
      tier: 'keystone' | 'notable' | 'jewel';
      kindLabel: string;
      stats: string[];
    }> = [];
    const smallMap = new Map<string, AggregatedSmall>();

    if (frontier && frontier.allocated_enriched.length > 0) {
      for (const node of frontier.allocated_enriched) {
        const displayName =
          englishNames || lang === 'en'
            ? node.name_en || node.name_client
            : node.name_client || node.name_en;
        const searchable = `${displayName} ${node.name_en} ${node.stats.join(' ')}`.toLowerCase();
        if (q && !searchable.includes(q)) continue;

        if (node.is_ascendancy) {
          const isNotable = node.kind === 'notable' || node.id.toLowerCase().includes('notable');
          ascendancy.push({
            id: node.id,
            name: displayName,
            kindLabel:
              lang === 'en'
                ? isNotable
                  ? `${node.ascendancy ?? 'Ascendancy'} · Notable`
                  : `${node.ascendancy ?? 'Ascendancy'} · Minor`
                : isNotable
                  ? `${node.ascendancy ?? 'Ascensão'} · Notável`
                  : `${node.ascendancy ?? 'Ascensão'} · Menor`,
            stats: node.stats,
          });
        } else if (node.kind === 'keystone' || node.kind === 'notable' || node.kind === 'jewel') {
          const tier =
            node.kind === 'keystone'
              ? 'keystone'
              : node.kind === 'jewel'
                ? 'jewel'
                : 'notable';
          notables.push({
            id: node.id,
            name: displayName,
            tier,
            kindLabel:
              tier === 'keystone'
                ? 'Keystone'
                : tier === 'jewel'
                  ? lang === 'en'
                    ? 'Jewel Socket'
                    : 'Encaixe de Joia'
                  : lang === 'en'
                    ? 'Notable'
                    : 'Notável',
            stats: node.stats,
          });
        } else {
          const key = displayName.toLowerCase();
          const prev = smallMap.get(key);
          if (prev) prev.count += 1;
          else smallMap.set(key, { key, name: displayName, count: 1 });
        }
      }
    } else {
      for (const raw of Object.values(snapshot.allocated_passives)) {
        const cleanName = raw.name
          .replace(/\[([^|\]]+)\|([^\]]+)\]/g, (_m, en, pt) =>
            englishNames || lang === 'en' ? en : pt,
          )
          .trim();
        if (q && !cleanName.toLowerCase().includes(q)) continue;
        if (raw.is_ascendancy) {
          ascendancy.push({
            id: raw.id,
            name: cleanName,
            kindLabel: t.passives.ascendancy,
            stats: [],
          });
        } else if (raw.id.toLowerCase().includes('jewel')) {
          notables.push({
            id: raw.id,
            name: cleanName,
            tier: 'jewel',
            kindLabel: lang === 'en' ? 'Jewel Socket' : 'Encaixe de Joia',
            stats: [],
          });
        } else {
          const key = cleanName.toLowerCase();
          const prev = smallMap.get(key);
          if (prev) prev.count += 1;
          else smallMap.set(key, { key, name: cleanName, count: 1 });
        }
      }
    }

    ascendancy.sort((a, b) => Number(b.kindLabel.includes('Not')) - Number(a.kindLabel.includes('Not')));
    notables.sort((a, b) => a.name.localeCompare(b.name));
    const small = Array.from(smallMap.values()).sort(
      (a, b) => b.count - a.count || a.name.localeCompare(b.name),
    );
    const smallTotal = small.reduce((acc, s) => acc + s.count, 0);

    return { ascendancy, notables, small, smallTotal };
  }, [frontier, snapshot.allocated_passives, lang, englishNames, query, t.passives.ascendancy]);

  const totalAllocated = Object.keys(snapshot.allocated_passives).length;
  const jewelSockets = frontier?.jewel_sockets ?? [];
  const showAsc = (filter === 'all' || filter === 'ascendancy') && structured.ascendancy.length > 0;
  const showNotables = (filter === 'all' || filter === 'notables') && structured.notables.length > 0;
  const showSmall = (filter === 'all' || filter === 'small') && structured.small.length > 0;
  const hasVisible = showAsc || showNotables || showSmall;

  return (
    <div className="passives-screen">
      {/* Top: Interactive Multi-Option Real-Graph Next Passives */}
      <section className="passives-ribbon-panel" aria-label={t.passives.nextUp}>
        <div className="folio-subhead">
          <div className="folio-subhead-left">
            <GiCompass size={15} className="gold-icon" aria-hidden="true" />
            <span className="folio-kicker">{t.passives.nextUp}</span>
            {frontier && (
              <span className="rpg-chip chip-ok">
                {frontier.matched_in_graph}/{frontier.allocated_total} GGG
              </span>
            )}
            {frontier && (
              <span className={`rpg-chip ${unspentPoints > 0 ? 'chip-ok' : ''}`}>
                {unspentPoints > 0
                  ? `${unspentPoints} ${t.passives.unspentPoints}`
                  : snapshot.character.level != null
                    ? `${t.passives.nextPointLvl} ${snapshot.character.level + 1}`
                    : `0 ${t.passives.unspentPoints}`}
              </span>
            )}
            {frontier?.ascendancy_name && (
              <span className="rpg-chip chip-gold">{frontier.ascendancy_name}</span>
            )}
          </div>

          <div className="folio-subhead-right">
            <button
              type="button"
              className="btn-rpg btn-sm"
              disabled={aiBusy || busy || totalAllocated === 0}
              onClick={onReanalyzePassives}
            >
              <RefreshCw size={12} className={aiBusy ? 'spin-icon' : ''} aria-hidden="true" />
              <span>{aiBusy ? t.passives.reanalyzing : t.passives.reanalyzeBtn}</span>
            </button>
            {!ledger?.setup_completed && (
              <button type="button" className="btn-rpg btn-gold btn-sm" onClick={onOpenStrategist}>
                <span>{t.passives.openStrategist}</span>
              </button>
            )}
          </div>
        </div>

        {nextOptions.length > 0 && (
          <div className="roadmap-ribbon">
            {nextOptions.map((node, idx) => {
              const label = displayPassiveName(node, lang, englishNames);
              const statLine = node.stats && node.stats.length > 0 ? node.stats[0] : null;
              const isAsc = node.kind === 'ascendancy';
              const isDirect = node.hop_cost === 1;
              const steps = node.path_steps ?? [];
              const firstStep = steps.length > 0 ? steps[0] : null;
              const kindBadge = isAsc
                ? t.passives.ascTrialBadge
                : node.kind === 'keystone'
                  ? 'KEYSTONE'
                  : node.kind === 'jewel'
                    ? lang === 'en'
                      ? 'JEWEL'
                      : 'JOIA'
                    : null;
              return (
                <article
                  key={node.id}
                  className={`ribbon-node is-interactive ${isAsc ? 'is-asc' : ''} ${isDirect && !isAsc ? 'is-direct-1pt' : ''}`}
                  title={node.stats?.join(' · ') || node.reason}
                >
                  <div className="ribbon-node-top">
                    <PassiveNodeIcon
                      isAscendancy={isAsc}
                      completed={false}
                      index={idx + 1}
                    />
                    <div className="ribbon-node-head-meta">
                      <span className="ribbon-node-name">{label}</span>
                      <div className="ribbon-node-badges">
                        {isDirect && !isAsc ? (
                          <span className="rpg-chip chip-ok">{t.passives.directNow}</span>
                        ) : node.hop_cost != null ? (
                          <span className="rpg-chip chip-gold">
                            {node.hop_cost} {t.passives.ptsAway}
                          </span>
                        ) : null}
                        {kindBadge && <span className="rpg-chip">{kindBadge}</span>}
                      </div>
                    </div>
                  </div>
                  {steps.length > 1 && firstStep && (
                    <div className="ribbon-node-path" title={steps.join(' → ')}>
                      <span className="ribbon-path-kicker">{t.passives.firstClick}:</span>{' '}
                      <span className="ribbon-path-step">{firstStep}</span>
                      {steps.length === 2 ? ` → ${label}` : ` → … → ${label}`}
                    </div>
                  )}
                  <div className="ribbon-node-reason">{node.reason || statLine}</div>
                  {statLine && node.reason && node.reason !== statLine && (
                    <div className="ribbon-node-stat">{statLine}</div>
                  )}
                  <button
                    type="button"
                    className="btn-rpg btn-gold btn-xs ribbon-choose-btn"
                    disabled={aiBusy || busy}
                    onClick={() => onChoosePassive(node.id)}
                  >
                    <Check size={12} strokeWidth={2.5} aria-hidden="true" />
                    <span>{t.passives.chooseNext}</span>
                  </button>
                </article>
              );
            })}
          </div>
        )}

        {adjacentOneHop.length > 0 && (
          <div className="adjacent-1hop-strip" aria-label={t.passives.connectedNowTitle}>
            <span className="adjacent-1hop-kicker">{t.passives.connectedNowTitle}:</span>
            <div className="adjacent-1hop-pills">
              {adjacentOneHop.map((n) => (
                <button
                  key={n.node_id}
                  type="button"
                  className={`adjacent-1hop-chip ${n.kind === 'keystone' || n.kind === 'notable' ? 'is-major' : ''}`}
                  disabled={aiBusy || busy}
                  onClick={() => onChoosePassive(n.node_id)}
                  title={n.stats.join(' · ') || n.name_en}
                >
                  <span>{n.name_en}</span>
                </button>
              ))}
            </div>
          </div>
        )}
      </section>

      {/* Toolbar: Search + Tier Filter + Export .build */}
      <div className="passives-bar">
        <div className="search-box">
          <Search size={14} strokeWidth={1.75} className="search-glyph" aria-hidden="true" />
          <input
            type="search"
            className="rpg-input has-icon"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t.passives.search}
            aria-label={t.passives.search}
          />
        </div>

        <div className="seg-pill" role="group" aria-label="Passive Tier Filter">
          <button
            type="button"
            className={filter === 'all' ? 'is-active' : ''}
            onClick={() => setFilter('all')}
          >
            {t.passives.all} ({totalAllocated})
          </button>
          <button
            type="button"
            className={filter === 'ascendancy' ? 'is-active' : ''}
            onClick={() => setFilter('ascendancy')}
          >
            {t.passives.ascendancy} ({structured.ascendancy.length})
          </button>
          <button
            type="button"
            className={filter === 'notables' ? 'is-active' : ''}
            onClick={() => setFilter('notables')}
          >
            {lang === 'en' ? 'Notables' : 'Notáveis'} ({structured.notables.length})
          </button>
          <button
            type="button"
            className={filter === 'small' ? 'is-active' : ''}
            onClick={() => setFilter('small')}
          >
            {lang === 'en' ? 'Minor' : 'Menores'} ({structured.smallTotal})
          </button>
        </div>

        <div className="passives-bar-right">
          <span className="rpg-chip">
            +{snapshot.character.quest_passive_rewards} {t.passives.quest}
          </span>
          <span className="rpg-chip">
            {snapshot.character.respec_unallocations} {t.passives.respecs}
          </span>
          <button
            type="button"
            className="btn-rpg btn-gold btn-sm"
            disabled={busy || totalAllocated === 0}
            onClick={onExportBuild}
          >
            <Download size={14} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.passives.exportBuild}</span>
          </button>
        </div>
      </div>

      {/* Tiered Constellation Breakdown + Allocated Jewel Sockets */}
      <div className="passives-grid-scroll">
        {totalAllocated === 0 ? (
          <div className="drawer-empty">{t.passives.empty}</div>
        ) : !hasVisible ? (
          <div className="drawer-empty">{t.passives.noMatches}</div>
        ) : (
          <div className="passive-tiers-stack">
            {jewelSockets.length > 0 && (
              <section className="passive-tier-group" aria-label={t.passives.jewelSockets}>
                <div className="folio-kicker">
                  {t.passives.jewelSockets} · {jewelSockets.length}
                </div>
                <div className="jewel-sockets-grid">
                  {jewelSockets.map((js, idx) => (
                    <div key={js.node_id} className="jsocket-card">
                      <span className="pnode-icon is-jewel" aria-hidden="true">
                        <GiCrystalCluster size={14} />
                      </span>
                      <div className="jsocket-body">
                        <div className="pnode-name">
                          {js.socketed_jewel
                            ? displayGameName(js.socketed_jewel.name, englishNames)
                            : `${t.passives.emptySocket} (#${idx + 1})`}
                        </div>
                        <div className="pnode-kind">
                          {js.socketed_jewel
                            ? js.socketed_jewel.explicits.slice(0, 2).join(' · ')
                            : js.node_id}
                        </div>
                      </div>
                      <button
                        type="button"
                        className="btn-rpg btn-xs"
                        onClick={() => onPasteJewel(js.node_id)}
                      >
                        <ClipboardPaste size={11} strokeWidth={2} aria-hidden="true" />
                        <span>{t.passives.socketJewelBtn}</span>
                      </button>
                    </div>
                  ))}
                </div>
              </section>
            )}

            {showAsc && (
              <section className="passive-tier-group" aria-label={t.passives.ascendancy}>
                <div className="folio-kicker">
                  {t.passives.ascendancy} · {structured.ascendancy.length}
                </div>
                <div className="passives-node-grid">
                  {structured.ascendancy.map((node) => (
                    <div
                      key={node.id}
                      className="pnode-card is-asc"
                      title={node.stats.join(' · ')}
                    >
                      <span className="pnode-icon is-asc" aria-hidden="true">
                        <GiCrown size={15} />
                      </span>
                      <div className="pnode-text">
                        <div className="pnode-name">{node.name}</div>
                        <div className="pnode-kind">
                          {node.stats[0] ? node.stats[0] : node.kindLabel}
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              </section>
            )}

            {showNotables && (
              <section className="passive-tier-group" aria-label="Notables">
                <div className="folio-kicker">
                  {lang === 'en' ? 'Keystones, Notables & Jewels' : 'Keystones, Notáveis & Joias'} ·{' '}
                  {structured.notables.length}
                </div>
                <div className="passives-node-grid">
                  {structured.notables.map((node) => (
                    <div
                      key={node.id}
                      className={`pnode-card ${node.tier === 'jewel' ? 'is-jewel' : 'is-notable'}`}
                      title={node.stats.join(' · ')}
                    >
                      <span
                        className={`pnode-icon ${node.tier === 'jewel' ? 'is-jewel' : 'is-notable'}`}
                        aria-hidden="true"
                      >
                        {node.tier === 'jewel' ? (
                          <GiCrystalCluster size={14} />
                        ) : (
                          <GiBeveledStar size={14} />
                        )}
                      </span>
                      <div className="pnode-text">
                        <div className="pnode-name">{node.name}</div>
                        <div className="pnode-kind">
                          {node.stats[0] ? node.stats[0] : node.kindLabel}
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              </section>
            )}

            {showSmall && (
              <section className="passive-tier-group" aria-label="Small & Attribute Nodes">
                <div className="folio-kicker">
                  {lang === 'en' ? 'Minor Nodes & Attributes' : 'Nós Menores & Atributos'} ·{' '}
                  {structured.smallTotal}
                </div>
                <div className="small-nodes-pills">
                  {structured.small.map((entry) => (
                    <span key={entry.key} className="small-node-chip">
                      <GiBranchArrow size={12} className="small-node-glyph" aria-hidden="true" />
                      <span className="small-node-label">{entry.name}</span>
                      <span className="small-node-count">×{entry.count}</span>
                    </span>
                  ))}
                </div>
              </section>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
