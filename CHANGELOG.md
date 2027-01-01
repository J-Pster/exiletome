# Changelog

All notable changes to **ExileTome** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.7.0] - 2027-01-01

### Added & Changed
- **Always-English Game Entity Names (`english_game_names: true` by default):**
  - Added canonical PT-BR -> English translation (`english_names.rs` + `englishNames.ts`) for item classes, uniques, bases, flasks, charms, gems, runes, currencies, and passives, matching PoE 2's `show_english_item_names=true` + `show_english_skill_names=true` while keeping UI labels and AI coaching prose in the user's chosen language (`pt-BR` / `en`). Toggleable in `Settings -> HUD & System`.
- **2-Handed (`2M`/`2H`) vs 1-Handed (`1M`/`1H`) Weapon Detection, Dimmed Offhand Mirror & Weapon Set Sync:**
  - Automatically detects 2-handed weapons across EN and PT-BR (including `Talismans`/`Talismãs`, Staves, Quarterstaves, Crossbows, Bows, and 2H Swords/Axes/Maces), clears incompatible stale offhands (preserving Quivers for Bows), syncs the active Paperdoll Weapon Set (`I` / `II`) via `POST /api/capture/weapon-set`, and renders a dimmed/ghosted mirror of the 2H weapon in the offhand slot.
- **Multi-Charm (`Patuá I/II/III`) & Multi-Ring LRU Fix + Clear Capture Flash Feedback:**
  - Fixed overwriting Charm #1 when capturing Charm #2 (and Ring #1/#2) by using full item identity matching, rapid-session charm capacity expansion, and oldest-`captured_at` LRU replacement.
  - Added high-contrast `SALVO` flash highlight animation (with `prefers-reduced-motion` fallback) on updated Paperdoll slots, 2H mirrors, Jewel sockets, and Skill cards plus a live confirmation pill inside the `Update Equipment` banner.
- **Strict Connected Proximity-First Passive Graph & 1-Hop Next-Step Paths:**
  - Enforced hard graph reachability (`MAX_NEXT_MAIN_HOPS = 6`, `MAX_NEXT_ASC_HOPS = 4`) so disconnected nodes on the other side of the tree can never be recommended or kept in the roadmap, automatically purging stale legacy roadmaps on load.
  - Surfaced exact `estimated_unspent_points`, `Conectadas Agora (1 pt)` adjacent node strip, Main-Tree-first ordering ahead of Ascendancy Trial nodes, and explicit `1º clique: <step1> -> <target>` guidance across Passives, Overlay HUD, 2nd-Screen Monitor, Level-Up toasts, and GNOME Shell bridge.
- **Equipped Skills, Levels & Linked Support Gems Tracking (`GemLinkGroup`):**
  - Added sequential `Ctrl+C` auto-linking in `Equip` mode (copy an Active/Spirit Skill Gem to focus it, then `Ctrl+C` its Support Gems to attach them automatically), inline `- / +` level steppers and removable support chips (`POST /api/skills/active`, `POST /api/skills/group`, `DELETE /api/skills/group/{name}`), and 1-click passive Vision **`Scan Tela G`** (`POST /api/skills/scan-image` / `scan_skills_screen_now`) to capture the entire open PoE 2 `G` Skills screen in one pass.
  - Fed live `equipped_skill_links` directly into Strategist Chat, Drop Triage rubrics, and Smart Stash `Uncut Skill Gem` level alerts.
- **Strategist Chat Immediate User Message Visibility:**
  - Lifted optimistic `pendingUserMessage` into `App.tsx` with clear `Você` / `Estrategista IA` sender headers so sent messages appear immediately at `0ms` and remain visible across tab switches during AI replies.

## [0.6.0] - 2027-01-01

### Added & Changed
- **Hybrid Smart Stash ("Baú Inteligente") (`crates/exiletome-core/src/stash.rs`, `StashView.tsx`):**
  - Replaced manual grid/tab mirroring with 4 auto-organized build-actionable drawers: **Equipment & Bases** (unified single source of truth with Triage `Hold`/`Segurados`), **Gems** (Uncut Skill/Support/Spirit + spare cut gems), **Runes & Jewels** (Socketables + spare Jewels), and **Currency & Craft** (Orbs, Essences, Omens).
  - Added hybrid capture: 1-click passive Vision **`Scan Tab`** (and `Ctrl+V` / image upload) via `POST /api/stash/scan-image` and `scan_stash_tab_now` to read an entire open PoE 2 Currency, Socketable, or Gem tab in one pass, alongside `CaptureMode::Stash` (`Ctrl+C`) for gear/jewels/stacks and inline `- / +` quantity steppers (`POST /api/stash/item/{id}/quantity`) + optional short location tags (`POST /api/ledger/held/{id}/tag`).
  - Added deterministic zero-AI live action alerts reconciled automatically on `Client.txt` level-ups and gear edits: **Level-Up Unlocks** (surfaced in Desktop, Overlay HUD, GNOME Wayland bridge, and OS notifications), **Empty Socket + Owned Rune Matcher** (with 1-click `Use 1×`), **Ready Upgrades**, and **Uncut Gem Upgrades**.
  - Added Quartermaster **Audit Stash** (`POST /api/stash/audit`) classifying stored equipment (`Equip Now`, `Keep`, `Craft Base`, `Sell`) and recommending free upgrades and gem cuts using only resources currently owned, plus fed Smart Stash awareness into Strategist Chat and Drop Triage rubrics.

## [0.5.0] - 2027-01-01

### Added & Changed
- **Official PoE 2 Passive Skill Tree Graph Engine (`crates/exiletome-core/src/skilltree.rs`):**
  - Bundled and locally cached GGG's official `poe2-skilltree-export` graph (`4,999` allocatable nodes with exact `Client.txt` IDs, undirected edges, ascendancy sub-trees, jewel sockets, stats, and `unlockConstraint` rules such as Oracle's *The Unseen Path*).
  - Eliminated passive hallucinations and already-allocated recommendations via deterministic BFS frontier computation (`<2ms`) and strict recommendation validation (`GET /api/passives/frontier`, `POST /api/passives/refresh-tree`).
  - Upgraded Passives into an interactive multi-option chooser (`Escolher` -> `POST /api/ledger/passive/{id}/choose`) showing exact point distance (`2 pts`, `3 pts`), real in-game stats, allocated Jewel Sockets with socketed Jewels (`socketed_jewels`), and live frontier re-analysis.
- **Fast `<30s` Parallel Drop Triage, 500-Item Disk LRU Cache & Holding (`Segurados`):**
  - Added persistent 500-item SHA-256 disk LRU cache (`~/.exiletome/eval-cache.json`) for instant `<5ms` repeated drop evaluations plus instant local detection of already-equipped items.
  - Added parallel Drop Triage worker pool (up to 3 concurrent evaluations with live `Analisando...` cards), compact ~300-token build rubrics, `30s` hard triage timeout, `agy --effort low` + shared `agy server` reuse, and optional dedicated fast `triage_model`.
  - Added Holding (`Segurados` tab via `POST /api/ledger/triage/{id}/hold`) alongside 5-minute automatic expiry for untouched Triage drops.
- **Multi-Charm (`Patuá 1..3`) & Cleaner Native Capture UX:**
  - Expanded equipment capture and Paperdoll Altar to support multiple Charms (`Charm`, `Charm2`, `Charm3` auto-detected from Belt capacity) and socketed Passive Tree Jewels.
  - Enabled passive `Ctrl+C` capture natively by default in Triage mode and removed the topbar `Ctrl+C` and `Equip | Evaluate` switches in favor of a clear inline **Update Equipment** (`Atualizar Equipamentos`) button inside the Equipment folio.
  - De-duplicated the active Strategist Blueprint (focusing it on Priorities & Decisions rather than repeating Passives/Gems tabs).
- **GNOME Wayland Native Overlay Bridge (`gnome-extension/exiletome-overlay@exiletome`):**
  - Bundled a lightweight, 100% read-only GNOME Shell 46–51 extension rendering ExileTome's HUD inside `Main.uiGroup` (with fullscreen unredirect control while visible) so the overlay stays reliably above both Fullscreen and Borderless Fullscreen PoE 2 on Ubuntu GNOME Wayland without stealing focus, with 1-click installer in `HUD & System`.

## [0.4.0] - 2027-01-01

### Changed & Added
- **Complete Minimalist ARPG UI Redesign (`Split Grimoire`):**
  - Replaced the entire legacy dashboard frontend with a zero-scroll (`100dvh`) warm volcanic obsidian & burnished brass RPG interface using locally bundled `Cinzel`, `IBM Plex Sans`, `IBM Plex Mono`, and `react-icons/gi` game iconography.
  - Added an authentic anatomical PoE 2 Paperdoll Altar with rarity top-hairline indicators, elemental resistance micro-bars parsed directly from equipped EN/PT-BR gear, collapsed-by-default item details projected into an on-demand PoE Item Lens, and a single-expanded AI Drop Triage accordion.
  - Rendered Strategist AI chat responses with real Markdown formatting (`react-markdown` + `remark-gfm`) and replaced the stacked Ledger prose sidebar with a clean 4-tab visual RPG Build Blueprint (`Passives`, `Priorities`, `Gems`, `Notes`) plus a collapsible summary.
  - Persisted Strategist setup phase across tab switches and simplified onboarding to a direct 3 Build Paths chooser + "Customize with AI" flow.
  - Replaced the legacy Settings drawer with a purposeful tabbed **Commands & Settings** modal (`Commands` with Keyboard + Xbox/PlayStation controller bindings, `AI Provider`, and `HUD & System`).
- **True Semi-Transparent Overlay & Dedicated 2nd-Screen Monitor (`apps/desktop/src-tauri`):**
  - Split the single secondary window into two distinct experiences: a true RGBA semi-transparent borderless in-game Overlay (`?view=overlay`, `.transparent(true)`, live opacity slider `45%–95%`) and a dedicated larger resizable 3-column **2nd-Screen Monitor Cockpit** (`?view=second-screen`, `1060×700`, `min 840×560`) with permanent Next Passives + Gems + Drop Triage.
  - Added 3rd read-only gamepad chord **`LB+RB+B` (or `○`)** to toggle the 2nd-Screen Monitor window alongside `LB+RB+Y` (Vision Screen Scan) and `LB+RB+X` (Semi-Transparent Overlay).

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
