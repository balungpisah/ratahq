use ratahq_standing_propagation_oracle::{
    bounded_artifact::{ArtifactClass, parse_bounded_json},
    replacement_preregistration_v6::{
        FROZEN_V6_IMPLEMENTATION_BASELINE, REPLACEMENT_PREREGISTRATION_SCHEMA_V6,
        ReplacementPreregistrationV6, V6_PREDECESSOR_REVIEW_TARGET,
    },
};
use sha2::{Digest, Sha256};

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn frozen_v6_fixture_is_strict_pre_result_and_carries_no_external_identity() {
    let fixture = ReplacementPreregistrationV6::from_frozen_fixture().unwrap();
    fixture.validate().unwrap();
    assert_eq!(
        fixture.schema_version,
        REPLACEMENT_PREREGISTRATION_SCHEMA_V6
    );
    assert_eq!(
        fixture.implementation_baseline_commit,
        FROZEN_V6_IMPLEMENTATION_BASELINE
    );
    assert_eq!(
        fixture.predecessor_review.reviewed_commit,
        V6_PREDECESSOR_REVIEW_TARGET
    );
    assert!(fixture.result_artifact.is_none());
    assert!(
        fixture
            .external_identities
            .approver_ed25519_key_hex
            .is_none()
    );
    assert!(
        fixture
            .external_identities
            .custodian_ed25519_key_hex
            .is_none()
    );
    assert!(
        fixture
            .external_identities
            .witness_ed25519_keys_hex
            .is_empty()
    );
    assert!(
        fixture
            .external_identities
            .custody_service_endpoint
            .is_none()
    );
    assert!(fixture.external_identities.execution_provider.is_none());
    assert!(!fixture.external_identities.execution_authorized);
    assert!(!fixture.disposition.candidate_advancement_authorized);
    assert!(!fixture.disposition.production_authorized);
    assert_eq!(fixture.review.exact_target_review_status, "pending");
    assert_eq!(
        ReplacementPreregistrationV6::frozen_fixture_sha256(),
        sha(ReplacementPreregistrationV6::frozen_fixture_bytes())
    );
}

#[test]
fn frozen_v6_fixture_denies_unknown_and_trailing_json() {
    let fixture = ReplacementPreregistrationV6::frozen_fixture_bytes();
    let mut value: serde_json::Value = serde_json::from_slice(fixture).unwrap();
    value["unknown"] = serde_json::json!(true);
    assert!(
        parse_bounded_json::<ReplacementPreregistrationV6>(
            &serde_json::to_vec(&value).unwrap(),
            ArtifactClass::Preregistration,
        )
        .is_err()
    );
    let mut trailing = fixture.to_vec();
    trailing.extend_from_slice(b"{}\n");
    assert!(
        parse_bounded_json::<ReplacementPreregistrationV6>(
            &trailing,
            ArtifactClass::Preregistration,
        )
        .is_err()
    );
}

#[test]
fn every_load_bearing_v6_section_refuses_mutation() {
    let fixture = ReplacementPreregistrationV6::frozen_fixture_bytes();
    let mutations: &[(&[&str], serde_json::Value)] = &[
        (&["schema_version"], serde_json::json!("forged")),
        (&["frozen_before_results"], serde_json::json!(false)),
        (&["result_artifact"], serde_json::json!("result.json")),
        (
            &["implementation_baseline_commit"],
            serde_json::json!("0".repeat(40)),
        ),
        (
            &["predecessor_review", "verdict"],
            serde_json::json!("approved"),
        ),
        (&["predecessor_review", "blockers"], serde_json::json!(0)),
        (
            &["contract_pins", "interpretation_manifest_sha256"],
            serde_json::json!("0".repeat(64)),
        ),
        (
            &["custody_protocol", "witness_quorum_minimum"],
            serde_json::json!(1),
        ),
        (
            &["custody_protocol", "approval_signature_domain"],
            serde_json::json!("forged/domain"),
        ),
        (
            &["execution_wire", "terminal_schema"],
            serde_json::json!("forged"),
        ),
        (
            &["trust_anchor", "independence_status"],
            serde_json::json!("verified"),
        ),
        (
            &["audit_package", "application_cells_per_report"],
            serde_json::json!(19),
        ),
        (
            &["audit_package", "heldout_cell_keys_sha256"],
            serde_json::json!("0".repeat(64)),
        ),
        (
            &["orchestration", "owning_api"],
            serde_json::json!("public::anyone"),
        ),
        (
            &["external_identities", "approver_ed25519_key_hex"],
            serde_json::json!("0".repeat(64)),
        ),
        (
            &["external_identities", "custodian_ed25519_key_hex"],
            serde_json::json!("0".repeat(64)),
        ),
        (
            &["external_identities", "execution_provider"],
            serde_json::json!("operator-owned"),
        ),
        (
            &["external_identities", "keys_status"],
            serde_json::json!("present"),
        ),
        (
            &["external_identities", "witness_ed25519_keys_hex"],
            serde_json::json!(["0".repeat(64)]),
        ),
        (
            &["external_identities", "custody_service_endpoint"],
            serde_json::json!("https://operator.local"),
        ),
        (
            &["external_identities", "execution_authorized"],
            serde_json::json!(true),
        ),
        (
            &["seed", "tracked_secret_material"],
            serde_json::json!(true),
        ),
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
        let mutated = parse_bounded_json::<ReplacementPreregistrationV6>(
            &serde_json::to_vec(&value).unwrap(),
            ArtifactClass::Preregistration,
        );
        let refused = match mutated {
            Err(_) => true,
            Ok(parsed) => parsed.validate().is_err(),
        };
        assert!(refused, "mutation {path:?} must refuse");
    }
}
