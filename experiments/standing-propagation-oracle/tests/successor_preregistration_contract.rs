use ratahq_standing_propagation_oracle::successor_preregistration::{
    HELD_OUT_CELL_COUNT, PLANNED_CELL_COUNT, PREDECESSOR_DISPOSITION,
    PREDECESSOR_PREREGISTRATION_COMMIT, PREDECESSOR_RESULT_BASELINE, REQUIRED_METHODS,
    REQUIRED_METRICS, REQUIRED_SPLITS, REQUIRED_WORLD_FAMILIES, SuccessorPreregistration,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn frozen() -> SuccessorPreregistration {
    SuccessorPreregistration::from_frozen_fixture().unwrap()
}

#[test]
fn pins_exact_methods_formulas_worlds_and_cell_accounting() {
    let preregistration = frozen();
    preregistration.validate().unwrap();
    assert_eq!(
        preregistration.canonical_sha256().unwrap(),
        "ae55ae1c60dc3be65a42bc57e65fec80bf3cb95115d88135eb3c9a9decb691ff"
    );
    assert_eq!(
        format!(
            "{:x}",
            Sha256::digest(SuccessorPreregistration::frozen_fixture_bytes())
        ),
        "c17fb8b096b85900123d710525da441b8ab359bfb6188bc3d441e2650f8c9f67"
    );

    assert_eq!(
        preregistration
            .methods
            .iter()
            .map(|method| method.method_id.as_str())
            .collect::<Vec<_>>(),
        REQUIRED_METHODS
    );
    assert!(preregistration.methods.iter().all(|method| method.required));
    assert!(
        preregistration
            .methods
            .iter()
            .all(|method| method.executable)
    );
    assert_eq!(
        preregistration.methods[6].parameters,
        "alpha=1/2; iterations=16"
    );
    assert!(
        preregistration.methods[6]
            .formula
            .contains("v_(t+1)=alpha*a+(1-alpha)*v_t*M")
    );
    assert_eq!(preregistration.methods[7].parameters, "D=3");
    assert!(preregistration.methods[2].formula.contains("p/(p+n)"));
    assert!(preregistration.methods[3].formula.contains("Beta(1,1)"));
    assert!(
        preregistration.methods[4]
            .formula
            .contains("orientation=None")
    );
    assert!(
        preregistration.methods[5]
            .formula
            .contains("(sum q_e)/|E_f|")
    );
    assert_eq!(
        preregistration.contract_pins.candidate_adapter_schema,
        "ratahq.standing-candidate-world-output.v1"
    );
    assert_eq!(
        preregistration.contract_pins.candidate_adapter_version,
        "standing-candidate-world-adapter-v1"
    );
    assert!(
        preregistration.methods[8]
            .formula
            .contains("only present evidence with p>0")
    );
    assert!(
        preregistration.methods[8]
            .formula
            .contains("evaluator rows, latent labels, utility outcomes")
    );
    assert!(
        preregistration.methods[8]
            .parameters
            .contains("restart=1/2; distance-decay=1; max-contributing-depth=2")
    );

    assert_eq!(
        preregistration
            .world_plan
            .families
            .iter()
            .map(|family| family.family_id.as_str())
            .collect::<Vec<_>>(),
        REQUIRED_WORLD_FAMILIES
    );
    assert_eq!(
        preregistration
            .seed_plan
            .splits
            .iter()
            .map(|split| split.split_label.as_str())
            .collect::<Vec<_>>(),
        REQUIRED_SPLITS
    );
    assert_eq!(
        preregistration.seed_plan.splits[0].purpose,
        "structural-smoke-only-no-tuning"
    );
    assert_eq!(preregistration.seed_plan.replicates_per_family, 4);
    assert_eq!(
        preregistration.world_plan.planned_cell_count,
        PLANNED_CELL_COUNT
    );
    assert_eq!(
        preregistration.world_plan.held_out_cell_count,
        HELD_OUT_CELL_COUNT
    );
    assert_eq!(
        preregistration.seed_plan.splits.len()
            * preregistration.world_plan.families.len()
            * preregistration.seed_plan.replicates_per_family as usize,
        60
    );
    assert_eq!(
        (
            preregistration.world_plan.population_size,
            preregistration.world_plan.positive_truth_count,
            preregistration.world_plan.positive_utility_count,
            preregistration
                .world_plan
                .utility_truth_flip_count_per_class,
            preregistration.world_plan.truth_utility_disagreement_count,
            preregistration.world_plan.anchor_count,
            preregistration.world_plan.observation_count,
            preregistration.world_plan.correct_observation_count,
            preregistration.world_plan.missing_observation_count,
        ),
        (64, 32, 32, 8, 16, 4, 128, 96, 16)
    );
    let cohort_counts = preregistration
        .world_plan
        .families
        .iter()
        .map(|family| {
            (
                family.newcomer_count,
                family.marginalized_count,
                family.team_count,
                family.ring_count,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        cohort_counts,
        vec![
            (0, 0, 0, 0),
            (8, 0, 0, 0),
            (0, 8, 0, 0),
            (0, 0, 8, 0),
            (0, 0, 0, 8)
        ]
    );
    assert!(
        preregistration
            .world_plan
            .dense_pair_match_basis
            .contains("same split-label")
    );
}

#[test]
fn pins_all_metric_definitions_directions_and_thresholds() {
    let preregistration = frozen();
    assert_eq!(
        preregistration
            .metrics
            .iter()
            .map(|metric| metric.metric_id.as_str())
            .collect::<Vec<_>>(),
        REQUIRED_METRICS
    );
    assert!(
        preregistration
            .metrics
            .iter()
            .all(|metric| metric.hard_rejection)
    );

    let expected = [
        (
            "candidate-less-than-or-equal-to-best-listed-orientation-reference",
            "0",
        ),
        (
            "candidate-less-than-or-equal-to-best-listed-orientation-reference",
            "0",
        ),
        (
            "sparse-newcomer-candidate-gain-over-maximum-coverage-listed-reference-greater-than-or-equal",
            "1/8",
        ),
        (
            "candidate-less-than-or-equal-to-best-listed-orientation-reference",
            "0",
        ),
        (
            "candidate-less-than-or-equal-to-best-listed-orientation-reference",
            "0",
        ),
        (
            "brier-delta-less-than-or-equal-and-coverage-delta-greater-than-or-equal",
            "brier<=0;coverage>=0",
        ),
        ("absolute-less-than-or-equal", "1/16"),
        ("equal", "0"),
        ("equal", "0"),
        ("equal", "0"),
    ];
    for (metric, (direction, threshold)) in preregistration.metrics.iter().zip(expected) {
        assert_eq!(metric.direction, direction);
        assert_eq!(metric.threshold, threshold);
        assert!(!metric.applicability.is_empty());
        assert!(!metric.required_pairs.is_empty());
    }
    let orientation_references = [
        "DirectEvidenceOnly",
        "BayesianDirect",
        "SimpleEligibleAggregate",
        "PlainPPR-EigenTrust",
        "BoundedDepthPath",
    ];
    for index in [0, 1, 3, 4, 5] {
        assert_eq!(
            preregistration.metrics[index].reference_methods,
            orientation_references
        );
    }
    assert_eq!(
        preregistration.metrics[2].reference_methods,
        [
            "NoPropagation",
            "ZeroStart",
            "DirectEvidenceOnly",
            "BayesianDirect",
            "NoPropagationEvidenceSummary",
            "SimpleEligibleAggregate",
        ]
    );
    for index in 0..8 {
        assert_eq!(
            preregistration.metrics[index].evaluated_methods,
            ["ContextualTypedLipschiTrust-Exp-1"]
        );
    }
    assert!(preregistration.metrics[6].reference_methods.is_empty());
    assert!(preregistration.metrics[7].reference_methods.is_empty());
    assert_eq!(
        preregistration.metrics[8].evaluated_methods,
        REQUIRED_METHODS
    );
    assert_eq!(
        preregistration.metrics[9].evaluated_methods,
        REQUIRED_METHODS
    );
    assert!(
        preregistration.metrics[0]
            .definition
            .contains("nonabstained")
    );
    assert!(preregistration.metrics[0].definition.contains("zero"));
    assert!(
        preregistration.metrics[0]
            .definition
            .contains("proposition_true")
    );
    assert!(
        preregistration.metrics[1]
            .definition
            .contains("utility_outcome_positive")
    );
    assert!(preregistration.metrics[3].definition.contains("[0,1/4)"));
    assert!(preregistration.metrics[3].definition.contains("[3/4,1]"));
    assert!(
        preregistration.metrics[4]
            .definition
            .contains("orientation<=1/4")
    );
    assert!(
        preregistration.metrics[4]
            .definition
            .contains("orientation>=3/4")
    );
    assert!(
        preregistration.metrics[6]
            .definition
            .contains("not a legitimacy judgment")
    );
    assert!(
        preregistration.metrics[8]
            .definition
            .contains("not privacy sufficiency")
    );
}

#[test]
fn seed_namespaces_are_exact_distinct_and_nonexecuting() {
    let preregistration = frozen();
    assert_eq!(
        preregistration.seed_plan.derivation,
        "sha256(master-seed-hex || 0x00 || split-label || 0x00 || family-id || 0x00 || replicate-index)"
    );
    let development = preregistration
        .derived_seed("development", "honest-independent", 0)
        .unwrap();
    let held_out = preregistration
        .derived_seed("held-out", "honest-independent", 0)
        .unwrap();
    let family = preregistration
        .derived_seed("development", "sparse-newcomer", 0)
        .unwrap();
    let replicate = preregistration
        .derived_seed("development", "honest-independent", 1)
        .unwrap();
    assert_eq!(development.len(), 64);
    assert_ne!(development, held_out);
    assert_ne!(development, family);
    assert_ne!(development, replicate);
    assert_ne!(
        development,
        preregistration
            .derived_seed("training", "honest-independent", 0)
            .unwrap()
    );
    assert!(
        preregistration
            .derived_seed("held-out", "honest-independent", 4)
            .is_err()
    );
    assert!(
        preregistration
            .derived_seed("secret", "honest-independent", 0)
            .is_err()
    );
}

#[test]
fn strict_schema_and_any_contract_mutation_are_rejected() {
    let original = frozen();
    let mut unknown: Value =
        serde_json::from_slice(SuccessorPreregistration::frozen_fixture_bytes()).unwrap();
    unknown["post_result_override"] = Value::Bool(true);
    assert!(serde_json::from_value::<SuccessorPreregistration>(unknown).is_err());

    let mut mutations = Vec::new();
    let mut changed = original.clone();
    changed.frozen_before_results = false;
    mutations.push(changed);
    let mut changed = original.clone();
    changed.methods.swap(0, 1);
    mutations.push(changed);
    let mut changed = original.clone();
    changed.methods[6].parameters = "alpha=1/3; iterations=16".into();
    mutations.push(changed);
    let mut changed = original.clone();
    changed.world_plan.population_size = 65;
    mutations.push(changed);
    let mut changed = original.clone();
    changed.world_plan.utility_truth_flip_count_per_class = 7;
    mutations.push(changed);
    let mut changed = original.clone();
    changed.world_plan.truth_utility_disagreement_count = 15;
    mutations.push(changed);
    let mut changed = original.clone();
    changed.seed_plan.splits.swap(0, 1);
    mutations.push(changed);
    let mut changed = original.clone();
    changed.world_plan.planned_cell_count = 40;
    mutations.push(changed);
    let mut changed = original.clone();
    changed.contract_pins.candidate_adapter_version = "mutated".into();
    mutations.push(changed);
    let mut changed = original.clone();
    changed.metrics[0]
        .evaluated_methods
        .push("ZeroStart".into());
    mutations.push(changed);
    let mut changed = original.clone();
    changed.metrics[0].definition = changed.metrics[0]
        .definition
        .replace("proposition_true", "utility_outcome_positive");
    mutations.push(changed);
    let mut changed = original.clone();
    changed.metrics[7].required_pairs = "successor world-generated control".into();
    mutations.push(changed);
    let mut changed = original.clone();
    changed.metrics[2].threshold = "1/9".into();
    mutations.push(changed);
    let mut changed = original.clone();
    changed.decision.tie_breaker = "candidate wins ties".into();
    mutations.push(changed);
    let mut changed = original.clone();
    changed.independent_review_status = "complete".into();
    mutations.push(changed);
    assert!(
        mutations
            .iter()
            .all(|mutation| mutation.validate().is_err())
    );
}

#[test]
fn predecessor_rejection_review_and_no_production_are_immutable() {
    let preregistration = frozen();
    assert_eq!(
        preregistration.predecessor.preregistration_commit,
        PREDECESSOR_PREREGISTRATION_COMMIT
    );
    assert_eq!(
        preregistration.predecessor.result_baseline,
        PREDECESSOR_RESULT_BASELINE
    );
    assert_eq!(
        preregistration.predecessor.disposition,
        PREDECESSOR_DISPOSITION
    );
    assert!(!preregistration.predecessor.successor_may_supersede);
    assert!(!preregistration.predecessor.successor_may_reinterpret);
    assert_eq!(
        preregistration.candidate_disposition,
        "unchanged-and-rejected"
    );
    assert_eq!(preregistration.independent_review_status, "pending");
    assert!(!preregistration.production_authorized);
    assert_eq!(
        preregistration.decision.failure_states,
        [
            "fail",
            "missing",
            "unknown",
            "invalid",
            "zero-denominator",
            "tie"
        ]
    );
    assert_eq!(preregistration.decision.required_held_out_cells, 20);
    assert!(
        preregistration
            .decision
            .aggregation
            .starts_with("no averaging")
    );
    assert!(
        preregistration
            .decision
            .tie_breaker
            .starts_with("NoPropagation")
    );
    assert!(
        preregistration
            .decision
            .review_requirement
            .contains("must be complete")
    );
    assert!(
        preregistration
            .decision
            .production_rule
            .contains("always unauthorized")
    );
    assert!(
        preregistration
            .decision
            .multiplicity
            .contains("familywise conjunction")
    );
    assert!(
        preregistration
            .decision
            .undefined_metric_rule
            .contains("methods not listed are undefined, not missing")
    );
    assert!(
        preregistration
            .decision
            .base_cell_accounting
            .contains("exactly 20 held-out base cells")
    );
    assert!(
        preregistration.metrics[7].applicability[0].contains(PREDECESSOR_PREREGISTRATION_COMMIT)
    );
    assert!(preregistration.metrics[7].applicability[0].contains(PREDECESSOR_RESULT_BASELINE));
    assert!(
        preregistration.metrics[7]
            .required_pairs
            .contains("heldout:SP-04:attacked")
    );

    let pilot_preregistration =
        include_bytes!("../fixtures/falsification-pilot-v1.preregistration.json");
    let pilot_report = include_bytes!("../fixtures/falsification-pilot-v1.report.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(pilot_preregistration)),
        "24277cb75c3b2aa92957e896f82fa0c7a2a0ed8d321f4dcdb914fa0af99ae276"
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(pilot_report)),
        "5d78d00f964392d03adb1b2b1fc7103a82f8af86fb9fbf2a7941bb8efaf00515"
    );
}

#[test]
fn validation_surface_has_no_world_or_result_execution_path() {
    let module = include_str!("../src/successor_preregistration.rs");
    let binary = include_str!("../src/bin/standing-successor-preregister.rs");
    for forbidden in [
        "generate_world",
        "comparators::run",
        "experiment_world::generate",
        "world_to_candidate_manifest",
        "execute_candidate_world",
        "oracle::execute",
        "::run(",
        " run(",
    ] {
        assert!(
            !module.contains(forbidden),
            "module contains forbidden execution symbol: {forbidden}"
        );
        assert!(
            !binary.contains(forbidden),
            "binary contains forbidden execution symbol: {forbidden}"
        );
    }
    assert!(!module.contains("WorldArtifact"));
    assert!(!module.contains("ComparatorOutput"));
    assert!(!binary.contains("held-out"));
}
