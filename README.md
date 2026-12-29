<div align="center">
  <img src="./assets/exiletome-banner.png" alt="ExileTome" width="100%" />

  <br />
  <br />

**Local-First, Anti-Ban Path of Exile 2 Companion & Character Telemetry Suite.**
<br />
Real-time passive tree reconstruction, official item clipboard capture, Path of Building 2 sync, native `.build` export, and an embedded Rust Local API — packaged as a single cross-platform desktop app.

  <br />

[![License: MIT](https://img.shields.io/badge/License-MIT-D6A954?style=flat-square&labelColor=0F1115)](./LICENSE.md)
[![GGG ToS Compliant](https://img.shields.io/badge/GGG%20ToS-100%25%20Anti--Ban-5DB075?style=flat-square&labelColor=0F1115)](./AGENTS.md)
[![Rust](https://img.shields.io/badge/Rust-Core%20%2B%20Axum-DEA584?style=flat-square&logo=rust&logoColor=white&labelColor=0F1115)](./crates/exiletome-core)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8D8?style=flat-square&logo=tauri&logoColor=white&labelColor=0F1115)](./apps/desktop)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?style=flat-square&logo=react&logoColor=white&labelColor=0F1115)](./apps/desktop/src)
[![Platforms](https://img.shields.io/badge/Platforms-Linux%20%7C%20Windows%20%7C%20macOS%20%7C%20Mobile-F3EFE6?style=flat-square&labelColor=0F1115)](./docs/HOW-TO-INSTALL.md)
</div>

---

> **Strict Anti-Ban & GGG ToS Guarantee:** ExileTome is engineered from first principles to be **100% compliant with Grinding Gear Games' Terms of Service**. It **never** reads game process memory, **never** patches or hooks client binaries, **never** sniffs network packets, **never** hijacks `POESESSID` cookies, and **never** automates gameplay inputs. Every single data channel uses official or sanctioned local interfaces. See [AGENTS.md](./AGENTS.md) and [ARCHITECTURE.md](./docs/ARCHITECTURE.md).

## Core Capabilities

| Domain | What it does |
| :--- | :--- |
| **Live `Client.txt` Watcher** | Auto-discovers PoE 2 `logs/Client.txt` across Linux Steam/Proton (`2694490`), Windows, and macOS. Incrementally tails level-ups, zone/act transitions, quest passive rewards, deaths, and exact allocated/respecced passive & ascendancy nodes in **EN** and **PT-BR** (with chat-spoofing protection). |
| **Official `Ctrl+C` Item Capture** | Opt-in passive clipboard watcher and manual paste box parsing EN & PT-BR PoE 2 `Ctrl+C` / `Ctrl+Alt+C` item tooltips with automatic slot inference (`Weapon`, `Offhand`, `Helmet`, `Body Armour`, `Gloves`, `Boots`, `Amulet`, `Ring 1/2`, `Belt`, `Flasks`, `Charm`). |
| **Path of Building 2 Importer** | Imports allowlisted `https://pobb.in/<id>` links, base64url + zlib share codes (with 8 MiB zip-bomb bounds), and raw PoB2 XML (respecting `activeItemSet` and `activeSkillSet`). |
| **Official GGG OAuth 2.1 (PKCE)** | Built-in RFC 7636 PKCE (`S256`) authorization client targeting `https://api.pathofexile.com/character/poe2` (`account:characters` scope) with a ready-to-copy client registration template for `oauth@grindinggear.com`. |
| **Native `BuildPlanner/` `.build`** | Lists and atomically exports Path of Exile 2's native in-game `.build` JSON format directly into `Documents/My Games/Path of Exile 2/BuildPlanner/`. |
| **Embedded Rust Local API** | Loopback HTTP/JSON server (`http://127.0.0.1:48721`) bundled inside the desktop binary — secured with `Host` DNS-rebinding guards, strict CORS/Origin checks, atomic snapshot writes (`~/.exiletome/live-character.json`), and ready for LAN mobile companion pairing. |
| **Bilingual Dual-Label UI** | Warm **Obsidian Tome & Brass** interface defaulting to English (`en`) with an instant `pt-BR` toggle that renders canonical English game terms beneath localized labels. |
| **Mobile Companion (Parked v1)** | Offline-first Expo React Native companion in [`apps/mobile`](./apps/mobile) featuring an Uncut Gem Oracle, verified PoE2DB support tiers, campaign reward checklists, and future Desktop API sync. |

## Architecture

```mermaid
flowchart LR
  subgraph PoE2["Sanctioned PoE 2 Channels (100% ToS-Safe)"]
    LOG["logs/Client.txt (Read-Only)"]
    CLIP["User Ctrl+C Item Tooltip"]
    POB["pobb.in / PoB2 XML"]
    OAUTH["Official GGG OAuth 2.1 API"]
    BP["BuildPlanner/*.build"]
  end

  subgraph Core["exiletome-core (Rust)"]
    PARSE["Parsers & Path Discovery"]
    STORE["Atomic Snapshot Store<br/>~/.exiletome/live-character.json"]
    API["Embedded Axum Local API<br/>127.0.0.1:48721"]
  end

  subgraph Clients["Clients"]
    DESK["Tauri v2 Desktop App<br/>Linux · Windows · macOS"]
    MOB["Expo Mobile Companion<br/>(Future LAN Sync)"]
  end

  LOG --> PARSE
  CLIP --> PARSE
  POB --> PARSE
  OAUTH --> PARSE
  PARSE --> STORE
  PARSE --> API
  API <--> BP
  API <--> DESK
  API -. "Opt-in LAN Sync" .-> MOB
```

For full security boundaries, lock ordering, and parser contracts, read [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md).

## Monorepo Layout

```text
exiletome/
├── crates/
│   └── exiletome-core/       Pure Rust core parsers, Steam/Proton/OS discovery, atomic store, Axum Local API
├── apps/
│   ├── desktop/              Tauri v2 + React 19 + Vite + TypeScript native desktop app
│   └── mobile/               Expo + React Native offline-first companion (parked for desktop-first focus)
├── assets/                   Repository banner & brand artwork
├── docs/                     Architecture & installation guides
├── .github/                  CI workflows, cross-platform release pipeline, issue/PR templates, policies
├── AGENTS.md                 Permanent Anti-Ban & engineering contract (symlinked to CLAUDE.md & GEMINI.md)
├── Cargo.toml                Rust workspace manifest
└── package.json              Root workspace scripts
```

## Installation & Quick Start

For full platform instructions (Linux `.deb`, Windows `.msi`/`.exe`, macOS `.dmg`, and system dependencies), see [docs/HOW-TO-INSTALL.md](./docs/HOW-TO-INSTALL.md).

### Prerequisites

- **Rust** (`rustup` / `cargo` 1.80+)
- **Node.js 20+** and **npm 10+**
- **Linux desktop builds:** `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libsoup-3.0-dev`, `librsvg2-dev`, `libssl-dev`

### Run From Source

```bash
# 1. Install desktop frontend dependencies
npm --prefix apps/desktop install

# 2. Run Rust core & desktop tests
cargo test --workspace

# 3. Launch Desktop app in development mode (starts embedded Local API automatically)
npm run desktop:dev
```

### Build Native Installers

```bash
# Cross-platform native release bundle (.deb on Linux, .msi/.exe on Windows, .dmg on macOS)
npm run desktop:build

# Debian / Ubuntu .deb package specifically
npm run desktop:build:deb
```

### Environment Variables (Optional)

ExileTome auto-discovers PoE 2 across Steam libraries (`libraryfolders.vdf`), Proton (`2694490`), Windows, and macOS. To override defaults, see [`.env.example`](./.env.example).

## Embedded Local API (`http://127.0.0.1:48721`)

| Method | Endpoint | Purpose |
| :--- | :--- | :--- |
| `GET` | `/health` | Service liveness & `anti_ban_compliant` status |
| `GET` | `/api/status` | Discovered paths, watcher states, and OAuth configuration |
| `GET` | `/api/snapshot` | Full live character snapshot JSON (passives, gear, gems, recent events) |
| `POST` | `/api/sync/client-log` | Trigger immediate incremental `Client.txt` sync |
| `POST` | `/api/capture/clipboard` | Parse and store an official `Ctrl+C` PoE 2 item tooltip |
| `DELETE` | `/api/loadout/item/{slot}` | Remove an equipped item from a slot |
| `POST` | `/api/import/pob2` | Import `pobb.in` link, base64url share code, or PoB2 XML |
| `GET` / `POST` | `/api/build-planner` · `/export` | List or export native `.build` files in `BuildPlanner/` |
| `GET` / `POST` | `/api/oauth/*` | Official GGG OAuth 2.1 PKCE setup, callback, character list, and sync |

## Root Scripts

| Script | Description |
| :--- | :--- |
| `npm run core:test` | Run `exiletome-core` Rust unit & integration tests |
| `npm run rust:test` | Run all Rust workspace tests (`cargo test --workspace`) |
| `npm run desktop:dev` | Run Tauri v2 Desktop app in dev mode |
| `npm run desktop:typecheck` | Type-check Desktop React/TypeScript frontend |
| `npm run desktop:ui:build` | Build Desktop production frontend (`tsc --noEmit && vite build`) |
| `npm run desktop:build` | Build native desktop release binary and platform bundles |
| `npm run desktop:build:deb` | Build Linux `.deb` package |
| `npm run mobile:test` | Run Mobile Jest test suite |
| `npm run mobile:typecheck` | Type-check Mobile TypeScript code |

## Roadmap

- [x] `exiletome-core` Rust parsers (`Client.txt`, `Ctrl+C`, PoB2, GGG OAuth 2.1 PKCE, `.build`)
- [x] Tauri v2 Desktop app with embedded Axum Local API and Obsidian Tome UI (`EN` / `PT-BR`)
- [x] Linux `.deb` native packaging & automated GitHub Actions CI + release pipeline
- [ ] Opt-in authenticated LAN pairing between Desktop Local API and Mobile Companion (`apps/mobile`)
- [ ] Visual Passive Skill Tree diff & build comparison overlay inside Desktop
- [ ] Official registered GGG OAuth 2.1 public client ID for one-click character sync
- [ ] Multi-character & multi-build switcher

## Contributing, Security & License

- Read [CONTRIBUTING.md](./.github/CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](./.github/CODE_OF_CONDUCT.md) before opening a pull request.
- Report security issues or ToS-compliance concerns privately via [SECURITY.md](./.github/SECURITY.md).
- Licensed under the **MIT License** — see [LICENSE.md](./LICENSE.md).

---

<sub>**Disclaimer:** ExileTome is an independent, community-built open-source project and is not affiliated with, endorsed by, or sponsored by Grinding Gear Games. Path of Exile and Path of Exile 2 are registered trademarks of Grinding Gear Games.</sub>
