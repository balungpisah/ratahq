use ratahq_standing_propagation_oracle::social_parameter_selection::{
    CreditRule, run_social_parameter_selection, validate_social_parameter_selection,
};
use sha2::{Digest, Sha256};

#[test]
fn social_selection_is_constrained_deterministic_and_non_authorizing() {
    let mut envelope = run_social_parameter_selection().unwrap();
    let report = &envelope.report;
    assert_eq!(report.candidate_count, 64);
    assert_eq!(report.training_cell_count, 20);
    assert_eq!(report.development_cell_count, 20);
    assert!(report.candidates.iter().any(|candidate| {
        candidate.parameters.credit_rule == CreditRule::Raw
            && !candidate.attack_constraints.lone_capture_fixture_zero
    }));
    assert!(report.candidates.iter().any(|candidate| {
        candidate.parameters.credit_rule == CreditRule::DirectThenTrimmedTailTwo
            && candidate.attack_constraints.lone_capture_fixture_zero
            && candidate
                .attack_constraints
                .completion_fixture_gain_bounded_by_own_contribution
    }));
    assert!(report.candidates.iter().any(|candidate| {
        candidate.parameters.credit_rule == CreditRule::TrimmedTailTwo
            && candidate.attack_constraints.lone_capture_fixture_zero
            && candidate
                .attack_constraints
                .completion_fixture_gain_bounded_by_own_contribution
            && candidate
                .attack_constraints
                .bounded_grid_marginal_gain_established
    }));
    assert!(report.candidates.iter().all(|candidate| {
        !candidate
            .attack_constraints
            .hidden_common_control_safety_established
    }));
    assert_eq!(report.held_out_cell_count, 0);
    assert_eq!(report.prospective_threshold_count, 0);
    assert!(!report.social_usefulness_established);
    assert!(!report.representative_social_validity_established);
    assert!(!report.advancement_authorized);
    assert!(!report.production_authorized);
    validate_social_parameter_selection(&envelope).unwrap();

    envelope.report.candidates[0].positive_credit_rate =
        ratahq_standing_propagation_oracle::rational::Rational::one();
    envelope.report_sha256 = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&envelope.report).unwrap())
    );
    assert!(validate_social_parameter_selection(&envelope).is_err());
}
