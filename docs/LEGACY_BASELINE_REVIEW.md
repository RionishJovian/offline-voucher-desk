# Legacy archive inspection — verified source findings

## Integrity
- Original filename: `MegaMagic-Offline-Vouchers.zip`
- Repository path: repository root (`MegaMagic-Offline-Vouchers.zip`)
- SHA-256: `8f7ea3ce3ba1b452df7f9944d6bab6e4c5052a54bc796e7941bf996d798444ef`
- Size: 73,962 bytes
- Repository Git blob SHA-1: `a9434be92c8f6c7ae9105efa842475deb6349aaa`, matching the original file's locally computed Git blob SHA-1
- ZIP integrity test: passed
- Members: `index.html`, `README.md`, `router-portal/preview.html`, `router-portal/login.html`, and `router-portal/bg.jpg` (plus directory entries)
- The supplied archive was inspected read-only; its bytes were not changed.

## Confirmed legacy behavior from the bundled README
- Runs as a local web app by opening `index.html` in Microsoft Edge or Chrome on Windows.
- README states it makes no network requests and does not connect to or configure a router.
- Default batch: 50 unique six-digit codes.
- Default limits: one-day cumulative HotSpot uptime and 1,024 MB per code.
- Users can adjust plan, count, limits, price, and receipt details.
- Codes are stored in browser local storage in readable form.
- JSON backup/restore is used to move data between PCs; import merges non-duplicate batches and rejects duplicate codes.
- A `.rsc` script is exported for manual paste into WinBox → New Terminal.
- User must separately confirm users under IP → Hotspot → Users and update local voucher stock status.
- Custom portal installation is manual: back up the active HotSpot HTML folder, upload `login.html` and `bg.jpg`, and retain RouterOS `md5.js` for CHAP.
- Printing supports A4 and 58 mm thermal slips.

## Explicit legacy limitations from the bundled README
- `limit-uptime` is cumulative connected time, not calendar expiry after first use.
- Data limits are decimal MB (1 GB = 1,000 MB).
- Exported script only adds HotSpot users; it does not configure HotSpot server, DHCP, firewall, or the TP-Link.
- No QR printing, reseller accounts, router sync, cloud sync, or executable installer.
- Local codes are readable in browser storage; JSON backups and printed slips are secrets.

## Migration implications
- Preserve six-digit numeric legacy codes exactly during import; do not silently convert them to the new six-character code format.
- Keep the legacy app's manual RouterOS script/export workflow distinct from any future live router integration.
- Do not describe the old cumulative uptime limit as first-activation calendar expiry.
- Treat legacy local storage and JSON backup data as sensitive.
- Rebuild the app with secure local persistence and encrypted backup, but retain a compatibility import path for the old backup format only after its schema is inspected and tested.

## Evidence boundary
This note records what the bundled README says and what the archive structure/hash test confirmed. It is not a claim that RouterOS commands were executed, that a physical router was tested, or that all UI behavior in `index.html` has been exhaustively audited. The exact original archive is now committed unchanged; see `legacy-baseline/UPLOAD_STATUS.md` for verification evidence.
