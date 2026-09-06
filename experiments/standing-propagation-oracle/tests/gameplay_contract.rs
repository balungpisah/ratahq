use std::panic::{AssertUnwindSafe, catch_unwind};

use ratahq_standing_propagation_oracle::{
    OracleError,
    gameplay::{
        FixtureOutcome, GameplayEnvelope, RETAINED_PRODUCTION_TARGET, run_gameplay_suite,
        validate_envelope,
    },
};
use sha2::{Digest, Sha256};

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

fn refuse_without_panic(envelope: &GameplayEnvelope) {
    match catch_unwind(AssertUnwindSafe(|| validate_envelope(envelope))) {
        Ok(Err(_)) => {}
        Ok(Ok(())) => panic!("malformed envelope was accepted"),
        Err(_) => panic!("malformed envelope unwound instead of returning a typed error"),
    }
}

fn refresh_report_digest(envelope: &mut GameplayEnvelope) {
    envelope.report_sha256 = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&envelope.report).unwrap())
    );
}

fn cardinality_refusal_without_panic(envelope: &GameplayEnvelope) {
    match catch_unwind(AssertUnwindSafe(|| validate_envelope(envelope))) {
        Ok(Err(OracleError::Invalid(message))) => {
            assert!(
                message.contains("candidate execution cardinality"),
                "wrong typed refusal: {message}"
            );
        }
        Ok(Err(other)) => panic!("wrong typed cardinality refusal: {other:?}"),
        Ok(Ok(())) => panic!("malformed cardinality was accepted"),
        Err(_) => panic!("malformed cardinality unwound instead of returning a typed error"),
    }
}

#[test]
fn remediation_research_03_execution_cardinality_refuses_without_panic() {
    let canonical = run_gameplay_suite().unwrap();
    let round_tripped: GameplayEnvelope =
        serde_json::from_slice(&serde_json::to_vec(&canonical).unwrap()).unwrap();
    assert_eq!(round_tripped, canonical);
    validate_envelope(&canonical).unwrap();
    assert_eq!(canonical.report.scenarios[0].candidate_executions.len(), 2);
    assert_eq!(canonical.report.scenarios[3].scenario_id, "SP-04");
    assert_eq!(canonical.report.scenarios[3].candidate_executions.len(), 3);
    assert_eq!(canonical.report.candidate_execution_count, 45);

    let mut empty = canonical.clone();
    empty.report.scenarios[0].candidate_executions.clear();
    refresh_report_digest(&mut empty);
    cardinality_refusal_without_panic(&empty);

    let mut one = canonical.clone();
    one.report.scenarios[0].candidate_executions.truncate(1);
    refresh_report_digest(&mut one);
    cardinality_refusal_without_panic(&one);

    let mut extra = canonical.clone();
    let cloned = extra.report.scenarios[0].candidate_executions[0].clone();
    extra.report.scenarios[0].candidate_executions.push(cloned);
    refresh_report_digest(&mut extra);
    cardinality_refusal_without_panic(&extra);

    let mut extra_triple = canonical.clone();
    let cloned = extra_triple.report.scenarios[3].candidate_executions[0].clone();
    extra_triple.report.scenarios[3]
        .candidate_executions
        .push(cloned);
    refresh_report_digest(&mut extra_triple);
    cardinality_refusal_without_panic(&extra_triple);

    let mut census = canonical;
    census.report.candidate_execution_count = 44;
    refresh_report_digest(&mut census);
    refuse_without_panic(&census);
}
