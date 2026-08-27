# Gates: operation and OAuth lifecycle authority

Scope: Give command effects and OAuth delegation one normative state model and singular aggregate ownership.

- [x] O1: One authoritative operation aggregate owns idempotency, semantic fingerprint, phase, effect knowledge, final outcome, transaction link and retention/tombstone behavior.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check operation-oauth
  EXPECT: /OPERATION AND OAUTH LIFECYCLES: complete/
  EVIDENCE: `operation-receipt-and-effect-lifecycle.md` assigns sole ownership to Application command/query/event, fixes the authenticated six-part idempotency scope, canonical fields, atomic target revision/causal link and non-reconstructive tombstone. Focused checker returned `OPERATION AND OAUTH LIFECYCLES: complete` on 2026-08-28.

- [x] O2: HTTP, polling, batch/item and delivery states are exact projections of the operation aggregate with a complete transition table and irreversible-effect boundary.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check operation-oauth
  EXPECT: /OPERATION AND OAUTH LIFECYCLES: complete/
  EVIDENCE: The Operation card contains the phase table, effect-knowledge and final-outcome definitions, exhaustive valid-combination table, total HTTP/polling mapping, atomic/independent batch rules and cancellation boundary; shared module/state/persistence cards reject rival authorities. Focused checker passed.

- [x] O3: Client, authorization transaction/PAR, consent, grant, code, access token and refresh family have owners, cardinalities, states and expiry/revocation/contest/recovery rules.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check operation-oauth
  EXPECT: /OPERATION AND OAUTH LIFECYCLES: complete/
  EVIDENCE: `oauth-delegation-and-grant-lifecycle.md` inventories all seven aggregates with singular owners and exact relations, provides per-aggregate state machines, and specifies suspension, transfer, unlink, revocation, expiry, contest, recovery, duplicate correction, retention and restore. Focused checker passed.

- [x] O4: Current authority is revalidated at PAR, approval, code redemption, token/refresh issuance, introspection and protected effect; OIDC relying-party and OAuth authorization-server roles stay distinct.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check operation-oauth
  EXPECT: /OPERATION AND OAUTH LIFECYCLES: complete/
  EVIDENCE: The OAuth card defines six mandatory current-authority cuts and an explicit OIDC-RP/OAuth-AS separation matrix with distinct issuer/audience/client/key/parser/session/endpoint scopes. Module catalog and system context carry the same ownership. Focused checker passed.

- [x] O5: Lifecycle scenarios and destructive mutations reject rival status authorities, stale grants, replay, client/tenant ambiguity and cancellation manufactured after effect.
  CHECK: bash scripts/test_integration_protocol_repair_checks.sh
  EXPECT: /INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK/
  EVIDENCE: Required verification/release blockers cover state combinations, same/different fingerprints, commit/cancel races, complete batches, stale authority at all six cuts, code replay, refresh reuse and role/client/tenant confusion. `bash scripts/test_integration_protocol_repair_checks.sh` returned `INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK`; reference architecture, persistence and OKF checks also passed on 2026-08-28.
