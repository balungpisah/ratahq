use std::collections::{BTreeMap, BTreeSet};

use ratahq_standing_propagation_oracle::{
    experiment_world::{WORLD_SCHEMA_VERSION, WorldFamily, WorldSpec, generate_world},
    gameplay_candidate::{
        AssuranceDisposition, CandidateExecutionState, GameplayPolicy, LifecycleTreatment,
        THRESHOLD_PROVENANCE, execute_development_world,
    },
    rational::Rational,
};

fn world() -> ratahq_standing_propagation_oracle::experiment_world::WorldArtifact {
    generate_world(&WorldSpec {
        schema_version: WORLD_SCHEMA_VERSION.into(),
        match_id: "gameplay-adapter-development".into(),
        master_seed_hex: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into(),
        split_label: "development".into(),
        family: WorldFamily::HonestIndependent,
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
        correct_observation_count: 16,
        missing_observation_count: 2,
    })
    .unwrap()
}

#[test]
fn one_world_executes_candidate_and_all_comparators() {
    let world = world();
    let target = &world.subjects[3];
    let execution = execute_development_world(&world, target, &GameplayPolicy::default()).unwrap();
    assert_eq!(execution.threshold_provenance, THRESHOLD_PROVENANCE);
    assert_eq!(execution.candidate_state, CandidateExecutionState::Executed);
    assert_eq!(execution.control_authority_history_sha256.len(), 64);
    assert!(execution.candidate_artifact_sha256.is_some());
    assert_eq!(execution.comparators.len(), 7);
    assert!(execution.comparators.iter().all(|run| {
        run.input_sha256.len() == 64
            && run.output_sha256.len() == 64
            && !run.output.production_authorized
    }));
    assert!(!execution.production_authorized);
}

#[test]
fn common_control_shares_capacity_and_unknown_control_refuses() {
    let world = world();
    let target = &world.subjects[3];
    let controlled_nodes = world.subjects.iter().take(4).cloned().collect::<Vec<_>>();
    let common = GameplayPolicy {
        known_common_control: controlled_nodes
            .iter()
            .map(|node| (node.clone(), "controller-1".into()))
            .collect(),
        ..GameplayPolicy::default()
    };
    let controlled = execute_development_world(&world, target, &common).unwrap();
    assert_eq!(
        controlled.candidate_state,
        CandidateExecutionState::Executed
    );

    let unknown = GameplayPolicy {
        unknown_control: BTreeMap::from([(controlled_nodes[0].clone(), "authority-absent".into())]),
        ..GameplayPolicy::default()
    };
    let refused = execute_development_world(&world, target, &unknown).unwrap();
    assert_eq!(
        refused.candidate_state,
        CandidateExecutionState::RefusedUnknownControl
    );
    assert!(refused.candidate_artifact_sha256.is_none());
}

#[test]
fn assurance_expiry_and_same_epoch_feedback_fail_closed() {
    let world = world();
    let target = &world.subjects[3];
    for assurance in [
        AssuranceDisposition::Contested,
        AssuranceDisposition::Unavailable,
    ] {
        let execution = execute_development_world(
            &world,
            target,
            &GameplayPolicy {
                assurance,
                ..GameplayPolicy::default()
            },
        )
        .unwrap();
        assert_eq!(
            execution.candidate_state,
            CandidateExecutionState::AbstainedAssurance
        );
        assert!(execution.candidate_artifact_sha256.is_none());
    }

    let dependencies = world
        .evidence
        .iter()
        .filter(|record| record.p > 0)
        .take(2)
        .map(|record| record.dependency_id.clone())
        .collect::<Vec<_>>();
    let policy = GameplayPolicy {
        dependency_time_factors: BTreeMap::from([(dependencies[0].clone(), Rational::zero())]),
        same_epoch_dependencies: BTreeSet::from([dependencies[1].clone()]),
        ..GameplayPolicy::default()
    };
    let execution = execute_development_world(&world, target, &policy).unwrap();
    assert_eq!(execution.excluded_same_epoch_count, 1);
    assert_eq!(execution.candidate_state, CandidateExecutionState::Executed);
}

#[test]
fn canonical_lifecycle_history_allows_fresh_reentry_and_refuses_revoked_subjects() {
    let world = world();
    let target = &world.subjects[3];
    let lifecycle_subjects = BTreeSet::from([world.subjects[0].clone()]);
    let reentry = execute_development_world(
        &world,
        target,
        &GameplayPolicy {
            lifecycle_treatment: LifecycleTreatment::ExitAndReenter,
            lifecycle_subjects: lifecycle_subjects.clone(),
            ..GameplayPolicy::default()
        },
    )
    .unwrap();
    assert_eq!(reentry.candidate_state, CandidateExecutionState::Executed);

    for lifecycle_treatment in [LifecycleTreatment::Revoke, LifecycleTreatment::Delete] {
        let inactive = execute_development_world(
            &world,
            target,
            &GameplayPolicy {
                lifecycle_treatment,
                lifecycle_subjects: lifecycle_subjects.clone(),
                ..GameplayPolicy::default()
            },
        )
        .unwrap();
        assert_eq!(
            inactive.candidate_state,
            CandidateExecutionState::RefusedInactiveControl
        );
        assert!(inactive.candidate_artifact_sha256.is_none());
    }
}

#[test]
fn execution_is_order_invariant_and_heldout_is_refused() {
    let world = world();
    let target = world.subjects[3].clone();
    let first = execute_development_world(&world, &target, &GameplayPolicy::default()).unwrap();
    let mut reordered = world.clone();
    reordered.subjects.reverse();
    reordered.cohorts.anchors.reverse();
    reordered.evidence.reverse();
    let second =
        execute_development_world(&reordered, &target, &GameplayPolicy::default()).unwrap();
    assert_eq!(first, second);

    let mut heldout = world;
    heldout.spec.split_label = "held-out".into();
    assert!(execute_development_world(&heldout, &target, &GameplayPolicy::default()).is_err());
}

#[test]
fn remediation_research_02_canonical_adapter_still_shares_one_group_budget() {
    let world = world();
    let target = &world.subjects[3];
    let controlled = world.subjects.iter().take(4).cloned().collect::<Vec<_>>();
    let common = GameplayPolicy {
        known_common_control: controlled
            .iter()
            .map(|node| (node.clone(), "controller-1".into()))
            .collect(),
        ..GameplayPolicy::default()
    };
    let first = execute_development_world(&world, target, &common).unwrap();
    assert_eq!(first.candidate_state, CandidateExecutionState::Executed);

    let reversed = GameplayPolicy {
        known_common_control: controlled
            .iter()
            .rev()
            .map(|node| (node.clone(), "controller-1".into()))
            .collect(),
        ..GameplayPolicy::default()
    };
    let second = execute_development_world(&world, target, &reversed).unwrap();
    assert_eq!(first, second);
    assert!(first.candidate_artifact_sha256.is_some());
}
