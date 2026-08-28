use ratahq_standing_propagation_oracle::{
    bounded_artifact::{ArtifactClass, PREREGISTRATION_JSON_MAX_BYTES, parse_bounded_json},
    replacement_preregistration_v4::{
        FROZEN_V4_IMPLEMENTATION_BASELINE, HELDOUT_CELL_KEYS_SHA256, ReplacementPreregistrationV4,
        V4_AUTHORITY_VERIFICATION_KEY_HEX, V4_CANONICAL_HELDOUT_CELL_SET_SHA256,
        V4_SEED_COMMITMENT_SHA256,
    },
    successor_world::{ImplementationIdentity, canonical_heldout_cell_set_sha256_v4},
};
use sha2::{Digest, Sha256};

#[test]
fn frozen_v4_fixture_is_strict_bounded_pre_result_and_runner_bound() {
    let fixture = ReplacementPreregistrationV4::from_frozen_fixture().unwrap();
    fixture.validate().unwrap();
    assert!(
        ReplacementPreregistrationV4::frozen_fixture_bytes().len() < PREREGISTRATION_JSON_MAX_BYTES
    );
    assert_eq!(fixture.result_artifact, None);
    assert_eq!(fixture.authority.authorization_artifact, None);
    assert!(!fixture.authority.execution_authorized);
    assert!(!fixture.seed.tracked_secret_material);
    assert_eq!(fixture.seed.commitment_sha256, V4_SEED_COMMITMENT_SHA256);
    assert_eq!(
        fixture.authority.ed25519_verification_key_hex,
        V4_AUTHORITY_VERIFICATION_KEY_HEX
    );
    assert_eq!(
        fixture.canonical_cells.heldout_cell_keys_sha256,
        HELDOUT_CELL_KEYS_SHA256
    );
    let binding = fixture.runner_binding().unwrap();
    assert_eq!(
        binding.replacement_preregistration_sha256(),
        format!(
            "{:x}",
            Sha256::digest(ReplacementPreregistrationV4::frozen_fixture_bytes())
        )
    );
    assert_eq!(
        binding.implementation(),
        &ImplementationIdentity::Frozen(FROZEN_V4_IMPLEMENTATION_BASELINE.into())
    );
    assert_eq!(
        canonical_heldout_cell_set_sha256_v4(
            binding.replacement_preregistration_sha256(),
            binding.implementation()
        )
        .unwrap(),
        V4_CANONICAL_HELDOUT_CELL_SET_SHA256
    );
}

#[test]
fn every_load_bearing_v4_section_refuses_mutation() {
    let fixture = ReplacementPreregistrationV4::from_frozen_fixture().unwrap();
    let mut mutations = Vec::new();

    let mut value = fixture.clone();
    value.implementation_baseline_commit = "0".repeat(40);
    mutations.push(value);
    let mut value = fixture.clone();
    value.predecessor_review.blockers = 5;
    mutations.push(value);
    let mut value = fixture.clone();
    value.contract_pins.runner_schema.push_str("-changed");
    mutations.push(value);
    let mut value = fixture.clone();
    value.authority.ed25519_verification_key_hex = "0".repeat(64);
    mutations.push(value);
    let mut value = fixture.clone();
    value.authority.execution_authorized = true;
    mutations.push(value);
    let mut value = fixture.clone();
    value.canonical_cells.heldout_cell_keys.swap(0, 1);
    mutations.push(value);
    let mut value = fixture.clone();
    value.seed.tracked_secret_material = true;
    mutations.push(value);
    let mut value = fixture.clone();
    value.analysis.unsupported_mapping = "supported-only".into();
    mutations.push(value);
    let mut value = fixture.clone();
    value.resource_caps.rational_integer_digits += 1;
    mutations.push(value);
    let mut value = fixture.clone();
    value.disposition.production_authorized = true;
    mutations.push(value);
    let mut value = fixture;
    value.review.exact_target_review_status = "approved".into();
    mutations.push(value);

    assert_eq!(mutations.len(), 11);
    assert!(mutations.into_iter().all(|value| value.validate().is_err()));
}

#[test]
fn v4_fixture_denies_unknown_and_trailing_json() {
    let fixture = ReplacementPreregistrationV4::frozen_fixture_bytes();
    let mut unknown: serde_json::Value = serde_json::from_slice(fixture).unwrap();
    unknown
        .as_object_mut()
        .unwrap()
        .insert("unknown".into(), true.into());
    assert!(
        parse_bounded_json::<ReplacementPreregistrationV4>(
            &serde_json::to_vec(&unknown).unwrap(),
            ArtifactClass::Preregistration
        )
        .is_err()
    );
    let mut trailing = fixture.to_vec();
    trailing.extend_from_slice(b"{}");
    assert!(
        parse_bounded_json::<ReplacementPreregistrationV4>(
            &trailing,
            ArtifactClass::Preregistration
        )
        .is_err()
    );
}
