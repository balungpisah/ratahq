---
type: Policy
title: Common independence and design-selection lineage
description: Material and high-consequence derivations are independent of Common at runtime and throughout method development, selection, tuning, and validation.
tags:
  - trust
  - standing
  - provenance
  - causal-independence
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Common independence and design-selection lineage

Common standing is a narrowly accessible orientation result, not a training target for consequential decisions. A `material-controlled` or `high-consequence` derivation is **Common-independent** only when both its runtime computation and the process that selected its method, configuration, objectives, and validation criteria are causally independent of relevant Common information. Deleting a serialized value after it influenced design does not erase that influence.

This policy distinguishes deliberate reconstruction from accidental equality without declaring every shared public fact contaminated. It assigns a reviewable causal boundary; it does not select a provenance system, development process, algorithm, or implementation language.

## Relevant Common information

For a proposed material/high derivation, **relevant Common information** includes person-level values, bands, ranks, reasons, availability, cohort membership or order, class-specific anchor or seed distributions, tuned methods or parameters, cached paths, thresholds, evaluation artifacts, and aggregates that disclose or enable reconstruction of the Common decisional prior for the same or a materially overlapping subject population, domain, time, or reliance question.

Independently public source objects, public vocabulary versions, constitutional rules, and general algorithm descriptions are not relevant Common information merely because Common also uses them. They remain eligible only through their own authority and provenance. A public Common method description may inform general scrutiny, but it cannot be used as an equality target, calibration oracle, candidate-selection objective, or shortcut for a materially overlapping recipient derivation.

## Two independent obligations

A conforming material/high derivation satisfies both obligations:

1. **Runtime independence.** Remove every Common result and Common-class derived artifact. The precommitted candidate-universe/selection rules, realized input eligibility, cohort construction, anchor or seed selection, semantic routes, method configuration, thresholds, and output remain unchanged. The `EligibilitySelectionSpecification` names the independently constituted selection procedure; the `EligibilitySnapshotRecord` names the source objects actually inspected, excluded or used; and the linked derivation/run records name the exact later computation.
2. **Development and selection independence.** In the counterfactual world where relevant Common information was unavailable from before candidate generation and precommitment through method selection, tuning, validation, and approval, the selection procedure and chosen configuration would remain materially unchanged. Relevant Common information may not become a comparison label, optimization target, stopping signal, tie-breaker, rejection criterion, benchmark, human memory cue, or post-hoc justification.

The deletion test is necessary evidence for runtime independence and is explicitly insufficient for development independence. Coincidental equality is allowed only when the development lineage independently establishes that no equality-seeking or Common-informed choice produced it. If the two-world causal judgment is unknown, the derivation is unavailable; uncertainty is not resolved by observing that the shipped runtime has no Common input.

## Design-selection lineage

Every material/high derivation carries a versioned **design-selection lineage** beginning before candidate generation, substantive protected eligibility selection, or access to relevant Common information. Its identity/digest is sealed into the `EligibilitySelectionSpecification` before Phase 2 may inspect candidate membership, so it cannot be reconstructed after seeing the realized snapshot. It records at least:

- the proposition, overlapping Common classes considered relevant, and the time boundary at which selection began;
- candidate method families, configuration space, admissibility constraints, evaluation datasets, objectives, metrics, stopping rules, and tie-breakers fixed before results;
- who proposed, implemented, evaluated, selected, approved, and reviewed each material choice, including their authorized exposure to relevant Common information;
- every comparison, tuning run, rejected candidate, material manual adjustment, exception, and external artifact that could have influenced selection;
- the runtime dependency manifest and Common-removal result;
- the development two-world judgment, its evidence, uncertainty, reviewer, version, and expiry or reopening conditions; and
- any lineage gap, exposure incident, or later discovery that could make the independence claim unavailable.

This lineage is a governance and derivation-provenance record, not evidence about the subject. It cannot be used to infer that an exposed designer acted maliciously. It exists to determine whether the selection may execute and the derivation class may be used. A final run record, favorable output, or coincidentally clean runtime dependency set cannot backfill or endorse missing pre-selection lineage.

## Roles and information boundary

The chartered derivation-policy authority approves admissible candidate families and precommitment rules. A designated selection authority chooses the material/high method only under the recorded procedure. The independent derivation reviewer verifies both runtime and development independence. The selection authority and reviewer must be Common-blind to all relevant Common information for the overlapping scope—including person-level outputs, class-specific tuned methods/parameters, anchors, cohorts, order, and Common-derived evaluation artifacts—from before precommitment until approval. Independently published general algorithm descriptions may be known only when the lineage shows they were not used to imitate, calibrate against, or preserve the overlapping Common decisional prior.

A Common operator or other Common-exposed contributor may maintain Common, publish general method documentation, identify a safety concern, or implement a nondiscretionary precommitted selection or derivation specification. They may not choose, tune, rank, reject, approve, materially adjust candidates, or change selection rules after protected candidate observation for an overlapping material/high derivation. A verified information barrier and role separation may make another team eligible; deleting files, relying on memory, or merely changing personnel after selection does not cure an already Common-informed design choice.

A reviewer does not prove independence by trusting an uncorroborated assertion alone. Review evidence may include dated precommitments, access/exposure records, candidate and evaluation lineage, independent replication of the selection procedure, and the two counterfactuals above. Architecture may choose how to realize these records, but it must preserve their decision meaning and contestability.

## Failure and lifecycle

A missing, incomplete, contradictory, expired, post-candidate-observation, or materially Common-exposed lineage makes selection and the entire derivation class unavailable for the overlapping material/high scope. The selector emits no usable `EligibilitySnapshotRecord`. It cannot be repaired by relabeling the method as public, blessing an observed eligibility set, recomputing the same output from public runtime inputs, or using the result only as a preliminary filter. A genuinely fresh, Common-blind team may create a new version under a new precommitment and `EligibilitySelectionSpecification`; it does not retroactively cleanse the rejected version.

Later evidence that Common influenced a material choice invalidates the affected selection specification, snapshot, derivation specification, run/result and dependent publication; preserves audit and contest records; notifies authorized recipients according to consequence; and requires a wholly new four-phase independent derivation or refusal. A coincidentally equal result remains eligible when its precommitted and recorded independent procedure passes; equality alone neither proves dependence nor independence.

This contract specializes the [semantic dependency model](semantic-object-and-dependency-model.md), [network-standing modes](network-standing.md), [bounded reliance proposition](reliance-proposition.md), and [decision rights](../governance/decision-rights.md).

The Stage 11 [computation contract](standing-propagation-computation-contract.md) keeps Common, recipient-relative and Internal experiment selection specifications, snapshots, releases, parameter sets, runs, caches and explanations noninterchangeable. External `ModeScope` is fixed before parameters and cross-mode successors are schema-invalid; its only active scope is Internal experiment. The [method governance contract](../governance/standing-method-governance.md) additionally requires Common-blind candidate generation, objectives, cohorts, anchors, tuning, validation, selection, review and approval for any future overlapping material/high scope; a person-facing release remains unavailable when that lineage is absent or exposed. The [first](../prior-art/standing-propagation-cold-review-reconciliation.md) and [renewed](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md) reconciliations retain this fail-closed boundary; neither semantic-coordinate nor denominator repair weakens Common independence.
