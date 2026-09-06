# Gates: authz

Scope: SEC-10, SEC-09, RT-01. Own `engine/ratahq-authz/**`. Full matrices in `security.md` and `runtime-test-challenge.md`. PLAN.md contracts 8, 9, 37.

- [x] G1: SEC-10 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-authz SEC-10
  EXPECT: REGRESSION_PASSED: SEC-10:
  EVIDENCE: `REGRESSION_PASSED: SEC-10: 5 executed` — `remediation_sec_10_branching_obligations_follow_named_parent`, `remediation_sec_10_revoked_named_parent_is_not_bypassed_via_sibling`, `remediation_sec_10_invalid_first_candidate_does_not_mask_valid_second`, `remediation_sec_10_named_parent_scope_and_depth_still_bind`, `remediation_sec_10_prohibition_outranks_complete_paths`.

- [x] G2: SEC-09 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-authz SEC-09
  EXPECT: REGRESSION_PASSED: SEC-09:
  EVIDENCE: `REGRESSION_PASSED: SEC-09: 5 executed` — deny→grant→permit immediately; revoke→deny plus sealed restore; capacity stale-eviction; incomplete ledger schema refused; grants at authority generation 0 refused at restore.

- [x] G3: RT-01 exhausted policy version cannot activate a further rotation; prose matches the finite ceiling.
  EVIDENCE: `POLICY_VERSION_HEADROOM` remains `1024`; `POLICY_VERSION_ACTIVATION_CEILING` remains `u64::MAX - 1024`; `POLICY_VERSION_LAST_ORDINARY + 1 == CEILING`. After last ordinary is active, next activation is `AuthzError::PolicyVersionDomainExhausted` (not a lowered ceiling). `cargo test --locked -p ratahq-authz --all-features remediation_rt_01`: lib `remediation_rt_01_v1_snapshot_schema_is_refused` ok; integration `remediation_rt_01_exhausted_policy_version_refuses_next_activation` and `remediation_rt_01_exhausted_state_restores_and_still_refuses` ok (3 passed). `engine/ratahq-authz` has no remaining “room to rotate” / “reserve leaves future rotation” claim. Recovery is a new versioned authority (`pdp-snapshot:v2`), not shrinking the same u64.

## Passes

1. **Implement.** `resolve()` walks each live candidate’s declared `parent` lineage and unions that path’s obligations. Grant/revoke bump `DelegationAuthorityGeneration` and the decision cache keys on it with policy/revocation/context. Last ordinary policy version exhausts the domain.
2. **Expert reread.** Cheap version: pick first live grant to the current actor (the SEC-10 bug) or bump generation only on revoke (the SEC-09 bug) or lower `HEADROOM` (the RT-01 non-fix). Replaced: named-parent walk; grant-time refusal of a dead named parent; generation on grant and revoke; restore installs the persisted generation; dedicated `PolicyVersionDomainExhausted`.
3. **Defect hunt.** Sibling bypass via policy-collapsed named parent (child grant still live); invalid lexically-first path masking a later complete path; cached policy-backed denial surviving a grant; incomplete ledger JSON; generation 0 with grants; restored exhausted policy still refuses; v1 snapshot schema refused. Prohibitions and `MAX_DELEGATION_DEPTH` still win.
4. **Polish.** Snapshot signing domain `ratahq:authz:pdp-snapshot:v2` and `PDP_SNAPSHOT_SCHEMA_VERSION = 2`. rustfmt. Crate tests `8 + 86` passed.

## Decisions

- Restore **installs** the persisted authority generation rather than bumping again, so a sealed round-trip stays equal to the snapshot; the process-local cache starts empty and cannot resurrect a denial.
- Signed schema bump is fail-closed: missing `authority_generation` and snapshot schema v1 refuse restore. The u64 activation ceiling is not lowered.
