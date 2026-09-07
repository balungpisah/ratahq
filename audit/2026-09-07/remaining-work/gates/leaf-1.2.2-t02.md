# Gates: 1.2.2 T02 real Caddy→API→shell journey

Scope: Development proxy, API, shell and edge tests implement the same current route contract through real processes

Owned paths: `deploy/development/Caddyfile`, `scripts/development/check-edge-policy.sh`, `scripts/development/check-shell-edge-policy.sh`, disposable integration harness under `scripts/development/`; T02 block in `REMEDIATION-GATES.md`; development README only if route prose is stale. Preserve current dirty deployment changes. Do not restore retired `/api/v1/trust/*`.

Full matrix: `audit/2026-09-05/tooling.md` T02. Mock edge `DEVELOPMENT_EDGE_ROUTE_CONTRACT_OK` is not acceptance.

- [x] G1: disposable real API and shell chain exists (not mock upstreams)
  EVIDENCE: 2026-09-07 `bash scripts/development/check-real-edge-journey.sh` started project `ratahq-t02-661a68ab` with postgres:17-bookworm, caddy:2.10-alpine, `ratahq:t02-journey`, `ratahq-shell:t02-journey` (current binaries; 2026-09-05 `ratahq:development` has no `init`). Waited for `/readyz` on both HTTPS edges, then tore the project down. No mock upstreams.

- [x] G2: token exchange, claim submit, lifecycle submit, grant-bound projection, and dispute query reach real handlers through Caddy
  EVIDENCE: same run printed `T02_TOKEN_EXCHANGE_OK`, `T02_CLAIM_SUBMIT_OK`, `T02_LIFECYCLE_SUBMIT_OK`, `T02_GRANT_BOUND_PROJECTION_OK`, `T02_DISPUTE_QUERY_OK` then `REAL_EDGE_JOURNEY_OK`. Unbound grant returned handler `owner-presentation-refused` (422), not edge 404.

- [x] G3: shell submit and shell dispute query reach real handlers through the shell edge
  EVIDENCE: same run printed `T02_SHELL_SUBMIT_OK` and `T02_SHELL_DISPUTE_QUERY_OK` against `https://shell.ratahq.t02.test:<port>` with pinned Caddy CA.

- [x] G4: encoded claim and subject identifiers traverse both edges
  EVIDENCE: same run printed `T02_ENCODED_IDENTIFIERS_OK`. Wire form `raya:%2F%2Forang%2Fagusrahmat` / `...%2Famanah%2Fevent%2F3` (and event/4 on the shell) came back as decoded `raya://orang/agusrahmat` claim/subject ids in API projection, API dispute, shell submit, and shell dispute/projection bodies. Current probes use opaque `example://member/alex` / `.../event/3` with the same colon-kept / slash-%2F encoding rule; the 2026-09-07 evidence is the `raya://` run.

- [x] G5: unauthorized access returns the handler's typed refusal, not a proxy 404
  EVIDENCE: same run printed `T02_TYPED_REFUSAL_OK`. Unauthenticated POST `/api/v1/contribution/typed-claims` and encoded GET projection/dispute returned 401 `application/problem+json` `invalid-token`, not Caddy catch-all 404.

- [x] G6: retired paths, management paths, and metrics remain denied
  CHECK: bash ../../../scripts/development/check-real-edge-journey.sh
  EXPECT: EDGE_DENIALS_OK
  EVIDENCE: same run: `DEVELOPMENT_EDGE_POLICY_OK` then `SHELL_EDGE_POLICY_OK` then `EDGE_DENIALS_OK` after live HTTPS origins `https://ratahq.t02.test:<port>` and `https://shell.ratahq.t02.test:<port>` with `DEVELOPMENT_EDGE_CA` and `DEVELOPMENT_RESOLVE`. Retired `/api/v1/trust/*` and `/demo/trust/*` were not restored.

- [x] G7: T02 ledger box is checked; evidence names the real-chain command, not only the mock sentinel
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); blk=t.split('T02:')[1].split('- [')[0]; print('T02_CLOSED' if '- [x] T02:' in Path('../../2026-09-05/REMEDIATION-GATES.md').read_text() else 'T02_OPEN'); print('MOCK_ONLY' if 'DEVELOPMENT_EDGE_ROUTE_CONTRACT_OK' in blk and 'real' not in blk.lower() else 'REAL_NAMED')"
  EXPECT: T02_CLOSED
  EVIDENCE: ledger `- [x] T02:` with CHECK `bash scripts/development/check-real-edge-journey.sh` EXPECT `REAL_EDGE_JOURNEY_OK`; evidence names that command and sentinel, not only `DEVELOPMENT_EDGE_ROUTE_CONTRACT_OK`.
