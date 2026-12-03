# Implementation status

Last updated: 2026-12-04

## Working branch
`feat/milestone-1-desktop-foundation`

Pull request: [#1](https://github.com/RionishJovian/offline-voucher-desk/pull/1)

## Implemented
- Tauri 2 / React / TypeScript / Rust application shell.
- Responsive English/Burmese UI.
- Local SQLite database initialized in the application data directory.
- Atomic batch generation of unique six-digit numeric voucher codes.
- Recent voucher inventory query.
- Voucher plan persistence and listing.
- Plan validation rules:
  - Standard: exactly one device.
  - VIP and Staff: multiple devices and no byte quota.
  - Optional duration, separate upload/download byte limits for Standard, and optional throttle field.
- CI workflow for frontend build, Rust formatting, and Rust unit tests.

## Verification
- Frontend production build has passed in GitHub Actions.
- Rust formatting passed on the earlier foundation before the plan module was added.
- Rust test/build validation is being rerun after fixing the missing Tauri icon configuration and adding plan persistence. Do not treat it as passed until the latest run is green.

## Not implemented / not validated
- Windows MSI/NSIS installer and Windows 10/11 acceptance.
- RouterOS API-SSL transport or any live router write.
- Voucher-to-plan assignment and voucher lifecycle enforcement.
- First-activation calendar expiry, session/device binding, separate traffic accounting, disconnect/unblock.
- Sales, printing, encrypted backup/restore, credential protection.
- Post-quota throttling on actual RouterOS HotSpot.
- Physical MikroTik compatibility.

## Important constraints
- The application is standalone and is not part of MegaMagic SaaS.
- Local voucher operations must remain usable without internet.
- No router write may occur without preflight, explicit confirmation, durable operation journal, and read-back verification.
- Never fall back silently from API-SSL to plaintext API.
- VIP/Staff quota-free multi-device behaviour is a product rule, not proof that RouterOS enforcement is implemented.
