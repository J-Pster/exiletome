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
  | 'PathOfBuilding2'
  | 'GggOAuth'
  | 'BuildPlanner';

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
  recent_events: RecentEvent[];
  active_sources: DataSource[];
}

export interface DiscoveredPaths {
  client_log_path: string | null;
  build_planner_dir: string | null;
  pob2_builds_dir: string | null;
  snapshot_file_path: string;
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
  log_watcher_active: boolean;
  oauth: OAuthConfigState;
}

export interface BuildPlannerFileEntry {
  filename: string;
  path: string;
  build_name: string | null;
  passives_count: number;
  skills_count: number;
}

export interface GggCharacterSummary {
  id: string | null;
  name: string;
  realm: string | null;
  class: string;
  league: string | null;
  level: number;
}
