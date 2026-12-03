# Offline Voucher Desk

Standalone Windows desktop application for offline MikroTik HotSpot voucher operations.

## Product decisions
- Windows 10/11 target; English and Burmese UI.
- Tauri 2 + React + TypeScript frontend; Rust backend; SQLite persistence.
- Direct RouterOS API over TLS is the intended router integration.
- No SaaS/cloud dependency at runtime.
- Local voucher creation, inventory, sales, printing, and backup must work without a router or internet.

## Repository status
This is the Milestone 0 planning and preservation package. It is not yet an initialized Tauri application and does not claim to contain a working RouterOS client.

## Start here
1. Read `docs/PRODUCT_SPEC.md`.
2. Read `docs/ARCHITECTURE.md` and `docs/SECURITY_AND_ROUTER_API.md`.
3. Follow `tasks/MILESTONE_0.md`.
4. Use `tasks/CODEX_IMPLEMENTATION_PROMPT.md` to start cloud implementation.
5. Keep `legacy-baseline/MegaMagic-Offline-Vouchers.zip` immutable.

## Non-negotiable engineering rules
- Never treat local status as proof of router state.
- Never silently downgrade API-SSL to plaintext API.
- Treat interrupted router writes as `unknown` until reconciled.
- Do not claim activation expiry or post-quota throttling until proven on real RouterOS hardware.
- Do not commit credentials, voucher secrets, database files, or production backups.
