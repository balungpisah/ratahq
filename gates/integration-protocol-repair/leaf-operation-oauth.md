# Gates: operation and OAuth lifecycle authority

Scope: Give command effects and OAuth delegation one normative state model and singular aggregate ownership.

- [x] O1: One authoritative operation aggregate owns idempotency, semantic fingerprint, phase, effect knowledge, final outcome, transaction link and retention/tombstone behavior.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check operation-oauth
  EXPECT: /OPERATION AND OAUTH MODELS: structurally consistent across declared consumers/
  EVIDENCE: `operation-receipt-and-effect-lifecycle.md` assigns sole ownership to Application command/query/event, fixes the authenticated six-part idempotency scope, canonical fields, atomic target revision/causal link and non-reconstructive tombstone. The focused declared-consumer checker passed on 2026-08-28 without claiming semantic proof.

- [x] O2: HTTP, polling, batch/item and delivery states are exact projections of the operation aggregate with a complete transition table and irreversible-effect boundary.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check operation-oauth
  EXPECT: /OPERATION AND OAUTH MODELS: structurally consistent across declared consumers/
  EVIDENCE: The Operation card is the sole enum/transition authority; decision and API cards link without rival enums, scenario and consistency cards use only `cancellation-requested` plus `effect-already-committed`, and additive contradictions in decision, API, persistence and scenario fail the mutation suite.

- [x] O3: Human authorization-code and subjectless workload grant variants, with their clients, transactions, consent where applicable, grants, codes where applicable, access tokens and refresh policy, have owners, cardinalities, states and expiry/revocation/contest/recovery rules.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check operation-oauth
  EXPECT: /OPERATION AND OAUTH MODELS: structurally consistent across declared consumers/
  EVIDENCE: Registry owns `OAuthClient` and `WorkloadPrincipal`; Authority owns `WorkloadMandateDecision`, `WorkloadAuthorizationGrant`, `ClientCredentialsTransaction` and tagged access tokens. The workload variant is subjectless, has no refresh family, and has explicit suspension, revocation, incident, successor, retention and restore behavior.

- [x] O4: Current authority is revalidated at every applicable human and workload grant cut, including token issue, introspection and protected effect; OIDC relying-party and OAuth authorization-server roles stay distinct.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check operation-oauth
  EXPECT: /OPERATION AND OAUTH MODELS: structurally consistent across declared consumers/
  EVIDENCE: Human delegation retains six current-authority cuts; workload authority has separate mandate/grant creation, client-credentials issuance, introspection/revocation and protected-effect cuts. Fake/null humans, workload refresh, variant conversion and client-authentication-as-authorization are release-blocking and mutation-tested.

- [x] O5: Lifecycle scenarios and destructive mutations reject rival status authorities, fake-human workloads, stale grants, replay, client/tenant ambiguity and cancellation manufactured after effect.
  CHECK: bash scripts/test_integration_protocol_repair_checks.sh
  EXPECT: /INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK/
  EVIDENCE: The expanded suite passes 45 destructive mutations, including additive rival enums in four consumers, cancellation pseudo-state, missing workload owners/cuts, self-authorizing clients, fake/null subjects, workload refresh and principal conversion.
