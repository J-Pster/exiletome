<div align="center">
  <img src="./assets/exiletome-banner.png" alt="ExileTome" width="100%" />

  <br />
  <br />

**Local-First, Anti-Ban Path of Exile 2 AI Build Strategist & Overlay Companion.**
<br />
Real-time `Client.txt` passive & level tracking, universal `Ctrl+C` gear/gem/drop capture, persistent AI Build Ledger (Antigravity, Claude, ChatGPT), dual-mode Overlay / 2nd-Monitor HUD, and read-only controller screen scan — packaged as a single cross-platform desktop app.

  <br />

[![License: MIT](https://img.shields.io/badge/License-MIT-D6A954?style=flat-square&labelColor=0F1115)](./LICENSE.md)
[![GGG ToS Compliant](https://img.shields.io/badge/GGG%20ToS-100%25%20Anti--Ban-5DB075?style=flat-square&labelColor=0F1115)](./AGENTS.md)
[![Rust](https://img.shields.io/badge/Rust-Core%20%2B%20Axum-DEA584?style=flat-square&logo=rust&logoColor=white&labelColor=0F1115)](./crates/exiletome-core)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8D8?style=flat-square&logo=tauri&logoColor=white&labelColor=0F1115)](./apps/desktop)
[![React 19](https://img.shields.io/badge/React-19-61DAFB?style=flat-square&logo=react&logoColor=white&labelColor=0F1115)](./apps/desktop/src)
[![Platforms](https://img.shields.io/badge/Platforms-Linux%20%7C%20Windows%20%7C%20macOS%20%7C%20Mobile-F3EFE6?style=flat-square&labelColor=0F1115)](./docs/HOW-TO-INSTALL.md)
</div>

---

> **Strict Anti-Ban & GGG ToS Guarantee:** ExileTome is engineered from first principles to be **100% compliant with Grinding Gear Games' Terms of Service**. It **never** reads game process memory, **never** patches or hooks client binaries, **never** sniffs network packets, **never** hijacks `POESESSID` cookies, and **never** injects synthetic keyboard/mouse/gamepad inputs into the game. Every single data channel uses official or read-only local interfaces. See [AGENTS.md](./AGENTS.md) and [ARCHITECTURE.md](./docs/ARCHITECTURE.md).

## Core Capabilities

| Domain | What it does |
| :--- | :--- |
| **Live `Client.txt` Watcher** | Auto-discovers PoE 2 `logs/Client.txt` across Linux Steam/Proton (`2694490`), Windows, and macOS. Incrementally tails level-ups, zone/act transitions, quest passive rewards, deaths, and exact allocated/respecced passive & ascendancy nodes in **EN** and **PT-BR** (with chat-spoofing protection). |
| **Official PoE 2 Passive Graph (4,999 Nodes)** | Bundles and locally caches Grinding Gear Games' official PoE 2 skill tree graph (`grindinggear/poe2-skilltree-export`). Computes exact hop-distance reachable frontiers (`1 pt`, `2 pts`, `3 pts`), enforces `unlockConstraint` rules (e.g., Oracle's *The Unseen Path*), tracks allocated **Jewel Sockets**, blocks LLM hallucinations, and re-analyzes live when you click **Choose** on a next passive. |
| **Hybrid Smart Stash (`Baú`)** | Auto-organizes stored **Equipment & Bases** (unified with Triage `Hold`), **Uncut/Spare Gems**, **Runes & Jewels**, and **Currency/Essences** without tedious 1:1 grid mirroring. Capture whole Currency/Rune/Gem tabs in 1 click via passive Vision **`Scan Tab`** (or `Ctrl+V` screenshot), `Ctrl+C` gear/jewels in Stash Mode, trigger zero-AI **Level-Up Unlock** & **Empty-Socket Rune** alerts automatically, and run **Quartermaster Audit** using only orbs and runes you already own. |
| **Always-On `Ctrl+C` Triage, 500-Item Cache & Holding** | Passive `Ctrl+C` capture is always active in Drop Triage mode with a 500-item SHA-256 disk LRU cache (`~/.exiletome/eval-cache.json`), parallel worker pool (up to 3 drops evaluated simultaneously under 30s), **Hold** (`Segurados`) list that never expires, 5-minute auto-hide for untouched drops, multi-Charm (`Charm 1–3`) + Jewel Socket tracking, and an inline **Update Gear** mode inside the Equipment panel. |
| **Multi-Provider AI Build Strategist** | Guided 3-step build setup and live consultation supporting **Subscription CLIs** (`Antigravity agy` with `--effort low` + shared server reuse, `Claude Code claude`, `Codex/ChatGPT codex`) and **Direct API Keys** (`Gemini API`, `Anthropic Claude API`, `OpenAI API`) stored locally (`0600` permissions, redacted on HTTP reads). |
| **Persistent Build Ledger** | Stores your character's long-term build memory in `~/.exiletome/ledger.json`: archetype, goal, graph-validated `passive_roadmap` (auto-checked off when `Client.txt` detects allocation), slot upgrade priorities, gem targets, strategic decisions, drop triage queue, held items, and chat history. |
| **Overlay, GNOME Wayland Bridge & 2nd-Screen Cockpit** | Ships a semi-transparent in-game Overlay (`?view=overlay`, adjustable opacity `45%–95%`), an optional 100% read-only **GNOME Shell 46–51 Wayland extension** (`gnome-extension/exiletome-overlay@exiletome`) that floats above Fullscreen & Borderless Fullscreen PoE 2 without stealing focus, and a resizable **3-column 2nd-Screen Monitor Cockpit** (`?view=second-screen`). |
| **Controller / Gamepad Commands** | 100% read-only gamepad listener (`LB+RB+Y/△` Vision Screen Scan, `LB+RB+X/□` Semi-Transparent Overlay, `LB+RB+B/○` 2nd-Screen Monitor) with visual Xbox/PlayStation command bindings in Settings plus `Ctrl+V` / screenshot upload. |
| **Native `BuildPlanner/` `.build`** | Lists and atomically exports Path of Exile 2's native in-game `.build` JSON format directly into `Documents/My Games/Path of Exile 2/BuildPlanner/`. |
| **Embedded Rust Local API** | Loopback HTTP/JSON server (`http://127.0.0.1:48721`) bundled inside the desktop binary — secured with `Host` DNS-rebinding guards, strict CORS/Origin checks, and atomic file persistence (`~/.exiletome/`). |
| **Minimalist RPG Interface (`Split Grimoire`)** | Zero-scroll (`100dvh`) warm obsidian & burnished brass ARPG companion with real RPG slot/gem/passive icons, formatted Markdown Strategist chat, on-demand PoE Item Lens, and live `PT-BR` / `EN` switching. |
| **Mobile Companion (Parked v1)** | Offline-first Expo React Native companion in [`apps/mobile`](./apps/mobile) featuring an Uncut Gem Oracle, verified PoE2DB support tiers, campaign reward checklists, and future Desktop API sync. |

## Architecture

```mermaid
flowchart LR
  subgraph PoE2["Sanctioned PoE 2 Channels (100% ToS-Safe)"]
    LOG["logs/Client.txt (Read-Only)"]
    CLIP["User Ctrl+C Tooltip (Gear, Gems, Drops)"]
    VIS["Passive Screen Scan / Screenshot (Gamepad & Vision)"]
    BP["BuildPlanner/*.build"]
  end

  subgraph Core["exiletome-core (Rust)"]
    PARSE["Parsers & Path Discovery"]
    STORE["Atomic Stores<br/>~/.exiletome/live-character.json & ledger.json"]
    AI["Multi-Provider AI Engine<br/>agy / claude / codex CLIs + API Keys"]
    API["Embedded Axum Local API<br/>127.0.0.1:48721"]
  end

  subgraph Clients["Clients"]
    DESK["Tauri v2 Desktop App + Dual-Mode Overlay HUD<br/>Linux · Windows · macOS"]
    MOB["Expo Mobile Companion<br/>(Future LAN Sync)"]
  end

  LOG --> PARSE
  CLIP --> PARSE
  VIS --> AI
  PARSE --> STORE
  STORE <--> AI
  AI <--> API
  API <--> BP
  API <--> DESK
  API -. "Opt-in LAN Sync" .-> MOB
```

For full security boundaries, lock ordering, and parser contracts, read [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md).

## Monorepo Layout

```text
exiletome/
├── crates/
│   └── exiletome-core/       Pure Rust core parsers, persistent Build Ledger, multi-provider AI engine, Axum Local API
├── apps/
│   ├── desktop/              Tauri v2 + React 19 + Vite + TypeScript Desktop app + Dual-Mode Overlay HUD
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
| `GET` | `/api/status` | Discovered paths, watcher, capture mode, overlay & gamepad state |
| `GET` | `/api/snapshot` | Full live character snapshot JSON (passives, gear, gems, recent events) |
| `POST` | `/api/sync/client-log` | Trigger immediate incremental `Client.txt` sync + Ledger reconciliation |
| `POST` | `/api/capture/mode` | Switch universal capture mode (`equip` or `evaluate`) |
| `POST` | `/api/capture/clipboard` | Parse & equip gear/gems or run AI Drop Triage evaluation |
| `DELETE` | `/api/loadout/item/{slot}` · `/gem/{id}` | Remove an equipped item or captured gem |
| `GET` / `POST` | `/api/ai/status` · `/config` · `/cli-login` · `/test` | Configure subscription CLIs or API keys (redacted reads) and test provider connectivity |
| `POST` | `/api/ai/evaluate-image` | Multimodal Vision evaluation of a pasted/uploaded PoE 2 tooltip screenshot |
| `GET` / `POST` | `/api/ledger` · `/chat` · `/reset` | Read/reset persistent Build Ledger and consult the AI Build Strategist |
| `POST` / `DELETE` | `/api/ledger/passive/{id}/toggle` · `/triage/{id}[/equip]` | Toggle passive roadmap nodes, equip evaluated drops in 1 click, or dismiss triage items |
| `GET` / `POST` | `/api/build-planner` · `/export` | List or export native `.build` files in `BuildPlanner/` |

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

- [x] `exiletome-core` Rust parsers (`Client.txt`, universal `Ctrl+C` gear/gems/drops, `.build`)
- [x] Multi-provider AI Build Strategist (`agy`/`claude`/`codex` CLIs + Gemini/Anthropic/OpenAI API keys) & Persistent Build Ledger
- [x] Dual-mode Always-on-Top Overlay / 2nd-Monitor Dock HUD & read-only Gamepad Screen Scan
- [x] Linux `.deb` native packaging & automated GitHub Actions CI + release pipeline
- [ ] Opt-in authenticated LAN pairing between Desktop Local API and Mobile Companion (`apps/mobile`)
- [ ] Official registered GGG OAuth 2.1 public client ID once GGG re-opens developer applications
- [ ] Multi-character switcher inside the persistent Build Ledger

## Contributing, Security & License

- Read [CONTRIBUTING.md](./.github/CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](./.github/CODE_OF_CONDUCT.md) before opening a pull request.
- Report security issues or ToS-compliance concerns privately via [SECURITY.md](./.github/SECURITY.md).
- Licensed under the **MIT License** — see [LICENSE.md](./LICENSE.md).

---

<sub>**Disclaimer:** ExileTome is an independent, community-built open-source project and is not affiliated with, endorsed by, or sponsored by Grinding Gear Games. Path of Exile and Path of Exile 2 are registered trademarks of Grinding Gear Games.</sub>
