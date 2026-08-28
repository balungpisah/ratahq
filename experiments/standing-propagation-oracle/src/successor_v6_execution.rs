//! Provider-neutral wire contracts for independently administered v6 execution.
//!
//! Parsing in this module establishes bounded, canonical structure only. Attestation evaluation,
//! key custody, work execution, and terminal authentication belong to a separately administered
//! provider and are intentionally outside this crate.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const EXECUTION_JOB_IDENTITY_SCHEMA: &str =
    "ratahq.standing-successor-v6.execution-job-identity.v1";
pub const EXECUTION_LEASE_SCHEMA: &str = "ratahq.standing-successor-v6.execution-lease.v1";
pub const EXECUTION_TERMINAL_SCHEMA: &str = "ratahq.standing-successor-v6.execution-terminal.v1";
pub const JOB_IDENTITY_DIGEST_DOMAIN: &str = "ratahq/standing-successor/v6/execution-job-identity";

pub const EXECUTION_LEASE_MAX_BYTES: usize = 16 * 1024;
pub const EXECUTION_TERMINAL_MAX_BYTES: usize = 16 * 1024;
pub const ATTESTATION_FORMAT_MAX_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExecutionTerminalState {
    Committed,
    Burned,
}

#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
pub enum ExecutionBoundaryError {
    #[error("execution artifact exceeds its exact byte cap")]
    TooLarge,
    #[error("execution artifact is malformed or non-canonical")]
    Malformed,
    #[error("execution job-identity digest does not match its canonical fields")]
    JobIdentityMismatch,
}

/// A bounded canonical lease whose contents remain untrusted until an external provider-specific
/// authority authenticates them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnverifiedExecutionLease {
    identity: JobIdentity,
    job_identity_sha256: String,
    canonical_json: Vec<u8>,
}

/// A bounded canonical terminal record whose contents remain untrusted until an external
/// provider-specific authority authenticates them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnverifiedExecutionTerminal {
    identity: JobIdentity,
    job_identity_sha256: String,
    state: ExecutionTerminalState,
    scientific_payload_sha256: Option<String>,
    canonical_json: Vec<u8>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct LeaseWire {
    schema_version: String,
    job_identity: JobIdentity,
    job_identity_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct TerminalWire {
    schema_version: String,
    job_identity: JobIdentity,
    job_identity_sha256: String,
    state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scientific_payload_sha256: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct JobIdentity {
    schema_version: String,
    campaign_digest_sha256: String,
    campaign_epoch: u64,
    lease_digest_sha256: String,
    executor_measurement_sha256: String,
    attestation_format: String,
    attestation_evidence_sha256: String,
    hpke_x25519_public_key_hex: String,
    challenge_ed25519_public_key_hex: String,
    issued_at_unix_seconds: u64,
    expires_at_unix_seconds: u64,
}

impl UnverifiedExecutionLease {
    pub fn parse_bounded(bytes: &[u8]) -> Result<Self, ExecutionBoundaryError> {
        let wire: LeaseWire = parse_bounded(bytes, EXECUTION_LEASE_MAX_BYTES)?;
        if wire.schema_version != EXECUTION_LEASE_SCHEMA {
            return Err(ExecutionBoundaryError::Malformed);
        }
        wire.job_identity.validate()?;
        ensure_job_identity_digest(&wire.job_identity, &wire.job_identity_sha256)?;
        let canonical = canonical_json(&wire)?;
        ensure_canonical(bytes, &canonical)?;
        Ok(Self {
            identity: wire.job_identity,
            job_identity_sha256: wire.job_identity_sha256,
            canonical_json: canonical,
        })
    }

    pub fn canonical_bytes(&self) -> &[u8] {
        &self.canonical_json
    }

    pub fn schema_version(&self) -> &'static str {
        EXECUTION_LEASE_SCHEMA
    }

    pub fn job_identity_schema_version(&self) -> &'static str {
        EXECUTION_JOB_IDENTITY_SCHEMA
    }

    pub fn job_identity_canonical_bytes(&self) -> Vec<u8> {
        canonical_json(&self.identity).expect("validated identity always serializes")
    }

    pub fn recomputed_job_identity_sha256(&self) -> String {
        job_identity_digest(&self.identity).expect("validated identity always serializes")
    }

    pub fn job_identity_sha256(&self) -> &str {
        &self.job_identity_sha256
    }

    pub fn campaign_digest_sha256(&self) -> &str {
        &self.identity.campaign_digest_sha256
    }

    pub fn campaign_epoch(&self) -> u64 {
        self.identity.campaign_epoch
    }

    pub fn lease_digest_sha256(&self) -> &str {
        &self.identity.lease_digest_sha256
    }

    pub fn executor_measurement_sha256(&self) -> &str {
        &self.identity.executor_measurement_sha256
    }

    pub fn attestation_format(&self) -> &str {
        &self.identity.attestation_format
    }

    pub fn attestation_evidence_sha256(&self) -> &str {
        &self.identity.attestation_evidence_sha256
    }

    pub fn hpke_x25519_public_key_hex(&self) -> &str {
        &self.identity.hpke_x25519_public_key_hex
    }

    pub fn challenge_ed25519_public_key_hex(&self) -> &str {
        &self.identity.challenge_ed25519_public_key_hex
    }

    pub fn issued_at_unix_seconds(&self) -> u64 {
        self.identity.issued_at_unix_seconds
    }

    pub fn expires_at_unix_seconds(&self) -> u64 {
        self.identity.expires_at_unix_seconds
    }
}

impl UnverifiedExecutionTerminal {
    pub fn parse_bounded(bytes: &[u8]) -> Result<Self, ExecutionBoundaryError> {
        let wire: TerminalWire = parse_bounded(bytes, EXECUTION_TERMINAL_MAX_BYTES)?;
        if wire.schema_version != EXECUTION_TERMINAL_SCHEMA {
            return Err(ExecutionBoundaryError::Malformed);
        }
        wire.job_identity.validate()?;
        ensure_job_identity_digest(&wire.job_identity, &wire.job_identity_sha256)?;
        let state = match (
            wire.state.as_str(),
            wire.scientific_payload_sha256.as_deref(),
        ) {
            ("committed", Some(payload)) if is_lower_hex(payload, 64) => {
                ExecutionTerminalState::Committed
            }
            ("burned", None) => ExecutionTerminalState::Burned,
            _ => return Err(ExecutionBoundaryError::Malformed),
        };
        let canonical = canonical_json(&wire)?;
        ensure_canonical(bytes, &canonical)?;
        Ok(Self {
            identity: wire.job_identity,
            job_identity_sha256: wire.job_identity_sha256,
            state,
            scientific_payload_sha256: wire.scientific_payload_sha256,
            canonical_json: canonical,
        })
    }

    pub fn canonical_bytes(&self) -> &[u8] {
        &self.canonical_json
    }

    pub fn schema_version(&self) -> &'static str {
        EXECUTION_TERMINAL_SCHEMA
    }

    pub fn job_identity_schema_version(&self) -> &'static str {
        EXECUTION_JOB_IDENTITY_SCHEMA
    }

    pub fn job_identity_canonical_bytes(&self) -> Vec<u8> {
        canonical_json(&self.identity).expect("validated identity always serializes")
    }

    pub fn recomputed_job_identity_sha256(&self) -> String {
        job_identity_digest(&self.identity).expect("validated identity always serializes")
    }

    pub fn job_identity_sha256(&self) -> &str {
        &self.job_identity_sha256
    }

    pub fn campaign_digest_sha256(&self) -> &str {
        &self.identity.campaign_digest_sha256
    }

    pub fn campaign_epoch(&self) -> u64 {
        self.identity.campaign_epoch
    }

    pub fn lease_digest_sha256(&self) -> &str {
        &self.identity.lease_digest_sha256
    }

    pub fn executor_measurement_sha256(&self) -> &str {
        &self.identity.executor_measurement_sha256
    }

    pub fn attestation_format(&self) -> &str {
        &self.identity.attestation_format
    }

    pub fn attestation_evidence_sha256(&self) -> &str {
        &self.identity.attestation_evidence_sha256
    }

    pub fn hpke_x25519_public_key_hex(&self) -> &str {
        &self.identity.hpke_x25519_public_key_hex
    }

    pub fn challenge_ed25519_public_key_hex(&self) -> &str {
        &self.identity.challenge_ed25519_public_key_hex
    }

    pub fn issued_at_unix_seconds(&self) -> u64 {
        self.identity.issued_at_unix_seconds
    }

    pub fn expires_at_unix_seconds(&self) -> u64 {
        self.identity.expires_at_unix_seconds
    }

    pub fn state(&self) -> ExecutionTerminalState {
        self.state
    }

    pub fn scientific_payload_sha256(&self) -> Option<&str> {
        self.scientific_payload_sha256.as_deref()
    }

    pub fn has_same_job_identity(&self, lease: &UnverifiedExecutionLease) -> bool {
        self.job_identity_sha256 == lease.job_identity_sha256 && self.identity == lease.identity
    }
}

impl JobIdentity {
    fn validate(&self) -> Result<(), ExecutionBoundaryError> {
        let format = self.attestation_format.as_bytes();
        let format_is_valid = !format.is_empty()
            && format.len() <= ATTESTATION_FORMAT_MAX_BYTES
            && format[0].is_ascii_alphanumeric()
            && format.iter().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || matches!(byte, b'.' | b'_' | b'+' | b'-')
            });
        let valid = self.schema_version == EXECUTION_JOB_IDENTITY_SCHEMA
            && is_lower_hex(&self.campaign_digest_sha256, 64)
            && self.campaign_epoch != 0
            && is_lower_hex(&self.lease_digest_sha256, 64)
            && is_lower_hex(&self.executor_measurement_sha256, 64)
            && format_is_valid
            && is_lower_hex(&self.attestation_evidence_sha256, 64)
            && is_lower_hex(&self.hpke_x25519_public_key_hex, 64)
            && is_lower_hex(&self.challenge_ed25519_public_key_hex, 64)
            && self.hpke_x25519_public_key_hex != self.challenge_ed25519_public_key_hex
            && self.issued_at_unix_seconds < self.expires_at_unix_seconds;
        valid.then_some(()).ok_or(ExecutionBoundaryError::Malformed)
    }
}

fn ensure_job_identity_digest(
    identity: &JobIdentity,
    claimed: &str,
) -> Result<(), ExecutionBoundaryError> {
    if !is_lower_hex(claimed, 64) {
        return Err(ExecutionBoundaryError::Malformed);
    }
    let recomputed = job_identity_digest(identity)?;
    (claimed == recomputed)
        .then_some(())
        .ok_or(ExecutionBoundaryError::JobIdentityMismatch)
}

fn job_identity_digest(identity: &JobIdentity) -> Result<String, ExecutionBoundaryError> {
    let bytes = canonical_json(identity)?;
    let mut hasher = Sha256::new();
    hasher.update(JOB_IDENTITY_DIGEST_DOMAIN.as_bytes());
    hasher.update([0]);
    hasher.update(bytes);
    Ok(format!("{:x}", hasher.finalize()))
}

fn parse_bounded<T: DeserializeOwned>(
    bytes: &[u8],
    max_bytes: usize,
) -> Result<T, ExecutionBoundaryError> {
    if bytes.len() > max_bytes {
        return Err(ExecutionBoundaryError::TooLarge);
    }
    serde_json::from_slice(bytes).map_err(|_| ExecutionBoundaryError::Malformed)
}

fn canonical_json<T: Serialize>(value: &T) -> Result<Vec<u8>, ExecutionBoundaryError> {
    serde_json::to_vec(value).map_err(|_| ExecutionBoundaryError::Malformed)
}

fn ensure_canonical(input: &[u8], canonical: &[u8]) -> Result<(), ExecutionBoundaryError> {
    (input == canonical)
        .then_some(())
        .ok_or(ExecutionBoundaryError::Malformed)
}

fn is_lower_hex(value: &str, exact_length: usize) -> bool {
    value.len() == exact_length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
