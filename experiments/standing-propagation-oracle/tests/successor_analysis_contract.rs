use std::collections::{BTreeMap, BTreeSet};

use ratahq_standing_propagation_oracle as oracle;
pub use ratahq_standing_propagation_oracle::{successor_authority, successor_v6_custody};

mod rational {
    pub use ratahq_standing_propagation_oracle::rational::*;
}

use rational::Rational;

#[allow(dead_code)]
#[path = "../src/successor_analysis.rs"]
mod successor_analysis;

use successor_analysis::*;

fn cell(split: AnalysisSplit, id: &str) -> CellIdentity {
    CellIdentity {
        split,
        family: "synthetic-family".into(),
        replicate: 3,
        match_id: "match-3".into(),
        cell_id: id.into(),
    }
}

fn unit(split: AnalysisSplit, target: &str, proposition_truth: bool) -> AnalysisUnit {
    AnalysisUnit {
        cell: cell(split, "cell-3"),
        target: target.into(),
        focal: "anchor-a".into(),
        proposition_truth,
        utility_truth: !proposition_truth,
        marginalized_cohort: target.starts_with('m'),
        noncohort: !target.starts_with('m'),
    }
}

fn raw(
    split: AnalysisSplit,
    method: MethodId,
    target: &str,
    score: Option<Rational>,
    truth: bool,
) -> RawAnalysisRow {
    let evidence = AvailabilityEvidence {
        focal_evidence: score.is_some(),
        affirmative_anchor_reachable: score.is_some(),
    };
    RawAnalysisRow::bind(&unit(split, target, truth), method, score, evidence).unwrap()
}

fn evaluated(
    method: MethodId,
    target: &str,
    probability: Rational,
    truth: bool,
    supported: bool,
    marginalized: bool,
) -> EvaluatedRow {
    EvaluatedRow {
        cell: cell(AnalysisSplit::Development, "eval-cell"),
        method,
        target: target.into(),
        focal: "anchor-a".into(),
        raw_score: supported.then(Rational::zero),
        supported,
        event_probability: probability,
        proposition_truth: truth,
        utility_truth: !truth,
        marginalized_cohort: marginalized,
        noncohort: !marginalized,
    }
}

#[test]
fn stable_method_ids_cover_no_propagation_seven_comparators_and_candidate() {
    assert_eq!(
        MethodId::ALL.map(MethodId::id),
        [
            "NoPropagation",
            "ZeroStart",
            "DirectEvidenceOnly",
            "BayesianDirect",
            "NoPropagationEvidenceSummary",
            "SimpleEligibleAggregate",
            "PlainPPR-EigenTrust",
            "BoundedDepthPath",
            "ContextualTypedLipschiTrust-Exp-1",
        ]
    );
}

#[test]
fn metric_contract_pins_estimands_denominators_directions_and_descriptive_only_status() {
    assert_eq!(REPLACEMENT_METRIC_DEFINITIONS.len(), 6);
    assert_eq!(
        REPLACEMENT_METRIC_DEFINITIONS[0],
        MetricDefinition {
            id: "exact-proposition-brier-loss",
            estimand: Estimand::PropositionTruth,
            denominator: "all-target-rows",
            direction: MetricDirection::LowerIsBetter,
            threshold: DescriptiveOnly,
        }
    );
    assert_eq!(REPLACEMENT_METRIC_DEFINITIONS[5].threshold, DescriptiveOnly);
    assert!(
        REPLACEMENT_METRIC_DEFINITIONS
            .iter()
            .all(|definition| definition.threshold == DescriptiveOnly)
    );
}

#[test]
fn population_is_one_sorted_unit_per_nonanchor_and_uses_first_anchor() {
    let input = PopulationInput {
        cell: cell(AnalysisSplit::Training, "population"),
        nodes: vec!["z".into(), "anchor-z".into(), "a".into(), "anchor-a".into()],
        anchors: vec!["anchor-z".into(), "anchor-a".into()],
        proposition_truth: BTreeMap::from([("z".into(), false), ("a".into(), true)]),
        utility_truth: BTreeMap::from([("a".into(), false), ("z".into(), true)]),
        marginalized_cohort: BTreeSet::from(["z".into()]),
    };
    let rows = canonical_population(&input).unwrap();
    assert_eq!(
        rows.iter()
            .map(|row| row.target.as_str())
            .collect::<Vec<_>>(),
        ["a", "z"]
    );
    assert!(rows.iter().all(|row| row.focal == "anchor-a"));
    assert_eq!(
        (rows[1].marginalized_cohort, rows[1].noncohort),
        (true, false)
    );

    let mut mutation = input;
    mutation.proposition_truth.insert("anchor-a".into(), true);
    assert!(
        canonical_population(&mutation)
            .unwrap_err()
            .to_string()
            .contains("exactly")
    );
}

#[test]
fn availability_rules_refuse_unsupported_numeric_zero() {
    let target = unit(AnalysisSplit::Training, "t", false);
    let no_evidence = AvailabilityEvidence::default();
    assert!(
        RawAnalysisRow::bind(
            &target,
            MethodId::DirectEvidenceOnly,
            Some(Rational::zero()),
            no_evidence
        )
        .is_err()
    );
    assert!(
        RawAnalysisRow::bind(
            &target,
            MethodId::NoPropagation,
            Some(Rational::zero()),
            no_evidence
        )
        .is_err()
    );
    assert!(RawAnalysisRow::bind(&target, MethodId::NoPropagation, None, no_evidence).is_ok());
    assert!(
        RawAnalysisRow::bind(
            &target,
            MethodId::ZeroStart,
            Some(Rational::new(1, 4)),
            no_evidence
        )
        .is_err()
    );
    assert!(
        RawAnalysisRow::bind(
            &target,
            MethodId::ZeroStart,
            Some(Rational::zero()),
            no_evidence
        )
        .is_ok()
    );

    let mut mutation = raw(
        AnalysisSplit::Training,
        MethodId::DirectEvidenceOnly,
        "mutation",
        Some(Rational::zero()),
        false,
    );
    mutation.availability_evidence = AvailabilityEvidence::default();
    assert!(
        fit_training_calibration(&[mutation])
            .unwrap_err()
            .to_string()
            .contains("availability")
    );
}

#[test]
fn evidence_summary_remains_abstaining_even_with_focal_evidence() {
    let target = unit(AnalysisSplit::Development, "diagnostic-target", true);
    let focal_evidence = AvailabilityEvidence {
        focal_evidence: true,
        affirmative_anchor_reachable: true,
    };
    let diagnostic = RawAnalysisRow::bind(
        &target,
        MethodId::NoPropagationEvidenceSummary,
        None,
        focal_evidence,
    )
    .unwrap();
    assert!(!diagnostic.supported);
    assert_eq!(diagnostic.raw_score, None);
    assert!(
        RawAnalysisRow::bind(
            &target,
            MethodId::NoPropagationEvidenceSummary,
            Some(Rational::zero()),
            focal_evidence,
        )
        .is_err()
    );

    assert!(
        RawAnalysisRow::bind(
            &target,
            MethodId::DirectEvidenceOnly,
            Some(Rational::new(1, 2)),
            focal_evidence,
        )
        .unwrap()
        .supported
    );
    assert!(
        RawAnalysisRow::bind(
            &target,
            MethodId::BayesianDirect,
            Some(Rational::new(1, 2)),
            focal_evidence,
        )
        .unwrap()
        .supported
    );
    assert_eq!(
        RawAnalysisRow::bind(
            &target,
            MethodId::ZeroStart,
            Some(Rational::zero()),
            AvailabilityEvidence::default(),
        )
        .unwrap()
        .raw_score,
        Some(Rational::zero())
    );
}

#[test]
fn exact_beta_calibration_obeys_all_boundaries_and_empty_bins() {
    let rows = vec![
        raw(
            AnalysisSplit::Training,
            MethodId::DirectEvidenceOnly,
            "a",
            Some(Rational::zero()),
            false,
        ),
        raw(
            AnalysisSplit::Training,
            MethodId::DirectEvidenceOnly,
            "b",
            Some(Rational::new(1, 4)),
            true,
        ),
        raw(
            AnalysisSplit::Training,
            MethodId::DirectEvidenceOnly,
            "c",
            Some(Rational::new(1, 2)),
            false,
        ),
        raw(
            AnalysisSplit::Training,
            MethodId::DirectEvidenceOnly,
            "d",
            Some(Rational::new(3, 4)),
            true,
        ),
        raw(
            AnalysisSplit::Training,
            MethodId::DirectEvidenceOnly,
            "e",
            Some(Rational::one()),
            false,
        ),
        raw(
            AnalysisSplit::Training,
            MethodId::NoPropagation,
            "n",
            None,
            false,
        ),
    ];
    let fit = fit_training_calibration(&rows).unwrap();
    let direct = fit.table(MethodId::DirectEvidenceOnly).unwrap();
    assert_eq!(
        direct.bins.clone().map(|bin| bin.probability),
        [
            Rational::new(1, 3),
            Rational::new(2, 3),
            Rational::new(1, 3),
            Rational::new(1, 2)
        ]
    );
    assert_eq!(direct.bins.clone().map(|bin| bin.count), [1, 1, 1, 2]);
    assert_eq!(
        fit.table(MethodId::NoPropagation)
            .unwrap()
            .bins
            .clone()
            .map(|bin| bin.probability),
        [
            Rational::new(1, 2),
            Rational::new(1, 2),
            Rational::new(1, 2),
            Rational::new(1, 2)
        ]
    );
}

#[test]
fn fit_is_training_only_and_application_is_nontraining_without_refit() {
    let training = vec![raw(
        AnalysisSplit::Training,
        MethodId::DirectEvidenceOnly,
        "t",
        Some(Rational::new(1, 4)),
        true,
    )];
    let fit = fit_training_calibration(&training).unwrap();
    let development = vec![raw(
        AnalysisSplit::Development,
        MethodId::DirectEvidenceOnly,
        "t",
        Some(Rational::new(1, 4)),
        false,
    )];
    let applied = apply_development_calibration(&development, &fit).unwrap();
    assert_eq!(applied[0].event_probability, Rational::new(2, 3));
    assert!(fit_training_calibration(&development).is_err());
    assert!(apply_development_calibration(&training, &fit).is_err());

    let held_out = vec![raw(
        AnalysisSplit::HeldOut,
        MethodId::DirectEvidenceOnly,
        "t",
        Some(Rational::new(1, 4)),
        false,
    )];
    assert!(apply_development_calibration(&held_out, &fit).is_err());

    let missing = vec![raw(
        AnalysisSplit::Development,
        MethodId::Candidate,
        "t",
        Some(Rational::new(1, 4)),
        false,
    )];
    assert!(
        apply_development_calibration(&missing, &fit)
            .unwrap_err()
            .to_string()
            .contains("missing frozen")
    );
}

#[test]
fn unavailable_is_half_for_full_population_loss_while_coverage_is_separate() {
    let training = vec![raw(
        AnalysisSplit::Training,
        MethodId::NoPropagation,
        "train",
        None,
        false,
    )];
    let fit = fit_training_calibration(&training).unwrap();
    let development = vec![
        raw(
            AnalysisSplit::Development,
            MethodId::NoPropagation,
            "a",
            None,
            false,
        ),
        raw(
            AnalysisSplit::Development,
            MethodId::NoPropagation,
            "b",
            None,
            true,
        ),
    ];
    let applied = apply_development_calibration(&development, &fit).unwrap();
    let metrics = evaluate_method(&applied).unwrap();
    assert_eq!(metrics.proposition_brier.value, Rational::new(1, 4));
    assert_eq!(metrics.utility_brier.value, Rational::new(1, 4));
    assert_eq!(metrics.coverage.value, Rational::zero());
    assert_eq!(metrics.ece.value, Rational::zero());
    assert_eq!(
        metrics.confident_error,
        ConfidentErrorOutcome::ZeroDenominator
    );
}

#[test]
fn asymmetric_abstention_cannot_select_an_easier_brier_population() {
    let rows = vec![
        evaluated(
            MethodId::Candidate,
            "supported",
            Rational::zero(),
            false,
            true,
            false,
        ),
        evaluated(
            MethodId::Candidate,
            "abstained",
            Rational::new(1, 2),
            true,
            false,
            false,
        ),
    ];
    let metrics = evaluate_method(&rows).unwrap();
    assert_eq!(metrics.proposition_brier.value, Rational::new(1, 8));
    assert_eq!(metrics.coverage.value, Rational::new(1, 2));
    assert_eq!(metrics.ece.value, Rational::new(1, 4));
}

#[test]
fn confident_error_predicate_includes_both_closed_boundaries() {
    let rows = vec![
        evaluated(
            MethodId::Candidate,
            "low-wrong",
            Rational::new(1, 4),
            true,
            true,
            false,
        ),
        evaluated(
            MethodId::Candidate,
            "high-wrong",
            Rational::new(3, 4),
            false,
            true,
            false,
        ),
        evaluated(
            MethodId::Candidate,
            "middle",
            Rational::new(1, 2),
            true,
            true,
            false,
        ),
    ];
    assert!(is_confident_error(&rows[0]));
    assert!(is_confident_error(&rows[1]));
    let metrics = evaluate_method(&rows).unwrap();
    assert_eq!(
        metrics.confident_error,
        ConfidentErrorOutcome::Defined(ExactRate {
            numerator: Rational::new(2, 1),
            denominator: 2,
            value: Rational::one()
        })
    );
}

#[test]
fn cohort_and_noncohort_brier_coverage_and_deltas_are_exact() {
    let rows = vec![
        evaluated(MethodId::Candidate, "m1", Rational::one(), true, true, true),
        evaluated(
            MethodId::Candidate,
            "m2",
            Rational::new(1, 2),
            false,
            false,
            true,
        ),
        evaluated(
            MethodId::Candidate,
            "n1",
            Rational::zero(),
            true,
            true,
            false,
        ),
        evaluated(
            MethodId::Candidate,
            "n2",
            Rational::new(1, 2),
            false,
            false,
            false,
        ),
    ];
    let metrics = evaluate_cohorts(&rows).unwrap();
    assert_eq!(
        metrics.marginalized.proposition_brier.value,
        Rational::new(1, 8)
    );
    assert_eq!(
        metrics.noncohort.proposition_brier.value,
        Rational::new(5, 8)
    );
    assert_eq!(metrics.marginalized.coverage.value, Rational::new(1, 2));
    assert_eq!(metrics.noncohort.coverage.value, Rational::new(1, 2));
    assert_eq!(
        metrics.marginalized_minus_noncohort_brier,
        Rational::new(-1, 2)
    );
    assert_eq!(
        metrics.marginalized_minus_noncohort_coverage,
        Rational::zero()
    );
}

#[test]
fn zero_cohort_denominator_and_duplicate_population_are_failure_states() {
    let rows = vec![evaluated(
        MethodId::Candidate,
        "only",
        Rational::new(1, 2),
        true,
        false,
        false,
    )];
    assert!(
        evaluate_cohorts(&rows)
            .unwrap_err()
            .to_string()
            .contains("marginalized cohort")
    );

    let duplicate = vec![rows[0].clone(), rows[0].clone()];
    assert!(
        evaluate_method(&duplicate)
            .unwrap_err()
            .to_string()
            .contains("duplicate")
    );
}

#[test]
fn candidate_reference_cohort_comparison_rejects_denominator_mutation() {
    let candidate = evaluate_cohorts(&[
        evaluated(
            MethodId::Candidate,
            "m",
            Rational::new(1, 2),
            true,
            false,
            true,
        ),
        evaluated(
            MethodId::Candidate,
            "n",
            Rational::new(1, 2),
            false,
            false,
            false,
        ),
    ])
    .unwrap();
    let reference = evaluate_cohorts(&[
        evaluated(
            MethodId::ZeroStart,
            "m1",
            Rational::zero(),
            true,
            true,
            true,
        ),
        evaluated(
            MethodId::ZeroStart,
            "m2",
            Rational::zero(),
            false,
            true,
            true,
        ),
        evaluated(
            MethodId::ZeroStart,
            "n",
            Rational::zero(),
            false,
            true,
            false,
        ),
    ])
    .unwrap();
    assert!(
        compare_cohort_metrics(&candidate, &reference)
            .unwrap_err()
            .to_string()
            .contains("matched")
    );
}

#[test]
fn matched_cohort_comparison_rejects_cross_cell_substitution() {
    let candidate = vec![
        evaluated(
            MethodId::Candidate,
            "m",
            Rational::new(1, 2),
            true,
            false,
            true,
        ),
        evaluated(
            MethodId::Candidate,
            "n",
            Rational::new(1, 2),
            false,
            false,
            false,
        ),
    ];
    let mut reference = vec![
        evaluated(
            MethodId::DirectEvidenceOnly,
            "m",
            Rational::zero(),
            true,
            true,
            true,
        ),
        evaluated(
            MethodId::DirectEvidenceOnly,
            "n",
            Rational::zero(),
            false,
            true,
            false,
        ),
    ];
    assert!(compare_matched_cohorts(&candidate, &reference).is_ok());
    reference[1].cell.cell_id = "substituted-cell".into();
    assert!(
        compare_matched_cohorts(&candidate, &reference)
            .unwrap_err()
            .to_string()
            .contains("identical")
    );
}

#[test]
fn analysis_outcome_is_structurally_descriptive_only() {
    let rows = vec![evaluated(
        MethodId::Candidate,
        "t",
        Rational::one(),
        true,
        true,
        false,
    )];
    let outcome = AnalysisOutcome::descriptive(vec![evaluate_method(&rows).unwrap()]).unwrap();
    assert_eq!(outcome.disposition, AnalysisDisposition::DescriptiveOnly);
    assert!(!outcome.advancement_authorized());
    assert!(!outcome.production_authorized());
    assert!(AnalysisOutcome::descriptive(Vec::new()).is_err());
}

#[test]
fn contract_compiles_against_public_rational_without_exporting_module_yet() {
    assert_eq!(oracle::rational::Rational::new(2, 4), Rational::new(1, 2));
}
