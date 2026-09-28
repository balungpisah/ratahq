# Driver verification targets

These are review targets discovered while implementation is in progress, not claims that the final code has these defects. Each must be checked against final code and exercised where possible.

- Atomic memory publication: append duplicate/overflow/validation failure leaves operation, snapshot and contribution rows untouched. Unsupported store default refuses before mutating. PostgreSQL uses same transaction for history/archive and operation/snapshot.
- Pagination: lookahead does not skip one event; event order and upper revision remain stable across concurrent commits; cursor is bound to authenticated scope and filters; no cross-scope detail.
- Tenant history includes workload events in that tenant. Registration and client changes are scoped to affected client, not shared demo/manager caller. Actor attribution remains actual caller.
- Lifecycle event target retains both event ID and claim ID; registration filed state is pending; event kinds exclude reads/login/attempt telemetry. Replays append nothing.
- Pending mutation can be reconciled by its known idempotency identity after response loss/reload, even without operation ID. Search/detail never requires raw payload or seed.
- Cleanup is bounded for history/archive/challenges. Effective retention is enforced on reads even if background cleanup lags. Server timestamp is authoritative.
- Original credential file selects original archived registration after same app/key ID is refiled with a different seed; challenges bind submitted public key and uniform issuance avoids existence leak.
- Proof validates exact EdDSA/type/audience/identity/key/challenge/nonce digest/time; valid nonce consumption is atomic, replay resistant across restart/instances. Status proof cannot mint a workload token.
- Upgrade backfills only recoverable pending/decided registrations and surviving operations with honest provenance/coverage; no invented timestamps. Existing credentials and stored fingerprints remain compatible.
- Operator typed registration checks should remain useful for archived decisions when active decision cap pruning removes them; if an archive retention deadline has expired, return an honest missing/expired state.
- All runtime grant copies match required privileges; startup readiness fails safely against old schema/insufficient grants; additive migration only.
