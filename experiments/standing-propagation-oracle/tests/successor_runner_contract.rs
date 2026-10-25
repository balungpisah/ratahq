use std::collections::BTreeSet;

pub use ratahq_standing_propagation_oracle::{
    OracleError, candidate_world_adapter, comparators, execute, experiment_world, rational,
    successor_analysis, successor_world,
};
use sha2::{Digest, Sha256};

#[path = "../src/successor_runner.rs"]
mod successor_runner;

// Compile the world module in this test crate as well so the capability-only held-out seam can
// remain crate-private. Production runner types continue to use the library's world module.
#[allow(dead_code)]
#[path = "../src/successor_world.rs"]
mod successor_world_containment;

use ratahq_standing_propagation_oracle::successor_world::{
    CanonicalMechanismView, CellIdentity, ControlIdentity, ImplementationIdentity, MatchIdentity,
    SplitIdentity, TreatmentFamily, canonical_match_id,
};
use successor_runner::*;

const PREREG: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const SEED: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn binding() -> RunnerBinding {
    RunnerBinding::for_contract_test(
        PREREG.into(),
        ImplementationIdentity::Frozen("cccccccccccccccccccccccccccccccccccccccc".into()),
    )
}

fn cell(
    split: SplitIdentity,
    family: TreatmentFamily,
    _match_id: &str,
    replicate_index: u32,
) -> (
    ratahq_standing_propagation_oracle::successor_world::WorldArtifact,
    CanonicalMechanismView,
) {
    let pair = MatchIdentity {
        replacement_preregistration_sha256: PREREG.into(),
        implementation: binding().implementation().clone(),
        split,
        replicate_index,
        match_id: canonical_match_id(split, replicate_index).unwrap(),
    };
    let identity = CellIdentity::ordinary(pair.clone(), family.clone());
    let local_pair = serde_json::from_value(serde_json::to_value(&pair).unwrap()).unwrap();
    let local_family = serde_json::from_value(serde_json::to_value(&family).unwrap()).unwrap();
    let plan = successor_world_containment::TrackedSeedPlan {
        master_seed_commitment_sha256: format!("{:x}", Sha256::digest(SEED.as_bytes())),
    };
    let seed = plan.verify_runtime_secret(SEED).unwrap();
    let local_world =
        successor_world_containment::generate_nonheldout_world(local_pair, local_family, &seed)
            .unwrap();
    let world = serde_json::from_value(serde_json::to_value(local_world).unwrap()).unwrap();
    let view = CanonicalMechanismView::from_validated_world(&identity, &world).unwrap();
    (world, view)
}

fn sha<T: serde::Serialize>(value: &T) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(value).unwrap()))
}

fn rehash_row(row: &mut BoundMethodRow) {
    row.canonical_output_sha256 = sha(&row.output);
    row.canonical_row_sha256.clear();
    row.canonical_row_sha256 = sha(row);
}

fn rehash_execution(execution: &mut CellExecution) {
    execution.canonical_execution_sha256 = sha(&execution.rows);
}

#[test]
fn one_common_path_covers_nine_methods_and_sixty_targets() {
    let (world, view) = cell(
        SplitIdentity::Training,
        TreatmentFamily::SparseNewcomer,
        "train-sparse-0",
        0,
    );
    let run = execute_successor_cell(&binding(), &world, &view).unwrap();
    assert_eq!(run.rows.len(), 60 * 9);
    assert_eq!(
        run.rows
            .iter()
            .map(|r| r.output.target.clone())
            .collect::<BTreeSet<_>>()
            .len(),
        60
    );
    for target in view.analysis_targets() {
        let methods = run
            .rows
            .iter()
            .filter(|r| &r.output.target == target)
            .map(|r| r.output.method)
            .collect::<BTreeSet<_>>();
        assert_eq!(methods, SuccessorMethod::ALL.into_iter().collect());
    }
    let zero = run
        .rows
        .iter()
        .find(|r| r.output.method == SuccessorMethod::ZeroStart)
        .unwrap();
    assert!(zero.output.supported);
    assert_eq!(zero.output.raw_score.as_ref().unwrap().to_string(), "0");
    assert!(
        run.rows
            .iter()
            .filter(|r| matches!(
                r.output.method,
                SuccessorMethod::NoPropagation | SuccessorMethod::NoPropagationEvidenceSummary
            ))
            .all(|r| !r.output.supported && r.output.raw_score.is_none())
    );
    assert!(run.rows.iter().all(|r| r.output.focal == view.anchors()[0]));
    let candidate_artifacts = run
        .rows
        .iter()
        .filter(|row| row.output.method == SuccessorMethod::Candidate)
        .map(|row| row.output.execution_artifact_sha256.clone().unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(candidate_artifacts.len(), 1);
}

#[test]
fn lineage_determinism_controls_and_ceilings_fail_closed() {
    let (world, view) = cell(
        SplitIdentity::Development,
        TreatmentFamily::MarginalizedCohort,
        "development-marginalized-0",
        0,
    );
    let first = execute_successor_cell(&binding(), &world, &view).unwrap();
    let second = execute_successor_cell(&binding(), &world, &view).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.rows.len(), MAX_ROWS_PER_CELL);
    assert!(first.rows.iter().all(|r| {
        r.replacement_preregistration_sha256 == PREREG
            && r.max_path_expansions == 65_536
            && r.control == ControlIdentity::Ordinary
            && r.cell_sha256 == first.cell_sha256
            && r.canonical_row_sha256.len() == 64
    }));
    let wrong = RunnerBinding::for_contract_test(
        "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd".into(),
        binding().implementation().clone(),
    );
    assert!(execute_successor_cell(&wrong, &world, &view).is_err());

    let mut duplicate = first.clone();
    duplicate.rows[1] = duplicate.rows[0].clone();
    assert!(duplicate.validate().is_err());
    let mut swapped = first.clone();
    swapped.rows[0].cell_sha256 =
        "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee".into();
    assert!(swapped.validate().is_err());
    let mut truth_swap = first.clone();
    truth_swap.rows[1].proposition_truth = !truth_swap.rows[1].proposition_truth;
    rehash_row(&mut truth_swap.rows[1]);
    rehash_execution(&mut truth_swap);
    assert!(truth_swap.validate().is_err());
    let mut support_swap = first.clone();
    let index = support_swap
        .rows
        .iter()
        .position(|row| row.output.method == SuccessorMethod::NoPropagation)
        .unwrap();
    support_swap.rows[index].output.supported = true;
    support_swap.rows[index].output.raw_score = Some(rational::Rational::zero());
    rehash_row(&mut support_swap.rows[index]);
    rehash_execution(&mut support_swap);
    assert!(support_swap.validate().is_err());
    let mut candidate_provenance = first.clone();
    let index = candidate_provenance
        .rows
        .iter()
        .position(|row| row.output.method == SuccessorMethod::Candidate)
        .unwrap();
    candidate_provenance.rows[index]
        .output
        .execution_artifact_sha256 = Some("f".repeat(64));
    rehash_row(&mut candidate_provenance.rows[index]);
    rehash_execution(&mut candidate_provenance);
    assert!(candidate_provenance.validate().is_err());
    let mut unknown = serde_json::to_value(&first.rows[0]).unwrap();
    unknown
        .as_object_mut()
        .unwrap()
        .insert("unknown".into(), true.into());
    assert!(serde_json::from_value::<BoundMethodRow>(unknown).is_err());

    assert_eq!(PPR_RESTART_NUMERATOR, 1);
    assert_eq!(PPR_RESTART_DENOMINATOR, 2);
    assert_eq!(PPR_ITERATIONS, 16);
    assert_eq!(PATH_DEPTH, 3);
    assert_eq!(
        ratahq_standing_propagation_oracle::candidate_world_adapter::CANDIDATE_PARAMETER_SET,
        "parameter-set:falsification-pilot-v1"
    );
    assert_eq!(
        ratahq_standing_propagation_oracle::candidate_world_adapter::CANDIDATE_MAX_ITERATIONS,
        8
    );
    assert!(
        RunnerBinding::from_frozen_contract(
            PREREG.into(),
            ImplementationIdentity::PreFreezePlaceholder,
        )
        .is_err()
    );
}
