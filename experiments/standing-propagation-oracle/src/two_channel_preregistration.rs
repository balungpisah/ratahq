//! Immutable preregistration for the internally administered two-channel synthetic campaign.
//!
//! This is intentionally separate from the independently administered v6 protocol. It borrows
//! its commitment-first shape, but makes no claim of independent custody.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const TWO_CHANNEL_PREREGISTRATION_SCHEMA: &str =
    "ratahq.two-channel.synthetic-heldout-preregistration.v1";
pub const SELECTED_CANDIDATE: &str = "social-r1of2-d1-l4-trim2--confidence-n4-delta1of20";

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum PreregistrationError {
    #[error("digest or implementation identity is malformed")]
    MalformedIdentity,
    #[error("report/gameplay envelope is not canonical JSON")]
    NonCanonicalEnvelope,
    #[error("preregistration violates the frozen two-channel contract")]
    ContractRefused,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BoundDevelopmentEvidence {
    pub report_envelope_sha256: String,
    pub gameplay_envelope_sha256: String,
    pub gameplay_all_22_digest_sha256: String,
    pub propagation_structure_count: u32,
    pub confidence_policy_count: u32,
    pub publication_numerator: u32,
    pub publication_denominator: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HeldoutCommitments {
    pub canonical_cell_set_sha256: String,
    pub seed_commitment_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FrozenRules {
    pub anchor_count_sweep: Vec<u32>,
    pub positive_trace_raw_credit_required_before_publication: bool,
    pub direct_evidence_must_be_byte_preserved: bool,
    pub minimum_publication_coverage_numerator: u32,
    pub minimum_publication_coverage_denominator: u32,
    pub maximum_aggregate_brier_harm: String,
    pub maximum_cohort_brier_harm: String,
    pub maximum_matched_cell_brier_harm: String,
    pub failure_disposition: String,
    pub sole_pass_authority: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TwoChannelPreregistration {
    pub schema_version: String,
    pub custody_boundary: String,
    pub frozen_before_outcome_access: bool,
    pub implementation_commit: String,
    pub candidate_id: String,
    pub restart_probability: String,
    pub distance_decay: String,
    pub maximum_contributing_depth: u32,
    pub credit_rule: String,
    pub confidence_minimum_training_bin_count: u32,
    pub confidence_minimum_distance_from_neutral: String,
    pub development: BoundDevelopmentEvidence,
    pub heldout: HeldoutCommitments,
    pub rules: FrozenRules,
}

impl TwoChannelPreregistration {
    /// Bind canonical report/gameplay envelopes without depending on refreshable digest constants.
    pub fn from_canonical_envelopes(
        implementation_commit: &str,
        report_envelope: &[u8],
        gameplay_envelope: &[u8],
        gameplay_all_22_digest_sha256: &str,
        canonical_cell_set_sha256: &str,
        seed_commitment_sha256: &str,
    ) -> Result<Self, PreregistrationError> {
        Self::from_digests(
            implementation_commit,
            &canonical_json_digest(report_envelope)?,
            &canonical_json_digest(gameplay_envelope)?,
            gameplay_all_22_digest_sha256,
            canonical_cell_set_sha256,
            seed_commitment_sha256,
        )
    }

    /// Bind externally computed digests (for a parent-controlled freeze pipeline).
    pub fn from_digests(
        implementation_commit: &str,
        report_envelope_sha256: &str,
        gameplay_envelope_sha256: &str,
        gameplay_all_22_digest_sha256: &str,
        canonical_cell_set_sha256: &str,
        seed_commitment_sha256: &str,
    ) -> Result<Self, PreregistrationError> {
        let value = Self::from_digests_unchecked(
            implementation_commit,
            report_envelope_sha256,
            gameplay_envelope_sha256,
            gameplay_all_22_digest_sha256,
            canonical_cell_set_sha256,
            seed_commitment_sha256,
        );
        value.validate()?;
        Ok(value)
    }

    fn from_digests_unchecked(i: &str, r: &str, g: &str, a: &str, c: &str, s: &str) -> Self {
        Self {
            schema_version: TWO_CHANNEL_PREREGISTRATION_SCHEMA.into(),
            custody_boundary: "synthetic-internal-custody-not-independent-custody".into(),
            frozen_before_outcome_access: true,
            implementation_commit: i.into(),
            candidate_id: SELECTED_CANDIDATE.into(),
            restart_probability: "1/2".into(),
            distance_decay: "1".into(),
            maximum_contributing_depth: 4,
            credit_rule: "trimmed-tail-two-positive-trace-raw-credit-gated".into(),
            confidence_minimum_training_bin_count: 4,
            confidence_minimum_distance_from_neutral: "1/20".into(),
            development: BoundDevelopmentEvidence {
                report_envelope_sha256: r.into(),
                gameplay_envelope_sha256: g.into(),
                gameplay_all_22_digest_sha256: a.into(),
                propagation_structure_count: 48,
                confidence_policy_count: 4,
                publication_numerator: 28,
                publication_denominator: 371,
            },
            heldout: HeldoutCommitments {
                canonical_cell_set_sha256: c.into(),
                seed_commitment_sha256: s.into(),
            },
            rules: FrozenRules {
                anchor_count_sweep: vec![2, 4, 6],
                positive_trace_raw_credit_required_before_publication: true,
                direct_evidence_must_be_byte_preserved: true,
                minimum_publication_coverage_numerator: 28,
                minimum_publication_coverage_denominator: 371,
                maximum_aggregate_brier_harm: "0".into(),
                maximum_cohort_brier_harm: "0".into(),
                maximum_matched_cell_brier_harm: "1/40".into(),
                failure_disposition: "terminal-rejection-no-tuning-no-rerun".into(),
                sole_pass_authority: "technical-advancement-package".into(),
            },
        }
    }

    pub fn canonical_sha256(&self) -> Result<String, PreregistrationError> {
        serde_json::to_vec(self)
            .map(|bytes| sha256(&bytes))
            .map_err(|_| PreregistrationError::ContractRefused)
    }

    pub fn validate(&self) -> Result<(), PreregistrationError> {
        let digests = [
            self.development.report_envelope_sha256.as_str(),
            self.development.gameplay_envelope_sha256.as_str(),
            self.development.gameplay_all_22_digest_sha256.as_str(),
            self.heldout.canonical_cell_set_sha256.as_str(),
            self.heldout.seed_commitment_sha256.as_str(),
        ];
        if !is_hex(&self.implementation_commit, 40) || digests.iter().any(|v| !is_hex(v, 64)) {
            return Err(PreregistrationError::MalformedIdentity);
        }
        let expected = Self::from_digests_unchecked(
            &self.implementation_commit,
            &self.development.report_envelope_sha256,
            &self.development.gameplay_envelope_sha256,
            &self.development.gameplay_all_22_digest_sha256,
            &self.heldout.canonical_cell_set_sha256,
            &self.heldout.seed_commitment_sha256,
        );
        (*self == expected)
            .then_some(())
            .ok_or(PreregistrationError::ContractRefused)
    }
}

fn canonical_json_digest(bytes: &[u8]) -> Result<String, PreregistrationError> {
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| PreregistrationError::NonCanonicalEnvelope)?;
    let canonical =
        serde_json::to_vec(&value).map_err(|_| PreregistrationError::NonCanonicalEnvelope)?;
    (canonical == bytes)
        .then(|| sha256(bytes))
        .ok_or(PreregistrationError::NonCanonicalEnvelope)
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn is_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
