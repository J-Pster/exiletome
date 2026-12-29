## Summary

<!-- Briefly describe what this PR changes and why. -->

Closes #

## Type of Change

- [ ] Bug fix (non-breaking change that fixes an issue)
- [ ] New feature (non-breaking change that adds functionality)
- [ ] Breaking change (fix or feature that would cause existing behavior to change)
- [ ] Refactor / performance improvement
- [ ] Documentation / CI / governance update

## Area

- [ ] Rust Core & Parsers (`crates/exiletome-core`)
- [ ] Embedded Local API / Security (`crates/exiletome-core/src/api.rs`)
- [ ] Desktop Shell & Watchers (`apps/desktop/src-tauri`)
- [ ] Desktop UI (`apps/desktop/src`)
- [ ] Mobile Companion (`apps/mobile`)
- [ ] Docs / CI / Packaging

## Anti-Ban & GGG ToS Verification (Required)

- [ ] This change introduces **zero** process memory reading, client patching, DLL hooking, packet sniffing, cookie hijacking (`POESESSID`), or gameplay input automation (see [`AGENTS.md`](./AGENTS.md)).

## How Was This Tested?

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `npm --prefix apps/desktop run build`
- [ ] `npm --prefix apps/mobile test`
- [ ] Manual verification against live Path of Exile 2 `Client.txt` / `Ctrl+C` tooltips

## Checklist

- [ ] My code follows [CONTRIBUTING.md](./.github/CONTRIBUTING.md).
- [ ] I added regression tests for bug fixes or new parser formats.
- [ ] I updated documentation if APIs, behavior, or setup steps changed.
