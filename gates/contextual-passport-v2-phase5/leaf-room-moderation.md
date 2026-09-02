# Gates: Contextual Passport v2 Phase 5 room-moderation projection

Scope: Prove the additive internal room projection, nonzero newcomer baseline, frozen prior-epoch
weights, strict consumer/Passport parameter separation, governor-authenticated grouping, and bounded
individual/control/principal/reciprocal bonuses. Meeting this leaf authorizes no Phase 6, production
activation, external pilot, person-facing numeric weight, or relaxation of
`propagation-not-authorized`.

- [x] CP5-1: Every Phase 5 projection and Phase 4 prerequisite regression test executes with zero
  failures.
  CHECK: python3 scripts/check_contextual_passport_v2_phase5.py --service
  EXPECT: CPV2_PHASE5_SERVICE_OK
  EVIDENCE: 2026-09-02 service runner passed 134/134 with all 13 required Phase 5 and prerequisite tests present.

- [x] CP5-2: Newcomers receive a positive exact baseline, shared-control handles split one canonical
  baseline without group disclosure, and prior reliability bonuses remain exact and capped.
  CHECK: python3 scripts/check_contextual_passport_v2_phase5.py --service
  EXPECT: CPV2_PHASE5_SERVICE_OK
  EVIDENCE: 2026-09-02 baseline tests proved one rational unit per established control budget, positive fractional delivery across shared handles, zero-history equality, exact lower-quantile bonus arithmetic, and 1x/1.25x/1.5x/2x policy caps.

- [x] CP5-3: Current-epoch/post-freeze snapshots, policy overreach, and non-reproducing projections
  refuse; current votes are absent from the projection contract.
  CHECK: python3 scripts/check_contextual_passport_v2_phase5.py --freeze
  EXPECT: CPV2_PHASE5_FREEZE_OK
  EVIDENCE: 2026-09-02 freeze runner passed 134/134 with all three named freeze, policy-separation, and replay tests.

- [x] CP5-4: Individual, control, principal, and reciprocal bonuses cannot multiply; incomplete or
  forged grouping refuses under the continuity governor.
  CHECK: python3 scripts/check_contextual_passport_v2_phase5.py --budgets
  EXPECT: CPV2_PHASE5_BUDGETS_OK
  EVIDENCE: 2026-09-02 budget runner passed all six named cap/grouping tests, independently exercising shared-control, principal, and reciprocal caps plus real Ed25519 tenant-bound governor authentication.

- [x] CP5-5: Workspace and all prior Contextual Passport gates pass with only the documented seventeen
  environment-gated failures and unchanged production abstention.
  CHECK: python3 scripts/check_contextual_passport_v2_phase5.py --all
  EXPECT: CPV2_PHASE5_ALL_OK
  EVIDENCE: 2026-09-02 Phase 5 all-run passed service/freeze/budget/workspace/regression branches; Phase 4 and Phase 3 disposable PostgreSQL gates remained green and production retained PropagationNotAuthorized.
