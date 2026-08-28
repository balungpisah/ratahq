# Gates: live method releases and standing governance

Scope: Safe immutable live tuning and separated governance without widening authority or rewriting history.

- [x] G1: `MethodRelease` and `ParameterSetVersion` are immutable signed records with draft through retirement lifecycle and exact validation artifacts.
  EVIDENCE: `method-release-and-live-tuning.md` lines 18, 22–51 define both signed content-complete records, separate digest-bound validation/review decisions, append-only draft-to-retired states and no reverse transition.

- [x] G2: Activation is atomic only at a derivation/run boundary; each run pins one exact method/parameter pair and stale instances fail closed without mid-run change.
  EVIDENCE: `method-release-and-live-tuning.md` lines 53–65 specify one atomic activation epoch/pair, Phase-3 pinning, no mid-run change, bounded drain, signed expiry, exact multi-instance attestation and `method-unavailable` on mismatch/staleness.

- [x] G3: Simulation, shadow, canary/cohort isolation, scheduling, observation, suspension, supersession and retirement are specified without discriminatory experimentation.
  EVIDENCE: `method-release-and-live-tuning.md` lines 43–49 and 67–76 define scheduling through retirement plus staged simulation/shadow/canary/cohort controls, protected observation and categorical anti-targeting/person-effect limits.

- [x] G4: Rollback creates an auditable successor, preserves historical results, handles caches/projections/invalidation/replay/explanations and defines automatic narrowing/disable triggers.
  EVIDENCE: `method-release-and-live-tuning.md` lines 78–100 define predeclared automatic safe triggers, fail-closed fencing, ex-ante-approved rollback successors, cache/projection invalidation, new four-phase rebuilds, exact historical replay and versioned explanations.

- [x] G5: A propagation kill switch can narrow or disable output classes but cannot widen evidence, semantic, purpose, audience or consequence authority.
  EVIDENCE: `method-release-and-live-tuning.md` lines 86–90 define the signed dual-controlled `EmergencyRestriction`, its permitted narrowing/disable actions and explicit evidence/edge/semantic/purpose/audience/consequence widening prohibitions.

- [x] G6: Proposal, validation, independent review, approval, activation, suspension and retirement have separated roles, emergency narrowing powers and renewed-review thresholds.
  EVIDENCE: `standing-method-governance.md` lines 39–86 assign seven separated roles, an eight-step decision sequence, exhaustive review-renewal triggers and time-bounded emergency narrowing with retrospective review.

- [x] G7: Public method manifests, audit, dual control and anti-targeting rules prevent covert boosts to people, communities, tenants or applications.
  EVIDENCE: `standing-method-governance.md` lines 88–104 require public entries for every lifecycle act, disclose every result-affecting value/rule/failure, enforce independent dual control, ban target-specific overrides and audit every control action.
