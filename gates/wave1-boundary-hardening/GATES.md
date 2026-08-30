# Gates: wave-1 boundary hardening (findings 1–4)

Scope: Close library-fixable surfaces; leave irreducible host/process floors explicit and non-theatrical.

- [x] G1: Provider admission requires a domain-separated ed25519 signature under the route's configured adapter key; `VerifiedByExternalVerifier` alone is refused
  CHECK: cd /Users/laptopdp/Developer/sabrang/ratahq/engine && cargo test -p ratahq-authn --lib provider::tests -- --nocapture 2>&1 | tail -40
  EXPECT: test result: ok
  EVIDENCE: 11 provider::tests passed including `the_outcome_enum_alone_does_not_admit_without_a_signature`, `a_valid_signature_admits_regardless_of_outcome_enum`, `adapter_signature_faults_each_refuse` (2026-08-30)

- [x] G2: Identity privileged commands take sealed role capabilities; constructing `IdentityActor { role: TenantAdministrator, .. }` no longer opens admin gates
  CHECK: cd /Users/laptopdp/Developer/sabrang/ratahq/engine && cargo test -p ratahq-identity --lib -- --nocapture 2>&1 | tail -40
  EXPECT: test result: ok
  EVIDENCE: `role_capability_closes_self_asserted_admin_forgery` passed; 79 identity tests ok (2026-08-30)

- [x] G3: IdentityRegister sealed restore refuses structurally coherent but unsigned/wrong-key snapshots; seal+restore round-trips
  CHECK: cd /Users/laptopdp/Developer/sabrang/ratahq/engine && cargo test -p ratahq-identity sealed_restore -- --nocapture 2>&1 | tail -40
  EXPECT: test result: ok
  EVIDENCE: 4/4 sealed_restore_* tests passed (round-trip, bad sig, missing sig, wrong key) (2026-08-30)

- [x] G4: SessionAuthority sealed snapshot carries consumption/revocation; restore refuses unsigned state; a restored authority still treats a spent fact as spent
  CHECK: cd /Users/laptopdp/Developer/sabrang/ratahq/engine && cargo test -p ratahq-authn sealed_authority -- --nocapture 2>&1 | tail -40
  EXPECT: test result: ok
  EVIDENCE: 4/4 sealed_authority_* tests passed including `sealed_authority_restore_refuses_replayed_fact` (2026-08-30)

- [x] G5: Full wave-1 crates still pass
  CHECK: cd /Users/laptopdp/Developer/sabrang/ratahq/engine && cargo test -p ratahq-identity -p ratahq-authn -p ratahq-authz 2>&1 | tail -20
  EXPECT: test result: ok
  EVIDENCE: authn 74+7, authz lib+74 contract, identity 79 — all `test result: ok` (2026-08-30)

- [x] G6: Docs state residual floors (host bootstrap, key custody, cross-process) without claiming they are closed
  EVIDENCE: identity lib.rs THE IN-PROCESS TRUST BOUNDARY (bootstrap holder + snapshot key custody); authn lib.rs (adapter key sibling forgery closed; empty ::new still two realms; restore_sealed for restart); authz lib.rs (restore_sealed production path)
