# ExileTome — Agent & Contributor Rules

## STRICT ANTI-BAN & GGG TERMS OF SERVICE POLICY (NON-NEGOTIABLE)

**NEVER implement, suggest, or accept any code that violates Grinding Gear Games (GGG) Terms of Service or puts a player's Path of Exile / Path of Exile 2 account at risk of a ban.**

### Explicitly FORBIDDEN (Hard Stop — Reject Immediately)
1. **NO process memory reading or writing:** Never read `/proc/<pid>/mem`, `ReadProcessMemory`, `ptrace`, DMA, or any RAM inspection of `PathOfExile*.exe`.
2. **NO client file modification or patching:** Never modify `.ggpk`, `Bundles2/`, game `.exe`/`.dll` binaries, shaders, or render pipelines.
3. **NO DLL injection, hooking, or overlay injection** into the game process.
4. **NO packet sniffing or network interception** of game client traffic.
5. **NO gameplay automation or multi-action macros:** Never send synthetic keyboard/mouse inputs to automate flasks, skills, clicking, or multiple server actions from a single keypress.
6. **NO cookie hijacking or undocumented scraping:** Never ask for or scrape using raw `POESESSID` browser cookies, and never scrape private/internal third-party endpoints (e.g., `poe.ninja` internal build endpoints).

### Explicitly PERMITTED (Official & Sanctioned Data Channels ONLY)
1. **Read-only `Client.txt` log watching** (`Path of Exile 2/logs/Client.txt`) — character level-ups, zone transitions, passive skill allocation/unallocation events, quest rewards.
2. **Official `Ctrl+C` / `Ctrl+Alt+C` item clipboard parsing** — passive read of structured item text copied by the user themselves (same sanctioned mechanism as Awakened PoE Trade / Exile Exchange 2).
3. **Path of Building 2 (PoB2) XML & `pobb.in` share code import** — parsing user-supplied XML files or official `pobb.in` raw exports.
4. **Official GGG OAuth 2.1 Developer API** (`https://api.pathofexile.com/character/poe2`) with PKCE and explicit user consent (`account:characters` scope) using a properly registered application client ID.
5. **Official In-Game Build Planner `.build` JSON files** in `Documents/My Games/Path of Exile 2/BuildPlanner/` — GGG's native build planner format.
6. **Local user-owned storage & LAN sync** (`~/.exiletome/live-character.json` and local embedded HTTP API on `127.0.0.1:48721`, with opt-in LAN bind for companion mobile sync).

---

## Monorepo Architecture

- `crates/exiletome-core` — Pure Rust core library: `Client.txt` parser, `Ctrl+C` clipboard parser, PoB2 XML/`pobb.in` importer, GGG OAuth 2.1 PKCE client, PoE 2 `.build` BuildPlanner exporter, cross-platform PoE 2 path discovery, atomic snapshot store, and embedded Axum HTTP/JSON Local API.
- `apps/desktop` — Cross-platform Tauri v2 (Rust + Vite/React/TypeScript) Desktop application bundling the embedded Rust Local API and background watchers (Linux `.deb`/`.AppImage`, Windows `.msi`/`.exe`, macOS `.dmg`).
- `apps/mobile` — Expo + React Native mobile companion app (parked for v1 desktop focus; will sync with the Desktop Local API in a future phase).

## Engineering Standards

- **Language:** All code, comments, docs, and commit messages strictly in English. User-facing UI defaults to English (`en`) with a live `pt-BR` switcher that displays canonical English game terms underneath localized labels.
- **Security:** Sanitize all filenames against path traversal (`BuildPlanner`), validate external URLs against strict host allowlists (`pobb.in`, `pathofexile.com`, `api.pathofexile.com`), bind Local API to `127.0.0.1` by default, and use atomic file writes for snapshots.
- **Verification:** Run `cargo test --workspace`, `npm run typecheck` (in `apps/desktop`), and `npm run build` (in `apps/desktop`) before every commit.
