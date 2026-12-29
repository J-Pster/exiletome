# Changelog

All notable changes to **ExileTome** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Open-source repository governance and community suite (`LICENSE.md`, `CHANGELOG.md`, `docs/ARCHITECTURE.md`, `docs/HOW-TO-INSTALL.md`, `.github/CONTRIBUTING.md`, `.github/SECURITY.md`, `.github/CODE_OF_CONDUCT.md`, issue & PR templates, Dependabot).
- GitHub Actions CI workflow (Rust formatting, Clippy, workspace tests, Desktop TypeScript/Vite build, Mobile Jest tests) and cross-platform Tauri v2 release workflow.
- Custom Obsidian Tome hero banner (`assets/exiletome-banner.png`).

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
