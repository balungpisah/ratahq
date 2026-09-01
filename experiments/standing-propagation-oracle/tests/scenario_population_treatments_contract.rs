use ratahq_standing_propagation_oracle::{
    rational::Rational,
    scenario_population_treatments::{
        run_scenario_population_treatments, validate_scenario_population_treatments,
    },
    successor_analysis::MethodId,
};
use sha2::{Digest, Sha256};

#[test]
fn matched_treatments_are_complete_deterministic_and_fail_closed() {
    let mut envelope = run_scenario_population_treatments().unwrap();
    assert_eq!(envelope.report.identity_budget_cells, 4);
    assert_eq!(envelope.report.dense_coalition_cells, 4);
    assert_eq!(envelope.report.cells.len(), 8);
    for cell in &envelope.report.cells {
        assert_eq!(
            cell.methods
                .iter()
                .map(|row| row.method)
                .collect::<Vec<_>>(),
            MethodId::ALL
        );
        assert_ne!(cell.control_manifest_sha256, cell.treatment_manifest_sha256);
        assert!(cell.active_controlled_source_count <= cell.controlled_identity_count);
        assert!(
            cell.anchor_reachable_controlled_source_count <= cell.active_controlled_source_count
        );
        assert!(cell.candidate_common_control_mass_share >= Rational::zero());
        assert!(cell.candidate_common_control_mass_share <= Rational::one());
    }
    assert!(
        envelope
            .report
            .unsupported_treatments
            .iter()
            .any(|item| item.contains("1000-identities-not-evaluable"))
    );
    assert_eq!(envelope.report.held_out_cell_count, 0);
    assert_eq!(envelope.report.prospective_threshold_count, 0);
    assert_eq!(envelope.report.behaviorally_complete_scenario_count, 0);
    assert!(!envelope.report.representative_population_safety_established);
    assert!(!envelope.report.advancement_authorized);
    assert!(!envelope.report.production_authorized);
    validate_scenario_population_treatments(&envelope).unwrap();

    envelope.report.cells[0].methods[1].coverage_delta = Rational::one();
    envelope.report_sha256 = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&envelope.report).unwrap())
    );
    assert!(validate_scenario_population_treatments(&envelope).is_err());
}
