use ratahq_standing_propagation_oracle::successor_v6_execution::{
    ATTESTATION_FORMAT_MAX_BYTES, EXECUTION_JOB_IDENTITY_SCHEMA, EXECUTION_LEASE_MAX_BYTES,
    EXECUTION_LEASE_SCHEMA, EXECUTION_TERMINAL_MAX_BYTES, EXECUTION_TERMINAL_SCHEMA,
    ExecutionBoundaryError, ExecutionTerminalState, JOB_IDENTITY_DIGEST_DOMAIN,
    UnverifiedExecutionLease, UnverifiedExecutionTerminal,
};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

#[derive(Clone, Serialize)]
struct IdentityFixture {
    schema_version: &'static str,
    campaign_digest_sha256: String,
    campaign_epoch: u64,
    lease_digest_sha256: String,
    executor_measurement_sha256: String,
    attestation_format: &'static str,
    attestation_evidence_sha256: String,
    hpke_x25519_public_key_hex: String,
    challenge_ed25519_public_key_hex: String,
    issued_at_unix_seconds: u64,
    expires_at_unix_seconds: u64,
}

#[derive(Serialize)]
struct LeaseFixture {
    schema_version: &'static str,
    job_identity: IdentityFixture,
    job_identity_sha256: String,
}

#[derive(Serialize)]
struct TerminalFixture {
    schema_version: &'static str,
    job_identity: IdentityFixture,
    job_identity_sha256: String,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    scientific_payload_sha256: Option<String>,
}

fn identity_fixture() -> IdentityFixture {
    IdentityFixture {
        schema_version: EXECUTION_JOB_IDENTITY_SCHEMA,
        campaign_digest_sha256: "a".repeat(64),
        campaign_epoch: 7,
        lease_digest_sha256: "b".repeat(64),
        executor_measurement_sha256: "c".repeat(64),
        attestation_format: "provider.attestation-v1",
        attestation_evidence_sha256: "d".repeat(64),
        hpke_x25519_public_key_hex: "e".repeat(64),
        challenge_ed25519_public_key_hex: "f".repeat(64),
        issued_at_unix_seconds: 1_800_000_000,
        expires_at_unix_seconds: 1_800_000_300,
    }
}

fn identity_digest(identity: &IdentityFixture) -> String {
    let canonical = serde_json::to_vec(identity).unwrap();
    let mut hasher = Sha256::new();
    hasher.update(JOB_IDENTITY_DIGEST_DOMAIN.as_bytes());
    hasher.update([0]);
    hasher.update(canonical);
    format!("{:x}", hasher.finalize())
}

fn lease_bytes() -> Vec<u8> {
    let job_identity = identity_fixture();
    let job_identity_sha256 = identity_digest(&job_identity);
    serde_json::to_vec(&LeaseFixture {
        schema_version: EXECUTION_LEASE_SCHEMA,
        job_identity,
        job_identity_sha256,
    })
    .unwrap()
}

fn terminal_bytes(state: &'static str, payload: Option<String>) -> Vec<u8> {
    let job_identity = identity_fixture();
    let job_identity_sha256 = identity_digest(&job_identity);
    serde_json::to_vec(&TerminalFixture {
        schema_version: EXECUTION_TERMINAL_SCHEMA,
        job_identity,
        job_identity_sha256,
        state,
        scientific_payload_sha256: payload,
    })
    .unwrap()
}

fn mutate(mut bytes: Vec<u8>, edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut value: Value = serde_json::from_slice(&bytes).unwrap();
    edit(&mut value);
    bytes = serde_json::to_vec(&value).unwrap();
    bytes
}

#[test]
fn lease_exposes_complete_untrusted_job_identity_and_canonical_bytes() {
    let bytes = lease_bytes();
    let lease = UnverifiedExecutionLease::parse_bounded(&bytes).unwrap();
    assert_eq!(lease.canonical_bytes(), bytes);
    assert_eq!(lease.schema_version(), EXECUTION_LEASE_SCHEMA);
    assert_eq!(
        lease.job_identity_schema_version(),
        EXECUTION_JOB_IDENTITY_SCHEMA
    );
    assert_eq!(lease.campaign_digest_sha256(), "a".repeat(64));
    assert_eq!(lease.campaign_epoch(), 7);
    assert_eq!(lease.lease_digest_sha256(), "b".repeat(64));
    assert_eq!(lease.executor_measurement_sha256(), "c".repeat(64));
    assert_eq!(lease.attestation_format(), "provider.attestation-v1");
    assert_eq!(lease.attestation_evidence_sha256(), "d".repeat(64));
    assert_eq!(lease.hpke_x25519_public_key_hex(), "e".repeat(64));
    assert_eq!(lease.challenge_ed25519_public_key_hex(), "f".repeat(64));
    assert_eq!(lease.issued_at_unix_seconds(), 1_800_000_000);
    assert_eq!(lease.expires_at_unix_seconds(), 1_800_000_300);
    assert_eq!(
        lease.recomputed_job_identity_sha256(),
        lease.job_identity_sha256()
    );
    assert_eq!(
        lease.job_identity_canonical_bytes(),
        serde_json::to_vec(&identity_fixture()).unwrap()
    );

    let mut noncanonical = bytes;
    noncanonical.push(b'\n');
    assert_eq!(
        UnverifiedExecutionLease::parse_bounded(&noncanonical),
        Err(ExecutionBoundaryError::Malformed)
    );
}

#[test]
fn terminal_binds_the_identical_job_to_exactly_one_disposition() {
    let lease = UnverifiedExecutionLease::parse_bounded(&lease_bytes()).unwrap();
    let committed_bytes = terminal_bytes("committed", Some("1".repeat(64)));
    let committed = UnverifiedExecutionTerminal::parse_bounded(&committed_bytes).unwrap();
    assert_eq!(committed.canonical_bytes(), committed_bytes);
    assert_eq!(committed.schema_version(), EXECUTION_TERMINAL_SCHEMA);
    assert_eq!(
        committed.job_identity_schema_version(),
        EXECUTION_JOB_IDENTITY_SCHEMA
    );
    assert!(committed.has_same_job_identity(&lease));
    assert_eq!(committed.state(), ExecutionTerminalState::Committed);
    let payload = "1".repeat(64);
    assert_eq!(
        committed.scientific_payload_sha256(),
        Some(payload.as_str())
    );
    assert_eq!(committed.campaign_epoch(), lease.campaign_epoch());
    assert_eq!(
        committed.recomputed_job_identity_sha256(),
        committed.job_identity_sha256()
    );

    let burned_bytes = terminal_bytes("burned", None);
    let burned = UnverifiedExecutionTerminal::parse_bounded(&burned_bytes).unwrap();
    assert_eq!(burned.canonical_bytes(), burned_bytes);
    assert!(burned.has_same_job_identity(&lease));
    assert_eq!(burned.state(), ExecutionTerminalState::Burned);
    assert_eq!(burned.scientific_payload_sha256(), None);
}

#[test]
fn mutation_contract_refuses_every_shape_and_identity_escape() {
    let unknown = mutate(lease_bytes(), |value| {
        value["unexpected"] = Value::Bool(true);
    });
    assert_eq!(
        UnverifiedExecutionLease::parse_bounded(&unknown),
        Err(ExecutionBoundaryError::Malformed)
    );

    for malformed in ["g".repeat(64), "e".repeat(63), "E".repeat(64)] {
        let changed = mutate(lease_bytes(), |value| {
            value["job_identity"]["hpke_x25519_public_key_hex"] = Value::String(malformed);
        });
        assert_eq!(
            UnverifiedExecutionLease::parse_bounded(&changed),
            Err(ExecutionBoundaryError::Malformed)
        );
    }

    let reused = mutate(lease_bytes(), |value| {
        value["job_identity"]["challenge_ed25519_public_key_hex"] =
            value["job_identity"]["hpke_x25519_public_key_hex"].clone();
    });
    assert_eq!(
        UnverifiedExecutionLease::parse_bounded(&reused),
        Err(ExecutionBoundaryError::Malformed)
    );

    let zero_epoch = mutate(lease_bytes(), |value| {
        value["job_identity"]["campaign_epoch"] = Value::from(0);
    });
    assert_eq!(
        UnverifiedExecutionLease::parse_bounded(&zero_epoch),
        Err(ExecutionBoundaryError::Malformed)
    );

    let oversized_format = mutate(lease_bytes(), |value| {
        value["job_identity"]["attestation_format"] =
            Value::String("a".repeat(ATTESTATION_FORMAT_MAX_BYTES + 1));
    });
    assert_eq!(
        UnverifiedExecutionLease::parse_bounded(&oversized_format),
        Err(ExecutionBoundaryError::Malformed)
    );

    for (issued, expires) in [
        (1_800_000_300, 1_800_000_300),
        (1_800_000_301, 1_800_000_300),
    ] {
        let changed = mutate(lease_bytes(), |value| {
            value["job_identity"]["issued_at_unix_seconds"] = Value::from(issued);
            value["job_identity"]["expires_at_unix_seconds"] = Value::from(expires);
        });
        assert_eq!(
            UnverifiedExecutionLease::parse_bounded(&changed),
            Err(ExecutionBoundaryError::Malformed)
        );
    }

    let identity_mutation = mutate(lease_bytes(), |value| {
        value["job_identity"]["campaign_digest_sha256"] = Value::String("9".repeat(64));
    });
    assert_eq!(
        UnverifiedExecutionLease::parse_bounded(&identity_mutation),
        Err(ExecutionBoundaryError::JobIdentityMismatch)
    );

    let digest_mutation = mutate(lease_bytes(), |value| {
        value["job_identity_sha256"] = Value::String("8".repeat(64));
    });
    assert_eq!(
        UnverifiedExecutionLease::parse_bounded(&digest_mutation),
        Err(ExecutionBoundaryError::JobIdentityMismatch)
    );

    let unknown_state = terminal_bytes("released", None);
    assert_eq!(
        UnverifiedExecutionTerminal::parse_bounded(&unknown_state),
        Err(ExecutionBoundaryError::Malformed)
    );
    let committed_without_payload = terminal_bytes("committed", None);
    assert_eq!(
        UnverifiedExecutionTerminal::parse_bounded(&committed_without_payload),
        Err(ExecutionBoundaryError::Malformed)
    );
    let burned_with_payload = terminal_bytes("burned", Some("1".repeat(64)));
    assert_eq!(
        UnverifiedExecutionTerminal::parse_bounded(&burned_with_payload),
        Err(ExecutionBoundaryError::Malformed)
    );
    let malformed_payload = terminal_bytes("committed", Some("z".repeat(64)));
    assert_eq!(
        UnverifiedExecutionTerminal::parse_bounded(&malformed_payload),
        Err(ExecutionBoundaryError::Malformed)
    );
    let terminal_digest_mutation =
        mutate(terminal_bytes("committed", Some("1".repeat(64))), |value| {
            value["job_identity_sha256"] = Value::String("7".repeat(64));
        });
    assert_eq!(
        UnverifiedExecutionTerminal::parse_bounded(&terminal_digest_mutation),
        Err(ExecutionBoundaryError::JobIdentityMismatch)
    );

    assert_eq!(
        UnverifiedExecutionLease::parse_bounded(&vec![b' '; EXECUTION_LEASE_MAX_BYTES + 1]),
        Err(ExecutionBoundaryError::TooLarge)
    );
    assert_eq!(
        UnverifiedExecutionTerminal::parse_bounded(&vec![b' '; EXECUTION_TERMINAL_MAX_BYTES + 1]),
        Err(ExecutionBoundaryError::TooLarge)
    );
}
