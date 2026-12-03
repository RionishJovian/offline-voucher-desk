# Milestone 0 — Repository and Baseline

## Goal
Create a clean, auditable repository and establish a reproducible starting point without changing or losing the original archive.

## Tasks
- [x] Create the private GitHub repository `offline-voucher-desk`.
- [x] Add the planning package documentation and preserve the original archive unchanged.
- [x] Record the archive SHA-256 and verify the repository copy against the original.
- [x] Inspect and document the legacy app's current behaviour and known limitations.
- [x] Add `.gitignore`, security policy, contribution notes, and initial low-cost CI workflow.
- [ ] Establish branch protection / PR-based workflow when repository settings permit.
- [ ] Create and verify a baseline tag or immutable release identifying the preserved archive commit.
- [ ] Confirm no credentials, real voucher lists, production databases, or unencrypted backups are committed.

## Completion criteria
1. Repository exists with a documented default branch.
2. Original archive is committed unchanged and checksum verification passes.
3. Product, architecture, API security, legacy review, and implementation instructions are present.
4. Repository CI passes the required documentation and secret checks.
5. A baseline tag or immutable release identifies the preserved archive commit.

## Current status
The original archive is committed at the repository root (not under `legacy-baseline/`) and has been verified byte-for-byte using its SHA-256 and Git blob SHA-1. The archive preservation requirement is complete. Milestone 0 remains open until the remaining branch-protection, baseline-tag, and repository secret/content checks are verified.

## Important
Keep `MegaMagic-Offline-Vouchers.zip` immutable. Do not repackage it or change its recorded checksum.
