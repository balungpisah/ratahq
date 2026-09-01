# Gates: two-channel socially useful Passport

Scope: implement the approved architecture correction without weakening fairness or claiming representative/production validity.

- [x] TC1: The Passport result contract separates immutable direct evidence from contextual propagation, and the contextual channel has typed confidence, coverage, context, lineage, and abstention states.
  EVIDENCE: `TrustResult` retains `evidence_admission` independently and adds a tagged `ContextualOrientationOutcome`; the public JSON Schema validates both available and abstained forms and rejects the legacy root abstention field.
- [x] TC2: Production keeps direct admission and deterministic manifest derivation unchanged and returns a typed unavailable contextual channel while propagation lacks authorization.
  EVIDENCE: the focused service and HTTP journey tests preserve deterministic admission/manifest replay, bind lineage to the exact manifest digest, report eligible/oriented coverage `0/0`, and return `PropagationNotAuthorized` with hidden-control and representative-validity limitations.
- [x] TC3: The development simulation evaluates propagated orientation only as a distinct cold-start channel, selects confidence/abstention using training data only, and reports matched-cell/cohort usefulness and harm without blending it into direct evidence.
  EVIDENCE: 48 propagation structures × 4 confidence policies evaluate 371 development cold-start targets after per-family training-only calibration; the pinned direct-row digest is unchanged. The selected development candidate requires positive trace-derived raw credit, publishes 28, and abstains on 343.
- [x] TC4: Captured-anchor, quorum amplification, bounded marginal gain, hidden-control, minimum-usefulness, held-out, representative-population, and affected-party limitations remain explicit and fail closed.
  EVIDENCE: trimmed-tail-2 has zero lone-capture gain and passes completion/marginal bounds; minimum coverage, cohort floors, `1/8` coverage-gap and `1/40` matched-cell harm ceilings are explicit development criteria. Hidden control remains false, prospective/held-out counts remain zero, and production still abstains.
- [x] TC5: Focused production and experiment tests, strict linting, deterministic replay, semantic-tamper rejection, and regression checks pass.
  EVIDENCE: `test_standing_two_channel_passport.sh` reports `ALL_STANDING_TWO_CHANNEL_PASSPORT_CHECKS_OK` with strict Clippy, focused service/API tests, dual replay, and pinned development digest `3a7170971d6fe1e02639b0e7619e3a6ab1fe16cea920539ea83e78b5e505c617`. The external-process journey compiles under Clippy but is not executed because no `RATAHQ_PROCESS_DATABASE_URL` is present.
- [x] TC6: Documentation describes the two-channel semantics, measured result, and exact remaining authorization boundary without calling contextual orientation trustworthiness.
  EVIDENCE: the experiment README, trust-output and network-standing cards, and PLAN status log distinguish contextual orientation from trustworthiness, direct evidence, substantive evidence sufficiency, representative validity, and production authority.
