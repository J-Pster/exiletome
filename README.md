# ExileTome

Offline-first mobile build and progression companion for **Path of Exile 2**, built with Expo, React Native, TypeScript, and Expo Router.

## Features

- **Active Build Tracker (`Build`)**: Character level stepper, Act selector (`A1`–`A4` / `Endgame`), Pack Clear vs. Boss Burst rotations, and phase-filtered active skill links with live level tracking and checkable support chips.
- **Uncut Gem Oracle (`Gems`)**: Select any dropped **Skill Gem (1–20)**, **Support Gem (Tiers I–V)**, or **Spirit Gem (4–20)** to get an instant recommendation (cut new, upgrade core skill, or save in stash) tailored to what you already own. All Support Gem tiers are verified against PoE2DB.
- **Ascendancy & Passive Tree (`Oracle`)**: Checkable 4-Trial Ascendancy roadmap, PoE 2 attribute rules (`STR`/`DEX`/`INT`), and passive tree priorities by campaign phase.
- **Gear & Crafting (`Gear`)**: Slot-by-slot stat targets, rune tips, Salvage vs. Disenchant rules, and Currency Orb spend/save guidelines.
- **Campaign Checklist (`Acts`)**: Permanent campaign rewards across Acts 1–4 and Interlude (Passive Skill Points, 100 Base Spirit, Resistances, Benches) plus Act boss tips.
- **Bilingual Dual-Label Support (`EN` / `PT-BR`)**: Defaults to English; switching to Portuguese displays the localized game name prominently with the canonical English name underneath.

## Ships With

- **Plant Oracle Druid** (`Entangle` · `Thunderstorm` · `Thrashing Vines` · `Vulnerability` · `Cast on Critical`) — structured via `src/data/builds/` so additional PoE 2 builds can be added cleanly.

## Development

```bash
npm install
npm run typecheck
npm test
npx expo start
```

### Android Release APK

```bash
cd android && ./gradlew assembleRelease
adb install -r app/build/outputs/apk/release/app-release.apk
```
