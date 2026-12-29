# ExileTome

Cross-platform **Path of Exile 2** character telemetry, build progression, and companion suite built as a **Rust + Tauri v2 Desktop App** with an **embedded Local API** (`127.0.0.1:48721`) and an accompanying Expo React Native mobile app.

> **100% GGG ToS-Compliant (Anti-Ban by Construction):** ExileTome never reads game process memory, never patches/hooks client binaries, never sniffs network packets, and never automates gameplay inputs. See [AGENTS.md](./AGENTS.md) for the permanent repository security contract.

## Architecture

| Workspace | Stack | Role |
| :--- | :--- | :--- |
| `crates/exiletome-core` | Rust (`axum`, `reqwest`, `quick-xml`, `flate2`) | Core parsers, cross-platform Steam/Proton/Windows/macOS path discovery, atomic snapshot store (`~/.exiletome/live-character.json`), and embedded HTTP Local API |
| `apps/desktop` | Tauri v2 + React + Vite + TypeScript | Native Linux/Windows/macOS desktop app bundling the embedded Rust API, real-time `Client.txt` watcher, opt-in `Ctrl+C` clipboard watcher, and Obsidian Tome UI |
| `apps/mobile` | Expo + React Native + TypeScript | Offline-first mobile build & Uncut Gem companion (parked; ready to pair with the desktop Local API) |

## Sanctioned Data Channels

1. **Real-Time `Client.txt` Watcher (Read-Only):** Auto-discovers PoE 2 `logs/Client.txt` across Linux Steam/Proton (`2694490`), Windows, and macOS. Reconstructs character name, class/ascendancy, level, current zone/act, quest passive rewards, deaths, and the exact allocated passive & ascendancy tree (including respecs) in both **EN** and **PT-BR**.
2. **Official `Ctrl+C` Item Clipboard Parser:** Opt-in passive clipboard watcher + manual paste box parsing EN & PT-BR PoE 2 item tooltips with automatic slot detection (`Weapon`, `Offhand`, `Helmet`, `Body Armour`, `Gloves`, `Boots`, `Amulet`, `Ring 1/2`, `Belt`, `Flasks`, `Charm`).
3. **Path of Building 2 (PoB2) Importer:** Supports allowlisted `https://pobb.in/<id>` links, base64url+zlib share codes (with zip-bomb decompression limits), and raw PoB2 XML.
4. **Official GGG OAuth 2.1 (PKCE S256):** Built-in authorization flow (`api.pathofexile.com/character/poe2`, scope `account:characters`) plus a ready-to-copy registration email template for `oauth@grindinggear.com`.
5. **Native PoE 2 In-Game `BuildPlanner/` (`.build`):** Reads and atomically exports official `.build` JSON files directly to `Documents/My Games/Path of Exile 2/BuildPlanner/`.

## Embedded Local API (`http://127.0.0.1:48721`)

- `GET /health` — Service liveness & anti-ban compliance flag
- `GET /api/status` — Discovered paths, watcher state, and OAuth config
- `GET /api/snapshot` — Full live character JSON (passives, equipped gear, skill groups, events)
- `POST /api/sync/client-log` — Trigger immediate `Client.txt` re-parse
- `POST /api/capture/clipboard` — Parse and store a `Ctrl+C` PoE 2 item tooltip
- `DELETE /api/loadout/item/{slot}` — Clear an equipped slot
- `POST /api/import/pob2` — Import PoB2 link, share code, or XML
- `GET /api/build-planner` / `POST /api/build-planner/export` — List or export native `.build` files
- `GET /api/oauth/template`, `POST /api/oauth/config`, `POST /api/oauth/authorize-url`, `GET /api/oauth/callback`, `GET /api/oauth/characters`, `POST /api/oauth/sync`

## Development & Build

```bash
# Run all Rust core + desktop tests
cargo test --workspace

# Build Desktop frontend (TypeScript + Vite)
npm --prefix apps/desktop run build

# Run Desktop app in dev mode (with embedded Rust API)
npm --prefix apps/desktop run tauri:dev

# Build native release desktop binary & installer bundle (.deb on Linux, .msi on Windows, .dmg on macOS)
npm --prefix apps/desktop run tauri:build

# Build Debian/Ubuntu .deb package specifically (Linux)
npm --prefix apps/desktop run tauri:build:deb

# Run Mobile test suite
npm --prefix apps/mobile test
```
