export type Language = 'en' | 'pt-BR';

export type GearSlot =
  | 'Weapon1'
  | 'Offhand1'
  | 'Weapon2'
  | 'Offhand2'
  | 'Helmet'
  | 'BodyArmour'
  | 'Gloves'
  | 'Boots'
  | 'Amulet'
  | 'Ring1'
  | 'Ring2'
  | 'Belt'
  | 'LifeFlask'
  | 'ManaFlask'
  | 'Charm'
  | 'Charm2'
  | 'Charm3'
  | 'Jewel'
  | 'Unknown';

export type ItemRarity =
  | 'Normal'
  | 'Magic'
  | 'Rare'
  | 'Unique'
  | 'Gem'
  | 'Currency'
  | 'Unknown';

export type DataSource =
  | 'ClientLog'
  | 'Clipboard'
  | 'ScreenVision'
  | 'GggOAuth'
  | 'BuildPlanner'
  | 'Unknown';

export type CaptureMode = 'equip' | 'evaluate' | 'stash';
export type OverlayMode = 'overlay' | 'dock';
export type StashDrawer = 'gear' | 'gems' | 'socketables' | 'currency';
export type StashAuditAction = 'equip_now' | 'keep_later' | 'craft_base' | 'sell_disenchant';
export type StashAlertKind =
  | 'level_unlocked'
  | 'empty_socket_rune'
  | 'ready_upgrade'
  | 'uncut_gem_ready';

export type AiProviderKind =
  | 'antigravity_cli'
  | 'gemini_api'
  | 'claude_cli'
  | 'anthropic_api'
  | 'codex_cli'
  | 'openai_api';

export type DropVerdict = 'UPGRADE' | 'CRAFT' | 'KEEP' | 'SELL';

export interface EquippedItem {
  slot: GearSlot;
  item_class: string;
  rarity: ItemRarity;
  name: string;
  base_type: string;
  item_level: number | null;
  quality: number | null;
  sockets: string | null;
  requirements: string[];
  implicits: string[];
  explicits: string[];
  runes_and_enchants: string[];
  raw_text: string | null;
  source: DataSource;
  captured_at: string;
}

export interface CapturedGem {
  id: string;
  name: string;
  kind: 'active' | 'support' | 'spirit' | 'uncut' | 'unknown' | string;
  item_class: string;
  level: number | null;
  quality: number | null;
  tags: string[];
  cost: string | null;
  cast_time: string | null;
  requirements: string[];
  mods: string[];
  raw_text: string | null;
  source: DataSource;
  captured_at: string;
}

export interface CapturedStashItem {
  id: string;
  category: string;
  slot: GearSlot;
  item_class: string;
  rarity: ItemRarity;
  name: string;
  base_type: string;
  item_level: number | null;
  quality: number | null;
  sockets: string | null;
  requirements: string[];
  implicits: string[];
  explicits: string[];
  runes_and_enchants: string[];
  raw_text: string | null;
  source: DataSource;
  captured_at: string;
}

export interface PassiveNodeEntry {
  id: string;
  name: string;
  is_ascendancy: boolean;
  allocated_at: string | null;
}

export interface GemLinkGroup {
  slot: string;
  active_gem: string;
  level: number | null;
  quality: number | null;
  enabled: boolean;
  supports: string[];
  source: DataSource;
}

export interface RecentEvent {
  timestamp: string;
  kind: string;
  message: string;
}

export interface LogSummary {
  character_name: string | null;
  class_or_ascendancy: string | null;
  level: number | null;
  current_area_code: string | null;
  current_scene_name: string | null;
  current_area_level: number | null;
  estimated_act: number | null;
  deaths: number;
  quest_passive_rewards: number;
  respec_unallocations: number;
  last_log_timestamp: string | null;
}

export interface LiveCharacterSnapshot {
  schema_version: number;
  updated_at: string;
  character: LogSummary;
  allocated_passives: Record<string, PassiveNodeEntry>;
  oauth_passive_hashes: number[];
  equipped_items: Record<string, EquippedItem>;
  socketed_jewels?: Record<string, EquippedItem>;
  skill_groups: GemLinkGroup[];
  captured_gems: CapturedGem[];
  recent_events: RecentEvent[];
  active_sources: DataSource[];
}

export interface DiscoveredPaths {
  client_log_path: string | null;
  build_planner_dir: string | null;
  snapshot_file_path: string;
  ledger_file_path: string;
  ai_config_path: string;
  eval_cache_path?: string;
  skilltree_cache_path?: string;
  os: string;
}

export interface PendingTriageItem {
  id: string;
  name: string;
  category: string;
  slot: string;
  started_at: string;
}

export interface GnomeBridgeStatus {
  is_gnome_wayland: boolean;
  installed: boolean;
  enabled: boolean;
  active: boolean;
  needs_relogin: boolean;
  extension_dir: string | null;
}

export interface SkillTreeStatus {
  source: string;
  tree_version: string;
  total_nodes: number;
  notables_count: number;
  keystones_count: number;
  jewel_sockets_count: number;
  using_disk_cache: boolean;
}

export interface AllocatedPassiveEnriched {
  id: string;
  hash: string | null;
  name_client: string;
  name_en: string;
  kind: 'keystone' | 'notable' | 'jewel' | 'start' | 'small' | string;
  is_ascendancy: boolean;
  ascendancy: string | null;
  stats: string[];
  allocated_at: string | null;
  socketed_jewel: EquippedItem | null;
}

export interface AllocatedJewelSocket {
  node_id: string;
  hash: string;
  name: string;
  socketed_jewel: EquippedItem | null;
}

export interface ReachablePassiveNode {
  node_id: string;
  hash: string;
  name_en: string;
  kind: 'ascendancy' | 'keystone' | 'notable' | 'jewel' | string;
  ascendancy: string | null;
  hop_cost: number;
  path_ids: string[];
  path_names: string[];
  stats: string[];
}

export interface PassiveFrontier {
  allocated_total: number;
  main_allocated_count?: number;
  ascendancy_allocated_count?: number;
  estimated_unspent_points?: number;
  matched_in_graph: number;
  ascendancy_name: string | null;
  unseen_path_unlocked: boolean;
  allocated_enriched: AllocatedPassiveEnriched[];
  jewel_sockets: AllocatedJewelSocket[];
  adjacent_1_hop_main?: ReachablePassiveNode[];
  reachable_ascendancy: ReachablePassiveNode[];
  reachable_main: ReachablePassiveNode[];
}

export interface PassiveFrontierResponse {
  tree: SkillTreeStatus;
  frontier: PassiveFrontier;
}

export interface OAuthConfigState {
  client_id: string | null;
  redirect_uri: string;
  has_access_token: boolean;
  scopes: string[];
  registration_email: string;
}

export interface RuntimeStatus {
  api_url: string;
  bind_mode: string;
  anti_ban_compliant: boolean;
  api_listening: boolean;
  api_error: string | null;
  paths: DiscoveredPaths;
  clipboard_watcher_enabled: boolean;
  capture_mode: CaptureMode;
  active_weapon_set?: 1 | 2;
  active_skill_group?: string | null;
  english_game_names?: boolean;
  log_watcher_active: boolean;
  overlay_open: boolean;
  overlay_mode: OverlayMode | string;
  second_screen_open: boolean;
  gamepad_connected: boolean;
  ai_configured: boolean;
  ai_provider_label: string | null;
  eval_cache_entries?: number;
  eval_cache_hits?: number;
  skilltree_nodes?: number;
  pending_triage?: PendingTriageItem[];
  gnome_bridge?: GnomeBridgeStatus;
  oauth: OAuthConfigState;
}

export interface CliDetectionInfo {
  installed: boolean;
  path: string | null;
}

export interface AiPublicStatus {
  provider: AiProviderKind;
  provider_label: string;
  model: string;
  triage_model?: string;
  default_model: string;
  response_language: string;
  english_game_names?: boolean;
  configured: boolean;
  has_gemini_key: boolean;
  has_anthropic_key: boolean;
  has_openai_key: boolean;
  agy_cli: CliDetectionInfo;
  claude_cli: CliDetectionInfo;
  codex_cli: CliDetectionInfo;
}

export interface AiConfigUpdate {
  provider?: AiProviderKind;
  model?: string;
  triage_model?: string;
  gemini_api_key?: string;
  anthropic_api_key?: string;
  openai_api_key?: string;
  response_language?: string;
  english_game_names?: boolean;
}

export interface AiTestResult {
  ok: boolean;
  provider: string;
  latency_ms: number;
  message: string;
}

export interface PassiveRecommendation {
  id: string;
  name_pt: string;
  name_en: string;
  kind: 'passive' | 'notable' | 'keystone' | 'jewel' | 'ascendancy' | string;
  reason: string;
  priority: number;
  completed: boolean;
  hop_cost?: number | null;
  path_steps?: string[];
  path_ids?: string[];
  stats?: string[];
}

export interface SlotUpgradeTarget {
  slot: string;
  target_mods: string[];
  urgency: 'high' | 'medium' | 'low' | string;
  notes: string;
}

export interface GemPlanEntry {
  active_gem: string;
  supports: string[];
  notes: string;
}

export interface LedgerDecision {
  timestamp: string;
  summary: string;
}

export interface BuildPathOption {
  id: string;
  title: string;
  summary: string;
  pros: string[];
  cons: string[];
}

export interface ChatTurn {
  id: string;
  role: 'user' | 'assistant' | string;
  content: string;
  timestamp: string;
  suggested_paths: BuildPathOption[];
}

export interface EvaluatedDrop {
  id: string;
  item: CapturedStashItem;
  verdict: DropVerdict;
  score: number;
  headline: string;
  comparison: string[];
  reasoning: string;
  equipped_item_name: string | null;
  evaluated_by: string;
  evaluated_at: string;
  from_cache?: boolean;
  stash_tag?: string | null;
  required_level?: number | null;
  audit_action?: StashAuditAction | null;
  audit_note?: string | null;
}

export interface StashStackItem {
  id: string;
  drawer: StashDrawer;
  name: string;
  canonical_en: string;
  kind: string;
  quantity: number;
  level: number | null;
  effect: string;
  mods: string[];
  stash_tag?: string | null;
  source: DataSource;
  updated_at: string;
}

export interface StashActionableAlert {
  id: string;
  kind: StashAlertKind;
  title: string;
  detail: string;
  target_slot?: string | null;
  item_id?: string | null;
  action_kind: 'equip_held' | 'consume_stack' | 'open_gems' | 'open_gear' | string;
}

export interface SmartStash {
  items: StashStackItem[];
  alerts: StashActionableAlert[];
  last_audit_summary?: string | null;
  last_audit_at?: string | null;
  last_scanned_at?: string | null;
  last_level_jump?: [number, number] | null;
}

export interface CharacterLedger {
  character_key: string;
  setup_completed: boolean;
  archetype: string;
  goal: string;
  strategy_summary: string;
  passive_roadmap: PassiveRecommendation[];
  planned_passive_ids?: string[];
  slot_priorities: SlotUpgradeTarget[];
  gem_plan: GemPlanEntry[];
  decisions: LedgerDecision[];
  triage_items: EvaluatedDrop[];
  held_items?: EvaluatedDrop[];
  smart_stash?: SmartStash;
  chat_history: ChatTurn[];
  updated_at: string;
}

export interface LevelUpAlertPayload {
  level: number | null;
  quest_passives: number;
  next_passive_pt: string | null;
  next_passive_en: string | null;
  reason: string | null;
  unlocked_stash_items?: string[];
}
