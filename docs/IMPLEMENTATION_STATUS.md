# Implementation status

Last updated: 2026-12-04

## Working branch

`feat/milestone-1-desktop-foundation`

Pull request: [#1](https://github.com/RionishJovian/offline-voucher-desk/pull/1) — open, Draft.

## Implemented in branch

- Tauri 2 / React / TypeScript / Rust application shell.
- Responsive English/Burmese UI.
- Local SQLite database initialized in the application data directory.
- Voucher plan persistence and listing.
- Plan validation: Standard is single-device with upload/download quotas; VIP and Staff are multi-device and byte-quota-free.
- Plan-linked, atomic generation of unique six-digit numeric voucher codes.
- Searchable/filterable inventory and manual local status changes with voucher audit events.
- Local sales recording with duplicate-code rejection, available-stock validation, checked total calculation, and transactional inventory/audit updates.
- Daily sales count/revenue and recent sales list.
- Sale receipts with A4 and 58 mm thermal print layouts.
- Date-range sales reports and CSV export.
- Encrypted database backup/restore with authenticated encryption and pre-restore SQLite integrity checks.
- Legacy JSON import with preview, exact six-digit code preservation, duplicate detection, transaction-safe merge, and preserved print/limit metadata.

## Verification

Latest inspected run for head `a15e4d8d4e1cbf11e17022a3edce4def98e59592`: [Actions run 47196998075](https://github.com/RionishJovian/offline-voucher-desk/actions/runs/47196998075).

- Frontend production build: passed.
- Repository integrity and secret scan: passed.
- Windows 2022 and Windows 2025 MSI/NSIS builds and artifact uploads: passed.
- Rust formatting: failed because of one extra blank line in `src-tauri/src/lib.rs`; Rust tests were skipped. The formatting-only correction is in the current follow-up commit; a fresh validation is still required.

## Next product milestones

1. Test encrypted backup/restore and legacy import on Windows, including wrong-password, duplicate-code, and interrupted-restore scenarios.
2. Build a local WinBox command/export workflow that uses preserved legacy cumulative uptime and total-data metadata without implying router sync.
3. Implement the local voucher lifecycle UI and define which enforcement belongs to RouterOS before integration.
4. RouterOS API-SSL integration only after offline workflows and security review are stable.

## Not implemented / not validated

- First-activation calendar expiry, device/session binding, traffic accounting, router disconnect/unblock, and actual post-quota throttling.
- RouterOS API-SSL transport or any live router write.
- Physical MikroTik compatibility.
- Windows 10/11 install/launch acceptance on a user PC.

## Important constraints

- This is standalone software, not MegaMagic SaaS.
- Local voucher status and sales records do not prove router state.
- Local workflows must remain usable without internet or a router.
- Never silently fall back from API-SSL to plaintext API.
- Router writes require preflight, explicit owner confirmation, durable operation journal, and read-back verification.

## Encrypted backup implementation

The working branch now includes a versioned `.ovdbak` envelope, AES-256-GCM authenticated encryption in the desktop UI, PBKDF2-HMAC-SHA-256 key derivation, random salt/nonce, SQLite WAL checkpoint before export, and pre-restore SQLite integrity/schema/foreign-key validation. Restore stages a validated database beside the live file and attempts rollback if activation fails. This still needs completed Rust tests and Windows acceptance; do not treat it as release-accepted until those checks pass.

## Legacy import implementation

The branch now parses the original `megamagic.offline.vouchers.v1` JSON export shape. It previews batch/code counts, skips an identical previously imported batch, rejects conflicting batch IDs and cross-batch code collisions, and imports all new batches in one SQLite transaction. It preserves the original six-digit strings, batch IDs/timestamps, business and print details, duration/data/price metadata, and top-level print layout. Legacy statuses are mapped conservatively and recorded in the audit log; no router state is inferred. Automated tests cover leading-zero preservation, metadata retention, idempotent re-import, and conflict rejection. Completion remains subject to Rust tests and Windows acceptance.
