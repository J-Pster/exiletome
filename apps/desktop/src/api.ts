import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { openUrl } from '@tauri-apps/plugin-opener';
import {
  AiConfigUpdate,
  AiProviderKind,
  AiPublicStatus,
  AiTestResult,
  BuildPathOption,
  CaptureMode,
  CapturedGem,
  CharacterLedger,
  EquippedItem,
  EvaluatedDrop,
  GnomeBridgeStatus,
  LevelUpAlertPayload,
  LiveCharacterSnapshot,
  OverlayMode,
  PassiveFrontierResponse,
  RuntimeStatus,
  SkillTreeStatus,
  StashDrawer,
} from './types';

export const LOCAL_API_BASE = 'http://127.0.0.1:48721';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function apiJson<T>(path: string, init?: RequestInit): Promise<T> {
  const resp = await fetch(`${LOCAL_API_BASE}${path}`, {
    headers: { 'Content-Type': 'application/json', ...(init?.headers ?? {}) },
    ...init,
  });
  const text = await resp.text();
  let data: unknown = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = null;
  }
  if (!resp.ok) {
    const errObj = data as { error?: string } | null;
    throw new Error(errObj?.error || text || `HTTP ${resp.status}`);
  }
  return data as T;
}

export async function checkApiHealth(): Promise<boolean> {
  try {
    const resp = await fetch(`${LOCAL_API_BASE}/health`, { method: 'GET' });
    if (!resp.ok) return false;
    const data = await resp.json().catch(() => null);
    return data?.status === 'ok';
  } catch {
    return false;
  }
}

export async function probeApiHealth(retries = 5, baseDelayMs = 200): Promise<boolean> {
  for (let attempt = 0; attempt < retries; attempt++) {
    if (await checkApiHealth()) {
      return true;
    }
    if (attempt + 1 < retries) {
      await new Promise((resolve) => window.setTimeout(resolve, baseDelayMs * (attempt + 1)));
    }
  }
  return false;
}

export async function fetchStatus(): Promise<RuntimeStatus> {
  if (isTauriRuntime()) {
    return invoke<RuntimeStatus>('get_runtime_status');
  }
  return apiJson<RuntimeStatus>('/api/status');
}

export async function fetchSnapshot(): Promise<LiveCharacterSnapshot> {
  if (isTauriRuntime()) {
    return invoke<LiveCharacterSnapshot>('get_snapshot');
  }
  return apiJson<LiveCharacterSnapshot>('/api/snapshot');
}

export async function fetchLedger(): Promise<CharacterLedger> {
  if (isTauriRuntime()) {
    return invoke<CharacterLedger>('get_ledger');
  }
  return apiJson<CharacterLedger>('/api/ledger');
}

export async function syncClientLogNow(): Promise<LiveCharacterSnapshot> {
  if (isTauriRuntime()) {
    return invoke<LiveCharacterSnapshot>('sync_client_log_now');
  }
  const res = await apiJson<{ snapshot: LiveCharacterSnapshot }>('/api/sync/client-log', {
    method: 'POST',
    body: JSON.stringify({}),
  });
  return res.snapshot;
}

export async function setClipboardWatcher(enabled: boolean): Promise<boolean> {
  if (isTauriRuntime()) {
    return invoke<boolean>('set_clipboard_watcher', { enabled });
  }
  return enabled;
}

export async function setCaptureMode(mode: CaptureMode): Promise<CaptureMode> {
  if (isTauriRuntime()) {
    return invoke<CaptureMode>('set_capture_mode', { mode });
  }
  const res = await apiJson<{ mode: CaptureMode }>('/api/capture/mode', {
    method: 'POST',
    body: JSON.stringify({ mode }),
  });
  return res.mode;
}

export async function setActiveWeaponSet(weaponSet: 1 | 2): Promise<1 | 2> {
  if (isTauriRuntime()) {
    return invoke<1 | 2>('set_active_weapon_set', { weaponSet });
  }
  const res = await apiJson<{ weapon_set: 1 | 2 }>('/api/capture/weapon-set', {
    method: 'POST',
    body: JSON.stringify({ weapon_set: weaponSet }),
  });
  return res.weapon_set;
}

export async function setActiveSkillGroup(activeGem: string | null): Promise<string | null> {
  const res = await apiJson<{ active_skill_group: string | null }>('/api/skills/active', {
    method: 'POST',
    body: JSON.stringify({ active_gem: activeGem }),
  });
  return res.active_skill_group;
}

export async function upsertSkillGroup(payload: {
  active_gem: string;
  level?: number | null;
  quality?: number | null;
  slot?: string;
  supports?: string[];
  enabled?: boolean;
}): Promise<LiveCharacterSnapshot> {
  return apiJson<LiveCharacterSnapshot>('/api/skills/group', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function deleteSkillGroup(activeGem: string): Promise<void> {
  await apiJson(`/api/skills/group/${encodeURIComponent(activeGem)}`, { method: 'DELETE' });
}

export interface SkillsScanResult {
  skills_count: number;
  summary: string;
  snapshot: LiveCharacterSnapshot;
}

export async function scanSkillsScreenNow(): Promise<SkillsScanResult> {
  if (isTauriRuntime()) {
    return invoke<SkillsScanResult>('scan_skills_screen_now');
  }
  throw new Error('Passive Skills Screen Scan requires the ExileTome Desktop app.');
}

export async function scanSkillsImageBase64(
  imageBase64: string,
  mimeType: string,
): Promise<SkillsScanResult> {
  return apiJson<SkillsScanResult>('/api/skills/scan-image', {
    method: 'POST',
    body: JSON.stringify({
      image_base64: imageBase64,
      mime_type: mimeType,
    }),
  });
}

export async function captureClipboardItem(
  rawText: string,
  slotOverride?: string,
  mode?: CaptureMode,
  stashTag?: string,
): Promise<{
  kind: 'equipment' | 'gem' | 'evaluated' | 'stash_gear' | 'stash_stack';
  slot?: string;
  name?: string;
  item?: EquippedItem;
  gem?: CapturedGem;
  evaluation?: EvaluatedDrop;
  ledger?: CharacterLedger;
}> {
  return apiJson('/api/capture/clipboard', {
    method: 'POST',
    body: JSON.stringify({
      raw_text: rawText,
      slot_override: slotOverride || null,
      mode: mode || null,
      stash_tag: stashTag || null,
    }),
  });
}

export async function removeEquippedItem(slot: string): Promise<void> {
  await apiJson(`/api/loadout/item/${encodeURIComponent(slot)}`, { method: 'DELETE' });
}

export async function removeSocketedJewel(socketId: string): Promise<void> {
  await apiJson(`/api/loadout/jewel/${encodeURIComponent(socketId)}`, { method: 'DELETE' });
}

export async function removeCapturedGem(gemId: string): Promise<void> {
  await apiJson(`/api/loadout/gem/${encodeURIComponent(gemId)}`, { method: 'DELETE' });
}

export async function fetchPassivesFrontier(): Promise<PassiveFrontierResponse> {
  return apiJson<PassiveFrontierResponse>('/api/passives/frontier');
}

export async function refreshSkillTreeFromGgg(): Promise<{
  refreshed: boolean;
  tree: SkillTreeStatus;
}> {
  return apiJson('/api/passives/refresh-tree', {
    method: 'POST',
    body: JSON.stringify({}),
  });
}

export async function choosePassiveOption(
  passiveId: string,
  reanalyze = true,
): Promise<{
  chosen_id: string;
  reanalyzed: boolean;
  ai_note: string | null;
  ledger: CharacterLedger;
}> {
  return apiJson(`/api/ledger/passive/${encodeURIComponent(passiveId)}/choose`, {
    method: 'POST',
    body: JSON.stringify({ reanalyze }),
  });
}

export async function reanalyzePassives(
  note?: string,
): Promise<{ reanalyzed: boolean; ledger: CharacterLedger }> {
  return apiJson('/api/ledger/passives/reanalyze', {
    method: 'POST',
    body: JSON.stringify({ note: note || null }),
  });
}

export async function holdTriageDrop(evalId: string): Promise<CharacterLedger> {
  return apiJson<CharacterLedger>(`/api/ledger/triage/${encodeURIComponent(evalId)}/hold`, {
    method: 'POST',
    body: JSON.stringify({}),
  });
}

export async function equipHeldDrop(
  evalId: string,
  slotOverride?: string,
): Promise<{ snapshot: LiveCharacterSnapshot; ledger: CharacterLedger }> {
  return apiJson(`/api/ledger/held/${encodeURIComponent(evalId)}/equip`, {
    method: 'POST',
    body: JSON.stringify({ slot_override: slotOverride || null }),
  });
}

export async function deleteHeldDrop(evalId: string): Promise<CharacterLedger> {
  return apiJson<CharacterLedger>(`/api/ledger/held/${encodeURIComponent(evalId)}`, {
    method: 'DELETE',
  });
}

export async function tagHeldDrop(
  evalId: string,
  stashTag: string | null,
): Promise<CharacterLedger> {
  return apiJson<CharacterLedger>(`/api/ledger/held/${encodeURIComponent(evalId)}/tag`, {
    method: 'POST',
    body: JSON.stringify({ stash_tag: stashTag }),
  });
}

/* ==================== Hybrid Smart Stash API ==================== */

export interface StashScanResult {
  detected_tab: string;
  items_count: number;
  summary: string;
  ledger: CharacterLedger;
}

export async function scanStashTabNow(drawerHint?: string): Promise<StashScanResult> {
  if (isTauriRuntime()) {
    return invoke<StashScanResult>('scan_stash_tab_now', {
      drawerHint: drawerHint || null,
    });
  }
  throw new Error('Passive Stash Tab Scan requires the ExileTome Desktop app.');
}

export async function scanStashImageBase64(
  imageBase64: string,
  mimeType: string,
  drawerHint?: string,
): Promise<StashScanResult> {
  return apiJson<StashScanResult>('/api/stash/scan-image', {
    method: 'POST',
    body: JSON.stringify({
      image_base64: imageBase64,
      mime_type: mimeType,
      drawer_hint: drawerHint || null,
    }),
  });
}

export async function upsertStashItem(payload: {
  drawer: StashDrawer;
  name: string;
  canonical_en?: string;
  kind?: string;
  quantity: number;
  level?: number | null;
  effect?: string;
  stash_tag?: string | null;
}): Promise<CharacterLedger> {
  return apiJson<CharacterLedger>('/api/stash/item', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function adjustStashQuantity(
  itemId: string,
  delta: number,
): Promise<{ quantity: number; ledger: CharacterLedger }> {
  return apiJson(`/api/stash/item/${encodeURIComponent(itemId)}/quantity`, {
    method: 'POST',
    body: JSON.stringify({ delta }),
  });
}

export async function deleteStashItem(itemId: string): Promise<CharacterLedger> {
  return apiJson<CharacterLedger>(`/api/stash/item/${encodeURIComponent(itemId)}`, {
    method: 'DELETE',
  });
}

export async function runStashAudit(
  focus: 'all' | 'gear' | 'gems' = 'all',
): Promise<{ summary: string; updated_gear: number; ledger: CharacterLedger }> {
  return apiJson('/api/stash/audit', {
    method: 'POST',
    body: JSON.stringify({ focus }),
  });
}

export async function clearEvalCache(): Promise<{ cleared: boolean }> {
  return apiJson('/api/cache/clear', {
    method: 'POST',
    body: JSON.stringify({}),
  });
}

export async function installGnomeOverlayBridge(): Promise<GnomeBridgeStatus> {
  return apiJson<GnomeBridgeStatus>('/api/overlay/gnome-bridge/install', {
    method: 'POST',
    body: JSON.stringify({}),
  });
}

export async function exportBuildPlanner(buildName?: string): Promise<{
  exported_path: string;
  build_name: string;
  passives_count: number;
}> {
  return apiJson('/api/build-planner/export', {
    method: 'POST',
    body: JSON.stringify({ build_name: buildName || null }),
  });
}

/* ==================== AI Provider & Ledger API ==================== */

export async function fetchAiStatus(): Promise<AiPublicStatus> {
  if (isTauriRuntime()) {
    return invoke<AiPublicStatus>('get_ai_status');
  }
  return apiJson<AiPublicStatus>('/api/ai/status');
}

export async function updateAiConfig(update: AiConfigUpdate): Promise<AiPublicStatus> {
  return apiJson<AiPublicStatus>('/api/ai/config', {
    method: 'POST',
    body: JSON.stringify(update),
  });
}

export async function launchCliLogin(
  provider: AiProviderKind,
): Promise<{ started: boolean; message: string }> {
  return apiJson('/api/ai/cli-login', {
    method: 'POST',
    body: JSON.stringify({ provider }),
  });
}

export async function testAiConnection(): Promise<AiTestResult> {
  return apiJson<AiTestResult>('/api/ai/test', {
    method: 'POST',
    body: JSON.stringify({}),
  });
}

export async function sendStrategistChat(
  message: string,
  isInitialSetup = false,
): Promise<{
  reply: string;
  suggested_paths: BuildPathOption[];
  ready_to_lock: boolean;
  ledger: CharacterLedger;
}> {
  return apiJson('/api/ledger/chat', {
    method: 'POST',
    body: JSON.stringify({ message, is_initial_setup: isInitialSetup }),
  });
}

export async function resetCharacterLedger(): Promise<CharacterLedger> {
  return apiJson<CharacterLedger>('/api/ledger/reset', {
    method: 'POST',
    body: JSON.stringify({}),
  });
}

export async function toggleLedgerPassive(passiveId: string): Promise<CharacterLedger> {
  return apiJson<CharacterLedger>(
    `/api/ledger/passive/${encodeURIComponent(passiveId)}/toggle`,
    {
      method: 'POST',
      body: JSON.stringify({}),
    },
  );
}

export async function equipTriageDrop(
  evalId: string,
  slotOverride?: string,
): Promise<{ snapshot: LiveCharacterSnapshot; ledger: CharacterLedger }> {
  return apiJson(`/api/ledger/triage/${encodeURIComponent(evalId)}/equip`, {
    method: 'POST',
    body: JSON.stringify({ slot_override: slotOverride || null }),
  });
}

export async function deleteTriageDrop(evalId: string): Promise<CharacterLedger> {
  return apiJson<CharacterLedger>(`/api/ledger/triage/${encodeURIComponent(evalId)}`, {
    method: 'DELETE',
  });
}

export async function evaluateVisionImageBase64(
  imageBase64: string,
  mimeType: string,
): Promise<{ evaluation: EvaluatedDrop; ledger: CharacterLedger }> {
  return apiJson('/api/ai/evaluate-image', {
    method: 'POST',
    body: JSON.stringify({ image_base64: imageBase64, mime_type: mimeType }),
  });
}

/* ==================== Overlay HUD & Passive Screen Scan ==================== */

export async function openOverlayWindow(mode: OverlayMode = 'overlay'): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('open_overlay_window', { mode });
  }
}

export async function closeOverlayWindow(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('close_overlay_window');
  }
}

export async function openSecondScreenWindow(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('open_second_screen_window');
  }
}

export async function closeSecondScreenWindow(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('close_second_screen_window');
  }
}

export async function scanScreenNow(): Promise<EvaluatedDrop> {
  if (isTauriRuntime()) {
    return invoke<EvaluatedDrop>('scan_screen_now');
  }
  throw new Error('Passive Screen Scan requires the ExileTome Desktop app.');
}

const ALLOWED_EXTERNAL_HOSTS = new Set<string>([
  'antigravity.google',
  'code.claude.com',
  'chatgpt.com',
  'aistudio.google.com',
  'console.anthropic.com',
  'platform.openai.com',
]);

export async function openExternalUrl(url: string): Promise<void> {
  let parsed: URL;
  try {
    parsed = new URL(url.trim());
  } catch {
    throw new Error('Invalid external URL');
  }
  if (parsed.protocol !== 'https:' || !ALLOWED_EXTERNAL_HOSTS.has(parsed.hostname)) {
    throw new Error('Untrusted external URL');
  }
  const safeHref = parsed.toString();
  if (isTauriRuntime()) {
    await openUrl(safeHref);
  } else {
    window.open(safeHref, '_blank', 'noopener,noreferrer');
  }
}

export async function copyToClipboard(text: string): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('copy_text_to_clipboard', { text });
    return;
  }
  await navigator.clipboard.writeText(text);
}

export interface LiveEventHandlers {
  onSnapshot: (snap: LiveCharacterSnapshot) => void;
  onStatus: (status: RuntimeStatus) => void;
  onLedger: (ledger: CharacterLedger) => void;
  onClipboardCaptured?: (info: { slot: string; name: string; weapon_set?: number }) => void;
  onEvaluatingDrop?: (info: { name: string; category: string }) => void;
  onDropEvaluated?: (evalDrop: EvaluatedDrop) => void;
  onLevelUpAlert?: (alert: LevelUpAlertPayload) => void;
  onAiError?: (info: { error: string }) => void;
}

export function subscribeLiveEvents(handlers: LiveEventHandlers): () => void {
  if (!isTauriRuntime()) return () => {};

  let disposed = false;
  const unlisteners: Array<() => void> = [];

  const bind = <T,>(event: string, cb?: (payload: T) => void) => {
    if (!cb) return;
    listen<T>(event, (e) => {
      if (!disposed) cb(e.payload);
    }).then((un) => {
      if (disposed) un();
      else unlisteners.push(un);
    });
  };

  bind<LiveCharacterSnapshot>('exiletome://snapshot-updated', handlers.onSnapshot);
  bind<RuntimeStatus>('exiletome://status-updated', handlers.onStatus);
  bind<CharacterLedger>('exiletome://ledger-updated', handlers.onLedger);
  bind<{ slot: string; name: string; weapon_set?: number }>('exiletome://clipboard-captured', handlers.onClipboardCaptured);
  bind<{ name: string; category: string }>('exiletome://evaluating-drop', handlers.onEvaluatingDrop);
  bind<EvaluatedDrop>('exiletome://drop-evaluated', handlers.onDropEvaluated);
  bind<LevelUpAlertPayload>('exiletome://level-up-alert', handlers.onLevelUpAlert);
  bind<{ error: string }>('exiletome://ai-error', handlers.onAiError);

  return () => {
    disposed = true;
    for (const un of unlisteners) un();
  };
}
