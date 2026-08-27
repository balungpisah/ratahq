# Gates: human identity and application membership

Scope: Rebase normative identity semantics without pretending that technology can perfectly prove biological uniqueness.

- [x] H1: `SubjectId` has one current referent—one actual human—and all conflicting identity-context/persona doctrine is removed or explicitly historical.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check identity
  EXPECT: /HUMAN IDENTITY MODEL: complete/
  EVIDENCE: 2026-08-28 direct run returned `HUMAN IDENTITY MODEL: complete`; an owned-scope exhaustive `rg` found no active former-doctrine phrase, with the only retained match explicitly labeled `Superseded identity note` or pre-2026-08-28 history.

- [x] H2: Provisional identity, suspected duplicate, contested binding, canonical merge and erroneous-merge split have explicit owners, states, safeguards and invalidation consequences.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check identity
  EXPECT: /HUMAN IDENTITY MODEL: complete/
  EVIDENCE: 2026-08-28 direct identity check passed. The canonical-person contract separates root continuity, control-risk/controller grants, resolution cases and data disposition; supplies complete states/transitions, exact current-effect combinations, merge/split application manifests, restore precedence, notice, appeal and remedy; and never turns suspicion or erasure into trust standing.

- [x] H3: OAuth and direct signup create, bind, suspend, reactivate, terminate or succeed application memberships many-to-one to a human through one Identity-owned state machine; one external principal cannot have two active human bindings.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check membership
  EXPECT: /APPLICATION MEMBERSHIP MODEL: structurally consistent across declared consumers/
  EVIDENCE: Identity is now the singular owner across the reviewed consumer inventory. The canonical cards define the orthogonal person facts/current-effect predicate, one-current `ParticipationEpoch`, complete membership and immutable-binding lifecycles, atomic first-membership activation, provisional proposed-epoch binding, disjoint create versus suspended-only reactivate, fresh post-terminal membership/handle/binding successors, payload erasure without root death, and surviving claims without inherited authority. The checker and 118-mutation suite reject overloaded status, suspended-control bypass, rival ownership, resurrection, binding reparenting, claim rebinding, blanket termination of protected continuity and restore weakening.

- [x] H4: Each `ApplicationId` has exactly one owning `TenantId`, and no competing installation aggregate or ambient cross-tenant authority remains.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check membership
  EXPECT: /APPLICATION MEMBERSHIP MODEL: structurally consistent across declared consumers/
  EVIDENCE: 2026-08-28 direct membership check passed; both registry and identity contracts say one `ApplicationId` has exactly one owning `TenantId`, reject authoritative `InstallationId`, and require a separate tenant-owned application registration for each tenant-facing integration.

- [x] H5: Identity/signup/link/unlink/recovery/merge/split scenarios and negative mutations reject duplicate creation, silent merge, stale authority and cross-application correlation.
  CHECK: bash scripts/test_integration_protocol_repair_checks.sh
  EXPECT: /INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK/
  EVIDENCE: 2026-08-28 direct run returned `INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK mutations=118`. Owned architecture/stress scenarios cover OAuth/direct signup, principal races, same-principal terminal rejoin, provider recycling, canonical-person valid/invalid combinations, controller recovery, duplicate cases, re-entry, participation activation, merge/split, erasure/restore, invalidation/rebuild and two-application non-correlation.
