use ratahq_standing_propagation_oracle::{
    rational::Rational,
    two_channel_passport::{run_two_channel_passport, validate_two_channel_passport},
};
use sha2::{Digest, Sha256};

#[test]
fn two_channel_passport_preserves_direct_evidence_and_abstains_selectively() {
    let mut envelope = run_two_channel_passport().unwrap();
    let report = &envelope.report;
    assert!(report.direct_evidence_channel.preservation_verified);
    assert!(
        !report
            .direct_evidence_channel
            .contextual_orientation_may_mutate_direct_evidence
    );
    assert_eq!(report.parameter_count, 48);
    assert_eq!(report.confidence_policy_count, 4);
    assert_eq!(report.candidate_count, 192);
    assert!(report.candidates.iter().all(|candidate| {
        candidate.cold_start_population_count
            == candidate.published_orientation_count + candidate.abstained_orientation_count
    }));
    assert!(report.candidates.iter().any(|candidate| {
        candidate.published_orientation_count > 0 && candidate.abstained_orientation_count > 0
    }));
    assert!(report.best_eligible_development_grid_candidate_id.is_some());
    assert!(report.candidates.iter().any(|candidate| {
        candidate.eligible_in_development_grid
            && candidate.aggregate_and_cohort_non_harm_passed
            && candidate.matched_cell_harm_ceiling_passed
    }));
    assert!(report.candidates.iter().all(|candidate| {
        !candidate
            .attack_constraints
            .hidden_common_control_safety_established
    }));
    assert_eq!(report.held_out_cell_count, 0);
    assert_eq!(report.prospective_threshold_count, 0);
    assert!(!report.representative_social_validity_established);
    assert!(!report.advancement_authorized);
    assert!(!report.production_authorized);
    validate_two_channel_passport(&envelope).unwrap();

    envelope.report.development_minimum_coverage = Rational::one();
    envelope.report_sha256 = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&envelope.report).unwrap())
    );
    assert!(validate_two_channel_passport(&envelope).is_err());
}
