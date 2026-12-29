import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { openUrl } from '@tauri-apps/plugin-opener';
import {
  BuildPlannerFileEntry,
  EquippedItem,
  GggCharacterSummary,
  LiveCharacterSnapshot,
  OAuthConfigState,
  RuntimeStatus,
} from './types';

export const LOCAL_API_BASE = 'http://127.0.0.1:48721';

function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function apiJson<T>(path: string, init?: RequestInit): Promise<T> {
  const resp = await fetch(`${LOCAL_API_BASE}${path}`, {
    headers: { 'Content-Type': 'application/json', ...(init?.headers ?? {}) },
    ...init,
  });
  const text = await resp.text();
  let data: any = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = null;
  }
  if (!resp.ok) {
    throw new Error(data?.error || text || `HTTP ${resp.status}`);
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

export async function captureClipboardItem(
  rawText: string,
  slotOverride?: string,
): Promise<{ slot: string; item: EquippedItem }> {
  return apiJson('/api/capture/clipboard', {
    method: 'POST',
    body: JSON.stringify({
      raw_text: rawText,
      slot_override: slotOverride || null,
    }),
  });
}

export async function removeEquippedItem(slot: string): Promise<void> {
  await apiJson(`/api/loadout/item/${encodeURIComponent(slot)}`, { method: 'DELETE' });
}

export async function importPob2(input: string): Promise<{
  items_imported: number;
  skill_groups_imported: number;
  snapshot: LiveCharacterSnapshot;
}> {
  return apiJson('/api/import/pob2', {
    method: 'POST',
    body: JSON.stringify({ input }),
  });
}

export async function listBuildPlannerFiles(): Promise<{
  directory: string | null;
  files: BuildPlannerFileEntry[];
}> {
  return apiJson('/api/build-planner');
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

export async function fetchOAuthTemplate(): Promise<{ email: string; template: string }> {
  return apiJson('/api/oauth/template');
}

export async function saveOAuthConfig(
  clientId: string,
  contactEmail: string,
): Promise<OAuthConfigState> {
  return apiJson('/api/oauth/config', {
    method: 'POST',
    body: JSON.stringify({ client_id: clientId, contact_email: contactEmail }),
  });
}

export async function startOAuthFlow(): Promise<string> {
  const { authorize_url } = await apiJson<{ authorize_url: string }>('/api/oauth/authorize-url', {
    method: 'POST',
    body: JSON.stringify({}),
  });
  if (isTauriRuntime()) {
    await openUrl(authorize_url);
  } else {
    window.open(authorize_url, '_blank', 'noopener,noreferrer');
  }
  return authorize_url;
}

export async function fetchOAuthCharacters(): Promise<GggCharacterSummary[]> {
  const res = await apiJson<{ characters: GggCharacterSummary[] }>('/api/oauth/characters');
  return res.characters ?? [];
}

export async function syncViaGggOAuth(characterName: string): Promise<{
  items_synced: number;
  snapshot: LiveCharacterSnapshot;
}> {
  return apiJson('/api/oauth/sync', {
    method: 'POST',
    body: JSON.stringify({ character_name: characterName }),
  });
}

export async function copyToClipboard(text: string): Promise<void> {
  if (isTauriRuntime()) {
    await invoke('copy_text_to_clipboard', { text });
    return;
  }
  await navigator.clipboard.writeText(text);
}

export function subscribeLiveEvents(
  onSnapshot: (snap: LiveCharacterSnapshot) => void,
  onClipboardCaptured: (info: { slot: string; name: string }) => void,
  onStatus: (status: RuntimeStatus) => void,
): () => void {
  if (!isTauriRuntime()) return () => {};

  let disposed = false;
  const unlisteners: Array<() => void> = [];

  listen<LiveCharacterSnapshot>('exiletome://snapshot-updated', (e) => {
    if (!disposed) onSnapshot(e.payload);
  }).then((un) => {
    if (disposed) un();
    else unlisteners.push(un);
  });

  listen<RuntimeStatus>('exiletome://status-updated', (e) => {
    if (!disposed) onStatus(e.payload);
  }).then((un) => {
    if (disposed) un();
    else unlisteners.push(un);
  });

  listen<{ slot: string; name: string }>('exiletome://clipboard-captured', (e) => {
    if (!disposed) onClipboardCaptured(e.payload);
  }).then((un) => {
    if (disposed) un();
    else unlisteners.push(un);
  });

  return () => {
    disposed = true;
    for (const un of unlisteners) un();
  };
}
