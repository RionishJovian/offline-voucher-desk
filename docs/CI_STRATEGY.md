# CI strategy

CI protects product changes; it is not the product. Keep checks proportional, inspect failures before retrying, and do not rerun a whole workflow for a single deterministic failure.

## Current pipeline

- Repository integrity and secret scanning.
- Frontend production build.
- Rust formatting and unit tests.
- Windows MSI and NSIS build artifacts on Windows Server 2022 and 2025 runners.

## Cost controls

- Keep frontend, Rust, and Windows jobs independent.
- Cache npm and Cargo dependencies using lockfile-aware keys.
- Use branch-scoped concurrency cancellation to stop obsolete runs.
- Set bounded job timeouts.
- Do not add matrix dimensions or repeated full-workflow retries without a demonstrated compatibility need.
- For a failure, inspect the failed job log, make the smallest source fix, and validate the new commit once.

## Acceptance boundary

A successful Windows CI build proves that the project can compile and package on those hosted runners. It does not prove installation, launch, printing, upgrade behavior, or data persistence on a real Windows 10/11 PC.

Rust unit tests must pass before merge. Keep PR #1 Draft until the product code and tests are reviewed. RouterOS functionality requires separate physical-device acceptance; CI cannot prove router compatibility.
