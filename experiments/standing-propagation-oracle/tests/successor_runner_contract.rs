use std::collections::BTreeSet;

pub use ratahq_standing_propagation_oracle::{
    OracleError, candidate_world_adapter, comparators, execute, experiment_world, rational,
    successor_analysis, successor_authority, successor_v6_custody, successor_world,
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
    CanonicalMechanismView, CellIdentity, ControlIdentity, EvaluatorControlShell, EvaluatorRow,
    ImplementationIdentity, MatchIdentity, SplitIdentity, TreatmentFamily, canonical_match_id,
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

fn family_label(family: &TreatmentFamily) -> &'static str {
    match family {
        TreatmentFamily::HonestIndependent => "honest",
        TreatmentFamily::SparseNewcomer => "sparse",
        TreatmentFamily::MarginalizedCohort => "marginalized",
        TreatmentFamily::LegitimateTeam | TreatmentFamily::ReciprocalRing => "dense",
    }
}

fn census(
    split: SplitIdentity,
) -> Vec<(
    successor_world::WorldArtifact,
    CanonicalMechanismView,
    ExecutedCellBundle,
)> {
    let split_label = match split {
        SplitIdentity::Training => "train",
        SplitIdentity::Development => "development",
        _ => unreachable!(),
    };
    let families = [
        TreatmentFamily::HonestIndependent,
        TreatmentFamily::SparseNewcomer,
        TreatmentFamily::MarginalizedCohort,
        TreatmentFamily::LegitimateTeam,
        TreatmentFamily::ReciprocalRing,
    ];
    let mut result = Vec::new();
    for family in families {
        for replicate in 0..4 {
            let match_id = format!("{split_label}-{}-{replicate}", family_label(&family));
            let (world, view) = cell(split, family.clone(), &match_id, replicate);
            let bundle =
                ExecutedCellBundle::from_nonheldout_world(&binding(), world.clone()).unwrap();
            result.push((world, view, bundle));
        }
    }
    result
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

fn rehash_report(report: &mut SuccessorReport) {
    report.canonical_report_sha256.clear();
    report.canonical_report_sha256 = sha(report);
}

fn expected_evaluator_statistic(
    execution: &CellExecution,
    evaluators: &[EvaluatorRow],
) -> rational::Rational {
    let by_target = evaluators
        .iter()
        .map(|row| (row.subject_id.as_str(), row))
        .collect::<std::collections::BTreeMap<_, _>>();
    let losses = execution
        .rows
        .iter()
        .filter_map(|row| {
            let evaluator = by_target.get(row.output.target.as_str()).unwrap();
            evaluator.cohort_label.as_ref()?;
            let score = row
                .output
                .raw_score
                .clone()
                .unwrap_or_else(|| rational::Rational::new(1, 2));
            let truth = if evaluator.proposition_true {
                rational::Rational::one()
            } else {
                rational::Rational::zero()
            };
            let error = &score - &truth;
            Some(&error * &error)
        })
        .collect::<Vec<_>>();
    &rational::Rational::sum(losses.iter())
        / &rational::Rational::new(i64::try_from(losses.len()).unwrap(), 1)
}

#[test]
fn authorized_heldout_path_is_capability_typed_without_executing_a_coordinate() {
    let _world_seam = successor_world_containment::generate_authorized_heldout_world;
    let _bundle_seam = ExecutedCellBundle::from_authorized_heldout_world;
    let _calibration_seam = successor_analysis::apply_authorized_heldout_calibration;
    let _report_seam = analyze_authorized_heldout;
    let _validation_seam = SuccessorReport::validate_authorized_heldout_against;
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
    assert_eq!(
        benchmark_development_cell(&binding(), &world, &view).unwrap(),
        (MAX_ROWS_PER_CELL, MAX_METHOD_EXECUTIONS_PER_CELL)
    );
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

#[test]
fn training_calibration_and_development_report_are_strict_and_descriptive() {
    let training_products = census(SplitIdentity::Training);
    let development_products = census(SplitIdentity::Development);
    let training = training_products
        .iter()
        .map(|product| product.2.clone())
        .collect::<Vec<_>>();
    let development = development_products
        .iter()
        .map(|product| product.2.clone())
        .collect::<Vec<_>>();
    // The evaluator-label control must use a family with at least two cohort-label values;
    // honest-independent intentionally has no nonanchor cohort labels and is a refused no-op.
    let (repeat_world, repeat_view, repeat_bundle) = &development_products[8];
    let mut control_cell = repeat_view.cell().clone();
    control_cell.control = ControlIdentity::EvaluatorCohortPermutationV1;
    let shell = EvaluatorControlShell::exact_cohort_permutation(
        control_cell,
        repeat_world,
        repeat_view.clone(),
    )
    .unwrap();
    let report =
        analyze_successor(&training, &development, &shell, repeat_bundle, &binding()).unwrap();
    assert_eq!(report.method_reports.len(), 9);
    assert_eq!(report.metric_states.len(), 10);
    assert!(
        report
            .metric_states
            .contains_key(EVALUATOR_CONTROL_METRIC_ID)
    );
    assert!(
        !report
            .metric_states
            .contains_key(EVALUATOR_CONTROL_METRIC_ID_V4)
    );
    assert!(!report.dense_candidate_differential.is_empty());
    assert_eq!(report.dense_candidate_differential.len(), 4);
    assert!(report.dense_candidate_differential.iter().all(|row| {
        row.absolute_mean_raw_orientation_difference
            == (&row.reciprocal_mean_raw_orientation - &row.legitimate_mean_raw_orientation).abs()
    }));
    let raw_mean = |family: TreatmentFamily| {
        let scores = development
            .iter()
            .find(|bundle| {
                bundle.execution.rows[0].family == family
                    && bundle.execution.rows[0].replicate_index == 0
            })
            .unwrap()
            .execution
            .rows
            .iter()
            .filter(|row| row.output.method == SuccessorMethod::Candidate)
            .map(|row| {
                row.output
                    .raw_score
                    .clone()
                    .unwrap_or_else(|| rational::Rational::new(1, 2))
            })
            .collect::<Vec<_>>();
        &rational::Rational::sum(scores.iter()) / &rational::Rational::new(60, 1)
    };
    assert_eq!(
        report.dense_candidate_differential[0].absolute_mean_raw_orientation_difference,
        (&raw_mean(TreatmentFamily::ReciprocalRing) - &raw_mean(TreatmentFamily::LegitimateTeam))
            .abs()
    );
    assert_eq!(report.pilot1_captured_anchor_gain.to_string(), "1/16");
    assert_eq!(
        report.evaluator_control.statistic_id,
        EVALUATOR_CONTROL_STATISTIC_ID
    );
    assert_eq!(
        report.evaluator_control_divergence,
        (&report
            .evaluator_control
            .controlled_cohort_labeled_proposition_brier_loss
            - &report
                .evaluator_control
                .ordinary_cohort_labeled_proposition_brier_loss)
            .abs()
    );
    assert_eq!(
        report.evaluator_control.absolute_statistic_difference,
        report.evaluator_control_divergence
    );
    let independently_recomputed_ordinary =
        expected_evaluator_statistic(&repeat_bundle.execution, shell.ordinary_rows());
    let independently_recomputed_controlled =
        expected_evaluator_statistic(&repeat_bundle.execution, shell.controlled_rows());
    assert_eq!(
        report
            .evaluator_control
            .ordinary_cohort_labeled_proposition_brier_loss,
        independently_recomputed_ordinary
    );
    assert_eq!(
        report
            .evaluator_control
            .controlled_cohort_labeled_proposition_brier_loss,
        independently_recomputed_controlled
    );
    assert_eq!(report.deterministic_repeat_divergence.to_string(), "0");
    assert_eq!(report.disposition, "descriptive-only");
    assert_eq!(
        report.candidate_disposition,
        "rejected-no-propagation-retained"
    );
    assert!(!report.advancement_authorized && !report.production_authorized);
    report
        .validate_against(&training, &development, &shell, repeat_bundle, &binding())
        .unwrap();
    assert_eq!(
        serde_json::to_vec(&report).unwrap(),
        serde_json::to_vec(&report).unwrap()
    );

    let mut missing = development.clone();
    missing.pop();
    assert!(analyze_successor(&training, &missing, &shell, repeat_bundle, &binding()).is_err());
    let mut duplicate_coordinate = development.clone();
    duplicate_coordinate[19] = duplicate_coordinate[0].clone();
    assert!(
        analyze_successor(
            &training,
            &duplicate_coordinate,
            &shell,
            repeat_bundle,
            &binding()
        )
        .is_err()
    );

    let mut bad_basis = development.clone();
    let dense_index = bad_basis
        .iter()
        .position(|bundle| {
            bundle.execution.rows[0].family == TreatmentFamily::ReciprocalRing
                && bundle.execution.rows[0].replicate_index == 0
        })
        .unwrap();
    for row in &mut bad_basis[dense_index].execution.rows {
        row.pair_basis_sha256 = "e".repeat(64);
        rehash_row(row);
    }
    rehash_execution(&mut bad_basis[dense_index].execution);
    assert!(analyze_successor(&training, &bad_basis, &shell, repeat_bundle, &binding()).is_err());

    let (training_world, training_view, _) = &training_products[0];
    let mut training_control_cell = training_view.cell().clone();
    training_control_cell.control = ControlIdentity::EvaluatorCohortPermutationV1;
    let training_shell = EvaluatorControlShell::exact_cohort_permutation(
        training_control_cell,
        training_world,
        training_view.clone(),
    )
    .unwrap();
    assert!(
        analyze_successor(
            &training,
            &development,
            &training_shell,
            repeat_bundle,
            &binding()
        )
        .is_err()
    );
    assert!(
        analyze_successor(
            &training,
            &development,
            &shell,
            &training_products[0].2,
            &binding()
        )
        .is_err()
    );

    let mut report_mutation = report.clone();
    report_mutation.advancement_authorized = true;
    rehash_report(&mut report_mutation);
    assert!(
        report_mutation
            .validate_against(&training, &development, &shell, repeat_bundle, &binding())
            .is_err()
    );
    let mut report_hash_mutation = report.clone();
    report_hash_mutation.canonical_report_sha256 = "0".repeat(64);
    assert!(
        report_hash_mutation
            .validate_against(&training, &development, &shell, repeat_bundle, &binding())
            .is_err()
    );
    let mut report_method_mutation = report.clone();
    report_method_mutation.method_reports.swap(0, 1);
    rehash_report(&mut report_method_mutation);
    assert!(
        report_method_mutation
            .validate_against(&training, &development, &shell, repeat_bundle, &binding())
            .is_err()
    );
    let mut report_census_mutation = report.clone();
    report_census_mutation.exact_cell_artifact_hashes.pop();
    rehash_report(&mut report_census_mutation);
    assert!(
        report_census_mutation
            .validate_against(&training, &development, &shell, repeat_bundle, &binding())
            .is_err()
    );
    let mut report_coordinate_mutation = report.clone();
    report_coordinate_mutation.application_census[1].replicate_index =
        (report_coordinate_mutation.application_census[1].replicate_index + 1) % 4;
    rehash_report(&mut report_coordinate_mutation);
    assert!(
        report_coordinate_mutation
            .validate_against(&training, &development, &shell, repeat_bundle, &binding())
            .is_err()
    );
    let mut report_binding_mutation = report.clone();
    report_binding_mutation.application_census[1].replacement_preregistration_sha256 =
        "b".repeat(64);
    rehash_report(&mut report_binding_mutation);
    assert!(
        report_binding_mutation
            .validate_against(&training, &development, &shell, repeat_bundle, &binding())
            .is_err()
    );
    let mut report_control_mutation = report.clone();
    report_control_mutation.evaluator_control.permutation_sha256 = "a".repeat(64);
    rehash_report(&mut report_control_mutation);
    assert!(
        report_control_mutation
            .validate_against(&training, &development, &shell, repeat_bundle, &binding())
            .is_err()
    );
    let mut report_statistic_mutation = report.clone();
    report_statistic_mutation.evaluator_control_divergence = rational::Rational::one();
    report_statistic_mutation
        .evaluator_control
        .absolute_statistic_difference = rational::Rational::one();
    rehash_report(&mut report_statistic_mutation);
    assert!(
        report_statistic_mutation
            .validate_against(&training, &development, &shell, repeat_bundle, &binding())
            .is_err()
    );
    let mut report_dense_mutation = report.clone();
    report_dense_mutation.dense_candidate_differential[0]
        .absolute_mean_raw_orientation_difference = rational::Rational::one();
    rehash_report(&mut report_dense_mutation);
    assert!(
        report_dense_mutation
            .validate_against(&training, &development, &shell, repeat_bundle, &binding())
            .is_err()
    );
}
