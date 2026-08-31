# Gates: complete deterministic provenance and typed refusal

Scope: Preserve the repository engine's complete bounded admission audit and exact typed refusal vocabulary without authorizing propagation.

- [x] V1: One engine pass returns each requested subject's full Admission audit plus the derived control set with deterministic receipt digests, issuer/group attribution and rejection counts.
  CHECK: cd engine && cargo test --locked -p ratahq-engine admission::tests::every_signed_receipt_occurrence_has_one_exact_bounded_classification -- --exact && cargo test --locked -p ratahq-engine admission::tests::admission_audit_and_controls_share_one_deterministic_decision -- --exact 2>&1 && echo PCV1_V1_OK
  EXPECT: PCV1_V1_OK
  EVIDENCE: 2026-08-31 engine 70/70 and focused one-classification tests passed with exact receipt/policy provenance.

- [x] V2: The durable TrustResult contains that complete audit and exact retry/restart returns byte-identical provenance and manifest.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test consumer_service_journey complete_admission_provenance_is_deterministic_and_durable -- --exact 2>&1 && echo PCV1_V2_OK
  EXPECT: PCV1_V2_OK
  EVIDENCE: 2026-08-31 repaired exact V2 passed 1/1 and final workspace consumer journey passed 13/13.

- [x] V3: Every reachable engine and client-authority refusal has a registered safe machine code; token existence remains non-enumerating and no backend/debug detail leaks.
  CHECK: cd engine && cargo test --locked -p ratahq-api --test consumer_api exact_problem_codes_are_exhaustive_and_non_enumerating -- --exact 2>&1 && echo PCV1_V3_OK
  EXPECT: PCV1_V3_OK
  EVIDENCE: 2026-08-31 API consumer 9/9 and mapping/security units passed exact threshold and non-enumeration coverage.

- [x] V4: Result and documentation state propagation-not-authorized and preserve the hidden-control/collusion limitation; no score or terminal attribution is claimed.
  CHECK: scripts/production-consumer/audit-contract.sh
  EXPECT: PRODUCTION_CONSUMER_CONTRACT_AUDIT_OK
  EVIDENCE: 2026-08-31 contract audit emitted `PRODUCTION_CONSUMER_CONTRACT_AUDIT_OK` after negative mutation checks.
