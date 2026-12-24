# Gates: complete deterministic provenance and typed refusal

Scope: Preserve the repository engine's complete bounded admission audit and exact typed refusal vocabulary without authorizing propagation.

- [x] V1: One engine pass returns each requested subject's full Admission audit plus the derived control set with deterministic receipt digests, issuer/group attribution and rejection counts.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-engine lib admission::tests::every_signed_receipt_occurrence_has_one_exact_bounded_classification && scripts/production-consumer/run-named-test.sh ratahq-engine lib admission::tests::admission_audit_and_controls_share_one_deterministic_decision && echo PCV1_V1_OK
  EXPECT: PCV1_V1_OK
  EVIDENCE: 2026-08-31 engine 70/70 and focused one-classification tests passed with exact receipt/policy provenance.

- [x] V2: The durable TrustResult contains that complete audit and exact retry/restart returns byte-identical provenance and manifest.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-service test consumer_service_journey complete_admission_provenance_is_deterministic_and_durable && echo PCV1_V2_OK
  EXPECT: PCV1_V2_OK
  EVIDENCE: 2026-08-31 repaired exact V2 passed 1/1 and final workspace consumer journey passed 13/13.

- [x] V3: Every reachable engine and client-authority refusal has a registered safe machine code; token existence remains non-enumerating and no backend/debug detail leaks.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-api test consumer_api exact_problem_codes_are_exhaustive_and_non_enumerating && echo PCV1_V3_OK
  EXPECT: PCV1_V3_OK
  EVIDENCE: 2026-08-31 API consumer 9/9 and mapping/security units passed exact threshold and non-enumeration coverage.

- [x] V4: Result and documentation state propagation-not-authorized and preserve the hidden-control/collusion limitation; no score or terminal attribution is claimed.
  CHECK: scripts/production-consumer/audit-contract.sh
  EXPECT: PRODUCTION_CONSUMER_CONTRACT_AUDIT_OK
  EVIDENCE: 2026-08-31 contract audit emitted `PRODUCTION_CONSUMER_CONTRACT_AUDIT_OK` after negative mutation checks.

## Retired checks

- V1: RETIRED 2026-12-24 the first engine and its receipt admission were removed (they had no service caller); a trust opinion names the release and parameters it used and counts the disputed records it left out; no successor for one classification per submitted receipt; SUCCESSOR: scripts/production-consumer/run-named-test.sh ratahq-service lib trust_opinion::tests::community_and_personal_opinions_reproduce_the_worked_vector && scripts/production-consumer/run-named-test.sh ratahq-service lib trust_opinion::tests::a_disputed_record_is_counted_and_left_out
- V2: RETIRED 2026-10-22 trust-input channel removed (remediation F-04, Step 11a); no consumer surface emits propagated standing
- V3: RETIRED 2026-10-22 historical named problem-code test is absent; current client-authority mappings, safe consumer refusals and service-error families have focused coverage; no successor for exhaustive engine-variant enumeration; SUCCESSOR: scripts/production-consumer/run-named-test.sh ratahq-api lib consumer::tests::every_client_auth_error_has_an_exact_safe_consumer_mapping && scripts/production-consumer/run-named-test.sh ratahq-api lib consumer::tests::consumer_refusal_codes_are_registered_or_collapse_fail_closed && scripts/production-consumer/run-named-test.sh ratahq-api lib consumer::tests::reachable_service_error_groups_have_exact_registered_mappings
