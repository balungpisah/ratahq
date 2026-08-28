use ratahq_standing_propagation_oracle::replacement_preregistration::{
    BASE_CELL_COUNT, CELLS_PER_SPLIT, EXECUTION_AUTHORIZATION_SCHEMA, ExecutionAuthorization,
    FROZEN_IMPLEMENTATION_BASELINE, FROZEN_SEED_COMMITMENT, HELD_OUT_CELL_COUNT,
    HELD_OUT_ROW_COUNT, REPORT_CELL_COUNT, REPORT_ROW_COUNT, REQUIRED_FAMILIES, REQUIRED_METHODS,
    REQUIRED_METRICS, REQUIRED_SPLITS, ROWS_PER_CELL, ReplacementPreregistration, TOTAL_ROW_COUNT,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn frozen() -> ReplacementPreregistration {
    ReplacementPreregistration::from_frozen_fixture().unwrap()
}

fn artifact_sha256() -> String {
    format!(
        "{:x}",
        Sha256::digest(ReplacementPreregistration::frozen_fixture_bytes())
    )
}

#[test]
fn frozen_fixture_pins_population_methods_worlds_and_concealed_seed() {
    let preregistration = frozen();
    preregistration.validate().unwrap();
    assert_eq!(
        artifact_sha256(),
        "09f8a194853f2589099346afc0a771b6f691262056df292c64ae2455941695b1"
    );
    assert_eq!(
        preregistration.canonical_sha256().unwrap(),
        "f33674dd16cad89e8fbc40c3ed01263abfd81f8d2c47b46a5027e2b1256f742c"
    );
    assert_eq!(
        preregistration.implementation_baseline_commit,
        FROZEN_IMPLEMENTATION_BASELINE
    );
    assert_eq!(
        preregistration.seed_plan.master_seed_commitment_sha256,
        FROZEN_SEED_COMMITMENT
    );
    assert!(!preregistration.seed_plan.tracked_secret_material);
    let fixture_text = String::from_utf8_lossy(ReplacementPreregistration::frozen_fixture_bytes());
    assert!(!fixture_text.contains("master_seed_hex"));
    assert!(!fixture_text.contains("standing-successor-v3.seed"));

    assert_eq!(
        preregistration
            .methods
            .iter()
            .map(|method| method.method_id.as_str())
            .collect::<Vec<_>>(),
        REQUIRED_METHODS
    );
    assert_eq!(
        preregistration.world_plan.families,
        REQUIRED_FAMILIES.map(String::from)
    );
    assert_eq!(
        preregistration.world_plan.splits,
        REQUIRED_SPLITS.map(String::from)
    );
    assert_eq!(
        preregistration
            .metrics
            .iter()
            .map(|metric| metric.metric_id.as_str())
            .collect::<Vec<_>>(),
        REQUIRED_METRICS
    );
    assert!(
        preregistration
            .metrics
            .iter()
            .all(|metric| metric.descriptive_only)
    );
    assert_eq!(
        (
            preregistration.world_plan.base_cell_count,
            preregistration.world_plan.held_out_cell_count,
            preregistration.population.rows_per_cell,
            preregistration.population.total_rows,
            preregistration.population.held_out_rows,
        ),
        (
            BASE_CELL_COUNT,
            HELD_OUT_CELL_COUNT,
            ROWS_PER_CELL,
            TOTAL_ROW_COUNT,
            HELD_OUT_ROW_COUNT,
        )
    );
    assert_eq!(
        preregistration.world_plan.families.len()
            * preregistration.world_plan.splits.len()
            * preregistration.world_plan.replicates_per_family_split as usize,
        BASE_CELL_COUNT as usize
    );
}

#[test]
fn calibration_reporting_and_dense_pair_contract_are_exact() {
    let preregistration = frozen();
    assert_eq!(
        preregistration.calibration.bins,
        ["[0,1/4)", "[1/4,1/2)", "[1/2,3/4)", "[3/4,1]"]
    );
    assert_eq!(preregistration.calibration.fit_split, "training-only");
    assert_eq!(
        preregistration.calibration.application_splits,
        ["development", "held-out"]
    );
    assert_eq!(
        preregistration.calibration.unsupported_mapping,
        "exact-1/2-for-full-population-brier-and-ece"
    );
    assert_eq!(
        preregistration.world_plan.training_cells_per_report,
        CELLS_PER_SPLIT
    );
    assert_eq!(
        preregistration.world_plan.application_cells_per_report,
        CELLS_PER_SPLIT
    );
    assert_eq!(
        preregistration.resource_plan.max_cells_per_report,
        REPORT_CELL_COUNT
    );
    assert_eq!(
        preregistration.resource_plan.max_rows_per_report,
        REPORT_ROW_COUNT
    );
    assert!(
        preregistration
            .world_plan
            .dense_pair_proof
            .contains("prereg-implementation-split-replicate-match-and-control-key")
    );
    assert!(
        preregistration.metrics[6]
            .definition
            .contains("absolute raw candidate orientation delta")
    );
    assert_eq!(
        preregistration.contract_pins.candidate_artifact_provenance,
        "candidate-execution-artifact-sha256-required-on-every-candidate-row"
    );
    assert_eq!(
        preregistration.world_plan.evaluator_control_binding,
        "each-evaluator-control-is-bound-to-its-exact-application-cell"
    );
}

#[test]
fn mutations_and_unknown_fields_fail_closed() {
    let mut value: Value =
        serde_json::from_slice(ReplacementPreregistration::frozen_fixture_bytes()).unwrap();
    value["disposition"]["production_authorized"] = Value::Bool(true);
    let changed: ReplacementPreregistration = serde_json::from_value(value).unwrap();
    assert!(changed.validate().is_err());

    let mut unknown: Value =
        serde_json::from_slice(ReplacementPreregistration::frozen_fixture_bytes()).unwrap();
    unknown["seed_plan"]["secret"] = Value::String("not-a-seed".into());
    assert!(serde_json::from_value::<ReplacementPreregistration>(unknown).is_err());
}

#[test]
fn one_run_authorization_is_review_bound_expiring_and_never_production() {
    let preregistration = frozen();
    let authorization = ExecutionAuthorization {
        schema_version: EXECUTION_AUTHORIZATION_SCHEMA.into(),
        preregistration_artifact_sha256: artifact_sha256(),
        implementation_commit: FROZEN_IMPLEMENTATION_BASELINE.into(),
        review_target_commit: "d".repeat(40),
        independent_review_report_sha256: "a".repeat(64),
        reviewer_identity: "isolated-reviewer-1".into(),
        reviewer_independence_statement: "reviewer-did-not-author-target-and-had-no-seed-access"
            .into(),
        conflict_disclosure: "none-disclosed".into(),
        review_scope:
            "complete-v3-preregistration-runner-report-world-analysis-and-no-heldout-evidence"
                .into(),
        review_verdict: "ready-for-one-descriptive-held-out-execution".into(),
        authorization_issuer: "ratahq-experiment-custodian".into(),
        unresolved_blocker_count: 0,
        unresolved_major_count: 0,
        seed_commitment_sha256: FROZEN_SEED_COMMITMENT.into(),
        run_nonce_sha256: "b".repeat(64),
        application_split: "held-out".into(),
        application_cell_set_sha256: "c".repeat(64),
        issued_at_unix_seconds: 100,
        expires_at_unix_seconds: 200,
        max_runs: 1,
        consumption_rule: "atomically-consume-nonce-before-public-execution".into(),
        execution_authorized: true,
        production_authorized: false,
    };
    authorization
        .validate_for(&preregistration, &artifact_sha256(), 150)
        .unwrap();

    let mut changed = authorization.clone();
    changed.unresolved_major_count = 1;
    assert!(
        changed
            .validate_for(&preregistration, &artifact_sha256(), 150)
            .is_err()
    );
    let mut changed = authorization.clone();
    changed.production_authorized = true;
    assert!(
        changed
            .validate_for(&preregistration, &artifact_sha256(), 150)
            .is_err()
    );
    let mut changed = authorization.clone();
    changed.conflict_disclosure = "undisclosed".into();
    assert!(
        changed
            .validate_for(&preregistration, &artifact_sha256(), 150)
            .is_err()
    );
    assert!(
        authorization
            .validate_for(&preregistration, &artifact_sha256(), 200)
            .is_err()
    );
}
