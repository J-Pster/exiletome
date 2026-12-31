# ExileTome — Agent & Contributor Rules

## STRICT ANTI-BAN & GGG TERMS OF SERVICE POLICY (NON-NEGOTIABLE)

**NEVER implement, suggest, or accept any code that violates Grinding Gear Games (GGG) Terms of Service or puts a player's Path of Exile / Path of Exile 2 account at risk of a ban.**

### Explicitly FORBIDDEN (Hard Stop — Reject Immediately)
1. **NO process memory reading or writing:** Never read `/proc/<pid>/mem`, `ReadProcessMemory`, `ptrace`, DMA, or any RAM inspection of `PathOfExile*.exe`.
2. **NO client file modification or patching:** Never modify `.ggpk`, `Bundles2/`, game `.exe`/`.dll` binaries, shaders, or render pipelines.
3. **NO DLL injection, hooking, or overlay injection** into the game process.
4. **NO packet sniffing or network interception** of game client traffic.
5. **NO gameplay automation or multi-action macros:** Never send synthetic keyboard/mouse/gamepad inputs to automate flasks, skills, clicking, or multiple server actions from a single keypress.
6. **NO cookie hijacking or undocumented scraping:** Never ask for or scrape using raw `POESESSID` browser cookies, and never scrape private/internal third-party endpoints (e.g., `poe.ninja` internal build endpoints).

### Explicitly PERMITTED (Official & Sanctioned Data Channels ONLY)
1. **Read-only `Client.txt` log watching** (`Path of Exile 2/logs/Client.txt`) — character level-ups, zone transitions, passive skill allocation/unallocation events, quest rewards.
2. **Official `Ctrl+C` / `Ctrl+Alt+C` item & gem clipboard parsing** — passive read of structured tooltip text copied by the user themselves (same sanctioned mechanism as Awakened PoE Trade / Exile Exchange 2).
3. **Passive user-triggered screen capture & multimodal AI analysis** — standard OS screenshot tools or user-pasted screenshots triggered manually (button or read-only gamepad chord) with zero game process hooking or synthetic input injection.
4. **User-owned AI providers** — invoking official locally authenticated CLIs (`agy`, `claude`, `codex`) or direct provider APIs (`Gemini`, `Anthropic`, `OpenAI`) using the user's own subscription/key; never impersonating or scraping another app's credentials.
5. **Official In-Game Build Planner `.build` JSON files** in `Documents/My Games/Path of Exile 2/BuildPlanner/` — GGG's native build planner format.
6. **Official GGG OAuth 2.1 Developer API** (`https://api.pathofexile.com/character/poe2`) with PKCE and explicit user consent once an official application client ID is granted by GGG.
7. **Local user-owned storage & LAN sync** (`~/.exiletome/live-character.json`, `~/.exiletome/ledger.json`, `~/.exiletome/ai-config.json` with `0600` permissions, and embedded HTTP API on `127.0.0.1:48721`).

---

## Monorepo Architecture

- `crates/exiletome-core` — Pure Rust core library: `Client.txt` parser, universal `Ctrl+C` gear/gem/drop clipboard parser, persistent per-character AI Build Ledger, multi-provider AI engine (`agy`/`claude`/`codex` CLIs + Gemini/Anthropic/OpenAI APIs), PoE 2 `.build` BuildPlanner exporter, cross-platform PoE 2 path discovery, atomic stores, and embedded Axum HTTP/JSON Local API.
- `apps/desktop` — Cross-platform Tauri v2 (Rust + Vite/React/TypeScript) Desktop application bundling the embedded Rust Local API, dual-mode Always-on-Top Overlay / 2nd-Monitor Dock HUD, passive screen scan, read-only gamepad chord listener, and background watchers (Linux `.deb`/`.AppImage`, Windows `.msi`/`.exe`, macOS `.dmg`).
- `apps/mobile` — Expo + React Native mobile companion app (parked for v1 desktop focus; will sync with the Desktop Local API in a future phase).

## Engineering Standards

- **Language:** All code, comments, docs, and commit messages strictly in English. User-facing UI supports bilingual `PT-BR` / `EN` switching with canonical English Path of Exile 2 terms displayed alongside localized labels.
- **Security:** Sanitize all filenames against path traversal (`BuildPlanner`), keep AI API keys local (`0600` on Unix) and redacted from HTTP responses, bind Local API to `127.0.0.1` by default, and use atomic temp-file writes for snapshots, ledgers, and configs.
- **Verification:** Run `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `npm --prefix apps/desktop run build`, and `npm --prefix apps/mobile test` before every commit.
