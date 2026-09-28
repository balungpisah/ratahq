# Shell-only redeploy — 28a3ad9 (2026-09-29)

Commit `28a3ad9b7ffe5ec44702689991e83ce5c90ce0e2` pushed to `origin/main`, shipped to
`ratahq-dev-contabo-01` via `git archive` extract over `/opt/sabrang/ratahq` (archive tree;
untracked `deploy/development/runtime/` and `.env` preserved).

Scope: static browser assets only — no Rust, migration, or contract changes. Only the
shell image was rebuilt and only `shell` + `shell-operator` were recreated; the API
(`ratahq:53feb676688c`), database, credentials, TLS root, and SSO config were untouched.
No writer quiesce or backup window was needed: the shells are stateless BFFs.

Steps:

1. `git archive 28a3ad9 | ssh … tar -x -C /opt/sabrang/ratahq` — new assets confirmed on
   host before build.
2. `RATAHQ_SHELL_IMAGE=ratahq-shell:28a3ad9b7ff docker compose -f compose.yaml
   -f compose.operator.yaml build shell` (in `deploy/development/`).
3. `.env` `RATAHQ_SHELL_IMAGE` updated to `ratahq-shell:28a3ad9b7ff`;
   `RATAHQ_IMAGE` unchanged.
4. `docker compose -f compose.yaml -f compose.operator.yaml up -d shell shell-operator`
   — both recreated, healthy.
5. `record-deployment.sh --revision 28a3ad9b7ffe5ec44702689991e83ce5c90ce0e2`
   → `DEPLOYMENT_RECORDED`, then `verify-deployment-record.sh`
   → `DEPLOYMENT_RECORD_MATCHES: 28a3ad9b7ffe5ec44702689991e83ce5c90ce0e2`.

Live checks:

- `DEPLOYED_CONTRACT_OK` at `https://ratahq.internal` (edge CA pinned, resolve to
  127.0.0.1) — all consumer routes SERVED, management route DENIED at the edge.
- `https://ratahq.org/` — new "How it works" nav; escaped `&lt;your-ratahq-origin&gt;`
  renders in the CLI sample.
- `https://ratahq.org/consumer` — `consumer-claim-to-passport` button, both grant
  field-notes, and corrected handoff copy present; zero console errors on `/consumer`
  and `/join` (GhostChrome `verify-live` session, then stopped).
- Note: the earlier `https://ratahq.org` probe returning EDGE_BLIND for `/api/v1/*` is
  the intended public-edge posture, not a regression — the contract check targets
  `ratahq.internal`.

Script note: `scripts/development/check-deployed-contract.sh` fails on macOS bash 3.2
(`args[@]: unbound variable` when `DEVELOPMENT_EDGE_CA`/`DEVELOPMENT_RESOLVE` are unset);
it must be run on the host or under a newer bash. Left unfixed — out of scope.

## Follow-up — dd55ddd

Post-deploy review of 28a3ad9 found one edge case: a claim without an explicit `period`
could not widen the passport dates, so a backdated `recorded_at` would refuse right after
commit. `dd55ddd61465f0ab8f05954d3f3d4bf98b03fcda` keeps the claim's `recorded_at` day and
widens toward it when no `period` was submitted. Verified on a fresh disposable stack:
a period-less claim backdated to 2026-08-15 widened the passport start from the 2026-08-29
default to 2026-08-15 and the committed claim appeared in the projection.

Redeployed with the same shell-only sequence: `ratahq-shell:dd55ddd6146` built on-host,
`.env` updated, `shell` + `shell-operator` recreated healthy, `DEPLOYMENT_RECORDED` then
`DEPLOYMENT_RECORD_MATCHES: dd55ddd61465f0ab8f05954d3f3d4bf98b03fcda`. Live `consumer.js`
serves the fix; landing/consumer return 200.
