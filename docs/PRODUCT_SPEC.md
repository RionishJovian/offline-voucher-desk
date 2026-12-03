# Product Specification

## 1. Purpose
Build a standalone, offline-first Windows application for a small business to create, sell, print, inventory, and administer MikroTik HotSpot vouchers. The app is independent of MegaMagic SaaS.

## 2. Target and language
- Windows 10/11 desktop release.
- English and Burmese from the first UI implementation.
- Unicode-safe UI and print output; Burmese font fallback must be tested on clean Windows installations.

## 3. Operating modes
### Local-only mode
Must support dashboard, plan setup, voucher generation, local inventory, sales records, print layouts, encrypted backup/restore, and audit history without internet or router access.

### Router-connected mode
When a configured router is reachable, provide TLS-authenticated API access, capability detection, read-only inspection, controlled writes, verification, and reconciliation. Router connection failure must not disable local workflows.

## 4. Voucher types and initial policy defaults
- Standard: one device; configurable download and upload allowances; activation starts fixed expiry.
- VIP: multiple devices; no quota by default.
- Staff: same multi-device/no-quota behaviour as VIP.
- Voucher code: six characters, generated with a cryptographically secure RNG and collision checking. Existing archive used six-digit numeric codes; migration must preserve legacy records and avoid silently changing their credentials.
- Reset voucher: disabled but visible as a future/administrative capability.
- Manual unblock: supported with audit trail.
- MAC randomization: document and implement explicit recovery/reauthorization policy; never silently bypass single-device enforcement.
- Initial standard quota target: 2 GB download + 2 GB upload. Clarify decimal vs binary units in UI and plan metadata.
- Post-quota target: throttle below 1 Mbps; this is a research/validation item, not an assumed RouterOS capability.
- Expiry target: begins at first successful activation, not cumulative uptime.
- Five-minute timeout is a configurable policy reference and must be defined precisely (idle timeout vs another timeout) before implementation.

## 5. Main modules
1. Dashboard and local health.
2. Voucher plans.
3. Batch generation.
4. Voucher inventory and lifecycle.
5. Sales and transactions.
6. Router connections and capability detection.
7. Router users/profiles/sessions and controlled operations.
8. Reconciliation and operation history.
9. Captive portal assets and configuration export.
10. A4 and 58 mm thermal printing.
11. Reports.
12. Settings, localization, backup and restore.

## 6. Out of scope for initial release
Cloud sync, SaaS integration, reseller accounts, hosted RADIUS, remote relay/tunnel service, automatic router discovery across the internet, and multi-tenant operation.

## 7. Acceptance principles
- Local work remains available offline.
- Router state and local business state are distinct.
- Every router write requires permission checks, preflight, explicit confirmation, durable operation journaling, verification, and audit evidence.
- A failed or interrupted write is never reported as successful without read-back verification.
- Physical RouterOS acceptance is required before production claims for device restrictions, activation expiry, quota enforcement, or post-quota throttling.
