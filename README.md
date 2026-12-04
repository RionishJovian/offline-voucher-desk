# Offline Voucher Desk

Standalone, offline-first Windows desktop application for MikroTik HotSpot voucher operations. This is a separate product from MegaMagic SaaS.

## Current milestone

Milestone 1 is under development in [PR #1](https://github.com/RionishJovian/offline-voucher-desk/pull/1). The branch is not merged or release-accepted.

### Implemented in the working branch

- Tauri 2 + React + TypeScript + Rust application shell.
- English and Burmese UI.
- Local SQLite persistence.
- Voucher plan creation and listing, with Standard, VIP, and Staff validation.
- Plan-linked batches of unique six-digit numeric voucher codes.
- Searchable/filterable local voucher inventory and manual local status changes with audit events.
- Local sales recording: only available vouchers can be sold; sale, sale items, inventory status, and audit events are committed atomically.
- Daily sales count/revenue and recent sales list.
- Windows MSI and NSIS installer artifacts built successfully in GitHub Actions on Windows Server 2022 and 2025 runners.

## Not yet accepted or implemented

- Rust tests have not passed on the latest branch head because the formatting gate stopped before tests ran.
- Windows 10/11 installation, launch, upgrade, and data-persistence acceptance on a real PC.
- Receipt templates and A4/58 mm printing.
- Windows installation and physical printer acceptance.
- RouterOS API-SSL integration and physical MikroTik testing.
- First-activation expiry, device/session enforcement, traffic accounting, disconnect/unblock, and post-quota throttling.

## Development

Requires Node.js 22, Rust stable, and Tauri 2 system prerequisites.

```sh
npm install
npm run build
npm run tauri dev
```

## Safety

The current application is local-only. A local voucher status or sale is not proof of router state or router provisioning. Do not store router credentials in the frontend or silently downgrade API-SSL to plaintext. Router writes require preflight, explicit confirmation, durable operation journaling, and read-back verification.

## Backup security

Backups use the `.ovdbak` format. The desktop UI derives an AES-256-GCM key from a user-supplied password using PBKDF2-HMAC-SHA-256 (600,000 iterations), a random 16-byte salt, and a random 12-byte nonce. The authenticated header is protected as additional authenticated data. The app does not store the password. Restore verifies the authentication tag, SQLite integrity, required tables, and foreign-key consistency before replacing the live database. Keep the password separate from the backup file; a lost password cannot be recovered.

## Legacy JSON import

The importer accepts the original browser app's JSON shape: `{ batches: [...], layout: {...} }`. It validates the 5 MB file limit, batch metadata, timestamps, six-digit numeric codes, source statuses, and duplicate IDs/codes before a transaction. Existing identical batch IDs are skipped; a conflicting batch ID or code collision stops the import. Leading zeros are preserved. Original per-batch print and limit metadata and the global print layout are retained locally. Legacy cumulative uptime and combined traffic limits are not misrepresented as calendar expiry or separate upload/download quotas. Source status mapping is conservative: `not-installed`/`unused` → available, `handed-out` → sold, `used` → disabled. None of these mappings proves live router state.
