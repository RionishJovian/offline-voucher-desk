# Codex implementation prompt — Milestone 0 then Milestone 1

You are implementing **Offline Voucher Desk**, a standalone Windows 10/11 desktop application for MikroTik HotSpot voucher operations. The app must work offline for all local business workflows. It is independent of MegaMagic SaaS. Target UI languages are English and Burmese. Planned stack: Tauri 2, React, TypeScript, Rust, SQLite. Router integration will use RouterOS API over TLS; there is currently NO physical MikroTik available.

## First: inspect before changing
1. Read all files under `docs/` and `tasks/`.
2. Inspect `legacy-baseline/MegaMagic-Offline-Vouchers.zip` without modifying it. Verify SHA-256 against the manifest.
3. Extract legacy behaviour from README and source; distinguish actual implementation from assumptions.
4. Do not claim that router integration, quota enforcement, activation expiry, or physical compatibility is validated.

## Milestone 0 work
- Prepare repository structure, `.gitignore`, `SECURITY.md`, `CONTRIBUTING.md`, CI, and baseline manifest.
- Preserve the ZIP unchanged.
- Add a concise legacy feature/limitation inventory.
- Do not start rewriting the product UI before baseline preservation and CI are complete.

## Milestone 1 work after M0 acceptance
- Scaffold Tauri 2 + React + TypeScript + Rust for Windows.
- Add SQLite persistence behind Rust repositories and versioned migrations.
- Add English/Burmese localization framework and a minimal language switcher.
- Add secure local settings and a Windows credential-storage abstraction; never persist router passwords as plaintext.
- Implement a local-only vertical slice: app launch, dashboard shell, create plan, generate unique six-digit vouchers using cryptographic randomness, persist batch/vouchers, restart and verify persistence, export/restore a safe test backup.
- Preserve existing legacy archive; do not delete or rewrite it.
- Add unit/integration tests and Windows build workflow.

## Router API constraint
Do not implement live router writes yet. First create a transport trait and mock adapter. Research and select a maintained RouterOS API library only after verifying TLS certificate validation, Windows support, async compatibility, and error semantics. API-SSL must not silently downgrade to plaintext.

## Safety and correctness
- Local state and router-observed state are separate.
- Interrupted writes must be `unknown` until read-back reconciliation.
- Never blindly retry a possibly completed write.
- Never claim real-router acceptance without hardware testing.
- Post-quota throttling, activation expiry, MAC randomization recovery, and five-minute timeout semantics are explicit unresolved design/validation items.
- Do not invent successful test results. Run tests and report exact commands/results.

## Deliverables
- Commit-by-commit implementation.
- Updated README and architecture docs.
- CI checks.
- Test report separating passing automated/mock tests from unverified hardware behaviour.
- Short list of next blockers.
