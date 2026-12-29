# ExileTome Architecture & Security Model

This document describes ExileTome's monorepo design, sanctioned Path of Exile 2 data pipelines, concurrency guarantees, and security boundaries.

## 1. Anti-Ban Design Contract (GGG Terms of Service)

ExileTome enforces a strict architectural boundary documented in [`AGENTS.md`](../AGENTS.md):

- **Read-only local log telemetry:** Only opens `Path of Exile 2/logs/Client.txt` for sequential read-only tailing.
- **User-initiated item capture:** Only parses structured tooltip text explicitly copied to the OS clipboard by the player via PoE 2's built-in `Ctrl+C` / `Ctrl+Alt+C` command.
- **Official remote & file formats:** Only communicates with `https://pobb.in/<id>/raw` (user-triggered) and Grinding Gear Games' official OAuth 2.1 endpoints (`https://www.pathofexile.com/oauth/*`, `https://api.pathofexile.com/character/poe2`), and writes only to PoE 2's native `Documents/My Games/Path of Exile 2/BuildPlanner/*.build` directory.
- **Zero prohibited primitives:** No process memory access, no binary/shader/GGPK patching, no DLL injection, no packet capture, no `POESESSID` cookie usage, and no synthetic keyboard/mouse input.

## 2. Monorepo Modules

### `crates/exiletome-core`

Pure Rust library shared by the Desktop app (and any future headless CLI or relay):

- `discovery.rs`: Locates `Client.txt`, `BuildPlanner/`, and PoB2 build directories across Linux Steam/Proton (`compatdata/2694490`), Flatpak Steam, Windows, and macOS by parsing `libraryfolders.vdf` and OS standard directories.
- `client_log.rs`: Incremental byte-offset tailing (`ClientLogCursor`) with file rotation/truncation detection, partial-line holdback until newline, 64 KiB line cap, 128 MiB scan bound, and anchored header regex (`YYYY/MM/DD HH:MM:SS ... [INFO Client ...]`) to prevent in-game chat spoofing.
- `clipboard.rs`: Unicode-aware EN & PT-BR PoE 2 tooltip parser rejecting non-equippable items and inferring canonical `GearSlot` values.
- `pob2.rs`: Strict `pobb.in` host allowlist, redirect-disabling HTTP client, bounded response size, 8 MiB decompressed zip-bomb limit, and `quick-xml` parser respecting `activeItemSet` / `activeSkillSet`.
- `oauth.rs`: RFC 7636 PKCE (`S256`) generator, constant-time `state` comparison with expiration TTL, HTML-escaped callback page, and GGG `/character/poe2` mapper.
- `build_planner.rs`: Strict filename sanitization (blocks path traversal), tolerant `.build` reader, and atomic temp-file + rename exporter.
- `store.rs`: Atomic sibling temp-file persistence to `~/.exiletome/live-character.json`.
- `api.rs`: Embedded Axum HTTP/JSON server (`127.0.0.1:48721`) exposing all sync/import/export endpoints and emitting `CoreEvent` notifications.

### `apps/desktop`

Cross-platform **Tauri v2** shell wrapping `exiletome-core` and a React 19 + Vite + TypeScript UI:

- Boots the embedded Axum server on `127.0.0.1:48721` inside the Tauri runtime.
- Runs a debounced `notify` filesystem watcher on `Client.txt` (with all file I/O offloaded to `spawn_blocking`).
- Runs an opt-in passive clipboard watcher on a dedicated persistent `arboard` thread (prevents Linux X11/Wayland selection ownership loss).
- Bridges `CoreEvent` updates from `exiletome-core` into Tauri webview events (`exiletome://snapshot-updated`, `exiletome://clipboard-captured`, `exiletome://oauth-updated`).

### `apps/mobile`

Expo React Native companion parked while desktop features mature; designed to consume the exact `LiveCharacterSnapshot` JSON contract exposed by `GET /api/snapshot`.

## 3. Security & Concurrency Boundaries

| Boundary | Enforcement |
| :--- | :--- |
| **Loopback-only default** | Embedded Axum server binds strictly to `127.0.0.1:48721`. |
| **DNS rebinding protection** | Middleware validates `Host` header and URI authority against `127.0.0.1` / `localhost` / `[::1]` on every request (including `GET`). |
| **CORS & CSRF defense** | Allowlisted local origins (`tauri://localhost`, `http://tauri.localhost`, `http://localhost:1420`, `http://127.0.0.1:48721`); cross-origin state-mutating requests without trusted origin + JSON content-type are rejected. |
| **No arbitrary filesystem overrides** | API handlers never accept caller-supplied filesystem paths; log and BuildPlanner paths come exclusively from verified server-side discovery or host environment variables. |
| **Lock hygiene** | `RwLock` guards are never held across network I/O or blocking disk reads. Snapshot disk writes and `CoreEvent::SnapshotUpdated` broadcasts are linearized under `persist_lock` so UI state never regresses under concurrent mutations. |
| **Atomic persistence** | Snapshot and `.build` writes use unique sibling temporary files (`tempfile`) renamed atomically into place. |
