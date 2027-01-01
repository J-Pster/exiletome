import { useMemo, useState } from 'react';
import { Download, Search } from 'lucide-react';
import { COPY } from '../i18n';
import { CharacterLedger, Language, LiveCharacterSnapshot, PassiveNodeEntry } from '../types';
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
  snapshot: LiveCharacterSnapshot;
  ledger: CharacterLedger | null;
  busy: boolean;
  onExportBuild: () => void;
  onToggleRoadmapPassive: (id: string) => void;
  onOpenStrategist: () => void;
}

/** Strips PoE 2 `[English|Português]` dual-token markup so raw brackets never leak to UI. */
function cleanPassiveName(rawName: string, id: string, lang: Language): string {
  const cleaned = rawName
    .replace(/\[([^|\]]+)\|([^\]]+)\]/g, (_m, en, pt) => (lang === 'en' ? en : pt))
    .trim();

  const lower = cleaned.toLowerCase();
  const idLower = id.toLowerCase();
  if (lower === 'atributo' || lower === 'attribute') {
    if (idLower.includes('intelligence')) return lang === 'en' ? 'Intelligence' : 'Inteligência';
    if (idLower.includes('strength')) return lang === 'en' ? 'Strength' : 'Força';
    if (idLower.includes('dexterity')) return lang === 'en' ? 'Dexterity' : 'Destreza';
  }
  return cleaned;
}

type NodeTier = 'ascendancy' | 'jewel' | 'notable' | 'small';

const SMALL_PATTERNS = [
  'atributo',
  'attribute',
  'inteligência',
  'intelligence',
  'força',
  'strength',
  'destreza',
  'dexterity',
  'dano físico',
  'physical damage',
  'dano de habilidade de planta',
  'plant skill damage',
  'área de ataque',
  'attack area',
  'dano corpo a corpo',
  'melee damage',
  'duração aumentada',
  'increased duration',
  'dano de ataque e dano de feitiço',
];

function classifyNode(node: PassiveNodeEntry, cleanName: string, occurrences: number): NodeTier {
  if (node.is_ascendancy) return 'ascendancy';
  const idLow = node.id.toLowerCase();
  const nameLow = cleanName.toLowerCase();
  if (idLow.includes('jewel_slot') || nameLow.includes('encaixe de joia') || nameLow.includes('jewel socket')) {
    return 'jewel';
  }
  if (idLow.includes('notable') || idLow.includes('keystone')) {
    return 'notable';
  }
  if (
    occurrences > 1 ||
    SMALL_PATTERNS.some((pat) => nameLow === pat || nameLow.startsWith(pat)) ||
    /^(attributes|intelligence|strength|dexterity|physical|area_attacks|duration|melee|placeholder)\d/i.test(node.id)
  ) {
    // Distinguish genuine named notables whose internal ID is numbered (e.g. "Enraizado na Terra", "Voltar à Natureza")
    const looksGeneric =
      occurrences > 1 ||
      SMALL_PATTERNS.some((pat) => nameLow === pat || nameLow.startsWith(pat));
    return looksGeneric ? 'small' : 'notable';
  }
  return 'notable';
}

interface AggregatedSmall {
  key: string;
  name: string;
  count: number;
  ids: string[];
}

/**
 * Zero-Scroll RPG Passive Constellation View.
 * Cleanly separates Ascendancy -> Notables & Jewels -> Aggregated Small/Attribute nodes (×N chips)
 * with sanitized PoE 2 localization and zero raw graph IDs.
 */
export function PassivesView({
  lang,
  snapshot,
  ledger,
  busy,
  onExportBuild,
  onToggleRoadmapPassive,
  onOpenStrategist,
}: PassivesViewProps) {
  const t = COPY[lang];
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<PassiveFilter>('all');

  const allNodes = useMemo(() => {
    const logNodes = Object.values(snapshot.allocated_passives);
    const oauthHashes = snapshot.oauth_passive_hashes ?? [];
    return logNodes.length > 0
      ? logNodes
      : oauthHashes.map((hash) => ({
          id: String(hash),
          name: `Node #${hash}`,
          is_ascendancy: false,
          allocated_at: null,
        }));
  }, [snapshot.allocated_passives, snapshot.oauth_passive_hashes]);

  const structured = useMemo(() => {
    const counts = new Map<string, number>();
    const prepared = allNodes.map((node) => {
      const cleanName = cleanPassiveName(node.name, node.id, lang);
      counts.set(cleanName.toLowerCase(), (counts.get(cleanName.toLowerCase()) ?? 0) + 1);
      return { node, cleanName };
    });

    const q = query.trim().toLowerCase();
    const ascendancy: Array<{ node: PassiveNodeEntry; cleanName: string; kindLabel: string }> = [];
    const notables: Array<{ node: PassiveNodeEntry; cleanName: string; tier: 'notable' | 'jewel'; kindLabel: string }> = [];
    const smallMap = new Map<string, AggregatedSmall>();

    for (const { node, cleanName } of prepared) {
      if (q && !cleanName.toLowerCase().includes(q)) continue;
      const tier = classifyNode(node, cleanName, counts.get(cleanName.toLowerCase()) ?? 1);

      if (tier === 'ascendancy') {
        const isNotableAsc = node.id.toLowerCase().includes('notable');
        ascendancy.push({
          node,
          cleanName,
          kindLabel:
            lang === 'en'
              ? isNotableAsc
                ? 'Ascendancy · Notable'
                : 'Ascendancy · Minor'
              : isNotableAsc
                ? 'Ascensão · Notável'
                : 'Ascensão · Menor',
        });
      } else if (tier === 'notable' || tier === 'jewel') {
        notables.push({
          node,
          cleanName,
          tier,
          kindLabel:
            tier === 'jewel'
              ? lang === 'en'
                ? 'Jewel Socket'
                : 'Encaixe de Joia'
              : lang === 'en'
                ? 'Notable Passive'
                : 'Passiva Notável',
        });
      } else {
        const key = cleanName.toLowerCase();
        const existing = smallMap.get(key);
        if (existing) {
          existing.count += 1;
          existing.ids.push(node.id);
        } else {
          smallMap.set(key, { key, name: cleanName, count: 1, ids: [node.id] });
        }
      }
    }

    ascendancy.sort((a, b) => Number(b.node.id.toLowerCase().includes('notable')) - Number(a.node.id.toLowerCase().includes('notable')));
    notables.sort((a, b) => a.cleanName.localeCompare(b.cleanName));
    const small = Array.from(smallMap.values()).sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));
    const smallTotal = small.reduce((acc, s) => acc + s.count, 0);

    return { ascendancy, notables, small, smallTotal };
  }, [allNodes, lang, query]);

  const roadmap = ledger?.passive_roadmap ?? [];
  const showAsc = (filter === 'all' || filter === 'ascendancy') && structured.ascendancy.length > 0;
  const showNotables = (filter === 'all' || filter === 'notables') && structured.notables.length > 0;
  const showSmall = (filter === 'all' || filter === 'small') && structured.small.length > 0;
  const hasVisible = showAsc || showNotables || showSmall;

  return (
    <div className="passives-screen">
      {/* Top: AI Next-Up Constellation Ribbon */}
      <section className="passives-ribbon-panel" aria-label={t.passives.nextUp}>
        <div className="folio-subhead">
          <div className="folio-subhead-left">
            <GiCompass size={15} className="gold-icon" aria-hidden="true" />
            <span className="folio-kicker">{t.passives.nextUp}</span>
            {roadmap.length > 0 && (
              <span className="folio-counter">
                {roadmap.filter((r) => r.completed).length}/{roadmap.length}
              </span>
            )}
          </div>
          {roadmap.length === 0 && (
            <button type="button" className="btn-rpg btn-gold btn-sm" onClick={onOpenStrategist}>
              <span>{t.passives.openStrategist}</span>
            </button>
          )}
        </div>

        {roadmap.length > 0 && (
          <div className="roadmap-ribbon">
            {roadmap.map((node, idx) => {
              const label =
                lang === 'pt-BR' ? node.name_pt || node.name_en : node.name_en || node.name_pt;
              return (
                <button
                  key={node.id}
                  type="button"
                  className={`ribbon-node ${node.completed ? 'is-done' : ''} ${node.kind === 'ascendancy' ? 'is-asc' : ''}`}
                  onClick={() => onToggleRoadmapPassive(node.id)}
                  title={node.reason}
                >
                  <PassiveNodeIcon
                    isAscendancy={node.kind === 'ascendancy'}
                    completed={node.completed}
                    index={idx + 1}
                  />
                  <div className="ribbon-node-text">
                    <span className="ribbon-node-name">{label}</span>
                    <span className="ribbon-node-reason">{node.reason}</span>
                  </div>
                </button>
              );
            })}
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
            {t.passives.all} ({allNodes.length})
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
            {lang === 'en' ? 'Travel & Stats' : 'Menores'} ({structured.smallTotal})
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
            disabled={busy || allNodes.length === 0}
            onClick={onExportBuild}
          >
            <Download size={14} strokeWidth={1.75} aria-hidden="true" />
            <span>{t.passives.exportBuild}</span>
          </button>
        </div>
      </div>

      {/* Tiered Constellation Breakdown (Zero Raw Engine IDs, Zero Visual Noise Wall!) */}
      <div className="passives-grid-scroll">
        {allNodes.length === 0 ? (
          <div className="drawer-empty">{t.passives.empty}</div>
        ) : !hasVisible ? (
          <div className="drawer-empty">{t.passives.noMatches}</div>
        ) : (
          <div className="passive-tiers-stack">
            {showAsc && (
              <section className="passive-tier-group" aria-label={t.passives.ascendancy}>
                <div className="folio-kicker">
                  {t.passives.ascendancy} · {structured.ascendancy.length}
                </div>
                <div className="passives-node-grid">
                  {structured.ascendancy.map(({ node, cleanName, kindLabel }) => (
                    <div key={node.id} className="pnode-card is-asc">
                      <span className="pnode-icon is-asc" aria-hidden="true">
                        <GiCrown size={15} />
                      </span>
                      <div className="pnode-text">
                        <div className="pnode-name">{cleanName}</div>
                        <div className="pnode-kind">{kindLabel}</div>
                      </div>
                    </div>
                  ))}
                </div>
              </section>
            )}

            {showNotables && (
              <section className="passive-tier-group" aria-label="Notables">
                <div className="folio-kicker">
                  {lang === 'en' ? 'Notables & Jewel Sockets' : 'Notáveis & Encaixes de Joia'} ·{' '}
                  {structured.notables.length}
                </div>
                <div className="passives-node-grid">
                  {structured.notables.map(({ node, cleanName, tier, kindLabel }) => (
                    <div
                      key={node.id}
                      className={`pnode-card ${tier === 'jewel' ? 'is-jewel' : 'is-notable'}`}
                    >
                      <span
                        className={`pnode-icon ${tier === 'jewel' ? 'is-jewel' : 'is-notable'}`}
                        aria-hidden="true"
                      >
                        {tier === 'jewel' ? <GiCrystalCluster size={14} /> : <GiBeveledStar size={14} />}
                      </span>
                      <div className="pnode-text">
                        <div className="pnode-name">{cleanName}</div>
                        <div className="pnode-kind">{kindLabel}</div>
                      </div>
                    </div>
                  ))}
                </div>
              </section>
            )}

            {showSmall && (
              <section className="passive-tier-group" aria-label="Small & Attribute Nodes">
                <div className="folio-kicker">
                  {lang === 'en' ? 'Small Nodes & Attributes' : 'Nós Menores & Atributos'} ·{' '}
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
