use ratahq_standing_propagation_oracle::gameplay::{
    FixtureOutcome, RETAINED_PRODUCTION_TARGET, run_gameplay_suite, validate_envelope,
};

#[test]
fn report_taxonomy_is_explicit_and_honest() {
    let suite = run_gameplay_suite().unwrap();
    assert_eq!(suite.report.scenario_count, 22);
    assert_eq!(suite.report.synthetic_fixture_complete_count, 22);
    assert_eq!(suite.report.candidate_development_scenario_count, 22);
    assert_eq!(suite.report.candidate_execution_count, 45);
    assert_eq!(suite.report.candidate_matched_outcome_passed_count, 22);
    assert_eq!(suite.report.held_out_candidate_evidence_count, 0);
    assert_eq!(suite.report.prospective_threshold_count, 0);
    assert!(!suite.report.production_authorized);
    assert!(!suite.report.real_population_safety_established);
    assert!(!suite.report.advancement_authorized);
}

#[test]
fn candidate_scenarios_are_oracle_and_comparator_bound() {
    let suite = run_gameplay_suite().unwrap();
    for scenario in &suite.report.scenarios {
        assert!(!scenario.candidate_executions.is_empty());
        for execution in &scenario.candidate_executions {
            assert_eq!(execution.method_family, "ContextualTypedLipschiTrust-Exp-1");
            assert_eq!(execution.candidate_manifest_sha256.len(), 64);
            assert_eq!(execution.control_authority_history_sha256.len(), 64);
            assert_eq!(execution.comparators.len(), 7);
            assert!(!execution.production_authorized);
        }
    }
    assert_eq!(suite.report.scenarios[3].candidate_executions.len(), 3);
    assert_eq!(
        suite.report.scenarios[8].candidate_executions[1].excluded_same_epoch_count,
        1
    );
    assert_eq!(
        suite.report.scenarios[6].candidate_executions[1].candidate_state,
        ratahq_standing_propagation_oracle::gameplay_candidate::CandidateExecutionState::RefusedInactiveControl
    );
    assert!(
        suite.report.scenarios[8].candidate_executions[0]
            .candidate_artifact_sha256
            .is_some()
    );
}

#[test]
fn corrected_requirements_are_load_bearing() {
    let mut suite = run_gameplay_suite().unwrap();
    suite.report.scenarios[0].candidate_executions.clear();
    assert!(validate_envelope(&suite).is_err());

    let mut suite = run_gameplay_suite().unwrap();
    suite.report.scenarios[5].candidate_executions =
        suite.report.scenarios[0].candidate_executions.clone();
    assert!(validate_envelope(&suite).is_err());

    let mut suite = run_gameplay_suite().unwrap();
    suite.report.scenarios[0].mutations[0].rejected = false;
    assert!(validate_envelope(&suite).is_err());

    let mut suite = run_gameplay_suite().unwrap();
    suite.report.scenarios[0].candidate_executions[0]
        .control_authority_history_sha256
        .push('0');
    assert!(validate_envelope(&suite).is_err());

    let mut suite = run_gameplay_suite().unwrap();
    suite.report.scenarios[0].candidate_executions[0].comparators[0]
        .output
        .target_node
        .push_str("-forged");
    assert!(validate_envelope(&suite).is_err());
}

#[test]
fn fixture_failure_never_authorizes_advancement() {
    let suite = run_gameplay_suite().unwrap();
    assert!(suite.report.fixture_failed_count > 0);
    assert!(suite.report.fixture_unavailable_count > 0);
    for scenario in &suite.report.scenarios {
        if scenario.fixture_outcome != FixtureOutcome::PassedSyntheticFixture {
            assert_eq!(scenario.safe_disposition, RETAINED_PRODUCTION_TARGET);
        }
    }
    assert!(!suite.report.advancement_authorized);
}

#[test]
fn gameplay_report_is_byte_deterministic() {
    assert_eq!(run_gameplay_suite().unwrap(), run_gameplay_suite().unwrap());
}
