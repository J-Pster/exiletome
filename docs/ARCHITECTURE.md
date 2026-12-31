# ExileTome Architecture & Security Model

This document describes ExileTome's monorepo design, sanctioned Path of Exile 2 data pipelines, AI Build Strategist & Ledger architecture, concurrency guarantees, and security boundaries.

## 1. Anti-Ban Design Contract (GGG Terms of Service)

ExileTome enforces a strict architectural boundary documented in [`AGENTS.md`](../AGENTS.md):

- **Read-only local log telemetry:** Only opens `Path of Exile 2/logs/Client.txt` for sequential read-only tailing.
- **User-initiated item & gem capture:** Only parses structured tooltip text explicitly copied to the OS clipboard by the player via PoE 2's built-in `Ctrl+C` / `Ctrl+Alt+C` command.
- **Passive screen capture & read-only gamepad chords:** Screen scan uses standard OS screenshot commands (`grim`, `spectacle`, `gnome-screenshot`, `scrot`, `import`, `screencapture`, PowerShell `CopyFromScreen`) and read-only Linux `/dev/input/js*` + Web Gamepad API listeners. It never hooks DirectX/Vulkan and never injects synthetic inputs into the game.
- **Native `.build` interoperability:** Writes only to PoE 2's native `Documents/My Games/Path of Exile 2/BuildPlanner/*.build` directory.
- **Zero prohibited primitives:** No process memory access, no binary/shader/GGPK patching, no DLL injection, no packet capture, no `POESESSID` cookie usage, and no synthetic keyboard/mouse/gamepad input.

## 2. Monorepo Modules

### `crates/exiletome-core`

Pure Rust library shared by the Desktop app (and any future headless CLI or relay):

- `discovery.rs`: Locates `Client.txt` and `BuildPlanner/` across Linux Steam/Proton (`compatdata/2694490`), Flatpak Steam, Windows, and macOS by parsing `libraryfolders.vdf` and OS standard directories.
- `client_log.rs`: Incremental byte-offset tailing (`ClientLogCursor`) with file rotation/truncation detection, partial-line holdback until newline, 64 KiB line cap, 128 MiB scan bound, and anchored header regex (`YYYY/MM/DD HH:MM:SS ... [INFO Client ...]`) to prevent in-game chat spoofing.
- `clipboard.rs`: Unicode-aware EN & PT-BR universal PoE 2 tooltip parser handling equipment (including unusable-item warning headers), Skill/Spirit/Support/Uncut Gems (`CapturedGem`), and arbitrary drops (Currency, Runes, Waystones, Relics) with canonical `GearSlot` inference.
- `ledger.rs`: Atomic per-character Build Ledger persisted at `~/.exiletome/ledger.json`. Tracks build archetype, goal, strategy summary, ordered `passive_roadmap` (automatically checked off when `Client.txt` allocates matching passives/ascendancies), slot upgrade priorities, gem targets, strategic decisions, AI drop triage history, and bounded conversation history.
- `ai.rs`: Multi-provider AI engine supporting **Subscription CLIs** (`Antigravity agy`, `Claude Code claude`, `Codex/ChatGPT codex`) and **Direct API Keys** (`Gemini`, `Anthropic`, `OpenAI`). Persists configuration atomically at `~/.exiletome/ai-config.json` (`0600` on Unix) and always redacts API keys on HTTP reads. Handles Strategist consultation chat, structured drop evaluation (`UPGRADE | CRAFT | KEEP | SELL`), and multimodal Vision screen analysis.
- `oauth.rs`: Dormant RFC 7636 PKCE (`S256`) GGG OAuth 2.1 module kept ready for when GGG re-opens developer applications.
- `build_planner.rs`: Strict filename sanitization (blocks path traversal), tolerant `.build` reader, and atomic temp-file + rename exporter.
- `store.rs`: Atomic sibling temp-file persistence to `~/.exiletome/live-character.json`.
- `api.rs`: Embedded Axum HTTP/JSON server (`127.0.0.1:48721`) exposing sync, capture, AI, Ledger, and BuildPlanner endpoints with `CoreEvent` broadcasts.

### `apps/desktop`

Cross-platform **Tauri v2** shell wrapping `exiletome-core` and a React 19 + Vite + TypeScript UI:

- Boots the embedded Axum server on `127.0.0.1:48721` inside the Tauri runtime.
- Runs a debounced `notify` filesystem watcher on `Client.txt` (offloading file I/O to `spawn_blocking`), reconciling the Build Ledger on passive allocation and emitting desktop level-up alerts (`notify-send` / live events).
- Runs an opt-in passive clipboard watcher on a dedicated persistent `arboard` thread supporting both `Equip` and `Evaluate` modes.
- Hosts a secondary Tauri window (`?view=overlay`) switchable at runtime between **Always-on-Top Borderless Overlay** and **Movable 2nd-Monitor Dock HUD**.
- Runs a read-only Linux `/dev/input/js0..js3` gamepad chord listener (`LB+RB+Y` passive screen scan, `LB+RB+X` toggle Overlay HUD) alongside Web Gamepad API status detection.

### `apps/mobile`

Expo React Native companion parked while desktop features mature; designed to consume the exact `LiveCharacterSnapshot` JSON contract exposed by `GET /api/snapshot`.

## 3. Security & Concurrency Boundaries

| Boundary | Enforcement |
| :--- | :--- |
| **Loopback-only default** | Embedded Axum server binds strictly to `127.0.0.1:48721`. |
| **DNS rebinding protection** | Middleware validates `Host` header and URI authority against `127.0.0.1` / `localhost` / `[::1]` on every request (including `GET`). |
| **CORS & CSRF defense** | Allowlisted local origins (`tauri://localhost`, `http://tauri.localhost`, `http://localhost:1420`, `http://127.0.0.1:48721`); cross-origin state-mutating requests without trusted origin + JSON content-type are rejected. |
| **Secret hygiene** | AI API keys are persisted only in `~/.exiletome/ai-config.json` with `0600` permissions on Unix and never returned over HTTP (`AiPublicStatus` exposes booleans only). CLI subscriptions rely exclusively on official vendor CLI login flows (`agy login`, `claude auth login`, `codex login`). |
| **No arbitrary filesystem overrides** | API handlers never accept caller-supplied filesystem paths; log and BuildPlanner paths come exclusively from verified server-side discovery or host environment variables. |
| **Lock hygiene** | `RwLock` guards are never held across network I/O, AI calls, or blocking disk reads. Snapshot and Ledger disk writes plus `CoreEvent` broadcasts are linearized under `persist_lock`. |
| **Atomic persistence** | Snapshot, Ledger, AI config, and `.build` writes use unique sibling temporary files (`tempfile`) renamed atomically into place. |
