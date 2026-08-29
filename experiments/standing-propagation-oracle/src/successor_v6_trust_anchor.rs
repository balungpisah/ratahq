//! Bounded external trust-anchor candidate parsing and proof-of-possession checks.
//!
//! A successfully parsed candidate proves only that every declared Ed25519 verification key
//! signed the same candidate payload while binding its declared role and organization. The
//! declarations remain self-assertions: this module does not establish administrative
//! independence or grant operational authority.

use std::collections::BTreeSet;

use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const TRUST_ANCHOR_CANDIDATE_SCHEMA: &str =
    "ratahq.standing-successor-v6.trust-anchor-candidate.v1";
pub const TRUST_ANCHOR_PAYLOAD_SCHEMA: &str =
    "ratahq.standing-successor-v6.trust-anchor-candidate-payload.v1";
pub const TRUST_ANCHOR_PAYLOAD_DIGEST_DOMAIN: &str =
    "ratahq/standing-successor/v6/trust-anchor-candidate-payload";
pub const TRUST_ANCHOR_PROOF_DOMAIN: &str =
    "ratahq/standing-successor/v6/trust-anchor-candidate-proof";

pub const TRUST_ANCHOR_CANDIDATE_MAX_BYTES: usize = 64 * 1024;
pub const TRUST_ANCHOR_MAX_WITNESSES: usize = 16;
pub const TRUST_ANCHOR_ORGANIZATION_ID_MAX_BYTES: usize = 64;
pub const TRUST_ANCHOR_ENDPOINT_HOST_MAX_BYTES: usize = 253;
pub const TRUST_ANCHOR_ATTESTATION_FORMAT_MAX_BYTES: usize = 96;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdministrativeIndependenceStatus {
    UnverifiedSelfAssertion,
}

#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
pub enum TrustAnchorCandidateError {
    #[error("trust-anchor candidate exceeds its exact byte cap")]
    TooLarge,
    #[error("trust-anchor candidate is malformed or non-canonical")]
    Malformed,
    #[error("trust-anchor candidate topology was refused")]
    TopologyRefused,
    #[error("trust-anchor candidate payload digest does not match")]
    PayloadDigestMismatch,
    #[error("trust-anchor candidate proof was refused")]
    ProofRefused,
}

/// A role declaration whose identifiers remain unverified self-assertions.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DeclaredTrustAnchorParticipant {
    organization_id: String,
    https_endpoint_dns_host: String,
    https_endpoint_port: u16,
    tls_spki_sha256: String,
    ed25519_verification_key_hex: String,
}

/// An executor declaration with the attestation constraints a later authority would need.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DeclaredTrustAnchorExecutor {
    participant: DeclaredTrustAnchorParticipant,
    attestation_format: String,
    attestation_root_sha256: String,
    attestation_policy_sha256: String,
    frozen_measurement_sha256: String,
}

/// A canonical candidate whose signatures prove key possession, not administrative independence.
///
/// This wrapper deliberately does not implement `Deserialize`; bounded parsing is the only public
/// construction path, and all fields remain private.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnverifiedTrustAnchorCandidate {
    payload: CandidatePayload,
    payload_sha256: String,
    proof_count: usize,
    canonical_json: Vec<u8>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct CandidateWire {
    schema_version: String,
    payload: CandidatePayloadWire,
    payload_sha256: String,
    proofs: Vec<ProofWire>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct CandidatePayloadWire {
    schema_version: String,
    campaign_epoch: u64,
    ceremony_digest_sha256: String,
    policy_digest_sha256: String,
    approver: ParticipantWire,
    custodian: ParticipantWire,
    executor: ExecutorWire,
    witnesses: Vec<ParticipantWire>,
    witness_quorum: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct ParticipantWire {
    organization_id: String,
    https_endpoint_dns_host: String,
    https_endpoint_port: u16,
    tls_spki_sha256: String,
    ed25519_verification_key_hex: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct ExecutorWire {
    participant: ParticipantWire,
    attestation_format: String,
    attestation_root_sha256: String,
    attestation_policy_sha256: String,
    frozen_measurement_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct ProofWire {
    role: String,
    organization_id: String,
    signature_hex: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct CandidatePayload {
    schema_version: String,
    campaign_epoch: u64,
    ceremony_digest_sha256: String,
    policy_digest_sha256: String,
    approver: DeclaredTrustAnchorParticipant,
    custodian: DeclaredTrustAnchorParticipant,
    executor: DeclaredTrustAnchorExecutor,
    witnesses: Vec<DeclaredTrustAnchorParticipant>,
    witness_quorum: usize,
}

#[derive(Clone, Copy)]
enum ParticipantRole {
    Approver,
    Custodian,
    Executor,
    Witness,
}

impl ParticipantRole {
    fn as_str(self) -> &'static str {
        match self {
            Self::Approver => "approver",
            Self::Custodian => "custodian",
            Self::Executor => "executor",
            Self::Witness => "witness",
        }
    }
}

impl UnverifiedTrustAnchorCandidate {
    pub fn parse_bounded(bytes: &[u8]) -> Result<Self, TrustAnchorCandidateError> {
        let wire: CandidateWire = parse_bounded(bytes, TRUST_ANCHOR_CANDIDATE_MAX_BYTES)?;
        if wire.schema_version != TRUST_ANCHOR_CANDIDATE_SCHEMA {
            return Err(TrustAnchorCandidateError::Malformed);
        }

        let canonical = canonical_json(&wire)?;
        if bytes != canonical {
            return Err(TrustAnchorCandidateError::Malformed);
        }

        let payload: CandidatePayload = wire.payload.into();
        payload.validate()?;
        let recomputed_payload_sha256 = payload_digest(&payload)?;
        if !is_nonzero_lower_hex(&wire.payload_sha256, 64) {
            return Err(TrustAnchorCandidateError::Malformed);
        }
        if wire.payload_sha256 != recomputed_payload_sha256 {
            return Err(TrustAnchorCandidateError::PayloadDigestMismatch);
        }

        verify_complete_proofs(&payload, &wire.payload_sha256, &wire.proofs)?;

        Ok(Self {
            payload,
            payload_sha256: wire.payload_sha256,
            proof_count: wire.proofs.len(),
            canonical_json: canonical,
        })
    }

    pub fn administrative_independence_status(&self) -> AdministrativeIndependenceStatus {
        AdministrativeIndependenceStatus::UnverifiedSelfAssertion
    }

    pub fn canonical_bytes(&self) -> &[u8] {
        &self.canonical_json
    }

    pub fn schema_version(&self) -> &'static str {
        TRUST_ANCHOR_CANDIDATE_SCHEMA
    }

    pub fn payload_schema_version(&self) -> &'static str {
        TRUST_ANCHOR_PAYLOAD_SCHEMA
    }

    pub fn payload_sha256(&self) -> &str {
        &self.payload_sha256
    }

    pub fn campaign_epoch(&self) -> u64 {
        self.payload.campaign_epoch
    }

    pub fn ceremony_digest_sha256(&self) -> &str {
        &self.payload.ceremony_digest_sha256
    }

    pub fn policy_digest_sha256(&self) -> &str {
        &self.payload.policy_digest_sha256
    }

    pub fn approver(&self) -> &DeclaredTrustAnchorParticipant {
        &self.payload.approver
    }

    pub fn custodian(&self) -> &DeclaredTrustAnchorParticipant {
        &self.payload.custodian
    }

    pub fn executor(&self) -> &DeclaredTrustAnchorExecutor {
        &self.payload.executor
    }

    pub fn witnesses(&self) -> &[DeclaredTrustAnchorParticipant] {
        &self.payload.witnesses
    }

    pub fn witness_quorum(&self) -> usize {
        self.payload.witness_quorum
    }

    pub fn verified_key_possession_proof_count(&self) -> usize {
        self.proof_count
    }
}

impl DeclaredTrustAnchorParticipant {
    pub fn organization_id(&self) -> &str {
        &self.organization_id
    }

    pub fn https_endpoint_dns_host(&self) -> &str {
        &self.https_endpoint_dns_host
    }

    pub fn https_endpoint_port(&self) -> u16 {
        self.https_endpoint_port
    }

    pub fn tls_spki_sha256(&self) -> &str {
        &self.tls_spki_sha256
    }

    pub fn ed25519_verification_key_hex(&self) -> &str {
        &self.ed25519_verification_key_hex
    }

    fn validate(&self) -> Result<(), TrustAnchorCandidateError> {
        if !is_constrained_organization_id(&self.organization_id)
            || !is_dns_host(&self.https_endpoint_dns_host)
            || self.https_endpoint_port == 0
            || !is_nonzero_lower_hex(&self.tls_spki_sha256, 64)
            || parse_verifying_key(&self.ed25519_verification_key_hex).is_err()
        {
            return Err(TrustAnchorCandidateError::TopologyRefused);
        }
        Ok(())
    }
}

impl DeclaredTrustAnchorExecutor {
    pub fn participant(&self) -> &DeclaredTrustAnchorParticipant {
        &self.participant
    }

    pub fn attestation_format(&self) -> &str {
        &self.attestation_format
    }

    pub fn attestation_root_sha256(&self) -> &str {
        &self.attestation_root_sha256
    }

    pub fn attestation_policy_sha256(&self) -> &str {
        &self.attestation_policy_sha256
    }

    pub fn frozen_measurement_sha256(&self) -> &str {
        &self.frozen_measurement_sha256
    }

    fn validate(&self) -> Result<(), TrustAnchorCandidateError> {
        self.participant.validate()?;
        if !is_constrained_identifier(
            &self.attestation_format,
            TRUST_ANCHOR_ATTESTATION_FORMAT_MAX_BYTES,
        ) || !is_nonzero_lower_hex(&self.attestation_root_sha256, 64)
            || !is_nonzero_lower_hex(&self.attestation_policy_sha256, 64)
            || !is_nonzero_lower_hex(&self.frozen_measurement_sha256, 64)
        {
            return Err(TrustAnchorCandidateError::TopologyRefused);
        }
        Ok(())
    }
}

impl CandidatePayload {
    fn validate(&self) -> Result<(), TrustAnchorCandidateError> {
        if self.schema_version != TRUST_ANCHOR_PAYLOAD_SCHEMA
            || self.campaign_epoch == 0
            || !is_nonzero_lower_hex(&self.ceremony_digest_sha256, 64)
            || !is_nonzero_lower_hex(&self.policy_digest_sha256, 64)
            || self.witnesses.len() < 3
            || self.witnesses.len() > TRUST_ANCHOR_MAX_WITNESSES
            || self.witness_quorum < 2
            || self.witness_quorum > self.witnesses.len()
        {
            return Err(TrustAnchorCandidateError::TopologyRefused);
        }

        self.approver.validate()?;
        self.custodian.validate()?;
        self.executor.validate()?;
        for witness in &self.witnesses {
            witness.validate()?;
        }

        if !self
            .witnesses
            .windows(2)
            .all(|pair| pair[0].organization_id < pair[1].organization_id)
        {
            return Err(TrustAnchorCandidateError::TopologyRefused);
        }

        let participants = self.participants();
        if !all_unique(
            participants
                .iter()
                .map(|(_, participant)| participant.organization_id.as_str()),
        ) || !all_unique(
            participants
                .iter()
                .map(|(_, participant)| participant.https_endpoint_dns_host.as_str()),
        ) || !all_unique(
            participants
                .iter()
                .map(|(_, participant)| participant.tls_spki_sha256.as_str()),
        ) || !all_unique(
            participants
                .iter()
                .map(|(_, participant)| participant.ed25519_verification_key_hex.as_str()),
        ) {
            return Err(TrustAnchorCandidateError::TopologyRefused);
        }
        Ok(())
    }

    fn participants(&self) -> Vec<(ParticipantRole, &DeclaredTrustAnchorParticipant)> {
        let mut participants = Vec::with_capacity(3 + self.witnesses.len());
        participants.push((ParticipantRole::Approver, &self.approver));
        participants.push((ParticipantRole::Custodian, &self.custodian));
        participants.push((ParticipantRole::Executor, &self.executor.participant));
        participants.extend(
            self.witnesses
                .iter()
                .map(|witness| (ParticipantRole::Witness, witness)),
        );
        participants
    }
}

impl From<ParticipantWire> for DeclaredTrustAnchorParticipant {
    fn from(value: ParticipantWire) -> Self {
        Self {
            organization_id: value.organization_id,
            https_endpoint_dns_host: value.https_endpoint_dns_host,
            https_endpoint_port: value.https_endpoint_port,
            tls_spki_sha256: value.tls_spki_sha256,
            ed25519_verification_key_hex: value.ed25519_verification_key_hex,
        }
    }
}

impl From<ExecutorWire> for DeclaredTrustAnchorExecutor {
    fn from(value: ExecutorWire) -> Self {
        Self {
            participant: value.participant.into(),
            attestation_format: value.attestation_format,
            attestation_root_sha256: value.attestation_root_sha256,
            attestation_policy_sha256: value.attestation_policy_sha256,
            frozen_measurement_sha256: value.frozen_measurement_sha256,
        }
    }
}

impl From<CandidatePayloadWire> for CandidatePayload {
    fn from(value: CandidatePayloadWire) -> Self {
        Self {
            schema_version: value.schema_version,
            campaign_epoch: value.campaign_epoch,
            ceremony_digest_sha256: value.ceremony_digest_sha256,
            policy_digest_sha256: value.policy_digest_sha256,
            approver: value.approver.into(),
            custodian: value.custodian.into(),
            executor: value.executor.into(),
            witnesses: value.witnesses.into_iter().map(Into::into).collect(),
            witness_quorum: value.witness_quorum,
        }
    }
}

fn verify_complete_proofs(
    payload: &CandidatePayload,
    payload_sha256: &str,
    proofs: &[ProofWire],
) -> Result<(), TrustAnchorCandidateError> {
    let participants = payload.participants();
    if proofs.len() != participants.len() {
        return Err(TrustAnchorCandidateError::ProofRefused);
    }

    for (proof, (role, participant)) in proofs.iter().zip(participants) {
        if proof.role != role.as_str() || proof.organization_id != participant.organization_id {
            return Err(TrustAnchorCandidateError::ProofRefused);
        }
        let key = parse_verifying_key(&participant.ed25519_verification_key_hex)
            .map_err(|_| TrustAnchorCandidateError::ProofRefused)?;
        let signature = parse_signature(&proof.signature_hex)?;
        key.verify_strict(
            &proof_message(payload_sha256, role, &participant.organization_id),
            &signature,
        )
        .map_err(|_| TrustAnchorCandidateError::ProofRefused)?;
    }
    Ok(())
}

fn payload_digest(payload: &CandidatePayload) -> Result<String, TrustAnchorCandidateError> {
    let canonical = canonical_json(payload)?;
    let mut hasher = Sha256::new();
    hasher.update(TRUST_ANCHOR_PAYLOAD_DIGEST_DOMAIN.as_bytes());
    hasher.update([0]);
    hasher.update(canonical);
    Ok(format!("{:x}", hasher.finalize()))
}

fn proof_message(payload_sha256: &str, role: ParticipantRole, organization_id: &str) -> Vec<u8> {
    let mut message = Vec::with_capacity(
        TRUST_ANCHOR_PROOF_DOMAIN.len()
            + payload_sha256.len()
            + role.as_str().len()
            + organization_id.len()
            + 4,
    );
    message.extend_from_slice(TRUST_ANCHOR_PROOF_DOMAIN.as_bytes());
    message.push(0);
    message.extend_from_slice(payload_sha256.as_bytes());
    message.push(0);
    message.extend_from_slice(role.as_str().as_bytes());
    message.push(0);
    message.extend_from_slice(organization_id.as_bytes());
    message
}

fn parse_verifying_key(value: &str) -> Result<VerifyingKey, TrustAnchorCandidateError> {
    let bytes = decode_hex_exact::<32>(value)?;
    let key =
        VerifyingKey::from_bytes(&bytes).map_err(|_| TrustAnchorCandidateError::TopologyRefused)?;
    if key.is_weak() {
        return Err(TrustAnchorCandidateError::TopologyRefused);
    }
    Ok(key)
}

fn parse_signature(value: &str) -> Result<Signature, TrustAnchorCandidateError> {
    let bytes =
        decode_hex_exact::<64>(value).map_err(|_| TrustAnchorCandidateError::ProofRefused)?;
    Ok(Signature::from_bytes(&bytes))
}

fn decode_hex_exact<const N: usize>(value: &str) -> Result<[u8; N], TrustAnchorCandidateError> {
    if value.len() != N * 2 || !is_lower_hex(value, N * 2) {
        return Err(TrustAnchorCandidateError::Malformed);
    }
    let mut output = [0_u8; N];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        output[index] = (hex_nibble(pair[0]) << 4) | hex_nibble(pair[1]);
    }
    Ok(output)
}

fn hex_nibble(value: u8) -> u8 {
    match value {
        b'0'..=b'9' => value - b'0',
        b'a'..=b'f' => value - b'a' + 10,
        _ => unreachable!("lowercase hexadecimal was checked before decoding"),
    }
}

fn parse_bounded<T: DeserializeOwned>(
    bytes: &[u8],
    max_bytes: usize,
) -> Result<T, TrustAnchorCandidateError> {
    if bytes.len() > max_bytes {
        return Err(TrustAnchorCandidateError::TooLarge);
    }
    serde_json::from_slice(bytes).map_err(|_| TrustAnchorCandidateError::Malformed)
}

fn canonical_json<T: Serialize>(value: &T) -> Result<Vec<u8>, TrustAnchorCandidateError> {
    serde_json::to_vec(value).map_err(|_| TrustAnchorCandidateError::Malformed)
}

fn all_unique<'a>(values: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = BTreeSet::new();
    values.into_iter().all(|value| seen.insert(value))
}

fn is_constrained_organization_id(value: &str) -> bool {
    is_constrained_identifier(value, TRUST_ANCHOR_ORGANIZATION_ID_MAX_BYTES)
}

fn is_constrained_identifier(value: &str, max_bytes: usize) -> bool {
    let bytes = value.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= max_bytes
        && bytes[0].is_ascii_lowercase()
        && bytes[bytes.len() - 1].is_ascii_alphanumeric()
        && bytes.iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
        })
        && !bytes
            .windows(2)
            .any(|pair| is_identifier_separator(pair[0]) && is_identifier_separator(pair[1]))
}

fn is_identifier_separator(value: u8) -> bool {
    matches!(value, b'.' | b'_' | b'-')
}

fn is_dns_host(value: &str) -> bool {
    if value.is_empty()
        || value.len() > TRUST_ANCHOR_ENDPOINT_HOST_MAX_BYTES
        || !value.contains('.')
        || !value.bytes().any(|byte| byte.is_ascii_lowercase())
    {
        return false;
    }
    value.split('.').all(|label| {
        let bytes = label.as_bytes();
        !bytes.is_empty()
            && bytes.len() <= 63
            && bytes[0].is_ascii_alphanumeric()
            && bytes[bytes.len() - 1].is_ascii_alphanumeric()
            && bytes
                .iter()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
    })
}

fn is_nonzero_lower_hex(value: &str, exact_length: usize) -> bool {
    is_lower_hex(value, exact_length) && value.bytes().any(|byte| byte != b'0')
}

fn is_lower_hex(value: &str, exact_length: usize) -> bool {
    value.len() == exact_length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
