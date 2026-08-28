use std::collections::BTreeSet;

pub use ratahq_standing_propagation_oracle::{
    OracleError, candidate_world_adapter, comparators, execute, experiment_world, rational,
    successor_analysis, successor_world,
};

#[path = "../src/successor_runner.rs"]
mod successor_runner;

use ratahq_standing_propagation_oracle::successor_world::{
    CanonicalMechanismView, CellIdentity, ControlIdentity, EvaluatorControlShell,
    ImplementationIdentity, MatchIdentity, SplitIdentity, SuccessorWorldSpec, TreatmentFamily,
    generate_world,
};
use successor_runner::*;

const PREREG: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const SEED: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn binding() -> RunnerBinding {
    RunnerBinding {
        replacement_preregistration_sha256: PREREG.into(),
        implementation: ImplementationIdentity::Frozen(
            "cccccccccccccccccccccccccccccccccccccccc".into(),
        ),
    }
}

fn cell(
    split: SplitIdentity,
    family: TreatmentFamily,
    match_id: &str,
) -> (
    ratahq_standing_propagation_oracle::successor_world::WorldArtifact,
    CanonicalMechanismView,
) {
    let pair = MatchIdentity {
        replacement_preregistration_sha256: PREREG.into(),
        implementation: binding().implementation,
        split,
        replicate_index: 0,
        match_id: match_id.into(),
    };
    let identity = CellIdentity::ordinary(pair, family);
    let world = generate_world(&SuccessorWorldSpec::frozen(identity.clone(), SEED.into())).unwrap();
    let view = CanonicalMechanismView::from_validated_world(&identity, &world).unwrap();
    (world, view)
}

#[test]
fn one_common_path_covers_nine_methods_and_sixty_targets() {
    let (world, view) = cell(
        SplitIdentity::Training,
        TreatmentFamily::SparseNewcomer,
        "train-sparse-0",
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
}

#[test]
fn lineage_determinism_controls_and_ceilings_fail_closed() {
    let (world, view) = cell(
        SplitIdentity::Development,
        TreatmentFamily::MarginalizedCohort,
        "development-marginalized-0",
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
    let mut wrong = binding();
    wrong.replacement_preregistration_sha256 =
        "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd".into();
    assert!(execute_successor_cell(&wrong, &world, &view).is_err());

    let mut duplicate = first.clone();
    duplicate.rows[1] = duplicate.rows[0].clone();
    assert!(duplicate.validate().is_err());
    let mut swapped = first.clone();
    swapped.rows[0].cell_sha256 =
        "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee".into();
    assert!(swapped.validate().is_err());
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
}

#[test]
fn training_calibration_and_development_report_are_strict_and_descriptive() {
    let families = [
        TreatmentFamily::HonestIndependent,
        TreatmentFamily::SparseNewcomer,
        TreatmentFamily::MarginalizedCohort,
        TreatmentFamily::LegitimateTeam,
        TreatmentFamily::ReciprocalRing,
    ];
    let mut training = Vec::new();
    let mut development = Vec::new();
    let mut development_worlds = Vec::new();
    for family in families {
        let dense = matches!(
            family,
            TreatmentFamily::LegitimateTeam | TreatmentFamily::ReciprocalRing
        );
        let match_id = if dense {
            "train-dense-0"
        } else {
            match family {
                TreatmentFamily::HonestIndependent => "train-honest-0",
                TreatmentFamily::SparseNewcomer => "train-sparse-0",
                TreatmentFamily::MarginalizedCohort => "train-marginalized-0",
                _ => unreachable!(),
            }
        };
        let (world, view) = cell(SplitIdentity::Training, family.clone(), match_id);
        training.push(execute_successor_cell(&binding(), &world, &view).unwrap());
        let development_match = if dense {
            "development-dense-0"
        } else {
            match family {
                TreatmentFamily::HonestIndependent => "development-honest-0",
                TreatmentFamily::SparseNewcomer => "development-sparse-0",
                TreatmentFamily::MarginalizedCohort => "development-marginalized-0",
                _ => unreachable!(),
            }
        };
        let (world, view) = cell(SplitIdentity::Development, family, development_match);
        development.push(execute_successor_cell(&binding(), &world, &view).unwrap());
        development_worlds.push((world, view));
    }
    let (repeat_world, repeat_view) = &development_worlds[0];
    let mut control_cell = repeat_view.cell().clone();
    control_cell.control = ControlIdentity::EvaluatorCohortPermutationV1;
    let shell =
        EvaluatorControlShell::exact_cohort_permutation(control_cell, repeat_view.clone()).unwrap();
    let report = analyze_successor(
        &training,
        &development,
        &shell,
        repeat_world,
        repeat_view,
        &binding(),
    )
    .unwrap();
    assert_eq!(report.method_reports.len(), 9);
    assert_eq!(report.metric_states.len(), 10);
    assert!(!report.dense_candidate_differential.is_empty());
    assert_eq!(report.pilot1_captured_anchor_gain.to_string(), "1/16");
    assert_eq!(report.evaluator_control_divergence.to_string(), "0");
    assert_eq!(report.deterministic_repeat_divergence.to_string(), "0");
    assert_eq!(report.disposition, "descriptive-only");
    assert_eq!(
        report.candidate_disposition,
        "rejected-no-propagation-retained"
    );
    assert!(!report.advancement_authorized && !report.production_authorized);
    assert_eq!(
        serde_json::to_vec(&report).unwrap(),
        serde_json::to_vec(&report).unwrap()
    );
}
