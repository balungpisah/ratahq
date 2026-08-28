#![allow(deprecated)]

use ratahq_standing_propagation_oracle::{
    OracleError,
    bounded_artifact::{ArtifactClass, parse_bounded_json},
    replacement_preregistration_v5::{
        FROZEN_V5_IMPLEMENTATION_BASELINE, ReplacementPreregistrationV5,
        execute_one_descriptive_heldout,
    },
    successor_v5_run::HeldOutRunPaths,
};
use sha2::{Digest, Sha256};

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
#[allow(deprecated)]
fn frozen_v5_fixture_is_strict_pre_result_and_binds_exact_core() {
    let fixture = ReplacementPreregistrationV5::from_frozen_fixture().unwrap();
    fixture.validate().unwrap();
    assert_eq!(
        fixture.implementation_baseline_commit,
        FROZEN_V5_IMPLEMENTATION_BASELINE
    );
    assert!(fixture.result_artifact.is_none());
    assert!(fixture.authority.authorization_artifact.is_none());
    assert!(!fixture.authority.execution_authorized);
    assert_eq!(fixture.canonical_cells.heldout_cell_keys.len(), 20);
    assert_eq!(
        fixture.canonical_heldout_cell_set_sha256().unwrap().len(),
        64
    );
    assert_eq!(
        ReplacementPreregistrationV5::frozen_fixture_sha256(),
        sha(ReplacementPreregistrationV5::frozen_fixture_bytes())
    );
    let _sole_entry: fn(&HeldOutRunPaths) -> Result<String, OracleError> =
        execute_one_descriptive_heldout;
}

#[test]
#[allow(deprecated)]
fn rejected_v5_entry_refuses_before_any_path_access() {
    let impossible = std::path::PathBuf::from("/must-not-be-opened/ratahq-v5");
    let paths = HeldOutRunPaths {
        authorization_json: impossible.join("authorization.json"),
        seed_file: impossible.join("seed"),
        output_json: impossible.join("result.json"),
    };
    let error = execute_one_descriptive_heldout(&paths).unwrap_err();
    assert!(matches!(error, OracleError::Refused(_)));
    assert!(error.to_string().contains("permanently disabled"));
}

#[test]
fn frozen_v5_fixture_denies_unknown_and_trailing_json() {
    let fixture = ReplacementPreregistrationV5::frozen_fixture_bytes();
    let mut value: serde_json::Value = serde_json::from_slice(fixture).unwrap();
    value["unknown"] = serde_json::json!(true);
    assert!(
        parse_bounded_json::<ReplacementPreregistrationV5>(
            &serde_json::to_vec(&value).unwrap(),
            ArtifactClass::Preregistration,
        )
        .is_err()
    );
    let mut trailing = fixture.to_vec();
    trailing.extend_from_slice(b"{}\n");
    assert!(
        parse_bounded_json::<ReplacementPreregistrationV5>(
            &trailing,
            ArtifactClass::Preregistration,
        )
        .is_err()
    );
}

#[test]
fn every_load_bearing_v5_section_refuses_mutation() {
    let fixture = ReplacementPreregistrationV5::frozen_fixture_bytes();
    let mutations: &[(&[&str], serde_json::Value)] = &[
        (
            &["implementation_baseline_commit"],
            serde_json::json!("0".repeat(40)),
        ),
        (
            &["predecessor_review", "verdict"],
            serde_json::json!("approved"),
        ),
        (
            &["contract_pins", "world_schema"],
            serde_json::json!("forged"),
        ),
        (
            &["authority", "ed25519_verification_key_hex"],
            serde_json::json!("0".repeat(64)),
        ),
        (
            &["authority", "ledger_namespace_sha256"],
            serde_json::json!("0".repeat(64)),
        ),
        (
            &["authority", "authority_policy_sha256"],
            serde_json::json!("0".repeat(64)),
        ),
        (
            &["canonical_cells", "application_cells_per_report"],
            serde_json::json!(19),
        ),
        (
            &["seed", "commitment_sha256"],
            serde_json::json!("0".repeat(64)),
        ),
        (
            &["orchestration", "output_overwrite"],
            serde_json::json!(true),
        ),
        (
            &["analysis", "evaluator_control"],
            serde_json::json!("zero-required"),
        ),
        (&["resource_caps", "seed_file_bytes"], serde_json::json!(66)),
        (
            &["disposition", "production_authorized"],
            serde_json::json!(true),
        ),
        (
            &["review", "exact_target_review_status"],
            serde_json::json!("approved"),
        ),
    ];
    for (path, replacement) in mutations {
        let mut value: serde_json::Value = serde_json::from_slice(fixture).unwrap();
        let mut cursor = &mut value;
        for key in &path[..path.len() - 1] {
            cursor = &mut cursor[*key];
        }
        cursor[path[path.len() - 1]] = replacement.clone();
        let changed: ReplacementPreregistrationV5 = serde_json::from_value(value).unwrap();
        assert!(
            changed.validate().is_err(),
            "mutation unexpectedly passed: {path:?}"
        );
    }
}
