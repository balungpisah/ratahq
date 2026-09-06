# Gates: authn

Scope: SEC-01, SEC-02, SEC-03, SEC-11, SEC-RISK-01. Own `engine/ratahq-authn/**`. Full matrices in `audit/2026-09-05/security.md`. Follow PLAN.md contracts 5–7, 10, 35.

Schema versions: `ratahq-provider-assertion/2`, `ratahq-session-claim/2`, `ratahq-authentication-fact/2` (`AUTHENTICATION_FACT_DIGEST_DOMAIN` `ratahq:authn:authentication-fact:v2`). v1 assertions/claims refuse accept/verify/restore.

- [x] G1: SEC-01 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-authn SEC-01
  EXPECT: REGRESSION_PASSED: SEC-01:
  EVIDENCE: test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 85 filtered out; finished in 0.02s | REGRESSION_PASSED: SEC-01: 4 executed | signing binds identity plus authenticated_at, assertion_expiry, user_presence, user_verification, verification_outcome; signed NotVerified still admits; require_verified_by_external_verifier fails; tamper → SignatureInvalid; v1 refused

- [x] G2: SEC-02 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-authn SEC-02
  EXPECT: REGRESSION_PASSED: SEC-02:
  EVIDENCE: test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 85 filtered out; finished in 0.05s | REGRESSION_PASSED: SEC-02: 4 executed | SessionClaim and AuthenticationFact record both family epochs; verify iff application_epoch >= live AND binding_epoch >= live; no max cut; exhaustion returns current MAX without journaling accepted; v1 claims refuse verify/restore

- [x] G3: SEC-03 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-authn SEC-03
  EXPECT: REGRESSION_PASSED: SEC-03:
  EVIDENCE: test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 86 filtered out; finished in 0.01s | REGRESSION_PASSED: SEC-03: 3 executed | ChallengedRecoveryFactors retains assertion UV, subject, attempt, application, expiry, route fingerprint; AdditionalPasskey label never implies UV; presence-only cannot restore UV-required profile; foreign/expired/withdrawn/reused proofs refuse

- [x] G4: SEC-11 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-authn SEC-11
  EXPECT: REGRESSION_PASSED: SEC-11:
  EVIDENCE: test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 87 filtered out; finished in 0.00s | REGRESSION_PASSED: SEC-11: 2 executed | ProviderRouteRegistry::replace / SessionAuthority::replace_route remove old fingerprint by stable identity(); register remains additive; tests assert !contains_fingerprint(old)

- [x] G5: SEC-RISK-01 privacy claims match the implemented handle construction (keyed or explicitly narrowed).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-authn SEC-RISK-01
  EXPECT: REGRESSION_PASSED: SEC-RISK-01:
  EVIDENCE: test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 87 filtered out; finished in 0.00s | REGRESSION_PASSED: SEC-RISK-01: 2 executed | Unkeyed SubjectBinding::new is dictionary-matchable (test reproduces alice from a candidate list). Dictionary-resistance requires SubjectBinding::bind_keyed + SubjectBindingKey (redacted Debug, no Serialize). Crate/module docs state this; they no longer claim non-correlation against known subject IDs.
