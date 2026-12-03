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

## Verification

Latest inspected run for head `a15e4d8d4e1cbf11e17022a3edce4def98e59592`: [Actions run 47196998075](https://github.com/RionishJovian/offline-voucher-desk/actions/runs/47196998075).

- Frontend production build: passed.
- Repository integrity and secret scan: passed.
- Windows 2022 and Windows 2025 MSI/NSIS builds and artifact uploads: passed.
- Rust formatting: failed because of one extra blank line in `src-tauri/src/lib.rs`; Rust tests were skipped. The formatting-only correction is in the current follow-up commit; a fresh validation is still required.

## Next product milestones

1. Receipt details and print layouts for A4 and 58 mm thermal printers.
2. Daily/period sales reporting and export.
3. Encrypted backup/restore and compatibility import for the legacy JSON format.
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
