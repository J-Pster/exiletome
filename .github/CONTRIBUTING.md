# Contributing to ExileTome

Thank you for your interest in contributing to **ExileTome**! Whether you are fixing a parser edge case, adding PoE 2 build data, improving cross-platform packaging, or hardening the embedded Rust Local API, your contributions are welcome.

By participating in this project, you agree to abide by our [Code of Conduct](./CODE_OF_CONDUCT.md).

---

## Non-Negotiable Rule: GGG Anti-Ban Compliance

Every pull request must strictly honor [`AGENTS.md`](../AGENTS.md). We immediately reject any change that introduces:

- Process memory reading or writing (`/proc/<pid>/mem`, `ReadProcessMemory`, `ptrace`, DMA)
- Client file patching or hooking (`.ggpk`, `Bundles2/`, game executables/DLLs, shaders)
- Network packet sniffing or MITM interception of game traffic
- Gameplay automation or multi-action macros / synthetic inputs
- `POESESSID` cookie scraping or undocumented private endpoint scraping

Only official, read-only, or user-initiated data channels (`Client.txt`, `Ctrl+C` clipboard, passive user-triggered screenshots, native `BuildPlanner/*.build`, and official GGG OAuth 2.1 when approved) are permitted.

---

## Branch & Commit Workflow

1. **Fork** the repository and create your branch from `main`.
2. Use descriptive branch names:
   - `feat/<short-description>` — new feature
   - `fix/<short-description>` — bug fix
   - `docs/<short-description>` — documentation only
   - `refactor/<short-description>` — restructuring without behavior change
   - `chore/<short-description>` — tooling, CI, or maintenance
3. Follow **[Conventional Commits](https://www.conventionalcommits.org/)**:
   - `feat(core): add PT-BR jewel slot inference`
   - `fix(client-log): ignore weapon set passive line when counting quest rewards`
   - `docs(readme): document Windows build prerequisites`
4. Keep PRs focused and small. Open an issue first for major architectural changes.

---

## Language & Engineering Standards

- **English for all persistent text:** Code, comments, commit messages, PR descriptions, docs, and default UI strings are written in English.
- **Bilingual UI (`EN` / `PT-BR`):** User-facing UI copy defaults to English and provides `pt-BR` translations with canonical English Path of Exile 2 terms displayed underneath when localized.
- **Rust (`crates/exiletome-core`, `apps/desktop/src-tauri`):**
  - Format with `cargo fmt --all`.
  - Keep `cargo clippy --workspace --all-targets -- -D warnings` clean.
  - Never hold `RwLock` guards across network or blocking filesystem I/O.
  - Add regression tests in `crates/exiletome-core/src/lib.rs` for every parser or security fix.
- **Desktop & Mobile (`apps/desktop`, `apps/mobile`):**
  - Strict TypeScript with zero `tsc --noEmit` errors.

---

## Verification Before Opening a PR

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm --prefix apps/desktop run build
npm --prefix apps/mobile test
```

## Pull Request Checklist

- [ ] Strictly compliant with the GGG Anti-Ban policy in [`AGENTS.md`](../AGENTS.md).
- [ ] All Rust, Desktop, and Mobile checks pass locally.
- [ ] Regression tests added for bug fixes or new parser formats.
- [ ] Documentation updated if endpoints, CLI scripts, or architecture changed.

## License

By contributing to ExileTome, you agree that your contributions will be licensed under the **MIT License** ([LICENSE.md](../LICENSE.md)).
