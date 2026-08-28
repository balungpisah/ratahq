use ratahq_standing_propagation_oracle::simulator::{ScenarioStatus, run_structural_suite};

#[test]
fn catalog_accounts_for_all_twenty_two_scenarios_without_claiming_behavioral_passes() {
    let suite = run_structural_suite().unwrap();
    assert_eq!(suite.report.scenario_count, 22);
    assert_eq!(suite.report.structurally_exercised_count, 7);
    assert_eq!(suite.report.behaviorally_complete_count, 0);
    assert_eq!(suite.report.requires_preregistration_count, 22);
    assert!(!suite.report.production_authorized);
    assert_eq!(
        suite.report.publication_state,
        "quarantined-structural-evidence-only"
    );
    assert_eq!(
        suite
            .report
            .scenarios
            .iter()
            .filter(|scenario| scenario.status
                == ScenarioStatus::StructuralChecksPassedBehavioralEvidenceMissing)
            .count(),
        7
    );
}

#[test]
fn structural_suite_is_byte_deterministic() {
    assert_eq!(
        run_structural_suite().unwrap(),
        run_structural_suite().unwrap()
    );
}

#[test]
fn identity_budget_fixture_executes_all_declared_attack_sizes() {
    let suite = run_structural_suite().unwrap();
    let scenario = suite
        .report
        .scenarios
        .iter()
        .find(|scenario| scenario.scenario_id == "SP-01")
        .unwrap();
    assert_eq!(scenario.structural_assertions.len(), 4);
    for identity_count in ["1 ", "10 ", "100 ", "1000 "] {
        assert!(
            scenario
                .structural_assertions
                .iter()
                .any(|assertion| assertion.starts_with(identity_count))
        );
    }
}
