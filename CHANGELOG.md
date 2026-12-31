# Changelog

All notable changes to **ExileTome** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.0] - 2026-12-31

### Added
- **Multi-Provider AI Build Strategist (`crates/exiletome-core/src/ai.rs`):**
  - Supports **Subscription CLIs** (`Antigravity agy`, `Claude Code claude`, `Codex/ChatGPT codex`) with 1-click official CLI login and **Direct API Keys** (`Gemini API`, `Anthropic Claude API`, `OpenAI API`) stored locally (`0600` permissions, redacted in HTTP status).
  - Guided 3-step AI Setup Wizard (Connect Provider -> Scan Character via `Client.txt` + `Ctrl+C` checklist -> Build Consultation & Lock Plan) plus live Strategist Chat.
- **Persistent Per-Character Build Ledger (`crates/exiletome-core/src/ledger.rs`):**
  - Persisted atomically at `~/.exiletome/ledger.json` with build archetype, goal, strategy summary, ordered `passive_roadmap` (auto-reconciled against `Client.txt`), slot upgrade priorities, gem targets, strategic decisions, AI drop triage queue, and bounded chat history.
- **Universal `Ctrl+C` Capture & AI Drop Triage (`crates/exiletome-core/src/clipboard.rs`):**
  - Captures Equipment (fixing PT-BR/EN unusable-item warning headers), Skill/Spirit/Support/Uncut Gems (`captured_gems`), and non-gear drops (Currency, Runes, Waystones, Relics).
  - Instant `Equip` / `Evaluate` mode switch producing structured `UPGRADE | CRAFT | KEEP | SELL` verdicts with 1-click `Equip`.
- **Dual-Mode Overlay & 2nd-Monitor Dock HUD (`OverlayHud.tsx`):**
  - Secondary Tauri window (`?view=overlay`) switchable between **Always-on-Top Borderless Overlay** and **Movable 2nd-Monitor Dock HUD** showing Next Recommended Passive, live level-up alerts, latest AI drop verdict, and capture controls.
- **Read-Only Controller / Gamepad Support & Multimodal Vision Scan:**
  - Read-only Linux `/dev/input/js0..js3` gamepad chord listener (`LB+RB+Y/△` passive screen scan via Multimodal AI Vision; `LB+RB+X/□` toggle Overlay HUD) plus Web Gamepad API status indicator and `Ctrl+V` / screenshot upload in the Paste modal.

### Removed
- Removed Path of Building 2 (`pob2.rs`, `/api/import/pob2`, `Pob2Dialog`) and `flate2`/`quick-xml` dependencies in favor of ExileTome's native AI Build Strategist and persistent Build Ledger.

## [0.2.0] - 2026-12-29

### Added
- **Rust Core Engine (`crates/exiletome-core`):**
  - Cross-platform PoE 2 path auto-discovery (Steam `libraryfolders.vdf`, Linux Proton `2694490`, Windows, macOS).
  - Read-only incremental `Client.txt` parser (EN & PT-BR) reconstructing live character state, allocated/respecced passive & ascendancy nodes, quest passive rewards (excluding duplicate weapon-set lines), zones, and deaths, with chat-spoofing protection.
  - Official `Ctrl+C` / `Ctrl+Alt+C` item tooltip parser (EN & PT-BR) with full Unicode slot inference (`Peitorais`, `Patuás`, `Foci`, weapons, flasks, rings, charms).
  - Path of Building 2 importer supporting allowlisted `https://pobb.in/<id>` links, base64url + zlib share codes (with 8 MiB zip-bomb bounds), and XML with `activeItemSet`/`activeSkillSet`.
  - Official GGG OAuth 2.1 PKCE (`S256`) client targeting `api.pathofexile.com/character/poe2` plus `oauth@grindinggear.com` registration template.
  - Native PoE 2 `BuildPlanner/` `.build` JSON reader and atomic exporter with filename sanitization.
  - Embedded Axum Local API (`http://127.0.0.1:48721`) hardened against DNS rebinding (`Host` validation), cross-origin CSRF, and concurrent snapshot persistence races.
- **Tauri v2 Desktop App (`apps/desktop`):**
  - Single native desktop binary bundling the embedded Rust API, real-time `notify` `Client.txt` watcher, and opt-in passive clipboard watcher.
  - Obsidian Tome & Brass UI with 5 views (`Live Overview`, `Loadout`, `Passive Tree`, `Sync Hub`, `Local API & Anti-Ban`) and bilingual `EN` / `PT-BR` dual-label switcher.
  - Cross-platform Tauri bundle configuration and `.deb` Linux installer (`ExileTome_0.2.0_amd64.deb`).
- **Repository Restructuring & Policy:**
  - Permanent GGG Anti-Ban policy enforced in `AGENTS.md` (symlinked to `CLAUDE.md` and `GEMINI.md`).
  - Parked Expo React Native companion cleanly under `apps/mobile/`.

## [0.1.0] - 2026-12-29

### Added
- Initial Expo React Native mobile companion (`ExileTome`) featuring the Plant Oracle Druid leveling guide, Uncut Gem Oracle with PoE2DB-verified support tiers, Ascendancy roadmap, gear/crafting guide, campaign permanent rewards checklist, and EN/PT-BR dual-label support.
