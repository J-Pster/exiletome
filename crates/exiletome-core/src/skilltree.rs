use crate::ledger::PassiveRecommendation;
use crate::models::{EquippedItem, LiveCharacterSnapshot};
use crate::store::save_json_atomic;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, OnceLock};

const BUNDLED_SKILLTREE_JSON: &str = include_str!("../assets/poe2-skilltree-compact.json");
const GGG_SKILLTREE_EXPORT_URL: &str =
    "https://raw.githubusercontent.com/grindinggear/poe2-skilltree-export/master/data.json";
/// Hard proximity cap for recommended Main Tree passives (strictly connected within 1..=6 pts
/// from the player's actual allocated nodes — never across the skill tree!).
pub const MAX_NEXT_MAIN_HOPS: u32 = 6;
/// Hard proximity cap for recommended Ascendancy passives (strictly connected within 1..=4 pts).
pub const MAX_NEXT_ASC_HOPS: u32 = 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AscendancyMeta {
    pub name: String,
    pub class: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactSkillNode {
    /// Numeric PoE 2 node hash string (e.g. "34313")
    pub h: String,
    /// Exact PoE 2 `Client.txt` / GGPK passive skill id (e.g. "AscendancyDruid1Notable7", "physical62")
    pub id: String,
    /// Canonical English node name (PoE 2 markup already stripped)
    pub n: String,
    /// "keystone" | "notable" | "jewel" | "start" | "small"
    pub k: String,
    /// Clean English stat lines
    #[serde(default)]
    pub s: Vec<String>,
    /// Undirected neighbor hashes
    #[serde(default)]
    pub nb: Vec<String>,
    /// Ascendancy display name if this node belongs to an ascendancy sub-tree
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asc: Option<String>,
    /// True if this node is an Ascendancy Start root
    #[serde(default, skip_serializing_if = "is_false")]
    pub r#as: bool,
    /// Unlock constraint node hashes (e.g. ["5571"] = Oracle's "The Unseen Path")
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uc: Vec<String>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactSkillTreeFile {
    pub schema_version: u32,
    pub source: String,
    pub tree: String,
    #[serde(default)]
    pub ascendancies: BTreeMap<String, AscendancyMeta>,
    pub nodes: BTreeMap<String, CompactSkillNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillTreeStatus {
    pub source: String,
    pub tree_version: String,
    pub total_nodes: usize,
    pub notables_count: usize,
    pub keystones_count: usize,
    pub jewel_sockets_count: usize,
    pub using_disk_cache: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllocatedPassiveEnriched {
    pub id: String,
    pub hash: Option<String>,
    pub name_client: String,
    pub name_en: String,
    pub kind: String,
    pub is_ascendancy: bool,
    pub ascendancy: Option<String>,
    #[serde(default)]
    pub stats: Vec<String>,
    pub allocated_at: Option<String>,
    pub socketed_jewel: Option<EquippedItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllocatedJewelSocket {
    pub node_id: String,
    pub hash: String,
    pub name: String,
    pub socketed_jewel: Option<EquippedItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReachablePassiveNode {
    pub node_id: String,
    pub hash: String,
    pub name_en: String,
    /// "ascendancy" | "keystone" | "notable" | "jewel"
    pub kind: String,
    pub ascendancy: Option<String>,
    pub hop_cost: u32,
    #[serde(default)]
    pub path_ids: Vec<String>,
    #[serde(default)]
    pub path_names: Vec<String>,
    #[serde(default)]
    pub stats: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassiveFrontier {
    pub allocated_total: usize,
    #[serde(default)]
    pub main_allocated_count: usize,
    #[serde(default)]
    pub ascendancy_allocated_count: usize,
    #[serde(default)]
    pub estimated_unspent_points: u32,
    pub matched_in_graph: usize,
    pub ascendancy_name: Option<String>,
    pub unseen_path_unlocked: bool,
    #[serde(default)]
    pub allocated_enriched: Vec<AllocatedPassiveEnriched>,
    #[serde(default)]
    pub jewel_sockets: Vec<AllocatedJewelSocket>,
    /// All unallocated Main Tree nodes at EXACT distance = 1 hop (immediately clickable with 1 pt!).
    #[serde(default)]
    pub adjacent_1_hop_main: Vec<ReachablePassiveNode>,
    #[serde(default)]
    pub reachable_ascendancy: Vec<ReachablePassiveNode>,
    #[serde(default)]
    pub reachable_main: Vec<ReachablePassiveNode>,
}

pub struct SkillTreeGraph {
    pub source: String,
    pub tree_version: String,
    pub using_disk_cache: bool,
    nodes: Vec<CompactSkillNode>,
    by_hash: HashMap<String, usize>,
    by_id_lower: HashMap<String, usize>,
    by_name_norm: HashMap<String, Vec<usize>>,
    ascendancy_starts: HashMap<String, Vec<usize>>,
}

fn clean_poe_markup(input: &str) -> String {
    static PIPE_RE: OnceLock<Regex> = OnceLock::new();
    static SIMPLE_RE: OnceLock<Regex> = OnceLock::new();
    let pipe = PIPE_RE.get_or_init(|| Regex::new(r"\[[^|\]]+\|([^\]]+)\]").unwrap());
    let simple = SIMPLE_RE.get_or_init(|| Regex::new(r"\[([^\]]+)\]").unwrap());
    let pass1 = pipe.replace_all(input, "$1");
    simple.replace_all(&pass1, "$1").trim().to_string()
}

pub fn normalize_passive_key(input: &str) -> String {
    let cleaned = clean_poe_markup(input);
    cleaned
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Maps English or Brazilian Portuguese PoE 2 ascendancy names to GGG's canonical English `ascendancy` name.
pub fn resolve_canonical_ascendancy(raw: Option<&str>) -> Option<&'static str> {
    let norm = normalize_passive_key(raw?);
    if norm.is_empty() {
        return None;
    }
    match norm.as_str() {
        "oracle" | "oraculo" => Some("Oracle"),
        "shaman" | "xama" => Some("Shaman"),
        "infernalist" | "infernalista" => Some("Infernalist"),
        "blood mage" | "mago de sangue" | "feiticeira de sangue" | "bruxa de sangue" => {
            Some("Blood Mage")
        }
        "lich" => Some("Lich"),
        "abyssal lich" | "lich abissal" => Some("Abyssal Lich"),
        "deadeye" | "olho de aguia" | "atirador certeiro" => Some("Deadeye"),
        "pathfinder" | "desbravador" | "desbravadora" => Some("Pathfinder"),
        "stormweaver" | "tece tempestades" | "tecelao de tempestades" => Some("Stormweaver"),
        "chronomancer" | "cronomante" => Some("Chronomancer"),
        "titan" | "tita" => Some("Titan"),
        "warbringer" | "arauto da guerra" => Some("Warbringer"),
        "smith of kitava" | "ferreiro de kitava" => Some("Smith of Kitava"),
        "invoker" | "invocador" => Some("Invoker"),
        "acolyte of chayula" | "acolito de chayula" => Some("Acolyte of Chayula"),
        "witchhunter" | "cacador de bruxas" => Some("Witchhunter"),
        "gemling legionnaire" | "legionario de gemas" => Some("Gemling Legionnaire"),
        "tactician" | "tatico" => Some("Tactician"),
        "amazon" | "amazona" => Some("Amazon"),
        "ritualist" | "ritualista" => Some("Ritualist"),
        "disciple of varashta" | "discipulo de varashta" => Some("Disciple of Varashta"),
        _ => None,
    }
}

impl SkillTreeGraph {
    pub fn from_compact_file(file: CompactSkillTreeFile, using_disk_cache: bool) -> Self {
        let mut nodes = Vec::with_capacity(file.nodes.len());
        let mut by_hash = HashMap::with_capacity(file.nodes.len());
        let mut by_id_lower = HashMap::with_capacity(file.nodes.len());
        let mut by_name_norm: HashMap<String, Vec<usize>> = HashMap::new();
        let mut ascendancy_starts: HashMap<String, Vec<usize>> = HashMap::new();

        for (_, node) in file.nodes {
            let idx = nodes.len();
            by_hash.insert(node.h.clone(), idx);
            by_id_lower.insert(node.id.to_lowercase(), idx);
            let norm = normalize_passive_key(&node.n);
            if !norm.is_empty() {
                by_name_norm.entry(norm).or_default().push(idx);
            }
            if node.r#as {
                if let Some(ref asc) = node.asc {
                    ascendancy_starts
                        .entry(asc.to_lowercase())
                        .or_default()
                        .push(idx);
                }
            }
            nodes.push(node);
        }

        Self {
            source: file.source,
            tree_version: file.tree,
            using_disk_cache,
            nodes,
            by_hash,
            by_id_lower,
            by_name_norm,
            ascendancy_starts,
        }
    }

    pub fn load_bundled() -> Self {
        let parsed: CompactSkillTreeFile = serde_json::from_str(BUNDLED_SKILLTREE_JSON)
            .expect("bundled poe2-skilltree-compact.json must deserialize");
        Self::from_compact_file(parsed, false)
    }

    pub fn load_with_cache(cache_path: &Path) -> Arc<Self> {
        if cache_path.is_file() {
            if let Ok(raw) = std::fs::read_to_string(cache_path) {
                if let Ok(parsed) = serde_json::from_str::<CompactSkillTreeFile>(&raw) {
                    if !parsed.nodes.is_empty() {
                        return Arc::new(Self::from_compact_file(parsed, true));
                    }
                }
            }
        }
        Arc::new(Self::load_bundled())
    }

    pub fn status(&self) -> SkillTreeStatus {
        let mut notables_count = 0usize;
        let mut keystones_count = 0usize;
        let mut jewel_sockets_count = 0usize;
        for n in &self.nodes {
            match n.k.as_str() {
                "notable" => notables_count += 1,
                "keystone" => keystones_count += 1,
                "jewel" => jewel_sockets_count += 1,
                _ => {}
            }
        }
        SkillTreeStatus {
            source: self.source.clone(),
            tree_version: self.tree_version.clone(),
            total_nodes: self.nodes.len(),
            notables_count,
            keystones_count,
            jewel_sockets_count,
            using_disk_cache: self.using_disk_cache,
        }
    }

    pub fn get_by_id(&self, id: &str) -> Option<&CompactSkillNode> {
        self.by_id_lower
            .get(&id.trim().to_lowercase())
            .map(|&idx| &self.nodes[idx])
    }

    pub fn get_by_hash(&self, hash: &str) -> Option<&CompactSkillNode> {
        self.by_hash.get(hash.trim()).map(|&idx| &self.nodes[idx])
    }

    /// Resolves a node by exact `Client.txt` id, numeric hash, or normalized English name
    /// (preferring Notables/Keystones/Jewels/Ascendancies matching `preferred_asc` if multiple nodes share a name).
    pub fn resolve_node(
        &self,
        id_or_hash: &str,
        name_en: &str,
        preferred_asc: Option<&str>,
    ) -> Option<&CompactSkillNode> {
        let trimmed = id_or_hash.trim();
        if !trimmed.is_empty() {
            if let Some(n) = self.get_by_id(trimmed) {
                return Some(n);
            }
            if let Some(n) = self.get_by_hash(trimmed) {
                return Some(n);
            }
        }
        let norm = normalize_passive_key(name_en);
        if norm.is_empty() {
            return None;
        }
        let indices = self.by_name_norm.get(&norm)?;
        if indices.len() == 1 {
            return Some(&self.nodes[indices[0]]);
        }
        // Prefer matching ascendancy or notable/keystone/jewel over generic small nodes
        let mut best_idx = indices[0];
        let mut best_score = -1i32;
        for &idx in indices {
            let n = &self.nodes[idx];
            let mut score = match n.k.as_str() {
                "keystone" => 40,
                "notable" => 30,
                "jewel" => 25,
                _ => 5,
            };
            if let (Some(pref), Some(asc)) = (preferred_asc, n.asc.as_deref()) {
                if asc.eq_ignore_ascii_case(pref) {
                    score += 50;
                }
            } else if n.asc.is_none() {
                score += 10;
            }
            if score > best_score {
                best_score = score;
                best_idx = idx;
            }
        }
        Some(&self.nodes[best_idx])
    }

    fn resolve_ascendancy_for_snapshot(&self, snapshot: &LiveCharacterSnapshot) -> Option<String> {
        // 1. Prefer an allocated ascendancy node in Client.txt (100% authoritative!)
        for (pid, entry) in &snapshot.allocated_passives {
            if entry.is_ascendancy {
                if let Some(node) = self.get_by_id(pid) {
                    if let Some(ref asc) = node.asc {
                        return Some(asc.clone());
                    }
                }
            }
        }
        // 2. Fallback to character class_or_ascendancy name mapping (PT-BR or EN)
        resolve_canonical_ascendancy(snapshot.character.class_or_ascendancy.as_deref())
            .map(ToString::to_string)
    }

    /// Computes the exact graph frontier from the player's currently allocated passive nodes
    /// (plus any optional `extra_chosen_ids` simulated for planning).
    /// Respects PoE 2 `unlockConstraint` (e.g. Oracle's "The Unseen Path") and tracks allocated Jewel Sockets.
    pub fn compute_frontier(
        &self,
        snapshot: &LiveCharacterSnapshot,
        extra_chosen_ids: &[String],
        max_main_hops: u32,
        max_asc_hops: u32,
    ) -> PassiveFrontier {
        let ascendancy_name = self.resolve_ascendancy_for_snapshot(snapshot);
        let mut allocated_hashes: BTreeSet<String> = BTreeSet::new();
        let mut allocated_enriched: Vec<AllocatedPassiveEnriched> = Vec::new();
        let mut jewel_sockets: Vec<AllocatedJewelSocket> = Vec::new();

        for (pid, entry) in &snapshot.allocated_passives {
            if let Some(node) = self.get_by_id(pid) {
                allocated_hashes.insert(node.h.clone());
                let socketed = if node.k == "jewel" {
                    let j = snapshot.socketed_jewels.get(&node.id).cloned();
                    jewel_sockets.push(AllocatedJewelSocket {
                        node_id: node.id.clone(),
                        hash: node.h.clone(),
                        name: clean_poe_markup(&entry.name),
                        socketed_jewel: j.clone(),
                    });
                    j
                } else {
                    None
                };
                allocated_enriched.push(AllocatedPassiveEnriched {
                    id: node.id.clone(),
                    hash: Some(node.h.clone()),
                    name_client: clean_poe_markup(&entry.name),
                    name_en: node.n.clone(),
                    kind: node.k.clone(),
                    is_ascendancy: entry.is_ascendancy || node.asc.is_some(),
                    ascendancy: node.asc.clone(),
                    stats: node.s.clone(),
                    allocated_at: entry.allocated_at.clone(),
                    socketed_jewel: socketed,
                });
            } else {
                allocated_enriched.push(AllocatedPassiveEnriched {
                    id: pid.clone(),
                    hash: None,
                    name_client: clean_poe_markup(&entry.name),
                    name_en: clean_poe_markup(&entry.name),
                    kind: if pid.to_lowercase().contains("jewel") {
                        "jewel".to_string()
                    } else if entry.is_ascendancy {
                        "notable".to_string()
                    } else {
                        "small".to_string()
                    },
                    is_ascendancy: entry.is_ascendancy,
                    ascendancy: None,
                    stats: Vec::new(),
                    allocated_at: entry.allocated_at.clone(),
                    socketed_jewel: snapshot.socketed_jewels.get(pid).cloned(),
                });
            }
        }

        // Also seed OAuth numeric hashes if present
        for h in &snapshot.oauth_passive_hashes {
            let hs = h.to_string();
            if self.by_hash.contains_key(&hs) {
                allocated_hashes.insert(hs);
            }
        }

        // Seed any simulated/chosen roadmap ids when re-computing next frontier
        for cid in extra_chosen_ids {
            if let Some(node) = self.get_by_id(cid).or_else(|| self.get_by_hash(cid)) {
                allocated_hashes.insert(node.h.clone());
            }
        }

        let matched_in_graph = allocated_enriched
            .iter()
            .filter(|e| e.hash.is_some())
            .count();

        // Check if Oracle's "The Unseen Path" (hash 5571 / AscendancyDruid1Notable2) is unlocked
        let unseen_path_unlocked = self
            .get_by_id("AscendancyDruid1Notable2")
            .is_some_and(|n| allocated_hashes.contains(&n.h));

        // Seed BFS roots: all allocated nodes + player's Ascendancy Start root (if ascendancy known)
        let mut dist: HashMap<String, u32> = HashMap::new();
        let mut parent: HashMap<String, String> = HashMap::new();
        let mut q: VecDeque<String> = VecDeque::new();

        for h in &allocated_hashes {
            dist.insert(h.clone(), 0);
            q.push_back(h.clone());
        }

        if let Some(ref asc_name) = ascendancy_name {
            if let Some(start_indices) = self.ascendancy_starts.get(&asc_name.to_lowercase()) {
                for &idx in start_indices {
                    let h = &self.nodes[idx].h;
                    if !dist.contains_key(h) {
                        dist.insert(h.clone(), 0);
                        q.push_back(h.clone());
                    }
                }
            }
        }

        let max_depth = max_main_hops.max(max_asc_hops);
        while let Some(cur_h) = q.pop_front() {
            let cur_d = *dist.get(&cur_h).unwrap_or(&0);
            if cur_d >= max_depth {
                continue;
            }
            let Some(&cur_idx) = self.by_hash.get(&cur_h) else {
                continue;
            };
            let cur_node = &self.nodes[cur_idx];
            let cur_limit = if cur_node.asc.is_some() {
                max_asc_hops
            } else {
                max_main_hops
            };
            if cur_d >= cur_limit {
                continue;
            }

            for nb_h in &cur_node.nb {
                if dist.contains_key(nb_h) {
                    continue;
                }
                let Some(&nb_idx) = self.by_hash.get(nb_h) else {
                    continue;
                };
                let nb_node = &self.nodes[nb_idx];

                // Keep main tree and ascendancy tree traversals separate
                if cur_node.asc != nb_node.asc {
                    continue;
                }
                // Enforce PoE 2 unlock constraints (e.g. Oracle "The Unseen Path" hidden nodes!)
                if !nb_node.uc.is_empty()
                    && !nb_node.uc.iter().all(|req| allocated_hashes.contains(req))
                {
                    continue;
                }
                // Never traverse through another class's start node
                if nb_node.k == "start" && !nb_node.r#as {
                    continue;
                }

                dist.insert(nb_h.clone(), cur_d + 1);
                parent.insert(nb_h.clone(), cur_h.clone());
                q.push_back(nb_h.clone());
            }
        }

        let reconstruct_path = |target_h: &str| -> (Vec<String>, Vec<String>) {
            let mut ids = Vec::new();
            let mut names = Vec::new();
            let mut cur = target_h.to_string();
            let mut guard = 0usize;
            while let Some(prev) = parent.get(&cur) {
                if let Some(n) = self.get_by_hash(&cur) {
                    ids.push(n.id.clone());
                    names.push(n.n.clone());
                }
                cur = prev.clone();
                guard += 1;
                if guard > 32 {
                    break;
                }
            }
            ids.reverse();
            names.reverse();
            (ids, names)
        };

        let mut adjacent_1_hop_main = Vec::new();
        let mut reachable_main = Vec::new();
        let mut reachable_ascendancy = Vec::new();

        for (h, d) in &dist {
            if *d == 0 || allocated_hashes.contains(h) {
                continue;
            }
            let Some(node) = self.get_by_hash(h) else {
                continue;
            };
            // Track EVERY 1-hop connected Main Tree neighbor (including small/travel nodes!)
            // so the player & AI always see the exact nodes clickable RIGHT NOW with 1 point.
            if *d == 1 && node.asc.is_none() && node.k != "start" {
                let (path_ids, path_names) = reconstruct_path(h);
                adjacent_1_hop_main.push(ReachablePassiveNode {
                    node_id: node.id.clone(),
                    hash: node.h.clone(),
                    name_en: node.n.clone(),
                    kind: node.k.clone(),
                    ascendancy: None,
                    hop_cost: 1,
                    path_ids,
                    path_names,
                    stats: node.s.clone(),
                });
            }
            if !matches!(node.k.as_str(), "notable" | "keystone" | "jewel") {
                continue;
            }
            let (path_ids, path_names) = reconstruct_path(h);
            if let Some(ref asc) = node.asc {
                reachable_ascendancy.push(ReachablePassiveNode {
                    node_id: node.id.clone(),
                    hash: node.h.clone(),
                    name_en: node.n.clone(),
                    kind: "ascendancy".to_string(),
                    ascendancy: Some(asc.clone()),
                    hop_cost: *d,
                    path_ids,
                    path_names,
                    stats: node.s.clone(),
                });
            } else {
                reachable_main.push(ReachablePassiveNode {
                    node_id: node.id.clone(),
                    hash: node.h.clone(),
                    name_en: node.n.clone(),
                    kind: node.k.clone(),
                    ascendancy: None,
                    hop_cost: *d,
                    path_ids,
                    path_names,
                    stats: node.s.clone(),
                });
            }
        }

        let kind_rank = |k: &str| match k {
            "keystone" => 0u8,
            "notable" => 1,
            "jewel" => 2,
            _ => 3,
        };
        adjacent_1_hop_main.sort_by(|a, b| {
            kind_rank(&a.kind)
                .cmp(&kind_rank(&b.kind))
                .then_with(|| a.name_en.cmp(&b.name_en))
        });
        reachable_ascendancy.sort_by(|a, b| {
            a.hop_cost
                .cmp(&b.hop_cost)
                .then_with(|| a.name_en.cmp(&b.name_en))
        });
        reachable_main.sort_by(|a, b| {
            a.hop_cost
                .cmp(&b.hop_cost)
                .then_with(|| kind_rank(&a.kind).cmp(&kind_rank(&b.kind)))
                .then_with(|| a.name_en.cmp(&b.name_en))
        });

        jewel_sockets.sort_by(|a, b| a.node_id.cmp(&b.node_id));

        let ascendancy_allocated_count = allocated_enriched
            .iter()
            .filter(|e| e.is_ascendancy)
            .count();
        let main_allocated_count = allocated_enriched
            .len()
            .saturating_sub(ascendancy_allocated_count);
        let estimated_unspent_points = snapshot
            .character
            .level
            .map(|lvl| {
                let earned = lvl
                    .saturating_sub(1)
                    .saturating_add(snapshot.character.quest_passive_rewards);
                earned.saturating_sub(main_allocated_count as u32)
            })
            .unwrap_or(0);

        PassiveFrontier {
            allocated_total: snapshot.allocated_passives.len(),
            main_allocated_count,
            ascendancy_allocated_count,
            estimated_unspent_points,
            matched_in_graph,
            ascendancy_name,
            unseen_path_unlocked,
            allocated_enriched,
            jewel_sockets,
            adjacent_1_hop_main,
            reachable_ascendancy,
            reachable_main,
        }
    }

    /// Checks whether any active (uncompleted) roadmap entry needs graph cleanup/enrichment:
    /// unresolvable legacy node, wrong/pre-ascendancy ascendancy node, unmet `unlockConstraint`,
    /// already-allocated/planned duplicate, disconnected/too-far node (`> MAX_NEXT_MAIN_HOPS`
    /// or `hop_cost: None` when the character has allocated passives), missing `path_steps`/`path_ids`,
    /// or un-canonicalized legacy metadata.
    pub fn roadmap_needs_cleanup(
        &self,
        roadmap: &[PassiveRecommendation],
        snapshot: &LiveCharacterSnapshot,
        extra_chosen_ids: &[String],
    ) -> bool {
        let frontier = self.compute_frontier(
            snapshot,
            extra_chosen_ids,
            MAX_NEXT_MAIN_HOPS,
            MAX_NEXT_ASC_HOPS,
        );
        let preferred_asc = frontier.ascendancy_name.as_deref();
        let mut allocated_ids: HashSet<String> = snapshot
            .allocated_passives
            .keys()
            .map(|k| k.trim().to_lowercase())
            .collect();
        let mut allocated_hashes: HashSet<String> = HashSet::new();
        for pid in snapshot.allocated_passives.keys() {
            if let Some(n) = self.get_by_id(pid) {
                allocated_hashes.insert(n.h.clone());
                allocated_ids.insert(n.id.to_lowercase());
            }
        }
        for h in &snapshot.oauth_passive_hashes {
            let hs = h.to_string();
            if let Some(n) = self.get_by_hash(&hs) {
                allocated_hashes.insert(n.h.clone());
                allocated_ids.insert(n.id.to_lowercase());
            }
        }
        for cid in extra_chosen_ids {
            let trimmed = cid.trim();
            if trimmed.is_empty() {
                continue;
            }
            allocated_ids.insert(trimmed.to_lowercase());
            if let Some(n) = self
                .get_by_id(trimmed)
                .or_else(|| self.get_by_hash(trimmed))
            {
                allocated_ids.insert(n.id.to_lowercase());
                allocated_hashes.insert(n.h.clone());
            }
        }

        let has_allocated_main = allocated_hashes.iter().any(|h| {
            self.get_by_hash(h)
                .is_some_and(|n| n.asc.is_none() && n.k != "start")
        });
        let mut frontier_by_id: HashMap<String, &ReachablePassiveNode> = HashMap::new();
        for r in frontier
            .adjacent_1_hop_main
            .iter()
            .chain(frontier.reachable_ascendancy.iter())
            .chain(frontier.reachable_main.iter())
        {
            frontier_by_id.entry(r.node_id.to_lowercase()).or_insert(r);
        }

        let mut prev_sort_key: Option<(u8, u32)> = None;
        for r in roadmap {
            if r.completed {
                continue;
            }
            let Some(node) = self
                .resolve_node(&r.id, &r.name_en, preferred_asc)
                .or_else(|| self.resolve_node("", &r.name_pt, preferred_asc))
            else {
                return true;
            };
            if let Some(node_asc) = node.asc.as_deref() {
                let matches_char_asc =
                    preferred_asc.is_some_and(|char_asc| node_asc.eq_ignore_ascii_case(char_asc));
                if !matches_char_asc {
                    return true;
                }
            }
            if !node.uc.is_empty() && !node.uc.iter().all(|req| allocated_hashes.contains(req)) {
                return true;
            }
            let id_lower = node.id.to_lowercase();
            if allocated_ids.contains(&id_lower) || allocated_hashes.contains(&node.h) {
                return true;
            }
            let expected_kind = if node.asc.is_some() {
                "ascendancy"
            } else {
                node.k.as_str()
            };
            if r.kind != expected_kind {
                return true;
            }
            let reach = frontier_by_id.get(&id_lower).copied();
            let enforce_this = if node.asc.is_some() {
                preferred_asc.is_some()
            } else {
                has_allocated_main
            };
            if enforce_this {
                let Some(reach) = reach else {
                    return true;
                };
                if r.hop_cost != Some(reach.hop_cost)
                    || r.path_ids != reach.path_ids
                    || r.path_steps != reach.path_names
                {
                    return true;
                }
            } else if let Some(reach) = reach {
                if r.hop_cost != Some(reach.hop_cost)
                    || r.path_ids != reach.path_ids
                    || r.path_steps != reach.path_names
                {
                    return true;
                }
            }
            if r.id != node.id || (!node.s.is_empty() && r.stats.is_empty()) {
                return true;
            }
            let sort_key = (u8::from(r.kind == "ascendancy"), r.hop_cost.unwrap_or(99));
            if let Some(prev) = prev_sort_key {
                if sort_key < prev {
                    return true;
                }
            }
            prev_sort_key = Some(sort_key);
        }
        false
    }

    /// Validates AI-proposed passive recommendations against the REAL 4,999-node PoE 2 graph:
    /// - Drops any hallucinated node that does not exist in GGG's skill tree.
    /// - Drops any uncompleted node ALREADY allocated by the player or in `extra_chosen_ids`.
    /// - STRICTLY drops any uncompleted node NOT reachable within `MAX_NEXT_MAIN_HOPS` (6 pts)
    ///   or `MAX_NEXT_ASC_HOPS` (4 pts) from the player's actual allocated nodes (no more across-the-tree
    ///   recommendations!).
    /// - Enriches every valid recommendation with canonical `id`, real `name_en`, exact `hop_cost`,
    ///   `path_steps` (index 0 = exact 1-hop node to click next), `path_ids`, and real `stats`.
    /// - Sorts active options so closest connected Main Tree nodes (`1..=6` pts) come first and
    ///   Ascendancy Trial options never crowd out normal level-up points.
    pub fn validate_recommendations(
        &self,
        raw: Vec<PassiveRecommendation>,
        snapshot: &LiveCharacterSnapshot,
        extra_chosen_ids: &[String],
        fallback_fill_to: usize,
    ) -> Vec<PassiveRecommendation> {
        let frontier = self.compute_frontier(
            snapshot,
            extra_chosen_ids,
            MAX_NEXT_MAIN_HOPS,
            MAX_NEXT_ASC_HOPS,
        );
        let preferred_asc = frontier.ascendancy_name.as_deref();

        // Build lookup maps for already-allocated + OAuth + simulated chosen nodes and reachable nodes
        let mut allocated_ids: HashSet<String> = snapshot
            .allocated_passives
            .keys()
            .map(|k| k.trim().to_lowercase())
            .collect();
        let mut allocated_hashes: HashSet<String> = HashSet::new();
        for pid in snapshot.allocated_passives.keys() {
            if let Some(n) = self.get_by_id(pid) {
                allocated_hashes.insert(n.h.clone());
                allocated_ids.insert(n.id.to_lowercase());
            }
        }
        for h in &snapshot.oauth_passive_hashes {
            let hs = h.to_string();
            if let Some(n) = self.get_by_hash(&hs) {
                allocated_hashes.insert(n.h.clone());
                allocated_ids.insert(n.id.to_lowercase());
            }
        }
        for cid in extra_chosen_ids {
            let trimmed = cid.trim();
            if trimmed.is_empty() {
                continue;
            }
            allocated_ids.insert(trimmed.to_lowercase());
            if let Some(n) = self
                .get_by_id(trimmed)
                .or_else(|| self.get_by_hash(trimmed))
            {
                allocated_ids.insert(n.id.to_lowercase());
                allocated_hashes.insert(n.h.clone());
            }
        }

        let has_allocated_main = allocated_hashes.iter().any(|h| {
            self.get_by_hash(h)
                .is_some_and(|n| n.asc.is_none() && n.k != "start")
        });
        let mut frontier_by_id: HashMap<String, &ReachablePassiveNode> = HashMap::new();
        for r in frontier
            .adjacent_1_hop_main
            .iter()
            .chain(frontier.reachable_ascendancy.iter())
            .chain(frontier.reachable_main.iter())
        {
            frontier_by_id.entry(r.node_id.to_lowercase()).or_insert(r);
        }

        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut completed_recs: Vec<PassiveRecommendation> = Vec::new();
        let mut active_recs: Vec<PassiveRecommendation> = Vec::new();

        for mut rec in raw {
            let resolved = self
                .resolve_node(&rec.id, &rec.name_en, preferred_asc)
                .or_else(|| self.resolve_node("", &rec.name_pt, preferred_asc));

            // Preserve already-completed entries (manual toggles or reconciled allocations)
            if rec.completed {
                if let Some(node) = resolved {
                    let id_lower = node.id.to_lowercase();
                    if !seen_ids.insert(id_lower.clone()) {
                        continue;
                    }
                    let reach = frontier_by_id.get(&id_lower).copied();
                    rec.id = node.id.clone();
                    rec.name_en = node.n.clone();
                    if rec.name_pt.trim().is_empty() {
                        rec.name_pt = node.n.clone();
                    }
                    rec.kind = if node.asc.is_some() {
                        "ascendancy".to_string()
                    } else {
                        node.k.clone()
                    };
                    if allocated_ids.contains(&id_lower) || allocated_hashes.contains(&node.h) {
                        rec.hop_cost = None;
                        rec.path_steps = Vec::new();
                        rec.path_ids = Vec::new();
                    } else if let Some(r) = reach {
                        rec.hop_cost = Some(r.hop_cost);
                        rec.path_steps = r.path_names.clone();
                        rec.path_ids = r.path_ids.clone();
                    }
                    rec.stats = node.s.clone();
                } else {
                    let id_lower = rec.id.trim().to_lowercase();
                    if !id_lower.is_empty() && !seen_ids.insert(id_lower) {
                        continue;
                    }
                }
                completed_recs.push(rec);
                continue;
            }

            let Some(node) = resolved else {
                // Hallucinated / non-existent PoE 2 passive node — drop it!
                continue;
            };

            // Reject ascendancy nodes when pre-ascendancy (None) or belonging to a DIFFERENT ascendancy
            if let Some(node_asc) = node.asc.as_deref() {
                let matches_char_asc =
                    preferred_asc.is_some_and(|char_asc| node_asc.eq_ignore_ascii_case(char_asc));
                if !matches_char_asc {
                    continue;
                }
            }

            // Enforce unlockConstraint (respecting both allocated nodes and extra_chosen_ids!)
            if !node.uc.is_empty() && !node.uc.iter().all(|req| allocated_hashes.contains(req)) {
                continue;
            }

            let id_lower = node.id.to_lowercase();
            // Reject already-allocated or just-chosen nodes!
            if allocated_ids.contains(&id_lower) || allocated_hashes.contains(&node.h) {
                continue;
            }

            // HARD REACHABILITY GATE: when character passives are known, NEVER allow
            // disconnected or across-the-tree nodes (> MAX_NEXT_MAIN_HOPS / MAX_NEXT_ASC_HOPS)!
            let reach = frontier_by_id.get(&id_lower).copied();
            let enforce_this = if node.asc.is_some() {
                preferred_asc.is_some()
            } else {
                has_allocated_main
            };
            if enforce_this && reach.is_none() {
                continue;
            }

            if !seen_ids.insert(id_lower.clone()) {
                continue;
            }

            rec.id = node.id.clone();
            rec.name_en = node.n.clone();
            if rec.name_pt.trim().is_empty() {
                rec.name_pt = node.n.clone();
            }
            rec.kind = if node.asc.is_some() {
                "ascendancy".to_string()
            } else {
                node.k.clone()
            };
            rec.completed = false;
            rec.hop_cost = reach.map(|r| r.hop_cost);
            rec.path_steps = reach.map(|r| r.path_names.clone()).unwrap_or_default();
            rec.path_ids = reach.map(|r| r.path_ids.clone()).unwrap_or_default();
            rec.stats = node.s.clone();
            active_recs.push(rec);
        }

        // Supplement with closest real Main Tree connected nodes FIRST (so level-up points always
        // have immediate 1..6 pt connected targets), then at most 1 nearby Ascendancy Trial option.
        let mut active_main_count = active_recs
            .iter()
            .filter(|r| r.kind != "ascendancy")
            .count();
        let target_main_min = fallback_fill_to
            .saturating_sub(1)
            .max(1)
            .min(fallback_fill_to);
        if active_main_count < target_main_min {
            for c in frontier.reachable_main.iter().take(12) {
                if active_main_count >= target_main_min {
                    break;
                }
                let cid_lower = c.node_id.to_lowercase();
                if allocated_ids.contains(&cid_lower)
                    || allocated_hashes.contains(&c.hash)
                    || !seen_ids.insert(cid_lower)
                {
                    continue;
                }
                let stat_summary = c
                    .stats
                    .iter()
                    .take(2)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" · ");
                active_recs.push(PassiveRecommendation {
                    id: c.node_id.clone(),
                    name_pt: c.name_en.clone(),
                    name_en: c.name_en.clone(),
                    kind: c.kind.clone(),
                    reason: if stat_summary.is_empty() {
                        format!("{} pts from your current tree", c.hop_cost)
                    } else {
                        stat_summary
                    },
                    priority: 0,
                    completed: false,
                    hop_cost: Some(c.hop_cost),
                    path_steps: c.path_names.clone(),
                    path_ids: c.path_ids.clone(),
                    stats: c.stats.clone(),
                });
                active_main_count += 1;
            }
        }

        if active_recs.len() < fallback_fill_to {
            for c in frontier
                .reachable_ascendancy
                .iter()
                .take(1)
                .chain(frontier.reachable_main.iter().take(12))
            {
                if active_recs.len() >= fallback_fill_to {
                    break;
                }
                let cid_lower = c.node_id.to_lowercase();
                if allocated_ids.contains(&cid_lower)
                    || allocated_hashes.contains(&c.hash)
                    || !seen_ids.insert(cid_lower)
                {
                    continue;
                }
                let stat_summary = c
                    .stats
                    .iter()
                    .take(2)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" · ");
                active_recs.push(PassiveRecommendation {
                    id: c.node_id.clone(),
                    name_pt: c.name_en.clone(),
                    name_en: c.name_en.clone(),
                    kind: c.kind.clone(),
                    reason: if stat_summary.is_empty() {
                        format!("{} pts from your current tree", c.hop_cost)
                    } else {
                        stat_summary
                    },
                    priority: 0,
                    completed: false,
                    hop_cost: Some(c.hop_cost),
                    path_steps: c.path_names.clone(),
                    path_ids: c.path_ids.clone(),
                    stats: c.stats.clone(),
                });
            }
        }

        // Order active options: Main Tree connected nodes FIRST (sorted closest-first by hop_cost),
        // then Ascendancy (Trial) options cleanly after them so normal level-up points always see
        // actionable Main Tree connected steps right at #1!
        active_recs.sort_by_key(|r| {
            let is_asc = u8::from(r.kind == "ascendancy");
            let hops = r.hop_cost.unwrap_or(99);
            (is_asc, hops)
        });

        let mut validated = Vec::with_capacity(completed_recs.len() + active_recs.len());
        for mut r in completed_recs {
            r.priority = (validated.len() + 1) as u32;
            validated.push(r);
        }
        for mut r in active_recs {
            r.priority = (validated.len() + 1) as u32;
            validated.push(r);
        }
        validated
    }
}

/// Fetches the latest official `grindinggear/poe2-skilltree-export/master/data.json`,
/// compacts it into ExileTome's ~840 KB graph format, and persists atomically to `cache_path`.
pub async fn refresh_skilltree_from_ggg(cache_path: &Path) -> Result<Arc<SkillTreeGraph>, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent("ExileTome/0.5")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(GGG_SKILLTREE_EXPORT_URL)
        .send()
        .await
        .map_err(|e| format!("Failed downloading official PoE 2 skill tree: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "GGG skilltree export returned HTTP {}",
            resp.status().as_u16()
        ));
    }
    let raw: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid skill tree JSON: {e}"))?;

    let compact = compact_raw_ggg_export(&raw)?;
    let compact_for_disk = compact.clone();
    let disk_path = cache_path.to_path_buf();
    tokio::task::spawn_blocking(move || save_json_atomic(&disk_path, &compact_for_disk, false))
        .await
        .map_err(|e| format!("Task join error: {e}"))?
        .map_err(|e| format!("Failed saving cached skill tree: {e}"))?;

    Ok(Arc::new(SkillTreeGraph::from_compact_file(compact, true)))
}

pub fn compact_raw_ggg_export(raw: &serde_json::Value) -> Result<CompactSkillTreeFile, String> {
    let nodes_obj = raw
        .get("nodes")
        .and_then(|v| v.as_object())
        .ok_or_else(|| "Skill tree JSON missing 'nodes' map".to_string())?;

    let mut ascendancies: BTreeMap<String, AscendancyMeta> = BTreeMap::new();
    if let Some(classes) = raw.get("classes").and_then(|v| v.as_array()) {
        for cls in classes {
            let cname = cls
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            if let Some(ascs) = cls.get("ascendancies").and_then(|v| v.as_array()) {
                for asc in ascs {
                    let aid = asc
                        .get("id")
                        .or_else(|| asc.get("internalId"))
                        .or_else(|| asc.get("name"))
                        .and_then(|v| v.as_str())
                        .unwrap_or_default();
                    let aname = asc.get("name").and_then(|v| v.as_str()).unwrap_or_default();
                    if !aid.is_empty() && !aname.is_empty() {
                        ascendancies.insert(
                            aid.to_string(),
                            AscendancyMeta {
                                name: aname.to_string(),
                                class: cname.clone(),
                            },
                        );
                    }
                }
            }
        }
    }

    let is_excluded = |n: &serde_json::Value| -> bool {
        n.get("isMastery")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    };

    // Build undirected adjacency map
    let mut adj: HashMap<String, HashSet<String>> = HashMap::new();
    for (hk, n) in nodes_obj {
        if hk == "root" || is_excluded(n) {
            continue;
        }
        let mut add_edge = |nb_s: String| {
            if nb_s == "root" {
                return;
            }
            if let Some(nb_val) = nodes_obj.get(&nb_s) {
                if !is_excluded(nb_val) {
                    adj.entry(hk.clone()).or_default().insert(nb_s.clone());
                    adj.entry(nb_s).or_default().insert(hk.clone());
                }
            }
        };

        for field in ["out", "in"] {
            if let Some(arr) = n.get(field).and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        add_edge(s.to_string());
                    } else if let Some(u) = item.as_u64() {
                        add_edge(u.to_string());
                    }
                }
            }
        }
        if let Some(arr) = n.get("connections").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(id_val) = item.get("id") {
                    if let Some(s) = id_val.as_str() {
                        add_edge(s.to_string());
                    } else if let Some(u) = id_val.as_u64() {
                        add_edge(u.to_string());
                    }
                } else if let Some(u) = item.as_u64() {
                    add_edge(u.to_string());
                }
            }
        }
    }

    let mut compact_nodes: BTreeMap<String, CompactSkillNode> = BTreeMap::new();
    for (hk, n) in nodes_obj {
        if hk == "root"
            || is_excluded(n)
            || n.get("isBlighted")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
        {
            continue;
        }
        let Some(nid) = n.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        let asc_id = n.get("ascendancyId").and_then(|v| v.as_str());
        let asc_name = n
            .get("ascendancyName")
            .and_then(|v| v.as_str())
            .map(ToString::to_string)
            .or_else(|| asc_id.and_then(|aid| ascendancies.get(aid).map(|m| m.name.clone())));

        let is_keystone = n
            .get("isKeystone")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let is_notable = n
            .get("isNotable")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let is_jewel = n
            .get("isJewelSocket")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
            || nid.starts_with("jewel_slot");
        let is_asc_start = n
            .get("isAscendancyStart")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let is_start = n.get("classStartIndex").is_some() || is_asc_start;

        let kind = if is_keystone {
            "keystone"
        } else if is_notable {
            "notable"
        } else if is_jewel {
            "jewel"
        } else if is_start {
            "start"
        } else {
            "small"
        };

        let stats = n
            .get("stats")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| s.as_str().map(clean_poe_markup))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        let uc = n
            .get("unlockConstraint")
            .and_then(|v| v.get("nodes"))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| {
                        x.as_u64()
                            .map(|u| u.to_string())
                            .or_else(|| x.as_str().map(ToString::to_string))
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        let mut nb: Vec<String> = adj
            .remove(hk)
            .map(|s| s.into_iter().collect())
            .unwrap_or_default();
        nb.sort();

        compact_nodes.insert(
            hk.clone(),
            CompactSkillNode {
                h: hk.clone(),
                id: nid.to_string(),
                n: clean_poe_markup(n.get("name").and_then(|v| v.as_str()).unwrap_or_default()),
                k: kind.to_string(),
                s: stats,
                nb,
                asc: asc_name,
                r#as: is_asc_start,
                uc,
            },
        );
    }

    if compact_nodes.is_empty() {
        return Err("Compacted GGG skill tree had 0 nodes".to_string());
    }

    Ok(CompactSkillTreeFile {
        schema_version: 1,
        source: "grindinggear/poe2-skilltree-export".to_string(),
        tree: raw
            .get("tree")
            .and_then(|v| v.as_str())
            .unwrap_or("Default")
            .to_string(),
        ascendancies,
        nodes: compact_nodes,
    })
}
