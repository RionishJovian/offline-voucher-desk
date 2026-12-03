# Offline Voucher Desk

Standalone, offline-first Windows desktop application for MikroTik HotSpot voucher operations.

## Current milestone
Milestone 1 foundation is under development on `feat/milestone-1-desktop-foundation`.

### Implemented in this branch
- Tauri 2 + React + TypeScript shell.
- English/Burmese language toggle.
- SQLite local database initialized by Rust.
- Local batch generation of unique six-digit numeric vouchers using OS-backed random generation.
- Recent voucher list and basic input validation.
- Initial frontend build and Rust formatting CI workflow.

### Not yet implemented or validated
- Windows installer build and Windows 10/11 acceptance.
- RouterOS API-SSL connection, router writes, or hardware testing.
- Voucher plans, VIP/Staff policy, sales, printing, backup/restore, and activation lifecycle.
- Post-quota throttling and calendar expiry enforcement.
- Fully bundled offline fonts (the current UI uses system font fallbacks; no external runtime service is required).

## Development
Requires Node.js 22, Rust stable, and Tauri 2 system prerequisites.

```sh
npm install
npm run build
npm run tauri dev
```

## Safety
The router integration is intentionally absent. The local UI must never imply a router has been configured or that vouchers have been installed on a router.
