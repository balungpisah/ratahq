# Gates: 1.2.1 SEC-03 recovery credential/attempt binding

Scope: Recovery requires actual UV and subject/attempt-bound independent proof; UV-from-label stays fixed

Owned paths: `engine/ratahq-authn/src/recovery.rs`, `engine/ratahq-authn/src/provider.rs`, `engine/ratahq-authn/src/fact.rs`, related authn tests; SEC-03 block in `REMEDIATION-GATES.md`. Coordinate with SEC-01/SEC-02 contracts; do not weaken them.

Full matrix: `audit/2026-09-05/security.md` SEC-03. Ledger REVIEW residual: bind independently enrolled credential to subject+attempt; durable consumption of the original ceremony across attempts; foreign credential with matching context; re-admission of one assertion into another attempt.

- [x] G1: failing-before regression exists, then passes after the fix
  CHECK: python3 ../../../audit/2026-09-05/check_regression.py engine ratahq-authn SEC-03
  EXPECT: REGRESSION_PASSED: SEC-03:
  EVIDENCE: 2026-09-07 `REGRESSION_PASSED: SEC-03: 6 executed` (presence-only UV refuse, UV restore, foreign/unknown/stale, ceremony consume across attempts, legitimate once, expired/withdrawn)

- [x] G2: presence-only admitted passkey never satisfies a UV-required recovery profile
  EVIDENCE: `remediation_sec_03_presence_only_passkey_never_satisfies_uv_required_profile` (recovery.rs:1732) refuses PROFILE_RECOVERY with REASON_RECOVERY_USER_VERIFICATION_UNSATISFIED; presence profile still restores without UserVerificationObserved

- [x] G3: proof for another subject, application, or attempt is refused
  EVIDENCE: `remediation_sec_03_rejects_foreign_unknown_and_stale_recovery_passkeys` (recovery.rs:1821) — foreign subject OWNER_MISMATCH, unknown NOT_ENROLLED, foreign application ASSERTION_MISMATCH, stale enrollment STALE

- [x] G4: one signed passkey assertion cannot be re-admitted into another attempt
  EVIDENCE: `remediation_sec_03_consumes_a_provider_ceremony_across_attempts_and_restore` (recovery.rs:1998) second and post-restore third attempts get REASON_RECOVERY_PASSKEY_CEREMONY_REPLAYED; VerifiedProviderAssertion is not Clone (provider.rs:452)

- [x] G5: expired, withdrawn, or reused proof cannot be promoted at restore-control
  EVIDENCE: `remediation_sec_03_expired_and_withdrawn_passkey_proofs_refuse_at_restore` (recovery.rs:2127); UV-ok test reuses restore with REASON_RECOVERY_ATTEMPT_TERMINAL

- [x] G6: identity-owner evidence binds the credential to subject+attempt (not caller-stamped marker fields alone)
  EVIDENCE: `consume_recovery_passkey_challenge` (session.rs:944) requires enrollment key match on application, subject_binding, namespace, issuer, credential_handle and live epoch pair before consuming the ceremony

- [x] G7: SEC-03 ledger box is checked with REVIEW residual closed or explicitly narrowed
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('SEC03_CLOSED' if '- [x] SEC-03:' in t else 'SEC03_OPEN')"
  EXPECT: SEC03_CLOSED
  EVIDENCE: REMEDIATION-GATES.md `- [x] SEC-03:` REVIEW CLOSED 2026-09-07
