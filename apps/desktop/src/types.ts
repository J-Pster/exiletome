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

export type CaptureMode = 'equip' | 'evaluate';
export type OverlayMode = 'overlay' | 'dock';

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
  os: string;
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
  log_watcher_active: boolean;
  overlay_open: boolean;
  overlay_mode: OverlayMode | string;
  second_screen_open: boolean;
  gamepad_connected: boolean;
  ai_configured: boolean;
  ai_provider_label: string | null;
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
  default_model: string;
  response_language: string;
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
  gemini_api_key?: string;
  anthropic_api_key?: string;
  openai_api_key?: string;
  response_language?: string;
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
  kind: 'passive' | 'ascendancy' | string;
  reason: string;
  priority: number;
  completed: boolean;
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
}

export interface CharacterLedger {
  character_key: string;
  setup_completed: boolean;
  archetype: string;
  goal: string;
  strategy_summary: string;
  passive_roadmap: PassiveRecommendation[];
  slot_priorities: SlotUpgradeTarget[];
  gem_plan: GemPlanEntry[];
  decisions: LedgerDecision[];
  triage_items: EvaluatedDrop[];
  chat_history: ChatTurn[];
  updated_at: string;
}

export interface LevelUpAlertPayload {
  level: number | null;
  quest_passives: number;
  next_passive_pt: string | null;
  next_passive_en: string | null;
  reason: string | null;
}
