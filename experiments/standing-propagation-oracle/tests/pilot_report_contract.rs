use ratahq_standing_propagation_oracle::{
    pilot::{MetricStatus, PilotEnvelope, run_pilot},
    preregistration::Preregistration,
};

const FROZEN_COMMIT: &str = "1abcf18328d352ade6d94e62a4ed211da25aee0e";

fn preregistration() -> Preregistration {
    serde_json::from_str(include_str!(
        "../fixtures/falsification-pilot-v1.preregistration.json"
    ))
    .unwrap()
}

fn preserved_report() -> PilotEnvelope {
    serde_json::from_str(include_str!(
        "../fixtures/falsification-pilot-v1.report.json"
    ))
    .unwrap()
}

#[test]
fn preserved_report_reproduces_from_the_frozen_pair() {
    let expected = preserved_report();
    let actual = run_pilot(&preregistration(), FROZEN_COMMIT, FROZEN_COMMIT).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(actual.report.passed_metrics, 7);
    assert_eq!(actual.report.failed_metrics, 1);
    assert_eq!(actual.report.behaviorally_complete_scenarios, 0);
    assert_eq!(
        actual.report.advancement_disposition,
        "rejected-no-propagation-retained"
    );
    assert!(!actual.report.production_authorized);
}

#[test]
fn captured_anchor_failure_and_missing_comparators_are_load_bearing() {
    let report = preserved_report();
    let captured = report
        .report
        .metric_results
        .iter()
        .find(|metric| {
            metric.scenario_id == "SP-04"
                && metric.comparator_id == "ContextualTypedLipschiTrust-Exp-1"
        })
        .unwrap();
    assert_eq!(captured.observed.to_string(), "1/16");
    assert_eq!(captured.status, MetricStatus::Fail);
    assert_eq!(report.report.unavailable_required_comparators.len(), 7);
    assert_eq!(
        report.report.retained_production_target,
        "direct-evidence/no-propagation"
    );
}
