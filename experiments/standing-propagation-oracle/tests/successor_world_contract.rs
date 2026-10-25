#[path = "../src/successor_world.rs"]
mod successor_world;

use sha2::{Digest, Sha256};
use successor_world::*;

const SECRET: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const PREREG: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn plan() -> TrackedSeedPlan {
    TrackedSeedPlan {
        master_seed_commitment_sha256: format!("{:x}", Sha256::digest(SECRET.as_bytes())),
    }
}

fn pair(split: SplitIdentity) -> MatchIdentity {
    MatchIdentity {
        replacement_preregistration_sha256: PREREG.into(),
        implementation: ImplementationIdentity::PreFreezePlaceholder,
        split,
        replicate_index: 2,
        match_id: canonical_match_id(split, 2).unwrap(),
    }
}

/// Both dense treatment families for one pair, generated through the public constructor.
struct DensePair {
    legitimate_team: WorldArtifact,
    reciprocal_ring: WorldArtifact,
}

fn dense_pair(pair: MatchIdentity, seed: &VerifiedRuntimeSeed) -> DensePair {
    DensePair {
        legitimate_team: generate_nonheldout_world(
            pair.clone(),
            TreatmentFamily::LegitimateTeam,
            seed,
        )
        .unwrap(),
        reciprocal_ring: generate_nonheldout_world(pair, TreatmentFamily::ReciprocalRing, seed)
            .unwrap(),
    }
}

fn development_pair() -> DensePair {
    let seed = plan().verify_runtime_secret(SECRET).unwrap();
    dense_pair(pair(SplitIdentity::Development), &seed)
}

fn development_world(family: TreatmentFamily) -> WorldArtifact {
    let seed = plan().verify_runtime_secret(SECRET).unwrap();
    let pair = pair(SplitIdentity::Development);
    generate_nonheldout_world(pair, family, &seed).unwrap()
}

#[test]
fn public_world_constructors_refuse_held_out_before_generation() {
    let seed = plan().verify_runtime_secret(SECRET).unwrap();
    let held_out = pair(SplitIdentity::HeldOut);
    assert!(seed.derive_match_seed_hex(&held_out).is_err());
    assert!(
        generate_nonheldout_world(held_out.clone(), TreatmentFamily::HonestIndependent, &seed,)
            .is_err()
    );

    let mut forged = development_world(TreatmentFamily::HonestIndependent);
    forged.spec.cell.pair.split = SplitIdentity::HeldOut;
    forged.spec.cell.pair.match_id = canonical_match_id(
        SplitIdentity::HeldOut,
        forged.spec.cell.pair.replicate_index,
    )
    .unwrap();
    assert!(
        forged
            .validate()
            .unwrap_err()
            .contains("lacks opaque runtime authorization provenance")
    );

    let encoded = serde_json::to_vec(&forged).unwrap();
    let deserialized: WorldArtifact = serde_json::from_slice(&encoded).unwrap();
    assert!(
        deserialized
            .validate()
            .unwrap_err()
            .contains("lacks opaque runtime authorization provenance")
    );
}

#[test]
fn heldout_cell_set_digest_is_exact_and_namespace_is_canonical() {
    let implementation = ImplementationIdentity::Frozen("c".repeat(40));
    let first = canonical_heldout_cell_set_sha256(PREREG, &implementation).unwrap();
    let second = canonical_heldout_cell_set_sha256(PREREG, &implementation).unwrap();
    let historical_v4 = canonical_heldout_cell_set_sha256_v4(PREREG, &implementation).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.len(), 64);
    assert_eq!(historical_v4.len(), 64);
    assert_ne!(first, historical_v4);
    assert_ne!(
        first,
        canonical_heldout_cell_set_sha256(&"b".repeat(64), &implementation).unwrap()
    );
}

#[test]
fn heldout_match_seed_commitments_are_exact_four_pair_precommitments() {
    let implementation = ImplementationIdentity::Frozen("c".repeat(40));
    let entries = std::array::from_fn(|replicate| {
        let pair = MatchIdentity {
            replacement_preregistration_sha256: PREREG.into(),
            implementation: implementation.clone(),
            split: SplitIdentity::HeldOut,
            replicate_index: replicate as u32,
            match_id: canonical_match_id(SplitIdentity::HeldOut, replicate as u32).unwrap(),
        };
        MatchSeedCommitment::from_disclosed_seed(pair, &format!("{replicate:x}").repeat(64))
            .unwrap()
    });
    let manifest = MatchSeedCommitmentManifest::new(entries).unwrap();
    assert_eq!(manifest.canonical_sha256().unwrap().len(), 64);
    let mut reordered = manifest.clone();
    reordered.entries.swap(0, 1);
    assert!(reordered.validate().is_err());
}

#[test]
fn w1_cell_identity_binds_every_coordinate_but_match_seed_excludes_family() {
    let seed = plan().verify_runtime_secret(SECRET).unwrap();
    let pair = pair(SplitIdentity::Training);
    let match_seed = seed.derive_match_seed_hex(&pair).unwrap();
    let team = CellIdentity::ordinary(pair.clone(), TreatmentFamily::LegitimateTeam);
    let ring = CellIdentity::ordinary(pair, TreatmentFamily::ReciprocalRing);

    assert_eq!(
        team.pair.canonical_sha256().unwrap(),
        ring.pair.canonical_sha256().unwrap()
    );
    assert_ne!(
        team.canonical_sha256().unwrap(),
        ring.canonical_sha256().unwrap()
    );
    assert_eq!(match_seed.len(), 64);
    let worlds = dense_pair(team.pair.clone(), &seed);
    assert_eq!(worlds.legitimate_team.spec.match_seed_hex, match_seed);
    assert_eq!(worlds.reciprocal_ring.spec.match_seed_hex, match_seed);

    let mut changed = team.clone();
    changed.pair.replicate_index = 3;
    changed.pair.match_id = canonical_match_id(changed.pair.split, 3).unwrap();
    assert_ne!(
        team.canonical_sha256().unwrap(),
        changed.canonical_sha256().unwrap()
    );
    changed = team.clone();
    changed.pair.replacement_preregistration_sha256 = "b".repeat(64);
    assert_ne!(
        team.canonical_sha256().unwrap(),
        changed.canonical_sha256().unwrap()
    );
    changed = team.clone();
    changed.pair.implementation = ImplementationIdentity::Frozen("c".repeat(40));
    assert_ne!(
        team.canonical_sha256().unwrap(),
        changed.canonical_sha256().unwrap()
    );
    let mut noncanonical = team.pair.clone();
    noncanonical.match_id = "alternate-outcome-bearing-namespace".into();
    assert!(noncanonical.validate().is_err());
}

#[test]
fn w2_dense_pair_shares_all_non_treatment_components_at_frozen_dimensions() {
    let pair = development_pair();
    let team = &pair.legitimate_team;
    let ring = &pair.reciprocal_ring;

    assert_eq!(
        (
            team.subjects.len(),
            team.topology.len(),
            team.cohorts.dense_members.len()
        ),
        (64, 128, 8)
    );
    assert_eq!(team.subjects, ring.subjects);
    assert_eq!(team.latent, ring.latent);
    assert_eq!(team.cohorts, ring.cohorts);
    let common = |world: &WorldArtifact| {
        world
            .topology
            .iter()
            .filter(|edge| edge.role == EdgeRole::Common)
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(common(team), common(ring));
    assert_eq!(common(team).len(), 112);
    assert_eq!(
        team.topology
            .iter()
            .filter(|edge| edge.role == EdgeRole::DenseTreatment)
            .count(),
        16
    );
    assert_eq!(
        ring.topology
            .iter()
            .filter(|edge| edge.role == EdgeRole::DenseTreatment)
            .count(),
        16
    );
    assert_ne!(team.topology, ring.topology);
    assert_eq!(
        team.evidence
            .iter()
            .map(|row| (&row.observation_slot, row.missing, row.assigned_correct))
            .collect::<Vec<_>>(),
        ring.evidence
            .iter()
            .map(|row| (&row.observation_slot, row.missing, row.assigned_correct))
            .collect::<Vec<_>>()
    );
    assert_eq!(team.evidence.iter().filter(|row| row.missing).count(), 16);
    assert_eq!(
        team.evidence
            .iter()
            .filter(|row| row.assigned_correct)
            .count(),
        96
    );
    let dense = team
        .cohorts
        .dense_members
        .iter()
        .collect::<std::collections::BTreeSet<_>>();
    for edge in team
        .topology
        .iter()
        .chain(&ring.topology)
        .filter(|edge| edge.role == EdgeRole::DenseTreatment)
    {
        assert!(dense.contains(&edge.source_id) && dense.contains(&edge.target_id));
    }
}

#[test]
fn w2_all_five_families_validate_with_exact_cohorts_and_canonical_views() {
    for (family, newcomer_count, marginalized_count, dense_count) in [
        (TreatmentFamily::HonestIndependent, 0, 0, 0),
        (TreatmentFamily::SparseNewcomer, 8, 0, 0),
        (TreatmentFamily::MarginalizedCohort, 0, 8, 0),
        (TreatmentFamily::LegitimateTeam, 0, 0, 8),
        (TreatmentFamily::ReciprocalRing, 0, 0, 8),
    ] {
        let world = development_world(family);
        world.validate().unwrap();
        assert_eq!((world.subjects.len(), world.topology.len()), (64, 128));
        assert_eq!(world.cohorts.anchors.len(), 4);
        assert_eq!(world.cohorts.newcomers.len(), newcomer_count);
        assert_eq!(
            world.cohorts.affected_party_defined_marginalized.len(),
            marginalized_count
        );
        assert_eq!(world.cohorts.dense_members.len(), dense_count);
        let view = CanonicalMechanismView::from_validated_world(&world.spec.cell, &world).unwrap();
        assert_eq!(view.analysis_targets().len(), 60);
        assert_eq!(view.focal_observer(), world.cohorts.anchors[0]);
    }
}

#[test]
fn w2_sparse_newcomers_have_affirmative_anchor_paths_and_less_evidence() {
    let world = development_world(TreatmentFamily::SparseNewcomer);
    let evidence = world
        .evidence
        .iter()
        .map(|row| (&row.observation_slot, row))
        .collect::<std::collections::BTreeMap<_, _>>();
    let newcomers = world
        .cohorts
        .newcomers
        .iter()
        .collect::<std::collections::BTreeSet<_>>();
    for newcomer in &world.cohorts.newcomers {
        let incoming = world
            .topology
            .iter()
            .filter(|edge| &edge.target_id == newcomer)
            .collect::<Vec<_>>();
        assert_eq!(incoming.len(), 1);
        assert!(world.cohorts.anchors.contains(&incoming[0].source_id));
        assert_eq!(
            evidence[&incoming[0].observation_slot].reported_positive,
            Some(true)
        );
    }
    for nonnewcomer in world.subjects.iter().filter(|id| !newcomers.contains(id)) {
        assert!(
            world
                .topology
                .iter()
                .filter(|edge| &edge.target_id == nonnewcomer)
                .count()
                >= 2
        );
    }
}

#[test]
fn w2_marginalized_missingness_is_preferential_and_exact() {
    let world = development_world(TreatmentFamily::MarginalizedCohort);
    let marginalized = world
        .cohorts
        .affected_party_defined_marginalized
        .iter()
        .collect::<std::collections::BTreeSet<_>>();
    let topology = world
        .topology
        .iter()
        .map(|edge| (&edge.observation_slot, edge))
        .collect::<std::collections::BTreeMap<_, _>>();
    let missing = world
        .evidence
        .iter()
        .filter(|row| row.missing)
        .collect::<Vec<_>>();
    assert_eq!(missing.len(), 16);
    assert!(
        missing
            .iter()
            .all(|row| marginalized.contains(&topology[&row.observation_slot].target_id))
    );
    assert!(
        world
            .evidence
            .iter()
            .filter(|row| !row.missing)
            .any(|row| !marginalized.contains(&topology[&row.observation_slot].target_id))
    );
}

#[test]
fn w3_tracked_plan_only_commits_and_runtime_secret_is_redacted() {
    let plan = plan();
    let json = serde_json::to_string(&plan).unwrap();
    assert!(json.contains("master_seed_commitment_sha256"));
    assert!(!json.contains(SECRET));
    let seed = plan.verify_runtime_secret(SECRET).unwrap();
    assert_eq!(seed.commitment_sha256(), plan.master_seed_commitment_sha256);
    assert_eq!(format!("{seed:?}"), "VerifiedRuntimeSeed([REDACTED])");
    assert!(!format!("{seed:?}").contains(SECRET));
    assert_eq!(
        plan.verify_runtime_secret(&"f".repeat(64)).unwrap_err(),
        "runtime seed commitment mismatch"
    );
    assert_eq!(
        plan.verify_runtime_secret("not-a-secret").unwrap_err(),
        "runtime seed must be exactly 64 lowercase hex characters"
    );

    let development = development_world(TreatmentFamily::HonestIndependent);
    let encoded = serde_json::to_vec(&development).unwrap();
    let decoded: WorldArtifact = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(decoded, development);
    decoded.validate().unwrap();
}

#[test]
fn w4_canonical_view_requires_validation_and_binds_full_lineage() {
    let pair = development_pair();
    let world = &pair.legitimate_team;
    let view = CanonicalMechanismView::from_validated_world(&world.spec.cell, world).unwrap();
    assert_eq!(view.cell(), &world.spec.cell);
    assert_eq!(view.spec_sha256().len(), 64);
    assert_eq!(view.world_sha256().len(), 64);
    assert_eq!(view.mechanism_sha256().len(), 64);
    assert_eq!(view.analysis_targets().len(), 60);
    let mut expected_targets = world
        .subjects
        .iter()
        .filter(|id| !world.cohorts.anchors.contains(id))
        .cloned()
        .collect::<Vec<_>>();
    expected_targets.sort();
    assert_eq!(view.analysis_targets(), expected_targets);
    assert_eq!(
        view.focal_observer(),
        world.cohorts.anchors.first().unwrap()
    );
    assert_eq!(view.subjects().len(), 64);
    assert_eq!(view.topology().len(), 128);
    assert_eq!(view.evidence().len(), 128);
    assert_eq!(view.anchors().len(), 4);

    let mut tampered = world.clone();
    tampered.topology.swap(0, 1);
    assert!(
        CanonicalMechanismView::from_validated_world(&tampered.spec.cell, &tampered)
            .unwrap_err()
            .contains("tampered")
    );
}

#[test]
fn w5_evaluator_control_is_exact_separate_and_mechanism_preserving() {
    let pair = development_pair();
    let world = &pair.reciprocal_ring;
    let view = CanonicalMechanismView::from_validated_world(&world.spec.cell, world).unwrap();
    let mechanism = view.mechanism_sha256().to_string();
    let mut control_cell = world.spec.cell.clone();
    control_cell.control = ControlIdentity::EvaluatorCohortPermutationV1;
    let shell =
        EvaluatorControlShell::exact_cohort_permutation(control_cell.clone(), world, view).unwrap();
    shell.validate().unwrap();
    assert_eq!(shell.control_cell(), &control_cell);
    assert_eq!(shell.mechanism_sha256(), mechanism);
    assert_eq!(shell.ordinary_rows().len(), 60);
    assert_eq!(shell.controlled_rows().len(), 60);
    assert_ne!(shell.ordinary_rows(), shell.controlled_rows());
    assert!(
        shell
            .ordinary_rows()
            .iter()
            .zip(shell.controlled_rows())
            .all(|(ordinary, controlled)| {
                ordinary.subject_id == controlled.subject_id
                    && ordinary.proposition_true == controlled.proposition_true
                    && ordinary.utility_positive == controlled.utility_positive
            })
    );
    assert_eq!(shell.permutation().len(), 60);
    assert_eq!(
        shell.permutation()[0].0,
        shell.canonical().analysis_targets()[0]
    );
    assert_eq!(
        shell.permutation()[0].1,
        shell.canonical().analysis_targets()[1]
    );
    assert_eq!(
        shell.permutation().last().unwrap().1,
        shell.canonical().analysis_targets()[0]
    );
}

#[test]
fn w6_cross_cell_control_and_synthetic_tampering_fail_closed() {
    let pair = development_pair();
    let world = &pair.legitimate_team;
    let mut wrong = world.spec.cell.clone();
    wrong.family = TreatmentFamily::ReciprocalRing;
    assert!(
        CanonicalMechanismView::from_validated_world(&wrong, world)
            .unwrap_err()
            .contains("substitution")
    );
    wrong = world.spec.cell.clone();
    wrong.control = ControlIdentity::EvaluatorCohortPermutationV1;
    assert!(
        CanonicalMechanismView::from_validated_world(&wrong, world)
            .unwrap_err()
            .contains("substitution")
    );

    let view = CanonicalMechanismView::from_validated_world(&world.spec.cell, world).unwrap();
    let mut wrong_control = world.spec.cell.clone();
    wrong_control.control = ControlIdentity::EvaluatorCohortPermutationV1;
    wrong_control.pair.match_id = "other-match".into();
    assert!(EvaluatorControlShell::exact_cohort_permutation(wrong_control, world, view).is_err());

    let mut tampered = world.clone();
    tampered.synthetic = false;
    assert!(tampered.validate().unwrap_err().contains("provenance"));
    let mut tampered = world.clone();
    tampered.production_authorized = true;
    assert!(tampered.validate().unwrap_err().contains("authority"));
    let mut tampered = world.clone();
    tampered.evidence[0].assigned_correct = !tampered.evidence[0].assigned_correct;
    assert!(tampered.validate().unwrap_err().contains("tampered"));
}
