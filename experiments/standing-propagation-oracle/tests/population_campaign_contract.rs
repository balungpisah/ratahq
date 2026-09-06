use ratahq_standing_propagation_oracle::{
    population_campaign::{run_population_campaign, validate_population_campaign},
    successor_analysis::MethodId,
};
use sha2::{Digest, Sha256};

#[test]
fn campaign_executes_unpaired_training_and_development_populations() {
    let envelope = run_population_campaign().unwrap();
    let report = &envelope.report;
    assert_eq!(report.training_cell_count, 20);
    assert_eq!(report.development_cell_count, 20);
    assert_eq!(report.anchor_count_sweep, [2, 4, 6]);
    assert_eq!(report.non_anchor_target_count_per_family, 82);
    assert_eq!(report.training_method_row_count, 5 * 82 * 9);
    assert_eq!(report.development_method_row_count, 5 * 82 * 9);
    assert_eq!(report.method_reports.len(), 9);
    assert_eq!(
        report
            .method_reports
            .iter()
            .map(|method| method.method)
            .collect::<Vec<_>>(),
        MethodId::ALL
    );
}

#[test]
fn campaign_reports_candidate_derived_safe_baseline_deltas() {
    let envelope = run_population_campaign().unwrap();
    assert_eq!(envelope.report.safe_baseline_comparisons.len(), 3);
    assert!(
        envelope
            .report
            .safe_baseline_comparisons
            .iter()
            .all(|comparison| {
                comparison.overall.candidate == MethodId::Candidate
                    && comparison.overall.reference != MethodId::Candidate
                    && comparison.cohort.candidate == MethodId::Candidate
                    && comparison.cohort.reference == comparison.overall.reference
            })
    );
    assert!(!envelope.report.candidate_beats_or_ties_all_safe_baselines);
    assert_eq!(
        envelope.report.development_outcome,
        "failed-safe-baseline-conjunction"
    );
}

#[test]
fn campaign_is_deterministic_development_only_and_fail_closed() {
    let first = run_population_campaign().unwrap();
    validate_population_campaign(&first).unwrap();
    let second = run_population_campaign().unwrap();
    assert_eq!(first, second);
    assert_eq!(first.report.held_out_cell_count, 0);
    assert_eq!(first.report.prospective_threshold_count, 0);
    assert!(!first.report.representative_population_safety_established);
    assert!(!first.report.advancement_authorized);
    assert!(!first.report.production_authorized);
}

#[test]
fn report_tampering_is_refused() {
    let mut envelope = run_population_campaign().unwrap();
    envelope.report.safe_baseline_comparisons[0]
        .overall
        .utility_brier_delta = ratahq_standing_propagation_oracle::rational::Rational::zero();
    envelope.report_sha256 = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&envelope.report).unwrap())
    );
    assert!(validate_population_campaign(&envelope).is_err());
}
