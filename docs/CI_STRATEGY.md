# CI strategy

## Stage 0 — repository integrity (current)

The repository currently contains the product/architecture planning package but not the Tauri application scaffold or its lockfiles. CI therefore runs only checks that are meaningful today:

- Git whitespace validation.
- Secret scanning.
- Required planning-document presence checks.
- An explicit report that application builds are not yet configured.

No npm install, Cargo build, Linux system-package installation, or Windows runner is started at this stage. This avoids spending Actions minutes on commands that cannot succeed against a documentation-only repository.

## Stage 1 — application checks (enable after scaffold)

Once `package.json`, the npm lockfile, `src-tauri/Cargo.toml`, and `src-tauri/Cargo.lock` are committed:

- Frontend job: checkout, setup the Node version pinned by the project, restore npm cache, `npm ci`, typecheck, tests, production build.
- Rust job: checkout, stable Rust toolchain, cache Cargo registry/git/build outputs, `cargo fmt --check`, `cargo clippy -- -D warnings`, and `cargo test`.
- Keep frontend and Rust jobs independent so they run in parallel rather than serializing unrelated work.
- Use job timeouts and avoid automatic full-workflow reruns. Retry only a transient failed job after inspecting its logs.

## Stage 2 — Windows acceptance build

The product target is Windows 10/11. Add a Windows runner when the Tauri scaffold and Windows build configuration exist. Validate the actual Windows target and installer output; Ubuntu-only success is not release acceptance.

## Network and dependency rules

- Do not install Linux Tauri libraries unless a Linux Tauri build is actually part of the workflow.
- If an Ubuntu apt step is later required and apt mirror IPv6 failures are observed, set `Acquire::ForceIPv4 "true";` before apt update. Do not add apt setup to jobs that do not use apt.
- Use lockfile-keyed dependency caches. Cache npm's package cache rather than `node_modules`; cache Cargo registry, git checkouts, and target artifacts with keys that include OS and Cargo lockfile hash.
- Pin Node to the project's declared supported version; do not use a floating `lts/*` alias for reproducible builds.
- Use maintained action majors that support the current GitHub runner runtime. Revisit action versions as part of routine maintenance.
- Use branch-scoped concurrency cancellation to stop obsolete runs.

## Release gate

A release is blocked until the Windows build succeeds and the automated tests pass. RouterOS claims remain separately blocked on physical-device acceptance, as described in `SECURITY_AND_ROUTER_API.md`.
