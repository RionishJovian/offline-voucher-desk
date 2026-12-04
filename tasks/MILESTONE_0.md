# Milestone 0 — Repository and Baseline

## Goal
Create a clean, auditable repository and establish a reproducible starting point without changing or losing the original archive.

## Tasks
- [ ] Create a new private GitHub repository named `offline-voucher-desk` (unless the owner explicitly chooses public). _(Repository is currently public; the legacy archive was scanned and contains no secrets or real voucher codes.)_
- [x] Add this planning package's documentation and immutable archive baseline.
- [x] Record archive SHA-256 and per-file hashes in the baseline manifest.
- [x] Inspect and document the legacy app's current behaviour and known limitations.
- [x] Add `.gitignore`, security policy, contribution notes, and initial CI workflow.
- [x] Establish branch protection / PR-based workflow when repository settings permit.
- [x] Tag the commit that preserves the archive: `baseline-legacy-archive-v1` (`6d1cd17`).
- [ ] Create Milestone 1 issue/task list.
- [x] Confirm no credentials, real voucher lists, production databases, or unencrypted backups are committed.

## Completion criteria
1. Repository exists with a documented default branch.
2. Original archive is committed unchanged and checksum verification passes.
3. Product, architecture, API security, and implementation instructions are present.
4. CI runs at least formatting/lint and documentation/secret checks; desktop build checks can be added in Milestone 1.
5. A baseline tag or immutable release identifies the preserved archive commit.

## Important status
This package does not itself create the remote GitHub repository. Repository creation must be performed in GitHub UI because the available connected GitHub actions in this session do not expose a create-repository operation.
