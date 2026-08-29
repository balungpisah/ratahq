use ed25519_dalek::{Signer, SigningKey};
use ratahq_standing_propagation_oracle::successor_v6_trust_anchor::{
    AdministrativeIndependenceStatus, TRUST_ANCHOR_ATTESTATION_FORMAT_MAX_BYTES,
    TRUST_ANCHOR_CANDIDATE_MAX_BYTES, TRUST_ANCHOR_CANDIDATE_SCHEMA, TRUST_ANCHOR_MAX_WITNESSES,
    TRUST_ANCHOR_PAYLOAD_DIGEST_DOMAIN, TRUST_ANCHOR_PAYLOAD_SCHEMA, TRUST_ANCHOR_PROOF_DOMAIN,
    TrustAnchorCandidateError, UnverifiedTrustAnchorCandidate,
};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

#[derive(Clone, Serialize)]
struct CandidateFixture {
    schema_version: &'static str,
    payload: PayloadFixture,
    payload_sha256: String,
    proofs: Vec<ProofFixture>,
}

#[derive(Clone, Serialize)]
struct PayloadFixture {
    schema_version: &'static str,
    campaign_epoch: u64,
    ceremony_digest_sha256: String,
    policy_digest_sha256: String,
    approver: ParticipantFixture,
    custodian: ParticipantFixture,
    executor: ExecutorFixture,
    witnesses: Vec<ParticipantFixture>,
    witness_quorum: usize,
}

#[derive(Clone, Serialize)]
struct ParticipantFixture {
    organization_id: String,
    https_endpoint_dns_host: String,
    https_endpoint_port: u16,
    tls_spki_sha256: String,
    ed25519_verification_key_hex: String,
}

#[derive(Clone, Serialize)]
struct ExecutorFixture {
    participant: ParticipantFixture,
    attestation_format: String,
    attestation_root_sha256: String,
    attestation_policy_sha256: String,
    frozen_measurement_sha256: String,
}

#[derive(Clone, Serialize)]
struct ProofFixture {
    role: String,
    organization_id: String,
    signature_hex: String,
}

type CandidateMutation = Box<dyn Fn(&mut CandidateFixture)>;

fn signing_keys() -> Vec<SigningKey> {
    (1_u8..=6)
        .map(|value| SigningKey::from_bytes(&[value; 32]))
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn participant(
    organization_id: &str,
    endpoint_host: &str,
    marker: char,
    key: &SigningKey,
) -> ParticipantFixture {
    ParticipantFixture {
        organization_id: organization_id.to_owned(),
        https_endpoint_dns_host: endpoint_host.to_owned(),
        https_endpoint_port: 443,
        tls_spki_sha256: marker.to_string().repeat(64),
        ed25519_verification_key_hex: hex(key.verifying_key().as_bytes()),
    }
}

fn payload_fixture() -> PayloadFixture {
    let keys = signing_keys();
    PayloadFixture {
        schema_version: TRUST_ANCHOR_PAYLOAD_SCHEMA,
        campaign_epoch: 19,
        ceremony_digest_sha256: "a".repeat(64),
        policy_digest_sha256: "b".repeat(64),
        approver: participant("org.approver", "approval.example.test", '1', &keys[0]),
        custodian: participant("org.custodian", "custody.example.test", '2', &keys[1]),
        executor: ExecutorFixture {
            participant: participant("org.executor", "executor.example.test", '3', &keys[2]),
            attestation_format: "provider.attestation-v1".to_owned(),
            attestation_root_sha256: "c".repeat(64),
            attestation_policy_sha256: "d".repeat(64),
            frozen_measurement_sha256: "e".repeat(64),
        },
        witnesses: vec![
            participant("org.witness-a", "witness-a.example.test", '4', &keys[3]),
            participant("org.witness-b", "witness-b.example.test", '5', &keys[4]),
            participant("org.witness-c", "witness-c.example.test", '6', &keys[5]),
        ],
        witness_quorum: 2,
    }
}

fn payload_digest(payload: &PayloadFixture) -> String {
    let mut hasher = Sha256::new();
    hasher.update(TRUST_ANCHOR_PAYLOAD_DIGEST_DOMAIN.as_bytes());
    hasher.update([0]);
    hasher.update(serde_json::to_vec(payload).unwrap());
    format!("{:x}", hasher.finalize())
}

fn proof_message(payload_sha256: &str, role: &str, organization_id: &str) -> Vec<u8> {
    [
        TRUST_ANCHOR_PROOF_DOMAIN.as_bytes(),
        &[0],
        payload_sha256.as_bytes(),
        &[0],
        role.as_bytes(),
        &[0],
        organization_id.as_bytes(),
    ]
    .concat()
}

fn candidate_fixture() -> CandidateFixture {
    let payload = payload_fixture();
    let payload_sha256 = payload_digest(&payload);
    let bindings = [
        ("approver", payload.approver.organization_id.as_str()),
        ("custodian", payload.custodian.organization_id.as_str()),
        (
            "executor",
            payload.executor.participant.organization_id.as_str(),
        ),
        ("witness", payload.witnesses[0].organization_id.as_str()),
        ("witness", payload.witnesses[1].organization_id.as_str()),
        ("witness", payload.witnesses[2].organization_id.as_str()),
    ];
    let keys = signing_keys();
    let proofs = bindings
        .into_iter()
        .zip(keys)
        .map(|((role, organization_id), key)| ProofFixture {
            role: role.to_owned(),
            organization_id: organization_id.to_owned(),
            signature_hex: hex(&key
                .sign(&proof_message(&payload_sha256, role, organization_id))
                .to_bytes()),
        })
        .collect();
    CandidateFixture {
        schema_version: TRUST_ANCHOR_CANDIDATE_SCHEMA,
        payload,
        payload_sha256,
        proofs,
    }
}

fn candidate_bytes(candidate: &CandidateFixture) -> Vec<u8> {
    serde_json::to_vec(candidate).unwrap()
}

fn assert_refused(candidate: &CandidateFixture) {
    assert!(UnverifiedTrustAnchorCandidate::parse_bounded(&candidate_bytes(candidate)).is_err());
}

#[test]
fn candidate_topology_is_complete_bounded_canonical_and_explicitly_unverified() {
    let fixture = candidate_fixture();
    let bytes = candidate_bytes(&fixture);
    let candidate = UnverifiedTrustAnchorCandidate::parse_bounded(&bytes).unwrap();

    assert_eq!(candidate.canonical_bytes(), bytes);
    assert_eq!(candidate.schema_version(), TRUST_ANCHOR_CANDIDATE_SCHEMA);
    assert_eq!(
        candidate.payload_schema_version(),
        TRUST_ANCHOR_PAYLOAD_SCHEMA
    );
    assert_eq!(candidate.payload_sha256(), fixture.payload_sha256);
    assert_eq!(candidate.campaign_epoch(), 19);
    assert_eq!(candidate.ceremony_digest_sha256(), "a".repeat(64));
    assert_eq!(candidate.policy_digest_sha256(), "b".repeat(64));
    assert_eq!(candidate.approver().organization_id(), "org.approver");
    assert_eq!(
        candidate.approver().https_endpoint_dns_host(),
        "approval.example.test"
    );
    assert_eq!(candidate.approver().https_endpoint_port(), 443);
    assert_eq!(candidate.approver().tls_spki_sha256(), "1".repeat(64));
    assert_eq!(
        candidate.approver().ed25519_verification_key_hex(),
        fixture.payload.approver.ed25519_verification_key_hex
    );
    assert_eq!(candidate.custodian().organization_id(), "org.custodian");
    assert_eq!(
        candidate.executor().participant().organization_id(),
        "org.executor"
    );
    assert_eq!(
        candidate.executor().attestation_format(),
        "provider.attestation-v1"
    );
    assert_eq!(
        candidate.executor().attestation_root_sha256(),
        "c".repeat(64)
    );
    assert_eq!(
        candidate.executor().attestation_policy_sha256(),
        "d".repeat(64)
    );
    assert_eq!(
        candidate.executor().frozen_measurement_sha256(),
        "e".repeat(64)
    );
    assert_eq!(candidate.witnesses().len(), 3);
    assert_eq!(candidate.witness_quorum(), 2);
    assert_eq!(candidate.verified_key_possession_proof_count(), 6);
    assert_eq!(
        candidate.administrative_independence_status(),
        AdministrativeIndependenceStatus::UnverifiedSelfAssertion
    );

    let mut noncanonical = bytes;
    noncanonical.push(b'\n');
    assert_eq!(
        UnverifiedTrustAnchorCandidate::parse_bounded(&noncanonical),
        Err(TrustAnchorCandidateError::Malformed)
    );
    assert_eq!(
        UnverifiedTrustAnchorCandidate::parse_bounded(&vec![
            b' ';
            TRUST_ANCHOR_CANDIDATE_MAX_BYTES + 1
        ]),
        Err(TrustAnchorCandidateError::TooLarge)
    );
}

#[test]
fn candidate_topology_refuses_incomplete_reused_or_unconstrained_declarations() {
    let mut mutations: Vec<CandidateMutation> = vec![
        Box::new(|candidate| candidate.payload.campaign_epoch = 0),
        Box::new(|candidate| candidate.payload.witnesses.truncate(2)),
        Box::new(|candidate| candidate.payload.witness_quorum = 1),
        Box::new(|candidate| candidate.payload.witness_quorum = 4),
        Box::new(|candidate| candidate.payload.approver.organization_id = "UPPER".to_owned()),
        Box::new(|candidate| {
            candidate.payload.approver.organization_id = "org..approver".to_owned();
        }),
        Box::new(|candidate| {
            candidate.payload.approver.https_endpoint_dns_host = "https://bad.test".to_owned();
        }),
        Box::new(|candidate| candidate.payload.approver.https_endpoint_port = 0),
        Box::new(|candidate| {
            candidate.payload.custodian.organization_id =
                candidate.payload.approver.organization_id.clone();
        }),
        Box::new(|candidate| {
            candidate.payload.custodian.https_endpoint_dns_host =
                candidate.payload.approver.https_endpoint_dns_host.clone();
        }),
        Box::new(|candidate| {
            candidate.payload.custodian.tls_spki_sha256 =
                candidate.payload.approver.tls_spki_sha256.clone();
        }),
        Box::new(|candidate| {
            candidate.payload.custodian.ed25519_verification_key_hex = candidate
                .payload
                .approver
                .ed25519_verification_key_hex
                .clone();
        }),
        Box::new(|candidate| {
            candidate.payload.approver.ed25519_verification_key_hex =
                format!("01{}", "00".repeat(31));
        }),
        Box::new(|candidate| candidate.payload.witnesses.swap(0, 1)),
        Box::new(|candidate| {
            candidate.payload.executor.attestation_format =
                "a".repeat(TRUST_ANCHOR_ATTESTATION_FORMAT_MAX_BYTES + 1);
        }),
        Box::new(|candidate| {
            candidate.payload.executor.attestation_root_sha256 = "0".repeat(64);
        }),
        Box::new(|candidate| {
            candidate.payload.executor.attestation_policy_sha256 = "z".repeat(64);
        }),
        Box::new(|candidate| {
            candidate.payload.executor.frozen_measurement_sha256 = "f".repeat(63);
        }),
    ];
    for mutate in mutations.drain(..) {
        let mut candidate = candidate_fixture();
        mutate(&mut candidate);
        assert_eq!(
            UnverifiedTrustAnchorCandidate::parse_bounded(&candidate_bytes(&candidate)),
            Err(TrustAnchorCandidateError::TopologyRefused)
        );
    }

    let mut too_many = candidate_fixture();
    for offset in 0..=(TRUST_ANCHOR_MAX_WITNESSES - too_many.payload.witnesses.len()) {
        let suffix = char::from(b'd' + u8::try_from(offset).unwrap());
        let key = SigningKey::from_bytes(&[20 + u8::try_from(offset).unwrap(); 32]);
        let mut extra = participant(
            &format!("org.witness-{suffix}"),
            &format!("witness-{suffix}.example.test"),
            '7',
            &key,
        );
        extra.tls_spki_sha256 = format!("{:064x}", 100 + offset);
        too_many.payload.witnesses.push(extra);
    }
    assert_eq!(
        too_many.payload.witnesses.len(),
        TRUST_ANCHOR_MAX_WITNESSES + 1
    );
    assert_eq!(
        UnverifiedTrustAnchorCandidate::parse_bounded(&candidate_bytes(&too_many)),
        Err(TrustAnchorCandidateError::TopologyRefused)
    );

    let mut unknown: Value =
        serde_json::from_slice(&candidate_bytes(&candidate_fixture())).unwrap();
    unknown["payload"]["approver"]["unexpected"] = Value::Bool(true);
    assert!(
        UnverifiedTrustAnchorCandidate::parse_bounded(&serde_json::to_vec(&unknown).unwrap())
            .is_err()
    );
}

#[test]
fn proof_contract_accepts_only_complete_unique_canonical_role_bound_proofs() {
    let candidate = candidate_fixture();
    assert!(UnverifiedTrustAnchorCandidate::parse_bounded(&candidate_bytes(&candidate)).is_ok());

    let mut missing = candidate.clone();
    missing.proofs.pop();
    assert_refused(&missing);

    let mut duplicate = candidate.clone();
    duplicate.proofs[5] = duplicate.proofs[4].clone();
    assert_refused(&duplicate);

    let mut swapped_order = candidate.clone();
    swapped_order.proofs.swap(0, 1);
    assert_refused(&swapped_order);

    let mut swapped_signatures = candidate.clone();
    let first_signature = swapped_signatures.proofs[0].signature_hex.clone();
    swapped_signatures.proofs[0].signature_hex = swapped_signatures.proofs[1].signature_hex.clone();
    swapped_signatures.proofs[1].signature_hex = first_signature;
    assert_refused(&swapped_signatures);

    let mut malformed = candidate.clone();
    malformed.proofs[0].signature_hex = "g".repeat(128);
    assert_refused(&malformed);

    let mut unknown = candidate.clone();
    unknown.proofs[0].role = "reviewer".to_owned();
    assert_refused(&unknown);

    let mut role_mutation = candidate.clone();
    role_mutation.proofs[0].role = "custodian".to_owned();
    assert_refused(&role_mutation);

    let mut organization_mutation = candidate.clone();
    organization_mutation.proofs[0].organization_id = "org.custodian".to_owned();
    assert_refused(&organization_mutation);

    let mut signature_mutation = candidate.clone();
    let replacement = if signature_mutation.proofs[0].signature_hex.starts_with("00") {
        "01"
    } else {
        "00"
    };
    signature_mutation.proofs[0]
        .signature_hex
        .replace_range(0..2, replacement);
    assert_refused(&signature_mutation);

    let mut payload_mutation = candidate.clone();
    payload_mutation.payload.campaign_epoch += 1;
    payload_mutation.payload_sha256 = payload_digest(&payload_mutation.payload);
    assert_refused(&payload_mutation);

    let mut key_mutation = candidate;
    key_mutation.payload.approver.ed25519_verification_key_hex =
        hex(SigningKey::from_bytes(&[9_u8; 32])
            .verifying_key()
            .as_bytes());
    key_mutation.payload_sha256 = payload_digest(&key_mutation.payload);
    assert_refused(&key_mutation);
}
