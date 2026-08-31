# Final adversarial finding dispositions

All locally actionable blocker and major findings were accepted and repaired, with regressions or executable negative checks. There is no unresolved blocker or major.

- Receipt-level provenance: replaced aggregate-only rejection reporting with a complete bounded signed-receipt ledger, policy fingerprints, occurrence counts, exact typed dispositions, and one classification per distinct signed value. Per-subject rejection aggregates now explicitly cover only their signed subject; the run-level ledger covers cross-subject and out-of-population inputs exactly once.
- Identifier parity: unified the public and domain identifier profile at 128 bytes and added exact boundary tests across onboarding, token, lifecycle, and operation seams.
- Problem registry: removed unreachable engine/operator codes, corrected the reachable threshold constant, made code/status projection closed, and retained fail-closed handling for unknown future details.
- Retention shares: startup-fixed per-client operation, assertion-replay, and access-token shares prevent one tenant from exhausting another tenant's capacity and survive restart.
- Public issuer: validation now happens before durable work, requires an HTTPS origin, and strictly parses bracketed IPv6 plus bounded nonzero ports.
- Least privilege: runtime readiness verifies writable-primary state, exact migrations and table/schema privileges, SELECT-only migration custody, and absence of SUPERUSER, CREATEDB, CREATEROLE, REPLICATION, and BYPASSRLS.
- Server completion: unexpected HTTP server task completion wins the stop arbiter and terminates the process path; durable poison also requires nonzero exit and restart.
- Gate reachability: stale test names, environment-dependent PostgreSQL leaf checks, and temporary-init-server races were repaired; success sentinels now require real successful commands.

The two final reviewers rechecked the repaired mechanisms and returned FIT_TO_CLOSE for their local scopes. Their verdicts are release-candidate evidence only, not external production approval.
