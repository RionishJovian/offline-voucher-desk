# Offline Voucher Desk

Standalone Windows desktop application for offline MikroTik HotSpot voucher operations.

## Product decisions
- Windows 10/11 target; English and Burmese UI.
- Tauri 2 + React + TypeScript frontend; Rust backend; SQLite persistence.
- Direct RouterOS API over TLS is the intended router integration.
- No SaaS/cloud dependency at runtime.
- Local voucher creation, inventory, sales, printing, and backup must work without a router or internet.

## Current status
Milestone 1 foundation is under review in [PR #1](https://github.com/RionishJovian/offline-voucher-desk/pull/1). The branch contains a Tauri 2 / React / TypeScript shell, local SQLite persistence, voucher batch generation, and initial plan management. It is not yet merged or accepted as a Windows desktop release.

The original legacy archive is preserved unchanged at the repository root as [MegaMagic-Offline-Vouchers.zip](./MegaMagic-Offline-Vouchers.zip). Its SHA-256 is recorded in `legacy-baseline/SHA256SUMS.txt` and matches the original upload.

## Start here
1. Read `docs/PRODUCT_SPEC.md`.
2. Read `docs/ARCHITECTURE.md` and `docs/SECURITY_AND_ROUTER_API.md`.
3. Review `docs/LEGACY_BASELINE_REVIEW.md` for verified legacy findings.
4. Follow `tasks/MILESTONE_0.md` and `tasks/CODEX_IMPLEMENTATION_PROMPT.md`.

## Non-negotiable engineering rules
- Never treat local status as proof of router state.
- Never silently downgrade API-SSL to plaintext API.
- Treat interrupted router writes as `unknown` until reconciled.
- Do not claim activation expiry or post-quota throttling until proven on real RouterOS hardware.
- Do not commit credentials, voucher secrets, database files, or production backups.
