# Gates: standing propagation computation and parameters

Scope: An exact computation contract and exhaustive governed parameter registry for the selected experimental path.

- [x] C1: Input snapshots, typed edge semantics, semantic eligibility, seeds/anchors, normalization and dependent-source discounting are exact and mode-specific.
  EVIDENCE: `standing-propagation-computation-contract.md` lines 22–64 bind the exact four-phase tuple and three isolated modes; lines 74–106 define authorized normalized anchors, exact time factors, snapshot-wide canonical-dependency collapse and row-substochastic normalization without upgrading weak support.

- [x] C2: Restart, attenuation, depth, decay, confidence, uncertainty, graph coverage, convergence, determinism and withholding are specified without inventing production calibration.
  EVIDENCE: Computation lines 66–70 fix exact rational determinism; lines 84–146 define attenuation, bucketed time decay, clipped restart, exact sink conservation, contraction, hard depth, convergence and residual; lines 148–166 define non-offsetting uncertainty/coverage and fail-closed withholding. Registry lines 38–52 and 76–86 leave uncalibrated values unset and identify only four justified experiment-starting states.

- [x] C3: Signed, negative and conflicting evidence have exact non-cancellation, safety and explanation behavior.
  EVIDENCE: Computation lines 168–172 categorically exclude Negative, Cautionary, Contradicted, Disputed, Missing and Resolved-unfavorable material from weights/seeds/cancellation, preserve exact nonpropagating roles and make unauthorized protected material noninterfering.

- [x] C4: Explanation traces, run identity, lineage, incremental/full-rebuild equivalence, invalidation and replay consequences are exact.
  EVIDENCE: Computation lines 22–31 bind immutable selection/snapshot/specification/run identities and successor-only parameters; lines 174–188 require mass-reconciling protected traces, safe projections, separately sealed counterfactuals, zero-tolerance semantic incremental/full equivalence, invalidation and exact historical replay/unavailability.

- [x] C5: Common, recipient-relative and experiment modes are separate; material/high runtime, candidate, tuning, validation and approval remain Common-independent.
  EVIDENCE: Computation lines 56–64 define noninterchangeable Common, recipient-relative and Internal experiment input/output/release namespaces, disable both person-facing modes, quarantine experiments, and require Common independence across runtime, candidate space, objectives, cohorts, anchors, tuning, validation, selection and approval.

- [x] C6: Every parameter family records type, meaning, unit, bounds, experimental default or explicit unset status, scope, affected phase, interactions, unsafe combinations, owner, approval, prerequisite metrics, rollback and expiry.
  EVIDENCE: `standing-parameter-registry.md` lines 22–34 define canonical governed types/states/scopes; its paired tables at lines 38–70 and 76–100 exhaustively cover 22 parameter families with every required field. Lines 102–114 make completeness and compatibility conjunctive; lines 122–124 justify four experiment-only starting states and leave all other uncalibrated values unset.

- [x] C7: Consent, privacy, semantic eligibility, noninterference, consequence limits, constitutional authority and Common-independence are explicitly non-tunable invariants.
  EVIDENCE: Computation lines 190–198 and registry lines 116–120 categorically exclude consent/authority, privacy/noninterference, semantic and lifecycle eligibility, identity/influence, purpose/consequence, Common boundaries/independence, adverse routing, output/remedy authority, four-phase order and production no-propagation from tuning or emergency widening.

## Four-pass audit

1. **Implementation:** authored the exact experimental computation and complete parameter schema only in the two owned knowledge cards, preserving production direct evidence/no propagation.
2. **Domain-expert reread:** traced selection → typed snapshot → anchors/dependencies/transition → clipped restart → uncertainty/explanation → immutable run/replay; corrected dependency collapse to span the whole snapshot so copied Observations cannot multiply across source nodes.
3. **Defect hunt:** `python3 scripts/okf_lint.py knowledge` reports `OKF 0.2 VALID`; the registry audit measured 22 parameter families with paired specification/governance rows; unfinished-marker and `git diff --check` scans are clean.
4. **Polish:** reconciled the experimental-default count, made `GovernedState` serialization explicit, reread C1–C7 against the two final cards, and found no further in-scope correction.
