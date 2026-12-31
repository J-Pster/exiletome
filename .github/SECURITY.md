# Security Policy

## Supported Versions

ExileTome is in active development. Security fixes are applied to the latest `main` branch and the newest desktop release.

| Version | Supported |
| :--- | :--- |
| Latest release / `main` | Yes |
| Older snapshots | No |

## Reporting a Vulnerability

**Please do not open a public GitHub issue for security vulnerabilities.**

Instead, report vulnerabilities privately through GitHub's Private Vulnerability Reporting:

- https://github.com/J-Pster/exiletome/security/advisories/new

### High-Priority Security Scope

We especially welcome reports affecting:

- **Embedded Local API (`crates/exiletome-core/src/api.rs`):** loopback bind enforcement, `Host` header DNS-rebinding checks, CORS / Origin / CSRF boundaries, and request body limits.
- **AI Engine & Secret Storage (`crates/exiletome-core/src/ai.rs`, `ledger.rs`):** `0600` local API key storage, HTTP redaction, CLI argument safety, and bounded multimodal image uploads (`12 MiB`).
- **GGG OAuth 2.1 Client (`crates/exiletome-core/src/oauth.rs`):** PKCE S256 verifier/state handling, TTL enforcement, token exposure, and callback HTML escaping.
- **Filesystem & Persistence (`build_planner.rs`, `store.rs`, `client_log.rs`):** path traversal containment, atomic temp-file writes, and bounded log reading.
- **Tauri Desktop Shell (`apps/desktop/src-tauri`):** CSP, IPC capability scope, and external URL opener boundaries.
- **GGG Anti-Ban Policy Violations:** any code path that could inadvertently violate Grinding Gear Games' Terms of Service.

### What to Expect

- **Acknowledgment:** within 48 hours.
- **Initial triage & severity assessment:** within 5 business days.
- **Coordinated disclosure:** we will work with you on a fix and credit you in the security advisory (unless you prefer to remain anonymous).
