# Operator console runbook

The `/operator` console (Phase 1 frontend) is served by the opt-in `shell-operator`
process. This runbook covers daily use, session behavior, rotation, lockout recovery,
and closing the exposure. Deploy wiring lives in
[`deploy/development/README.md`](../deploy/development/README.md#operator-console);
endpoint reference in [`engine/ratahq-shell/README.md`](../engine/ratahq-shell/README.md).

## Reaching it

- Edge: `https://operator.<development-host>/operator` (TLS from Caddy's internal CA;
  trust the same pinned root workloads use). Owner decision (2026-09-24): reachable
  from the internet under the open edge policy.
- Fallback: SSH tunnel (`open-management-tunnel.sh <user@host> 18890 8890`), then
  `http://127.0.0.1:18890/operator`. Secure cookies work on localhost.
- Scripts keep using `Authorization: Bearer <operator-secret>`; the gate accepts the
  header on every operator route, with no CSRF token required.

## Sessions

- Login exchanges the operator secret once (`POST /operator/session`) for an `HttpOnly`,
  `Secure`, `SameSite=Strict` cookie plus a CSRF token kept in page memory. The secret is
  never stored by the page. Lock (or closing the tab long enough) ends it; `DELETE
  /operator/session` logs out explicitly.
- Timeouts: 30-minute idle, 12-hour absolute. A dead session is `401 invalid-token`
  (log in again); a live session with a missing or wrong CSRF token is `403
  access-denied`.
- Login is per-IP rate-limited (burst 5, one per minute). Wrong secrets consume the
  same budget, so five bad logins mean a 429 before the sixth attempt is even compared.
- Sessions are memory-only and bound to the single `shell-operator` process. Recreating
  the service logs the console out everywhere; nothing persists a session across restarts.

## Daily use

- Onboard preapproved applications, rotate client keys, and disable authority from the
  Operations and Lifecycle sections. Every write takes an idempotency key: kept after a
  refusal so a retry is the same request, replaced after success.
- Every accepted or refused write lands in the Operations journal (`action` `onboard` or
  `client-lifecycle`) and the activity feed, with its operation id and request id. Look up
  any operation id to refresh its last observed state.
- Dispute reads are read-only and journal nothing beyond the activity-feed request line.

## Rotation

Replace the token file and recreate `shell-operator` (paths and commands in
`deploy/development/README.md`). Recreation ends all browser sessions and resets the
login rate limiter, so rotation also recovers a tripped limiter or a suspected session
theft. There is no per-session server-side revocation list beyond logout and restart.
The contribution credential (workload file for dispute reads) rotates the same way:
replace the file, recreate the service. Sessions are unaffected by credential rotation
except through the recreation that applies it.

## Lockout recovery

- Tripped login limiter: wait (one attempt per minute refills) or recreate
  `shell-operator` from an SSH session to reset it immediately.
- Lost operator secret: write a new token file and recreate the service; old sessions
  die with the old process.
- Suspected session theft: recreate `shell-operator` (ends all sessions), then rotate
  the secret.

## Closing the exposure

To return the console to tunnel-only: remove the `operator.<domain>` site block from
`deploy/development/Caddyfile`, run `check-edge-route-contract.py` (it refuses anything
but the three declared sites, so update the checker with the removal), sync the
Caddyfile to the host, and `up -d` Caddy. The tunnel path is unaffected.

## Acceptance gate (Phase 1)

On Contabo dev, over the established drill path: log in over TLS, confirm the session
cookie flags, confirm the shell forwards real upstream refusals with exact codes
(unapproved onboard `422 application-onboarding-not-approved`, repeat demo onboard `422
application-onboarding-closed`), rotate the demo client's key to a fresh keypair and
then back to the exact original material (epochs from each previous result), read the
operations journal entries back, confirm a cookie-without-CSRF write is `403`, confirm
logout invalidates the cookie, and confirm one wrong secret is `401` without locking
out the next correct login. Pass criterion: exact problem-code accounting, zero 500s.
`200` onboard and `200` disable are integration-covered only: approvals are boot-time so
no new app can onboard live, and disabling the shared demo identity has no re-enable
path. Idle expiry is covered by unit tests (`session.rs`), not by waiting out
30 minutes live.
