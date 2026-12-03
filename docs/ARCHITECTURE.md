# Architecture

## High-level structure

```text
Windows 10/11
└── Tauri 2 shell
    ├── React + TypeScript UI
    │   ├── Dashboard / Plans / Vouchers / Sales
    │   ├── Router manager / Sessions / Reconciliation
    │   ├── Printing / Reports / Settings
    │   └── i18n: English + Burmese
    └── Rust backend commands
        ├── domain: voucher, plan, sale, lifecycle
        ├── persistence: SQLite repositories + migrations
        ├── router: transport trait + RouterOS API adapter
        ├── operations: preflight, journal, verify, reconcile
        ├── backup: encrypted export/import
        ├── security: credential protection + secret redaction
        └── audit: append-only operational events
```

## Architecture rules
- UI never connects directly to the router and never receives router passwords.
- Router credentials are stored through Windows-protected credential storage (DPAPI/Credential Manager abstraction); never store plaintext secrets in SQLite, logs, crash reports, or backups.
- SQLite access is exclusively through Rust repositories/commands. Do not expose arbitrary SQL to the WebView.
- Use migrations and foreign keys; enable SQLite foreign-key enforcement. Use transactions for batch generation, sales, backup import, and local lifecycle transitions.
- Keep local voucher lifecycle separate from router-observed state.
- Use UTC timestamps internally; render local time in the UI.
- Use stable IDs for batches, vouchers, routers, and router operations.
- Make writes idempotent where possible; use operation journals and read-back verification where true idempotency is not available.

## Suggested workspace layout

```text
src/                         # React UI
  app/ components/ pages/ i18n/
src-tauri/                    # Rust application
  src/commands/
  src/domain/
  src/persistence/
  src/router/
  src/operations/
  src/security/
  src/backup/
  src/audit/
migrations/                   # versioned SQL migrations
tests/                        # frontend, Rust, integration, acceptance
fixtures/routeros/            # sanitized mock API fixtures
docs/                         # product and technical docs
legacy-baseline/              # immutable source archive + hashes
```

## Database entities (initial proposal)
- business_settings
- voucher_plans
- voucher_batches
- vouchers
- voucher_activations
- voucher_sessions
- router_connections (non-secret metadata only)
- router_profiles
- router_operations
- sales and sale_items
- audit_logs
- backup_history

Store voucher credentials using a carefully designed secret-handling strategy. A plain hash alone is insufficient if the app must later install the original credential on a router; consider a keyed/encrypted credential field protected by a per-installation key and Windows OS protection. Document recovery implications.

## Error and operation states
Router operation state machine:
`prepared -> executing -> verifying -> confirmed | failed | unknown`

`unknown` means the client lost certainty (for example, network interruption during a write). It must trigger read-back reconciliation, never automatic blind retry.
