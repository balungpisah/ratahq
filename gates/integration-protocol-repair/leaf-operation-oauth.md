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
  EVIDENCE: Human OAuth is explicitly consent-only and `ConsentDecision` is its sole selected authority. Before consent, the transaction CAS-binds one exact immutable `HumanAuthorityOrigin`; the same person, participation-epoch, membership, binding, application and tenant coordinates propagate through every grant, code, access-token and refresh-family descendant. Successful code redemption atomically consumes the one code, records terminal `completed`, and records one initial issuance result with no second code/result or restore resurrection. The separate subjectless workload family remains complete and cannot synthesize a human or refresh family. Reviewed-consumer checks pass.

- [x] O4: Current authority is revalidated at every applicable human and workload grant cut, including token issue, introspection and protected effect; OIDC relying-party and OAuth authorization-server roles stay distinct.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check operation-oauth
  EXPECT: /OPERATION AND OAUTH MODELS: structurally consistent across declared consumers/
  EVIDENCE: OAuth, authentication-stack, session, system-context and integration cards require exact current equality with the immutable `HumanAuthorityOrigin` at issuance, redemption, refresh, introspection and protected effect; a successor participation epoch or membership never satisfies a predecessor origin. Subjectless workload mandate/grant cuts remain disjoint. Login/binding stays an OIDC relying-party concern and RataHQ API delegation a narrow OAuth authorization-server concern. Origin omission/substitution, undefined mandate and missing-success-terminal mutations fail.

- [x] O5: Lifecycle scenarios and destructive mutations reject rival status authorities, incomplete human transactions, fake-human workloads, stale grants, replay, client/tenant ambiguity and cancellation manufactured after effect.
  CHECK: bash scripts/test_integration_protocol_repair_checks.sh
  EXPECT: /INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK/
  EVIDENCE: The 2026-08-28 destructive run returned `INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK mutations=116`, retaining the earlier Operation/workload mutations and adding unbound-PAR qualification, exact human-origin plus canonical-person-cut binding/propagation, successor-substitution, refresh, completed-transaction, one-code/one-result, replay and restore-rebinding alarms.
