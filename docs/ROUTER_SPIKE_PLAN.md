# RouterOS spike plan (Milestone 2, step 0)

Goal: replace assumptions in `SECURITY_AND_ROUTER_API.md` with recorded facts from a real RouterOS 7 device, and choose the transport (REST over HTTPS vs binary API-SSL) before any adapter code is merged.

Nothing here is production code. Output is a results table (below) plus a short decision note.

## Sources (what the plan is based on)
- RouterOS API: ports 8728 (plain) / 8729 (TLS); since v6.43 the password is sent in plaintext inside the connection, so plain 8728 is never acceptable; API-SSL without a certificate uses anonymous DH, also unacceptable. Errors arrive as `!trap` with category 0-7.
- RouterOS REST API (RouterOS 7.1+): JSON wrapper over the API at `https://<router>/rest`, HTTP Basic auth, methods GET / PUT (create) / PATCH (update) / DELETE / POST (commands), failures are HTTP status >= 400 with a JSON body, 60 s command timeout, self-signed certificates need their CA imported.
- MikroTik forum: HotSpot logins behave as case-sensitive; admins normalise case in `login.html`. One API call per user is slow for large batches; `.rsc` import is faster but cannot be verified per user.
- Docs moved to `manual.mikrotik.com`; the `help.mikrotik.com` pages are frozen. Re-check field names on the device itself (`/ip/hotspot/user/print detail`, or the manual) before relying on them.

## Preconditions
- A physical RouterOS 7 device (record exact version and board), not production, with HotSpot already configured on a test interface for rows 1-19. Rows 20-25 need a spare interface or a reset router where creating a HotSpot is harmless.
- A configuration backup and export taken first (`/system backup save`, `/export`). Record them outside the repo.
- A test client device (phone or laptop) on the HotSpot network; ideally a second one, and one with MAC randomisation on.
- Never commit router addresses, credentials, certificates, private keys, or exports.

## Setup on the router
1. Create a router certificate (CA + server certificate for the router's IP/hostname), sign it, and assign it to `www-ssl`. Enable `www-ssl`; leave `www` and plain `api` disabled.
2. Restrict the services to the management address (`/ip service ... address=`).
3. Create a dedicated user group and user for the app. Start with the smallest policy set (read, write, and whatever REST needs) and add policies one at a time only when a call fails; record the final set. Do not use `full`.
4. Export the CA / certificate fingerprint to pin in the app.

## Test matrix
Run each step with a throwaway client, record the result in the table. "Expected" is what the docs currently assume, not a fact.

| # | Area | Action | Record |
|---|------|--------|--------|
| 1 | TLS | `GET /rest/system/resource` with pinned cert | works; version, board |
| 2 | TLS | Same call with wrong fingerprint / expired / changed cert | client must refuse; no fallback to HTTP |
| 3 | Auth | Wrong password; account missing a policy | exact HTTP status and body |
| 4 | Read | `GET /rest/system/identity`, `/rest/ip/hotspot/user/profile`, `/rest/ip/hotspot/user`, `/rest/ip/hotspot/active` | field names and types as returned |
| 5 | Write | `PUT /rest/ip/hotspot/user` with name, password, profile, limit-uptime | response shape; returned `.id` |
| 6 | Collision | `PUT` a duplicate name | error status/body (needed for preflight and idempotency) |
| 7 | Case | Create `AB2CD3`; log in as `ab2cd3` through the portal with and without the uppercase script | is login case-sensitive; does `login.html` fix it |
| 8 | Batch | Add 50, then 500 users, sequential vs a few in parallel | time; any rate/limit errors |
| 9 | Partial failure | Interrupt the connection mid-batch (disable the NIC / kill the client) | which users exist afterwards; confirms `unknown` -> read-back reconcile |
| 10 | Read-back | After each write, `GET` the user and compare | which fields round-trip unchanged (password, limits, profile) |
| 11 | Update/disable | `PATCH` disabled=yes, then no; `DELETE` a user | behaviour for active sessions |
| 12 | Sessions | Remove an active session via `/rest/ip/hotspot/active` | user kicked? can re-login? |
| 13 | Shared users | Profile `shared-users=1` vs higher; log in from 2 devices | enforcement of the one-device rule |
| 14 | MAC | Log in on a MAC-randomising device twice | does a new MAC count as a new device; what recovery is needed |
| 15 | Expiry | Try `limit-uptime` (cumulative) and any first-login expiry mechanism (comment-based script, scheduler, or user-profile `session-timeout`) | what actually expires and when; document, do not assume |
| 16 | Quota | `limit-bytes-in/out/total`: download past the limit | disconnect vs block; message shown; units (decimal vs binary) |
| 17 | Post-quota throttle | Attempt a throttling design (e.g. profile switch via script/scheduler); otherwise mark unsupported | proven design or an explicit "not supported" |
| 18 | Timeouts | Idle for 5 minutes with `idle-timeout` / `keepalive-timeout` | which setting matches the "five-minute timeout" requirement |
| 19 | Redaction | Capture app logs/errors during failures | no passwords or voucher codes anywhere |
| 20 | HotSpot plan | Router panel: Preview HotSpot setup on a spare interface (not WAN or management) | 7 steps listed; router unchanged afterwards (`/export` diff) |
| 21 | HotSpot create | Create on router | each PUT accepted (address, pool, dhcp network, dhcp server, hotspot profile, hotspot server, masquerade); record any rejected field names verbatim |
| 22 | HotSpot result | After create, `GET /rest/file`, `/rest/ip/hotspot`, `/rest/ip/hotspot/profile` | does `hotspot/login.html` exist without running the setup wizard; profile `html-directory` and `login-by` as stored |
| 23 | HotSpot client | Join the test client to that interface | DHCP lease from the new pool; any page redirects to login; after a voucher login the internet works (masquerade) |
| 24 | HotSpot rollback | Make a later step fail (e.g. remove the app account's firewall policy, or create a clashing object between preview and create) | everything created by that run is removed; nothing tagged `offline-voucher-desk` left over |
| 25 | HotSpot refusals | Preview on an interface that already has a HotSpot; an overlapping subnet; a taken name | refused before any write |
| 26 | Login upload | Upload the generated page (about 35 KB with the embedded background) | PATCH on `/rest/file/<id>` accepted; read-back equal; client shows the new page with background; record the size at which the router refuses |
| 27 | Upload backup | Upload over a page not made by this app | original text saved in the app (`portal.router_backup`); a second upload does not overwrite that backup |
| 28 | Upload paths | Profile with a non-default `html-directory` (including `flash/hotspot`); delete `login.html` and upload | upload follows the directory; missing file gives the "run HotSpot setup first" message; record whether REST can create the file |
| 29 | Cleanup scan | Users: one past `limit-uptime`, one past `limit-bytes-total`, one unused, one not in the app | field names and formats of `uptime`, `bytes-in`, `bytes-out` as returned; scan lists exactly the two used-up app users |
| 30 | Cleanup remove | Remove them; also try a user with an active session | deleted on router; local voucher `expired`; unused user skipped; sales rows untouched; what happens to the session |

## Transport decision (after the matrix)
Choose REST over HTTPS unless one of these shows up:
- certificate pinning cannot be done cleanly with the chosen HTTP client;
- REST cannot express a needed operation, or the 60 s limit blocks a needed command;
- batch speed is unacceptable even with limited parallelism.

If so, evaluate the binary API with `mikrotik-rs` (`tokio-tls` feature) and check first whether it allows a custom certificate verifier. Either way the app talks through the `RouterTransport` trait, so the choice stays swappable.

## Exit criteria
- Rows 1-30 filled in, with RouterOS version and board noted.
- Minimal policy set for the app account documented, including what file writes, IP/DHCP/firewall writes and user deletes each need.
- `SECURITY_AND_ROUTER_API.md` and `PRODUCT_SPEC.md` updated: every "assumed" item is now "verified", "unsupported", or "workaround".
- Decision note: transport, batch strategy (sequential, parallel, or import), expiry mechanism, quota/throttle approach.
- Only then start the adapter, with the mock tests listed in `SECURITY_AND_ROUTER_API.md`.

## Results table (fill in during the spike)
| # | Result | RouterOS version | Notes |
|---|--------|------------------|-------|
