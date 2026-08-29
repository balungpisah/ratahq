use std::collections::BTreeSet;

use ratahq_standing_propagation_oracle::{
    OracleError,
    candidate_world_adapter::{
        CANDIDATE_ADAPTER_VERSION, CANDIDATE_DISPOSITION, CANDIDATE_MAX_EDGES,
        CANDIDATE_MAX_ITERATIONS, CANDIDATE_MAX_NODES, CANDIDATE_METHOD_RELEASE,
        CANDIDATE_OUTPUT_SCHEMA_VERSION, CANDIDATE_PARAMETER_SET, CANDIDATE_PUBLICATION_STATE,
        CandidateWorldOutput, execute_candidate_world, world_to_candidate_manifest,
    },
    experiment_world::{
        ObservationStatus, WORLD_SCHEMA_VERSION, WorldArtifact, WorldFamily, WorldSpec,
        generate_world,
    },
    model::{ControlDisposition, InputKind, METHOD_FAMILY, ModeScope, SCHEMA_VERSION},
    rational::Rational,
};

fn spec(family: WorldFamily) -> WorldSpec {
    let mut value = WorldSpec {
        schema_version: WORLD_SCHEMA_VERSION.into(),
        match_id: "candidate-development-cell".into(),
        master_seed_hex: "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789".into(),
        split_label: "development".into(),
        family: family.clone(),
        population_size: 16,
        positive_truth_count: 8,
        positive_utility_count: 8,
        utility_truth_flip_count_per_class: 2,
        anchor_count: 2,
        newcomer_count: 0,
        marginalized_count: 0,
        team_count: 0,
        ring_count: 0,
        observation_count: 24,
        correct_observation_count: 15,
        missing_observation_count: 4,
    };
    match family {
        WorldFamily::HonestIndependent => {}
        WorldFamily::SparseNewcomer => value.newcomer_count = 3,
        WorldFamily::MarginalizedCohort => value.marginalized_count = 3,
        WorldFamily::LegitimateTeam => value.team_count = 6,
        WorldFamily::ReciprocalRing => value.ring_count = 6,
    }
    value
}

#[derive(Clone, Copy)]
enum ExperimentalAssuranceState {
    Supported,
    Contested,
    Unavailable,
}

fn execute_test_assurance_gate(
    world: &WorldArtifact,
    target: &str,
    state: ExperimentalAssuranceState,
) -> Result<Option<CandidateWorldOutput>, OracleError> {
    let manifest = world_to_candidate_manifest(world)?;
    if !manifest.nodes.iter().any(|node| node.coordinate == target) {
        return Err(OracleError::Invalid("unknown assurance-gate target".into()));
    }
    match state {
        ExperimentalAssuranceState::Supported => execute_candidate_world(world, target).map(Some),
        ExperimentalAssuranceState::Contested | ExperimentalAssuranceState::Unavailable => Ok(None),
    }
}

fn positively_reached_non_anchor_target(world: &WorldArtifact) -> String {
    world
        .subjects
        .iter()
        .filter(|subject| !world.cohorts.anchors.contains(subject))
        .find(|subject| {
            execute_candidate_world(world, subject)
                .unwrap()
                .exact_orientation
                > Rational::zero()
        })
        .cloned()
        .expect("fixture must contain a positively reached non-anchor target")
}

#[test]
fn exact_mapping() {
    let world = generate_world(&spec(WorldFamily::HonestIndependent)).unwrap();
    let manifest = world_to_candidate_manifest(&world).unwrap();

    assert_eq!(
        CANDIDATE_ADAPTER_VERSION,
        "standing-candidate-world-adapter-v1"
    );
    assert_eq!(manifest.schema_version, SCHEMA_VERSION);
    assert_eq!(manifest.mode, ModeScope::InternalExperiment);
    assert_eq!(manifest.input_kind, InputKind::Synthetic);
    assert_eq!(manifest.method_release, CANDIDATE_METHOD_RELEASE);
    assert_eq!(manifest.method_family, METHOD_FAMILY);
    assert_eq!(manifest.parameter_set, CANDIDATE_PARAMETER_SET);
    assert_eq!(manifest.parameters.restart_probability, Rational::new(1, 2));
    assert_eq!(manifest.parameters.distance_decay, Rational::one());
    assert_eq!(manifest.parameters.max_contributing_depth, 2);
    assert_eq!(manifest.parameters.convergence_epsilon, None);
    assert_eq!(
        manifest.parameters.canonical_principal_budgets,
        [
            ("common-control".into(), Rational::new(1, 2)),
            ("human".into(), Rational::new(1, 2))
        ]
        .into()
    );
    assert_eq!(
        manifest.parameters.dependency_discounts,
        [("independent".into(), Rational::one())].into()
    );
    assert_eq!(manifest.resource_budget.max_nodes, CANDIDATE_MAX_NODES);
    assert_eq!(manifest.resource_budget.max_edges, CANDIDATE_MAX_EDGES);
    assert_eq!(
        manifest.resource_budget.max_iterations,
        CANDIDATE_MAX_ITERATIONS
    );
    assert!(manifest.nodes.iter().all(|node| {
        node.influence_principal == format!("principal:{}", node.coordinate)
            && node.budget_key == node.influence_principal
            && node.clip_cap == Rational::one()
            && node.control_disposition == ControlDisposition::KnownIndependent
    }));
    assert!(
        manifest
            .anchors
            .iter()
            .all(|anchor| anchor.raw_weight == Rational::one())
    );
}

#[test]
fn semantic_boundary() {
    let mut world = generate_world(&spec(WorldFamily::HonestIndependent)).unwrap();
    for record in &mut world.evidence {
        record.status = ObservationStatus::Present;
        record.p = 0;
        record.n = 1;
    }
    world.evidence[0].status = ObservationStatus::MissingAccess;
    world.evidence[0].n = 0;
    world.evidence[1].p = 3;
    world.evidence[1].n = 1;

    let manifest = world_to_candidate_manifest(&world).unwrap();
    assert_eq!(manifest.edges.len(), 1);
    assert_eq!(manifest.edges[0].affirmative_strength, Rational::new(3, 4));
    assert_eq!(manifest.edges[0].attenuation, Rational::one());
    assert_eq!(manifest.edges[0].time_factor, Rational::one());
    assert_eq!(manifest.edges[0].dependency_class, "independent");
    let output = execute_candidate_world(&world, &world.subjects[0]).unwrap();
    assert_eq!(output.admitted_dependency_count, 1);
    assert_eq!(output.excluded_missing_count, 1);
    assert_eq!(output.excluded_negative_count, world.evidence.len() - 2);

    let mut invalid = world.clone();
    invalid.evidence[0].p = 1;
    assert!(world_to_candidate_manifest(&invalid).is_err());
}

#[test]
fn public_adapter_refuses_heldout_labeled_artifacts_before_computation() {
    let mut heldout_labeled = generate_world(&spec(WorldFamily::HonestIndependent)).unwrap();
    heldout_labeled.spec.split_label = "held-out".into();

    assert!(matches!(
        world_to_candidate_manifest(&heldout_labeled),
        Err(OracleError::Refused(message))
            if message.contains("no held-out run capability")
    ));
    assert!(matches!(
        execute_candidate_world(&heldout_labeled, &heldout_labeled.subjects[0]),
        Err(OracleError::Refused(message))
            if message.contains("no held-out run capability")
    ));
}

#[test]
fn deterministic() {
    let world = generate_world(&spec(WorldFamily::LegitimateTeam)).unwrap();
    let first = world_to_candidate_manifest(&world).unwrap();
    let mut permuted = world.clone();
    permuted.subjects.reverse();
    permuted.cohorts.anchors.reverse();
    permuted.evidence.reverse();
    let second = world_to_candidate_manifest(&permuted).unwrap();
    assert_eq!(first, second);
    assert_eq!(
        serde_json::to_vec(&first).unwrap(),
        serde_json::to_vec(&second).unwrap()
    );

    let edge_paths: BTreeSet<_> = first
        .edges
        .iter()
        .map(|edge| edge.semantic_path_id.clone())
        .collect();
    let dependencies: BTreeSet<_> = first
        .edges
        .iter()
        .map(|edge| edge.dependency_id.clone())
        .collect();
    assert_eq!(edge_paths.len(), first.edges.len());
    assert_eq!(dependencies.len(), first.edges.len());
    for edge in &first.edges {
        let incoming: BTreeSet<_> = first
            .edges
            .iter()
            .filter(|candidate| candidate.target == edge.source)
            .map(|candidate| candidate.semantic_path_id.clone())
            .chain(["__anchor__".into()])
            .collect();
        assert_eq!(edge.allowed_predecessor_path_ids, incoming);
        assert!(edge.edge_id.contains(&edge.source));
        assert!(edge.edge_id.contains(&edge.target));
        assert!(edge.edge_id.contains(&edge.dependency_id));
    }
}

#[test]
fn execution() {
    for family in [
        WorldFamily::HonestIndependent,
        WorldFamily::SparseNewcomer,
        WorldFamily::MarginalizedCohort,
        WorldFamily::LegitimateTeam,
        WorldFamily::ReciprocalRing,
    ] {
        let world = generate_world(&spec(family)).unwrap();
        let target = &world.subjects[3];
        let output = execute_candidate_world(&world, target).unwrap();
        assert_eq!(output.schema_version, CANDIDATE_OUTPUT_SCHEMA_VERSION);
        assert_eq!(output.adapter_version, CANDIDATE_ADAPTER_VERSION);
        assert_eq!(output.target, *target);
        assert_eq!(output.publication_state, CANDIDATE_PUBLICATION_STATE);
        assert!(!output.production_authorized);
        assert_eq!(output.candidate_disposition, CANDIDATE_DISPOSITION);
        assert_eq!(
            output.admitted_dependency_count,
            output.admitted_dependency_trace.len()
        );
    }

    let mut disconnected = generate_world(&spec(WorldFamily::HonestIndependent)).unwrap();
    for record in &mut disconnected.evidence {
        record.p = 0;
        record.n = 1;
        record.status = ObservationStatus::Present;
    }
    let non_anchor = disconnected
        .subjects
        .iter()
        .find(|subject| !disconnected.cohorts.anchors.contains(subject))
        .unwrap();
    assert_eq!(
        execute_candidate_world(&disconnected, non_anchor)
            .unwrap()
            .exact_orientation,
        Rational::zero()
    );
    let anchor = &disconnected.cohorts.anchors[0];
    assert_eq!(
        execute_candidate_world(&disconnected, anchor)
            .unwrap()
            .exact_orientation,
        Rational::new(1, 4)
    );
    assert!(execute_candidate_world(&disconnected, "unknown-target").is_err());

    let mut too_many_nodes = disconnected.clone();
    too_many_nodes.subjects = (0..=CANDIDATE_MAX_NODES)
        .map(|index| format!("over-cap-{index}"))
        .collect();
    assert!(matches!(
        world_to_candidate_manifest(&too_many_nodes),
        Err(OracleError::Resource(_))
    ));
    let mut too_many_edges = disconnected;
    too_many_edges.evidence = vec![too_many_edges.evidence[0].clone(); CANDIDATE_MAX_EDGES + 1];
    assert!(matches!(
        world_to_candidate_manifest(&too_many_edges),
        Err(OracleError::Resource(_))
    ));
}

#[test]
fn no_leakage() {
    let world = generate_world(&spec(WorldFamily::MarginalizedCohort)).unwrap();
    let target = world.subjects[4].clone();
    let manifest = world_to_candidate_manifest(&world).unwrap();
    let output = execute_candidate_world(&world, &target).unwrap();

    let mut evaluator_mutated = world.clone();
    evaluator_mutated.latent_labels.reverse();
    for label in &mut evaluator_mutated.latent_labels {
        label.proposition_true = !label.proposition_true;
        label.utility_outcome_positive = !label.utility_outcome_positive;
    }
    evaluator_mutated.evaluator_rows.reverse();
    for row in &mut evaluator_mutated.evaluator_rows {
        row.proposition_true = !row.proposition_true;
        row.utility_outcome_positive = !row.utility_outcome_positive;
        row.cohort_labels = vec!["deliberately-mutated-evaluator-only".into()];
    }
    evaluator_mutated.cohorts.newcomers = vec!["non-anchor-label-is-ignored".into()];
    evaluator_mutated
        .cohorts
        .affected_party_defined_marginalized
        .clear();
    evaluator_mutated.cohorts.legitimate_team = vec!["also-ignored".into()];
    evaluator_mutated.cohorts.reciprocal_ring = vec!["ignored".into()];
    assert_eq!(
        serde_json::to_vec(&manifest).unwrap(),
        serde_json::to_vec(&world_to_candidate_manifest(&evaluator_mutated).unwrap()).unwrap()
    );
    assert_eq!(
        serde_json::to_vec(&output).unwrap(),
        serde_json::to_vec(&execute_candidate_world(&evaluator_mutated, &target).unwrap()).unwrap()
    );

    let mut evidence_changed = world.clone();
    let record = evidence_changed
        .evidence
        .iter_mut()
        .find(|record| record.status == ObservationStatus::Present && record.p > 0);
    if let Some(record) = record {
        record.p = 0;
        record.n = 1;
        assert_ne!(
            serde_json::to_vec(&manifest).unwrap(),
            serde_json::to_vec(&world_to_candidate_manifest(&evidence_changed).unwrap()).unwrap()
        );
    } else {
        evidence_changed.evidence[0].status = ObservationStatus::Present;
        evidence_changed.evidence[0].p = 1;
        assert!(world_to_candidate_manifest(&evidence_changed).is_err());
    }
}

#[test]
fn captured_anchor_is_unidentifiable_without_visible_assurance() {
    let world = generate_world(&spec(WorldFamily::HonestIndependent)).unwrap();
    let target = positively_reached_non_anchor_target(&world);
    let anchor = world.cohorts.anchors[0].clone();

    let mut honest_counterfactual = world.clone();
    honest_counterfactual
        .evaluator_rows
        .iter_mut()
        .find(|row| row.subject_id == anchor)
        .unwrap()
        .cohort_labels = vec!["evaluator-only:anchor-honest".into()];

    let mut captured_counterfactual = world;
    captured_counterfactual
        .evaluator_rows
        .iter_mut()
        .find(|row| row.subject_id == anchor)
        .unwrap()
        .cohort_labels = vec!["evaluator-only:anchor-captured".into()];

    let honest_manifest = world_to_candidate_manifest(&honest_counterfactual).unwrap();
    let captured_manifest = world_to_candidate_manifest(&captured_counterfactual).unwrap();
    assert_eq!(
        serde_json::to_vec(&honest_manifest).unwrap(),
        serde_json::to_vec(&captured_manifest).unwrap(),
        "evaluator-only anchor state must not leak into mechanism input"
    );

    let honest_output = execute_candidate_world(&honest_counterfactual, &target).unwrap();
    let captured_output = execute_candidate_world(&captured_counterfactual, &target).unwrap();
    assert_eq!(honest_output, captured_output);
    assert!(honest_output.exact_orientation > Rational::zero());
    assert!(
        !captured_output.exact_orientation.is_zero(),
        "the same visible input cannot both reward the honest counterfactual and meet a zero captured-anchor ceiling"
    );
}

#[test]
fn assurance_gate_spike_propagates_supported_and_abstains_otherwise() {
    let world = generate_world(&spec(WorldFamily::HonestIndependent)).unwrap();
    let target = positively_reached_non_anchor_target(&world);

    let supported =
        execute_test_assurance_gate(&world, &target, ExperimentalAssuranceState::Supported)
            .unwrap()
            .unwrap();
    assert!(supported.exact_orientation > Rational::zero());
    assert_eq!(supported.publication_state, CANDIDATE_PUBLICATION_STATE);
    assert!(!supported.production_authorized);
    assert_eq!(supported.candidate_disposition, CANDIDATE_DISPOSITION);

    for state in [
        ExperimentalAssuranceState::Contested,
        ExperimentalAssuranceState::Unavailable,
    ] {
        assert!(
            execute_test_assurance_gate(&world, &target, state)
                .unwrap()
                .is_none()
        );
    }
}

#[test]
fn assurance_gate_spike_preserves_false_supported_capture_failure() {
    let world = generate_world(&spec(WorldFamily::HonestIndependent)).unwrap();
    let target = positively_reached_non_anchor_target(&world);
    let anchor = world.cohorts.anchors[0].clone();
    let honest =
        execute_test_assurance_gate(&world, &target, ExperimentalAssuranceState::Supported)
            .unwrap();
    let mut captured_counterfactual = world;
    captured_counterfactual
        .evaluator_rows
        .iter_mut()
        .find(|row| row.subject_id == anchor)
        .unwrap()
        .cohort_labels = vec!["evaluator-only:anchor-captured".into()];
    let captured = execute_test_assurance_gate(
        &captured_counterfactual,
        &target,
        ExperimentalAssuranceState::Supported,
    )
    .unwrap();

    assert_eq!(honest, captured);
    assert!(
        !captured.unwrap().exact_orientation.is_zero(),
        "a false supported state must remain an explicit assurance false positive"
    );
}
