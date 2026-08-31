# Gates: strict client assertion and opaque-token authority

Scope: Authenticate one registered confidential workload client without treating authentication as authorization.

- [x] A1: The strict registered-key `private_key_jwt` profile validates exact client, audience, algorithm/key, time and mandatory one-use `jti`, rejecting duplicate/unknown/ambiguous claims and algorithm confusion.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test client_authentication strict_private_key_jwt_profile_is_fail_closed -- --exact 2>&1 && echo PCV1_A1_OK
  EXPECT: PCV1_A1_OK
  EVIDENCE: 2026-08-31 focused test passed (1 passed, 0 failed) and emitted `PCV1_A1_OK`; fixtures include duplicate/unknown JOSE and claim fields, scalar exact audience, wrong algorithm/key, bounded times, mandatory `jti`, and non-canonical base64url tail bits.

- [x] A2: Assertion replay, concurrent replay, hypothetical changed authority epochs and restart replay all refuse with stable typed reasons; this low-level gate does not claim a supported lifecycle transition.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test client_authentication assertion_replay_and_stale_authority_refuse_across_restart -- --exact 2>&1 && echo PCV1_A2_OK
  EXPECT: PCV1_A2_OK
  EVIDENCE: 2026-08-31 focused test passed (1 passed, 0 failed) and emitted `PCV1_A2_OK`; one shared authority admits exactly one of two raced consumers, serialized state refuses replay after restore, and caller-supplied changed current-authority fixtures refuse. Supported durable rotation/revocation is proved only by `leaf-client-lifecycle.md`.

- [x] A3: Tokens are opaque, high-entropy, short-lived, verifier-only at rest, revocable and bound to exact workload/client/application/tenant/environment/audience/purpose/scope epochs with no refresh or human variant.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test client_authentication opaque_workload_tokens_are_bounded_and_separately_authorized -- --exact 2>&1 && echo PCV1_A3_OK
  EXPECT: PCV1_A3_OK
  EVIDENCE: 2026-08-31 focused test passed (1 passed, 0 failed) and emitted `PCV1_A3_OK`; a 256-bit caller-CSPRNG token is capped at 600 seconds, only its SHA-256 verifier serializes, restore/revocation work, and scope/context/epoch mismatches refuse.

- [x] A4: No consumer-facing path accepts a registry credential reference, operator token, maintenance token, raw key or client assertion as direct operation authority.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test client_authentication authentication_is_never_operation_authorization -- --exact 2>&1 && echo PCV1_A4_OK
  EXPECT: PCV1_A4_OK
  EVIDENCE: 2026-08-31 focused test passed (1 passed, 0 failed) and emitted `PCV1_A4_OK`; assertions, operator-like strings, registry references and raw-key-like strings all fail the opaque-token verifier, while caller-selected tenant grant data is rejected.
