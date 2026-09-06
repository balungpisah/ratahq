# Gates: tooling-edge

Scope: T02 current Caddy/API/shell route contract; T07 admission Compose validation in empty env. Own `deploy/development/**`, `scripts/development/check-edge-policy.sh`, `check-shell-edge-policy.sh`, `engine/ratahq-shell/README.md`. Preserve useful dirty deploy work; do not resurrect `/api/v1/trust/*`.

- [x] G1: Fixture-level Caddy routing allows current contribution/passport/demo methods and encoded IDs; retired trust/management/metrics stay denied.
  CHECK: bash scripts/development/check-edge-route-contract.sh
  EXPECT: DEVELOPMENT_EDGE_ROUTE_CONTRACT_OK
  EVIDENCE: `bash scripts/development/check-edge-route-contract.sh` -> DEVELOPMENT_EDGE_ROUTE_CONTRACT_OK. Disposable `caddy:2.10-alpine` (tls stripped, handlers copied from committed Caddyfile) forwarded POST token/typed-claims/lifecycle-events and GET encoded `raya:%2F%2F` projection/dispute paths to mocks (not edge 404); POST/GET trust, management, `/metrics`, wrong methods, `/operator/*`, demo-trust returned 404 without reaching mocks. Live probes `check-edge-policy.sh` / `check-shell-edge-policy.sh` now assert contribution and deny retired trust. This achieved mock contract does not close T02: the real proxy→API→shell integration and exact upstream URI/invariant validation remain open in `REMEDIATION-GATES.md`.

- [x] G2: `scripts/production-admission/check-engineering.sh` compose config succeeds without operator secrets; runtime still refuses missing real inputs.
  CHECK: env -u RATAHQ_SHELL_CREDENTIAL -u RATAHQ_SHELL_OPERATOR_TOKEN_FILE -u RATAHQ_SHELL_MANAGEMENT_BASE_URL -u ALERTMANAGER_CONFIG bash scripts/development/check-compose-config.sh && env -u RATAHQ_SHELL_CREDENTIAL -u RATAHQ_SHELL_OPERATOR_TOKEN_FILE -u RATAHQ_SHELL_MANAGEMENT_BASE_URL -u ALERTMANAGER_CONFIG bash scripts/production-admission/check-engineering.sh
  EXPECT: /DEVELOPMENT_COMPOSE_CONFIG_OK[\s\S]*PRODUCTION_ADMISSION_ENGINEERING_OK/
  EVIDENCE: same unset env, `bash scripts/development/check-compose-config.sh` -> DEVELOPMENT_COMPOSE_CONFIG_OK (fixture `deploy/development/fixtures/shell-credential.compose-config.json`; empty `RATAHQ_SHELL_CREDENTIAL` uses `:-` default; `--env-file /dev/null` missing password/domain fail closed naming the variable; fixture has no seed). Then `bash scripts/production-admission/check-engineering.sh` -> PRODUCTION_ADMISSION_ENGINEERING_OK. No `docker compose up`.
