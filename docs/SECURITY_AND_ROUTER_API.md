# Security and RouterOS API Specification

## Connection policy
- Prefer RouterOS API-SSL (normally TCP 8729) with certificate validation.
- Never silently downgrade to plaintext API (normally TCP 8728).
- Make trust-on-first-use an explicit, clearly labelled option only if product security review approves it; store and pin the accepted certificate fingerprint and warn on changes. Prefer a properly trusted certificate.
- Configure a dedicated least-privilege RouterOS account. Do not request or recommend `full` permissions by default.
- Do not expose router credentials to JavaScript, UI logs, telemetry, or error strings.
- Apply connection timeout, bounded retries for safe reads, and rate limits for writes.

## Adapter boundary
Define a Rust `RouterTransport`/`RouterAdapter` trait before choosing a specific client crate. Required capabilities: connect/authenticate, identity/version, list HotSpot profiles/users/active sessions, inspect counters, add/update/disable/enable users, remove active sessions, and read-back verification. Add explicit capability flags per RouterOS version.

Select and pin a RouterOS API crate only after a spike verifies: maintained status, TLS support, certificate validation/pinning support, async/runtime compatibility, RouterOS sentence encoding, error handling, and Windows build support. Do not invent crate capabilities.

## Safe write workflow
1. Validate router identity, version, permissions, selected profile, and required feature support.
2. Read current state and detect username/code collisions.
3. Show an impact summary and require explicit confirmation.
4. Persist an operation record before sending the write.
5. Send the smallest supported change.
6. Read back router state and compare with expected state.
7. Mark confirmed only after successful verification.
8. On disconnect/timeout after write, mark unknown and reconcile before retrying.
9. Append redacted audit evidence.

## Required mock tests (no physical router available in Milestone 0)
- Successful TLS handshake and authentication.
- Invalid credentials and insufficient permissions.
- Untrusted, expired, and changed certificates.
- RouterOS version/capability differences.
- Duplicate username collision.
- Partial batch success.
- Timeout before write, during write, and after write but before response.
- Read-back mismatch and reconciliation.
- Secret redaction in logs and errors.

## Real-router acceptance still required
Mock tests cannot establish RouterOS behaviour. A physical RouterOS 7 device is required to validate API permissions, HotSpot user/profile semantics, shared-users behaviour, activation-time expiry, upload/download accounting, quota response, session removal, and post-quota speed enforcement. RouterOS 6 compatibility must be a separate target, not assumed.

## Known policy risks to resolve
- RouterOS byte limits can disconnect at threshold; post-quota throttling needs a separately proven design.
- Activation-based fixed expiry needs persistent first-activation state and a reliable enforcement mechanism.
- MAC randomization changes the observed client MAC; define a controlled support/recovery workflow without bypassing the one-device rule.
- Define whether the five-minute timeout means idle-timeout, keepalive, or another timeout.
- Define quota units precisely (decimal GB vs GiB).
