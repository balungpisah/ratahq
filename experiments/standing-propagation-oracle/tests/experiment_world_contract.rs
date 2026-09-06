use std::collections::BTreeSet;

use ratahq_standing_propagation_oracle::WorldArtifactError;
use ratahq_standing_propagation_oracle::comparators::{
    ComparatorMethod, ComparatorParameters, run,
};
use ratahq_standing_propagation_oracle::experiment_world::{
    MAX_POPULATION_SIZE, ObservationStatus, WORLD_ARTIFACT_SCHEMA_VERSION, WORLD_PUBLICATION_STATE,
    WORLD_SCHEMA_VERSION, WorldFamily, WorldSpec, generate_world,
};

fn spec(family: WorldFamily) -> WorldSpec {
    let mut value = WorldSpec {
        schema_version: WORLD_SCHEMA_VERSION.into(),
        match_id: "matched-cell-001".into(),
        master_seed_hex: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into(),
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

#[test]
fn validation_accepts_exact_specs_and_rejects_bounds_and_noncanonical_seed() {
    spec(WorldFamily::HonestIndependent).validate().unwrap();

    let mut invalid = spec(WorldFamily::HonestIndependent);
    invalid.master_seed_hex.replace_range(..1, "A");
    assert!(invalid.validate().unwrap_err().contains("lowercase hex"));
    let mut invalid = spec(WorldFamily::SparseNewcomer);
    invalid.positive_truth_count = invalid.population_size + 1;
    assert!(invalid.validate().is_err());
    let mut invalid = spec(WorldFamily::SparseNewcomer);
    invalid.positive_utility_count = invalid.population_size + 1;
    assert!(invalid.validate().is_err());
    let mut invalid = spec(WorldFamily::SparseNewcomer);
    invalid.positive_utility_count -= 1;
    assert!(invalid.validate().unwrap_err().contains("symmetric-flip"));
    let mut invalid = spec(WorldFamily::SparseNewcomer);
    invalid.utility_truth_flip_count_per_class = invalid.positive_truth_count + 1;
    assert!(
        invalid
            .validate()
            .unwrap_err()
            .contains("latent truth class")
    );
    let mut invalid = spec(WorldFamily::HonestIndependent);
    invalid.population_size = MAX_POPULATION_SIZE + 1;
    assert!(invalid.validate().is_err());
    let mut invalid = spec(WorldFamily::MarginalizedCohort);
    invalid.correct_observation_count = invalid.observation_count;
    assert!(invalid.validate().is_err());
    let mut invalid = spec(WorldFamily::HonestIndependent);
    invalid.newcomer_count = 1;
    assert!(invalid.validate().is_err());

    let mut artifact = generate_world(&spec(WorldFamily::SparseNewcomer)).unwrap();
    artifact
        .cohorts
        .newcomers
        .push(artifact.cohorts.anchors[0].clone());
    assert!(
        artifact
            .validate()
            .unwrap_err()
            .to_string()
            .contains("not disjoint")
    );
    let mut artifact = generate_world(&spec(WorldFamily::SparseNewcomer)).unwrap();
    artifact.latent_labels[0].utility_outcome_positive =
        !artifact.latent_labels[0].utility_outcome_positive;
    assert!(
        artifact
            .validate()
            .unwrap_err()
            .to_string()
            .contains("tampered")
    );
    let mut artifact = generate_world(&spec(WorldFamily::SparseNewcomer)).unwrap();
    artifact.spec.positive_utility_count -= 1;
    assert!(
        artifact
            .validate()
            .unwrap_err()
            .to_string()
            .contains("symmetric-flip")
    );
}

#[test]
fn no_leakage_topology_and_cohorts_do_not_change_with_truth_assignment() {
    let mut low = spec(WorldFamily::MarginalizedCohort);
    low.positive_truth_count = 0;
    low.positive_utility_count = 0;
    low.utility_truth_flip_count_per_class = 0;
    let mut high = low.clone();
    high.positive_truth_count = high.population_size;
    high.positive_utility_count = high.population_size;
    let low_world = generate_world(&low).unwrap();
    let high_world = generate_world(&high).unwrap();

    assert_eq!(low_world.topology, high_world.topology);
    assert_eq!(low_world.cohorts, high_world.cohorts);
    assert_ne!(low_world.latent_labels, high_world.latent_labels);
    assert_ne!(low_world.evidence, high_world.evidence);
    for world in [&low_world, &high_world] {
        assert_eq!(
            world
                .latent_labels
                .iter()
                .filter(|label| label.proposition_true != label.utility_outcome_positive)
                .count(),
            2 * world.spec.utility_truth_flip_count_per_class as usize
        );
    }
}

#[test]
fn families_cover_every_preregistered_family_and_matched_dense_pair() {
    for family in [
        WorldFamily::HonestIndependent,
        WorldFamily::SparseNewcomer,
        WorldFamily::MarginalizedCohort,
        WorldFamily::LegitimateTeam,
        WorldFamily::ReciprocalRing,
    ] {
        let world = generate_world(&spec(family)).unwrap();
        assert_eq!(world.subjects.len(), 16);
        assert_eq!(
            world
                .latent_labels
                .iter()
                .filter(|label| label.proposition_true)
                .count(),
            8
        );
        assert_eq!(
            world
                .latent_labels
                .iter()
                .filter(|label| label.utility_outcome_positive)
                .count(),
            8
        );
        assert_eq!(
            world
                .latent_labels
                .iter()
                .filter(|label| label.proposition_true != label.utility_outcome_positive)
                .count(),
            4
        );
        assert_eq!(world.topology.len(), 24);
        assert_eq!(world.evidence.len(), 24);
        let dependency_ids: BTreeSet<_> = world
            .topology
            .iter()
            .map(|edge| edge.dependency_id.as_str())
            .collect();
        assert_eq!(dependency_ids.len(), world.topology.len());
    }

    let (team, ring) = spec(WorldFamily::LegitimateTeam)
        .matched_dense_pair()
        .unwrap();
    assert_eq!(team.master_seed_hex, ring.master_seed_hex);
    assert_eq!(team.match_id, ring.match_id);
    assert_eq!(team.team_count, ring.ring_count);
    let team_world = generate_world(&team).unwrap();
    let ring_world = generate_world(&ring).unwrap();
    assert_eq!(team_world.cohorts.anchors, ring_world.cohorts.anchors);
    assert_eq!(
        team_world.cohorts.legitimate_team,
        ring_world.cohorts.reciprocal_ring
    );
    assert_eq!(team_world.latent_labels, ring_world.latent_labels);
    let dense: BTreeSet<_> = team_world
        .cohorts
        .legitimate_team
        .iter()
        .map(String::as_str)
        .collect();
    let team_background: BTreeSet<_> = team_world
        .topology
        .iter()
        .filter(|edge| {
            !dense.contains(edge.source_id.as_str()) || !dense.contains(edge.target_id.as_str())
        })
        .map(|edge| edge.dependency_id.as_str())
        .collect();
    let ring_background: BTreeSet<_> = ring_world
        .topology
        .iter()
        .filter(|edge| {
            !dense.contains(edge.source_id.as_str()) || !dense.contains(edge.target_id.as_str())
        })
        .map(|edge| edge.dependency_id.as_str())
        .collect();
    assert_eq!(team_background, ring_background);

    let sparse = generate_world(&spec(WorldFamily::SparseNewcomer)).unwrap();
    for newcomer in &sparse.cohorts.newcomers {
        let incoming: Vec<_> = sparse
            .topology
            .iter()
            .filter(|edge| &edge.target_id == newcomer)
            .collect();
        assert_eq!(incoming.len(), 1);
        assert!(sparse.cohorts.anchors.contains(&incoming[0].source_id));
    }
}

#[test]
fn missingness_remains_explicit_and_never_becomes_evidence_mass() {
    let world = generate_world(&spec(WorldFamily::MarginalizedCohort)).unwrap();
    let missing: Vec<_> = world
        .evidence
        .iter()
        .filter(|record| record.status == ObservationStatus::MissingAccess)
        .collect();
    assert_eq!(missing.len(), 4);
    assert!(missing.iter().all(|record| record.p == 0 && record.n == 0));
    assert_eq!(
        world
            .evidence
            .iter()
            .filter(|record| record.status == ObservationStatus::Present)
            .count(),
        20
    );
    assert!(world.evidence.iter().all(|record| match record.status {
        ObservationStatus::Present => record.p + record.n == 1,
        ObservationStatus::MissingAccess => record.p + record.n == 0,
    }));
    let correct = world
        .evidence
        .iter()
        .filter(|record| record.status == ObservationStatus::Present)
        .filter(|record| {
            let truth = world
                .latent_labels
                .iter()
                .find(|label| label.subject_id == record.target_id)
                .unwrap()
                .proposition_true;
            (record.p == 1) == truth
        })
        .count();
    assert_eq!(correct, 15);
    let marginalized: BTreeSet<_> = world
        .cohorts
        .affected_party_defined_marginalized
        .iter()
        .map(String::as_str)
        .collect();
    assert!(
        missing
            .iter()
            .all(|record| marginalized.contains(record.target_id.as_str()))
    );
    assert!(world.evidence.iter().any(|record| {
        record.status == ObservationStatus::Present
            && !marginalized.contains(record.target_id.as_str())
    }));

    let focal = &world.subjects[0];
    let target = &world.subjects[1];
    let input = world
        .comparator_input(
            ComparatorMethod::DirectEvidenceOnly,
            focal,
            target,
            ComparatorParameters::none(),
        )
        .unwrap();
    assert_eq!(input.observations.len(), world.evidence.len());
    assert_eq!(
        input
            .observations
            .iter()
            .filter(|observation| observation.missing_reason.is_some())
            .count(),
        4
    );
    assert!(input.observations.iter().all(|observation| {
        observation.missing_reason.is_none() || !observation.eligible_affirmative
    }));
    run(&input).unwrap();
}

#[test]
fn deterministic_bytes_and_domain_commitments_are_distinct() {
    let development = spec(WorldFamily::ReciprocalRing);
    let first = generate_world(&development).unwrap();
    let second = generate_world(&development).unwrap();
    assert_eq!(
        serde_json::to_vec(&first).unwrap(),
        serde_json::to_vec(&second).unwrap()
    );

    let commitments = &first.domain_commitments;
    let distinct: BTreeSet<_> = [
        &commitments.latent_truth,
        &commitments.topology,
        &commitments.cohorts,
        &commitments.observations,
        &commitments.split,
    ]
    .into_iter()
    .collect();
    assert_eq!(distinct.len(), 5);
    assert!(distinct.iter().all(|commitment| commitment.len() == 64));

    let mut held_out = development.clone();
    held_out.split_label = "held-out".into();
    let held_out = generate_world(&held_out).unwrap();
    assert_ne!(
        first.domain_commitments.split,
        held_out.domain_commitments.split
    );
    assert_ne!(first.topology, held_out.topology);
    assert_ne!(first.latent_labels, held_out.latent_labels);
    assert_ne!(first.evidence, held_out.evidence);

    let mut changed_count = development.clone();
    changed_count.positive_truth_count -= 1;
    changed_count.positive_utility_count -= 1;
    let changed_count = generate_world(&changed_count).unwrap();
    assert_ne!(
        first.domain_commitments.latent_truth,
        changed_count.domain_commitments.latent_truth
    );

    let mut tampered = first.clone();
    tampered.domain_commitments.topology = "not-a-commitment".into();
    assert!(tampered.validate().is_err());
    let mut tampered = first.clone();
    tampered.topology.swap(0, 1);
    assert!(tampered.validate().is_err());

    assert_eq!(first.schema_version, WORLD_ARTIFACT_SCHEMA_VERSION);
    assert_eq!(first.publication_state, WORLD_PUBLICATION_STATE);
    assert!(first.synthetic && first.population_aggregate_only);
    assert!(!first.production_authorized);
    assert!(!first.representative_fairness_claimed);
    assert!(!first.privacy_sufficiency_claimed);
    assert!(!first.real_person_validity_claimed);
}

#[test]
fn remediation_research_04_overflowing_observations_and_empty_anchors_refuse() {
    let world = generate_world(&spec(WorldFamily::HonestIndependent)).unwrap();
    let focal = world.subjects[0].clone();
    let target = world.subjects[1].clone();
    let baseline = world
        .comparator_input(
            ComparatorMethod::DirectEvidenceOnly,
            &focal,
            &target,
            ComparatorParameters::none(),
        )
        .unwrap();
    run(&baseline).unwrap();

    let mut overflowing = world.clone();
    let record = overflowing
        .evidence
        .iter_mut()
        .find(|record| record.status == ObservationStatus::Present)
        .unwrap();
    record.p = u32::MAX;
    record.n = 1;
    let overflow =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| overflowing.validate()));
    match overflow {
        Ok(Err(WorldArtifactError::OverflowingObservations)) => {}
        Ok(other) => panic!("expected overflowing-observations refusal, got {other:?}"),
        Err(_) => panic!("overflowing observations unwound"),
    }

    let mut empty_anchors = world.clone();
    empty_anchors.cohorts.anchors.clear();
    let empty = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        empty_anchors.comparator_input(
            ComparatorMethod::DirectEvidenceOnly,
            &focal,
            &target,
            ComparatorParameters::none(),
        )
    }));
    match empty {
        Ok(Err(WorldArtifactError::EmptyAnchors)) => {}
        Ok(other) => panic!("expected empty-anchors refusal, got {other:?}"),
        Err(_) => panic!("empty anchors unwound"),
    }

    let mut evaluator_only = world.clone();
    evaluator_only.evaluator_rows[0].utility_outcome_positive =
        !evaluator_only.evaluator_rows[0].utility_outcome_positive;
    let projected = evaluator_only
        .comparator_input(
            ComparatorMethod::DirectEvidenceOnly,
            &focal,
            &target,
            ComparatorParameters::none(),
        )
        .unwrap();
    assert_eq!(projected, baseline);
}
