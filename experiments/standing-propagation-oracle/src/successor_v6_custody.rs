//! V6 approval and independent campaign-custody protocol.
//!
//! This module defines verification-only production surfaces. It deliberately contains no
//! production custodian, transport, local-ledger fallback, seed access, world construction, or
//! result execution. The deterministic custodian at the bottom of the file exists only in tests.

use std::collections::BTreeSet;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub const APPROVAL_SCHEMA: &str = "ratahq.standing-successor-v6.approval.v1";
pub const APPROVAL_SIGNATURE_DOMAIN: &str = "ratahq/standing-successor/v6/review-approval";
pub const CUSTODY_RECEIPT_SCHEMA: &str = "ratahq.standing-successor-v6.custody-receipt.v1";
pub const CUSTODY_SIGNATURE_DOMAIN: &str = "ratahq/standing-successor/v6/custody-transition";
pub const CHECKPOINT_SCHEMA: &str = "ratahq.standing-successor-v6.checkpoint.v1";
pub const CHECKPOINT_SIGNATURE_DOMAIN: &str = "ratahq/standing-successor/v6/log-checkpoint";
pub const WITNESS_SIGNATURE_DOMAIN: &str = "ratahq/standing-successor/v6/checkpoint-witness";

const APPROVAL_MAX_BYTES: usize = 32 * 1024;
const RECEIPT_MAX_BYTES: usize = 32 * 1024;
const CHECKPOINT_MAX_BYTES: usize = 64 * 1024;
const MAX_WITNESSES: usize = 16;
const ZERO_DIGEST: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Error, Eq, PartialEq)]
pub enum CustodyError {
    #[error("artifact exceeds its exact byte cap")]
    TooLarge,
    #[error("artifact is malformed or non-canonical")]
    Malformed,
    #[error("trusted custody policy is invalid")]
    InvalidPolicy,
    #[error("approval identity or disposition refused")]
    ApprovalRefused,
    #[error("signature refused")]
    SignatureRefused,
    #[error("custody transition refused")]
    TransitionRefused,
    #[error("checkpoint inclusion or consistency refused")]
    CheckpointRefused,
    #[error("witness quorum refused")]
    WitnessQuorumRefused,
    #[error("claim time window refused")]
    TimeRefused,
    #[error("campaign is already claimed")]
    AlreadyClaimed,
    #[error("terminal recovery conflicts with the committed transition")]
    RecoveryConflict,
}

/// Complete immutable lineage reviewed by the approver.
///
/// This type intentionally has no `Deserialize` implementation. The only decoding entry point is
/// the capped, strict top-level approval parser.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CampaignLineage {
    preregistration_fixture_sha256: String,
    frozen_implementation_commit: String,
    review_target_commit: String,
    tracked_review_report_sha256: String,
    canonical_heldout_cell_set_sha256: String,
    seed_commitment_sha256: String,
    match_seed_commitment_manifest_sha256: String,
    interpretation_manifest_sha256: String,
    approver_key_sha256: String,
    custodian_key_sha256: String,
    witness_policy_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct CampaignLineageWire {
    preregistration_fixture_sha256: String,
    frozen_implementation_commit: String,
    review_target_commit: String,
    tracked_review_report_sha256: String,
    canonical_heldout_cell_set_sha256: String,
    seed_commitment_sha256: String,
    match_seed_commitment_manifest_sha256: String,
    interpretation_manifest_sha256: String,
    approver_key_sha256: String,
    custodian_key_sha256: String,
    witness_policy_sha256: String,
}

impl CampaignLineage {
    #[allow(dead_code)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        preregistration_fixture_sha256: &str,
        frozen_implementation_commit: &str,
        review_target_commit: &str,
        tracked_review_report_sha256: &str,
        canonical_heldout_cell_set_sha256: &str,
        seed_commitment_sha256: &str,
        match_seed_commitment_manifest_sha256: &str,
        interpretation_manifest_sha256: &str,
        approver_key_sha256: &str,
        custodian_key_sha256: &str,
        witness_policy_sha256: &str,
    ) -> Result<Self, CustodyError> {
        let lineage = Self {
            preregistration_fixture_sha256: preregistration_fixture_sha256.to_owned(),
            frozen_implementation_commit: frozen_implementation_commit.to_owned(),
            review_target_commit: review_target_commit.to_owned(),
            tracked_review_report_sha256: tracked_review_report_sha256.to_owned(),
            canonical_heldout_cell_set_sha256: canonical_heldout_cell_set_sha256.to_owned(),
            seed_commitment_sha256: seed_commitment_sha256.to_owned(),
            match_seed_commitment_manifest_sha256: match_seed_commitment_manifest_sha256.to_owned(),
            interpretation_manifest_sha256: interpretation_manifest_sha256.to_owned(),
            approver_key_sha256: approver_key_sha256.to_owned(),
            custodian_key_sha256: custodian_key_sha256.to_owned(),
            witness_policy_sha256: witness_policy_sha256.to_owned(),
        };
        lineage.validate()?;
        Ok(lineage)
    }

    pub fn review_target_commit(&self) -> &str {
        &self.review_target_commit
    }

    pub fn preregistration_fixture_sha256(&self) -> &str {
        &self.preregistration_fixture_sha256
    }

    pub fn frozen_implementation_commit(&self) -> &str {
        &self.frozen_implementation_commit
    }

    pub fn tracked_review_report_sha256(&self) -> &str {
        &self.tracked_review_report_sha256
    }

    pub fn canonical_heldout_cell_set_sha256(&self) -> &str {
        &self.canonical_heldout_cell_set_sha256
    }

    pub fn seed_commitment_sha256(&self) -> &str {
        &self.seed_commitment_sha256
    }

    pub fn match_seed_commitment_manifest_sha256(&self) -> &str {
        &self.match_seed_commitment_manifest_sha256
    }

    pub fn interpretation_manifest_sha256(&self) -> &str {
        &self.interpretation_manifest_sha256
    }

    fn validate(&self) -> Result<(), CustodyError> {
        let valid = is_lower_hex(&self.preregistration_fixture_sha256, 64)
            && is_lower_hex(&self.frozen_implementation_commit, 40)
            && is_lower_hex(&self.review_target_commit, 40)
            && is_lower_hex(&self.tracked_review_report_sha256, 64)
            && is_lower_hex(&self.canonical_heldout_cell_set_sha256, 64)
            && is_lower_hex(&self.seed_commitment_sha256, 64)
            && is_lower_hex(&self.match_seed_commitment_manifest_sha256, 64)
            && is_lower_hex(&self.interpretation_manifest_sha256, 64)
            && is_lower_hex(&self.approver_key_sha256, 64)
            && is_lower_hex(&self.custodian_key_sha256, 64)
            && is_lower_hex(&self.witness_policy_sha256, 64);
        valid.then_some(()).ok_or(CustodyError::Malformed)
    }
}

impl From<CampaignLineageWire> for CampaignLineage {
    fn from(value: CampaignLineageWire) -> Self {
        Self {
            preregistration_fixture_sha256: value.preregistration_fixture_sha256,
            frozen_implementation_commit: value.frozen_implementation_commit,
            review_target_commit: value.review_target_commit,
            tracked_review_report_sha256: value.tracked_review_report_sha256,
            canonical_heldout_cell_set_sha256: value.canonical_heldout_cell_set_sha256,
            seed_commitment_sha256: value.seed_commitment_sha256,
            match_seed_commitment_manifest_sha256: value.match_seed_commitment_manifest_sha256,
            interpretation_manifest_sha256: value.interpretation_manifest_sha256,
            approver_key_sha256: value.approver_key_sha256,
            custodian_key_sha256: value.custodian_key_sha256,
            witness_policy_sha256: value.witness_policy_sha256,
        }
    }
}

impl From<&CampaignLineage> for CampaignLineageWire {
    fn from(value: &CampaignLineage) -> Self {
        Self {
            preregistration_fixture_sha256: value.preregistration_fixture_sha256.clone(),
            frozen_implementation_commit: value.frozen_implementation_commit.clone(),
            review_target_commit: value.review_target_commit.clone(),
            tracked_review_report_sha256: value.tracked_review_report_sha256.clone(),
            canonical_heldout_cell_set_sha256: value.canonical_heldout_cell_set_sha256.clone(),
            seed_commitment_sha256: value.seed_commitment_sha256.clone(),
            match_seed_commitment_manifest_sha256: value
                .match_seed_commitment_manifest_sha256
                .clone(),
            interpretation_manifest_sha256: value.interpretation_manifest_sha256.clone(),
            approver_key_sha256: value.approver_key_sha256.clone(),
            custodian_key_sha256: value.custodian_key_sha256.clone(),
            witness_policy_sha256: value.witness_policy_sha256.clone(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ApprovalReceipt {
    claims: ApprovalClaims,
    signature_hex: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct ApprovalClaims {
    schema_version: String,
    signature_domain: String,
    lineage: CampaignLineage,
    verdict: String,
    unresolved_blockers: u32,
    unresolved_majors: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ApprovalReceiptWire {
    claims: ApprovalClaimsWire,
    signature_hex: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ApprovalClaimsWire {
    schema_version: String,
    signature_domain: String,
    lineage: CampaignLineageWire,
    verdict: String,
    unresolved_blockers: u32,
    unresolved_majors: u32,
}

impl ApprovalReceipt {
    pub fn from_json(bytes: &[u8]) -> Result<Self, CustodyError> {
        let wire: ApprovalReceiptWire = parse_bounded(bytes, APPROVAL_MAX_BYTES)?;
        let receipt = Self {
            claims: ApprovalClaims {
                schema_version: wire.claims.schema_version,
                signature_domain: wire.claims.signature_domain,
                lineage: wire.claims.lineage.into(),
                verdict: wire.claims.verdict,
                unresolved_blockers: wire.claims.unresolved_blockers,
                unresolved_majors: wire.claims.unresolved_majors,
            },
            signature_hex: wire.signature_hex,
        };
        receipt.claims.lineage.validate()?;
        canonical_round_trip(bytes, &receipt.to_json()?)?;
        Ok(receipt)
    }

    pub fn to_json(&self) -> Result<Vec<u8>, CustodyError> {
        let wire = ApprovalReceiptWire {
            claims: ApprovalClaimsWire::from(&self.claims),
            signature_hex: self.signature_hex.clone(),
        };
        serde_json::to_vec(&wire).map_err(|_| CustodyError::Malformed)
    }

    fn claims_bytes(&self) -> Result<Vec<u8>, CustodyError> {
        serde_json::to_vec(&ApprovalClaimsWire::from(&self.claims))
            .map_err(|_| CustodyError::Malformed)
    }
}

impl From<&ApprovalClaims> for ApprovalClaimsWire {
    fn from(value: &ApprovalClaims) -> Self {
        Self {
            schema_version: value.schema_version.clone(),
            signature_domain: value.signature_domain.clone(),
            lineage: (&value.lineage).into(),
            verdict: value.verdict.clone(),
            unresolved_blockers: value.unresolved_blockers,
            unresolved_majors: value.unresolved_majors,
        }
    }
}

#[derive(Clone)]
pub struct TrustedCustodyPolicy {
    approver_key: VerifyingKey,
    custodian_key: VerifyingKey,
    witness_keys: Vec<VerifyingKey>,
    witness_quorum: usize,
    expected_lineage: CampaignLineage,
    max_claim_seconds: u64,
}

impl TrustedCustodyPolicy {
    #[allow(dead_code)]
    pub(crate) fn new(
        approver_key_hex: &str,
        custodian_key_hex: &str,
        witness_key_hexes: &[String],
        witness_quorum: usize,
        expected_lineage: CampaignLineage,
        max_claim_seconds: u64,
    ) -> Result<Self, CustodyError> {
        if witness_key_hexes.len() < 2
            || witness_key_hexes.len() > MAX_WITNESSES
            || witness_quorum < 2
            || witness_quorum > witness_key_hexes.len()
            || max_claim_seconds == 0
        {
            return Err(CustodyError::InvalidPolicy);
        }
        let approver_key = parse_key(approver_key_hex)?;
        let custodian_key = parse_key(custodian_key_hex)?;
        let witness_keys = witness_key_hexes
            .iter()
            .map(|key| parse_key(key))
            .collect::<Result<Vec<_>, _>>()?;
        let mut distinct = BTreeSet::new();
        distinct.insert(approver_key.to_bytes());
        distinct.insert(custodian_key.to_bytes());
        for witness in &witness_keys {
            distinct.insert(witness.to_bytes());
        }
        if distinct.len() != witness_keys.len() + 2 {
            return Err(CustodyError::InvalidPolicy);
        }
        let witness_policy_sha256 = witness_policy_digest(&witness_keys, witness_quorum);
        if expected_lineage.approver_key_sha256 != sha256_hex(approver_key.as_bytes())
            || expected_lineage.custodian_key_sha256 != sha256_hex(custodian_key.as_bytes())
            || expected_lineage.witness_policy_sha256 != witness_policy_sha256
        {
            return Err(CustodyError::InvalidPolicy);
        }
        Ok(Self {
            approver_key,
            custodian_key,
            witness_keys,
            witness_quorum,
            expected_lineage,
            max_claim_seconds,
        })
    }

    pub fn verify_approval(
        &self,
        receipt: &ApprovalReceipt,
    ) -> Result<VerifiedApproval, CustodyError> {
        let claims = &receipt.claims;
        if claims.schema_version != APPROVAL_SCHEMA
            || claims.signature_domain != APPROVAL_SIGNATURE_DOMAIN
            || claims.verdict != "APPROVE"
            || claims.unresolved_blockers != 0
            || claims.unresolved_majors != 0
            || claims.lineage != self.expected_lineage
        {
            return Err(CustodyError::ApprovalRefused);
        }
        verify_signature(
            &self.approver_key,
            APPROVAL_SIGNATURE_DOMAIN,
            &receipt.claims_bytes()?,
            &receipt.signature_hex,
        )?;
        let campaign_digest_sha256 = sha256_hex(&receipt.claims_bytes()?);
        Ok(VerifiedApproval {
            campaign_digest_sha256,
            lineage: claims.lineage.clone(),
            approval_receipt_sha256: sha256_hex(&receipt.to_json()?),
        })
    }
}

/// Process-local proof that the frozen approval was independently signed.
///
/// It is non-serializable. It may be cloned neither into an authority token nor reconstructed from
/// a digest; verification of the external receipt is mandatory.
pub struct VerifiedApproval {
    campaign_digest_sha256: String,
    lineage: CampaignLineage,
    approval_receipt_sha256: String,
}

impl VerifiedApproval {
    pub fn campaign_digest_sha256(&self) -> &str {
        &self.campaign_digest_sha256
    }

    pub fn lineage(&self) -> &CampaignLineage {
        &self.lineage
    }

    /// Canonical digest of the exact signed approval receipt this verification consumed.
    #[allow(dead_code)]
    pub fn approval_receipt_sha256(&self) -> &str {
        &self.approval_receipt_sha256
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CustodyState {
    Claimed,
    Committed,
    Burned,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CustodyReceipt {
    claims: CustodyReceiptClaims,
    signature_hex: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct CustodyReceiptClaims {
    schema_version: String,
    signature_domain: String,
    campaign_digest_sha256: String,
    approval_receipt_sha256: String,
    sequence: u64,
    state: CustodyState,
    prior_state_receipt_sha256: String,
    claim_nonce_sha256: String,
    envelope_sha256: Option<String>,
    issued_at_unix_seconds: u64,
    expires_at_unix_seconds: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CustodyReceiptWire {
    claims: CustodyReceiptClaimsWire,
    signature_hex: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CustodyReceiptClaimsWire {
    schema_version: String,
    signature_domain: String,
    campaign_digest_sha256: String,
    approval_receipt_sha256: String,
    sequence: u64,
    state: String,
    prior_state_receipt_sha256: String,
    claim_nonce_sha256: String,
    envelope_sha256: Option<String>,
    issued_at_unix_seconds: u64,
    expires_at_unix_seconds: u64,
}

impl CustodyReceipt {
    /// When the custodian says it issued this receipt. (`dead_code` allowed: a test target
    /// compiles this file standalone without the publication module that calls it.)
    #[allow(dead_code)]
    pub(crate) fn issued_at_unix_seconds(&self) -> u64 {
        self.claims.issued_at_unix_seconds
    }

    /// When this receipt's claim window ends.
    #[allow(dead_code)]
    pub(crate) fn expires_at_unix_seconds(&self) -> u64 {
        self.claims.expires_at_unix_seconds
    }

    pub fn from_json(bytes: &[u8]) -> Result<Self, CustodyError> {
        let wire: CustodyReceiptWire = parse_bounded(bytes, RECEIPT_MAX_BYTES)?;
        let state = match wire.claims.state.as_str() {
            "CLAIMED" => CustodyState::Claimed,
            "COMMITTED" => CustodyState::Committed,
            "BURNED" => CustodyState::Burned,
            _ => return Err(CustodyError::Malformed),
        };
        let receipt = Self {
            claims: CustodyReceiptClaims {
                schema_version: wire.claims.schema_version,
                signature_domain: wire.claims.signature_domain,
                campaign_digest_sha256: wire.claims.campaign_digest_sha256,
                approval_receipt_sha256: wire.claims.approval_receipt_sha256,
                sequence: wire.claims.sequence,
                state,
                prior_state_receipt_sha256: wire.claims.prior_state_receipt_sha256,
                claim_nonce_sha256: wire.claims.claim_nonce_sha256,
                envelope_sha256: wire.claims.envelope_sha256,
                issued_at_unix_seconds: wire.claims.issued_at_unix_seconds,
                expires_at_unix_seconds: wire.claims.expires_at_unix_seconds,
            },
            signature_hex: wire.signature_hex,
        };
        canonical_round_trip(bytes, &receipt.to_json()?)?;
        Ok(receipt)
    }

    pub fn to_json(&self) -> Result<Vec<u8>, CustodyError> {
        serde_json::to_vec(&CustodyReceiptWire::from(self)).map_err(|_| CustodyError::Malformed)
    }

    pub fn state(&self) -> CustodyState {
        self.claims.state
    }

    pub fn digest_sha256(&self) -> Result<String, CustodyError> {
        Ok(sha256_hex(&self.to_json()?))
    }

    fn claims_bytes(&self) -> Result<Vec<u8>, CustodyError> {
        serde_json::to_vec(&CustodyReceiptClaimsWire::from(&self.claims))
            .map_err(|_| CustodyError::Malformed)
    }
}

impl From<&CustodyReceipt> for CustodyReceiptWire {
    fn from(value: &CustodyReceipt) -> Self {
        Self {
            claims: (&value.claims).into(),
            signature_hex: value.signature_hex.clone(),
        }
    }
}

impl From<&CustodyReceiptClaims> for CustodyReceiptClaimsWire {
    fn from(value: &CustodyReceiptClaims) -> Self {
        Self {
            schema_version: value.schema_version.clone(),
            signature_domain: value.signature_domain.clone(),
            campaign_digest_sha256: value.campaign_digest_sha256.clone(),
            approval_receipt_sha256: value.approval_receipt_sha256.clone(),
            sequence: value.sequence,
            state: match value.state {
                CustodyState::Claimed => "CLAIMED",
                CustodyState::Committed => "COMMITTED",
                CustodyState::Burned => "BURNED",
            }
            .to_owned(),
            prior_state_receipt_sha256: value.prior_state_receipt_sha256.clone(),
            claim_nonce_sha256: value.claim_nonce_sha256.clone(),
            envelope_sha256: value.envelope_sha256.clone(),
            issued_at_unix_seconds: value.issued_at_unix_seconds,
            expires_at_unix_seconds: value.expires_at_unix_seconds,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SignedCheckpoint {
    claims: CheckpointClaims,
    signature_hex: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct CheckpointClaims {
    schema_version: String,
    signature_domain: String,
    campaign_digest_sha256: String,
    tree_size: u64,
    root_sha256: String,
    prior_checkpoint_sha256: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct WitnessSignature {
    witness_key_sha256: String,
    signature_hex: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CheckpointEvidence {
    checkpoint: SignedCheckpoint,
    witness_signatures: Vec<WitnessSignature>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CheckpointEvidenceWire {
    checkpoint: SignedCheckpointWire,
    witness_signatures: Vec<WitnessSignatureWire>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SignedCheckpointWire {
    claims: CheckpointClaimsWire,
    signature_hex: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CheckpointClaimsWire {
    schema_version: String,
    signature_domain: String,
    campaign_digest_sha256: String,
    tree_size: u64,
    root_sha256: String,
    prior_checkpoint_sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WitnessSignatureWire {
    witness_key_sha256: String,
    signature_hex: String,
}

impl CheckpointEvidence {
    pub fn from_json(bytes: &[u8]) -> Result<Self, CustodyError> {
        let wire: CheckpointEvidenceWire = parse_bounded(bytes, CHECKPOINT_MAX_BYTES)?;
        if wire.witness_signatures.len() > MAX_WITNESSES {
            return Err(CustodyError::Malformed);
        }
        let evidence = Self {
            checkpoint: SignedCheckpoint {
                claims: CheckpointClaims {
                    schema_version: wire.checkpoint.claims.schema_version,
                    signature_domain: wire.checkpoint.claims.signature_domain,
                    campaign_digest_sha256: wire.checkpoint.claims.campaign_digest_sha256,
                    tree_size: wire.checkpoint.claims.tree_size,
                    root_sha256: wire.checkpoint.claims.root_sha256,
                    prior_checkpoint_sha256: wire.checkpoint.claims.prior_checkpoint_sha256,
                },
                signature_hex: wire.checkpoint.signature_hex,
            },
            witness_signatures: wire
                .witness_signatures
                .into_iter()
                .map(|signature| WitnessSignature {
                    witness_key_sha256: signature.witness_key_sha256,
                    signature_hex: signature.signature_hex,
                })
                .collect(),
        };
        canonical_round_trip(bytes, &evidence.to_json()?)?;
        Ok(evidence)
    }

    pub fn to_json(&self) -> Result<Vec<u8>, CustodyError> {
        serde_json::to_vec(&CheckpointEvidenceWire::from(self)).map_err(|_| CustodyError::Malformed)
    }

    pub fn tree_size(&self) -> u64 {
        self.checkpoint.claims.tree_size
    }

    fn checkpoint_digest(&self) -> Result<String, CustodyError> {
        Ok(sha256_hex(&self.checkpoint.to_json()?))
    }

    #[cfg(test)]
    pub fn conformance_drop_last_witness(&mut self) {
        self.witness_signatures.pop();
    }
}

impl SignedCheckpoint {
    fn claims_bytes(&self) -> Result<Vec<u8>, CustodyError> {
        serde_json::to_vec(&CheckpointClaimsWire::from(&self.claims))
            .map_err(|_| CustodyError::Malformed)
    }

    fn to_json(&self) -> Result<Vec<u8>, CustodyError> {
        serde_json::to_vec(&SignedCheckpointWire::from(self)).map_err(|_| CustodyError::Malformed)
    }
}

impl From<&CheckpointEvidence> for CheckpointEvidenceWire {
    fn from(value: &CheckpointEvidence) -> Self {
        Self {
            checkpoint: (&value.checkpoint).into(),
            witness_signatures: value
                .witness_signatures
                .iter()
                .map(WitnessSignatureWire::from)
                .collect(),
        }
    }
}

impl From<&SignedCheckpoint> for SignedCheckpointWire {
    fn from(value: &SignedCheckpoint) -> Self {
        Self {
            claims: (&value.claims).into(),
            signature_hex: value.signature_hex.clone(),
        }
    }
}

impl From<&CheckpointClaims> for CheckpointClaimsWire {
    fn from(value: &CheckpointClaims) -> Self {
        Self {
            schema_version: value.schema_version.clone(),
            signature_domain: value.signature_domain.clone(),
            campaign_digest_sha256: value.campaign_digest_sha256.clone(),
            tree_size: value.tree_size,
            root_sha256: value.root_sha256.clone(),
            prior_checkpoint_sha256: value.prior_checkpoint_sha256.clone(),
        }
    }
}

impl From<&WitnessSignature> for WitnessSignatureWire {
    fn from(value: &WitnessSignature) -> Self {
        Self {
            witness_key_sha256: value.witness_key_sha256.clone(),
            signature_hex: value.signature_hex.clone(),
        }
    }
}

/// Process-local view of the latest independently witnessed checkpoint.
///
/// Callers must initialize this from a trusted external checkpoint and retain/update it across
/// requests. A stale anchor supplied by every witness is outside this protocol's detectable view,
/// and so is custodian equivocation: two signed roots at the same tree size each look valid to a
/// tracker shown only one of them. Fork detection across observers relies on the witness quorum
/// refusing to double-sign — a property of the witness organizations, not of this type.
pub struct CheckpointTracker {
    campaign_digest_sha256: String,
    tree_size: u64,
    root_sha256: String,
    checkpoint_sha256: String,
}

impl CheckpointTracker {
    pub(crate) fn bootstrap(
        evidence: &CheckpointEvidence,
        campaign_digest_sha256: &str,
        policy: &TrustedCustodyPolicy,
    ) -> Result<Self, CustodyError> {
        verify_checkpoint_authentication(evidence, policy)?;
        let claims = &evidence.checkpoint.claims;
        if claims.campaign_digest_sha256 != campaign_digest_sha256
            || claims.tree_size != 0
            || claims.root_sha256 != genesis_root(campaign_digest_sha256)
            || claims.prior_checkpoint_sha256 != ZERO_DIGEST
        {
            return Err(CustodyError::CheckpointRefused);
        }
        Ok(Self {
            campaign_digest_sha256: campaign_digest_sha256.to_owned(),
            tree_size: 0,
            root_sha256: claims.root_sha256.clone(),
            checkpoint_sha256: evidence.checkpoint_digest()?,
        })
    }

    fn advance(
        &mut self,
        receipt: &CustodyReceipt,
        evidence: &CheckpointEvidence,
        policy: &TrustedCustodyPolicy,
    ) -> Result<(), CustodyError> {
        verify_checkpoint_authentication(evidence, policy)?;
        let claims = &evidence.checkpoint.claims;
        let next_size = self
            .tree_size
            .checked_add(1)
            .ok_or(CustodyError::CheckpointRefused)?;
        let expected_root = extend_root(&self.root_sha256, &receipt.digest_sha256()?);
        if claims.campaign_digest_sha256 != self.campaign_digest_sha256
            || claims.tree_size != next_size
            || claims.prior_checkpoint_sha256 != self.checkpoint_sha256
            || claims.root_sha256 != expected_root
        {
            return Err(CustodyError::CheckpointRefused);
        }
        self.tree_size = claims.tree_size;
        self.root_sha256 = claims.root_sha256.clone();
        self.checkpoint_sha256 = evidence.checkpoint_digest()?;
        Ok(())
    }

    /// Speculative verification view. Publication installs it only after the corresponding
    /// prepared payload has also finalized, so an unverified response cannot consume recovery
    /// progress in the caller's tracker.
    pub(crate) fn fork(&self) -> Self {
        Self {
            campaign_digest_sha256: self.campaign_digest_sha256.clone(),
            tree_size: self.tree_size,
            root_sha256: self.root_sha256.clone(),
            checkpoint_sha256: self.checkpoint_sha256.clone(),
        }
    }
}

/// Capability yielded only by a verified external claim receipt and witnessed log extension.
///
/// This type intentionally implements neither `Clone`, `Serialize`, nor `Deserialize`. Both the
/// signed wall-clock expiry and the locally captured monotonic deadline must remain live.
///
/// In-flight expiry policy: a live claim authorizes *starting* claimed seed generation, execution,
/// and calibration. Each of those seams samples a trusted clock and refuses once the claim has
/// expired. Work that has already entered a seam may run to completion; this crate does not
/// interrupt in-flight generation, runner execution, or calibration arithmetic. Boundary checks
/// cannot provide hard real-time cancellation. Historical committed-audit verification is not
/// live execution authority and remains valid after expiry.
pub struct VerifiedClaim {
    campaign_digest_sha256: String,
    approval_receipt_sha256: String,
    claim_receipt_sha256: String,
    claim_nonce_sha256: String,
    issued_at_unix_seconds: u64,
    expires_at_unix_seconds: u64,
    monotonic_deadline: Instant,
}

impl VerifiedClaim {
    pub fn campaign_digest_sha256(&self) -> &str {
        &self.campaign_digest_sha256
    }

    pub fn claim_receipt_sha256(&self) -> &str {
        &self.claim_receipt_sha256
    }

    #[allow(dead_code)]
    pub(crate) fn issued_at_unix_seconds(&self) -> u64 {
        self.issued_at_unix_seconds
    }

    #[allow(dead_code)]
    pub(crate) fn expires_at_unix_seconds(&self) -> u64 {
        self.expires_at_unix_seconds
    }

    pub fn ensure_live(&self, now_unix_seconds: u64) -> Result<(), CustodyError> {
        if now_unix_seconds >= self.expires_at_unix_seconds
            || Instant::now() >= self.monotonic_deadline
        {
            return Err(CustodyError::TimeRefused);
        }
        Ok(())
    }

    /// Recheck liveness against a fresh trusted clock sample before starting claimed work.
    #[allow(dead_code)]
    pub fn ensure_currently_live(&self) -> Result<(), CustodyError> {
        self.ensure_live(sample_trusted_unix_seconds()?)
    }
}

/// Sample the trusted wall clock used by live-claim seams.
///
/// Production reads the OS clock. Tests may install [`test_clock::FakeUnixClock`] so expiry can be
/// advanced without sleeping or running a held-out campaign.
#[allow(dead_code)]
pub(crate) fn sample_trusted_unix_seconds() -> Result<u64, CustodyError> {
    #[cfg(test)]
    if let Some(now) = test_clock::current() {
        return Ok(now);
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| CustodyError::TimeRefused)
}

#[cfg(test)]
#[allow(dead_code)]
pub(crate) mod test_clock {
    use std::cell::Cell;

    thread_local! {
        static NOW: Cell<Option<u64>> = const { Cell::new(None) };
    }

    /// Installs a fake unix clock for the current thread until dropped.
    pub(crate) struct FakeUnixClock {
        previous: Option<u64>,
    }

    impl FakeUnixClock {
        pub(crate) fn install(now: u64) -> Self {
            let previous = NOW.with(|cell| cell.replace(Some(now)));
            Self { previous }
        }

        pub(crate) fn set(&self, now: u64) {
            NOW.with(|cell| cell.set(Some(now)));
        }
    }

    impl Drop for FakeUnixClock {
        fn drop(&mut self) {
            NOW.with(|cell| cell.set(self.previous));
        }
    }

    pub(crate) fn current() -> Option<u64> {
        NOW.with(Cell::get)
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct VerifiedTerminal {
    pub state: CustodyState,
    pub receipt_sha256: String,
    pub envelope_sha256: Option<String>,
}

/// Historical authority for read-only audit of one already committed payload.
///
/// Unlike [`VerifiedClaim`], this object carries no liveness or execution capability. It proves
/// that a complete signed/witnessed chain committed one exact payload while its claim interval was
/// valid, and remains verifiable after that interval expires.
pub struct VerifiedAuditAuthority {
    campaign_digest_sha256: String,
    committed_payload_sha256: String,
    lineage: CampaignLineage,
    approval_receipt_sha256: String,
    claim_receipt_sha256: String,
    commit_receipt_sha256: String,
}

impl VerifiedAuditAuthority {
    pub fn campaign_digest_sha256(&self) -> &str {
        &self.campaign_digest_sha256
    }

    pub fn committed_payload_sha256(&self) -> &str {
        &self.committed_payload_sha256
    }

    pub fn lineage(&self) -> &CampaignLineage {
        &self.lineage
    }

    pub fn receipt_sha256s(&self) -> (&str, &str, &str) {
        (
            &self.approval_receipt_sha256,
            &self.claim_receipt_sha256,
            &self.commit_receipt_sha256,
        )
    }
}

/// Mint the process-local live-claim capability from signed custody evidence.
///
/// Single-use is not established here: the same signed bytes can mint another claim in this
/// process. Campaign-global uniqueness is the custodian's compare-and-set state machine — an
/// external deployment requirement this verification cannot create.
#[allow(dead_code)]
pub(crate) fn verify_claim(
    approval: &VerifiedApproval,
    receipt: &CustodyReceipt,
    checkpoint: &CheckpointEvidence,
    tracker: &mut CheckpointTracker,
    policy: &TrustedCustodyPolicy,
    now_unix_seconds: u64,
) -> Result<VerifiedClaim, CustodyError> {
    verify_receipt_signature(receipt, policy)?;
    let claims = &receipt.claims;
    if claims.schema_version != CUSTODY_RECEIPT_SCHEMA
        || claims.signature_domain != CUSTODY_SIGNATURE_DOMAIN
        || claims.campaign_digest_sha256 != approval.campaign_digest_sha256
        || claims.approval_receipt_sha256 != approval.approval_receipt_sha256
        || claims.sequence != 1
        || claims.state != CustodyState::Claimed
        || claims.prior_state_receipt_sha256 != ZERO_DIGEST
        || !is_lower_hex(&claims.claim_nonce_sha256, 64)
        || claims.envelope_sha256.is_some()
    {
        return Err(CustodyError::TransitionRefused);
    }
    let lifetime = claims
        .expires_at_unix_seconds
        .checked_sub(claims.issued_at_unix_seconds)
        .ok_or(CustodyError::TimeRefused)?;
    if lifetime == 0
        || lifetime > policy.max_claim_seconds
        || now_unix_seconds < claims.issued_at_unix_seconds
        || now_unix_seconds >= claims.expires_at_unix_seconds
    {
        return Err(CustodyError::TimeRefused);
    }
    tracker.advance(receipt, checkpoint, policy)?;
    let remaining = claims.expires_at_unix_seconds - now_unix_seconds;
    let monotonic_deadline = Instant::now()
        .checked_add(Duration::from_secs(remaining))
        .ok_or(CustodyError::TimeRefused)?;
    Ok(VerifiedClaim {
        campaign_digest_sha256: approval.campaign_digest_sha256.clone(),
        approval_receipt_sha256: approval.approval_receipt_sha256.clone(),
        claim_receipt_sha256: receipt.digest_sha256()?,
        claim_nonce_sha256: claims.claim_nonce_sha256.clone(),
        issued_at_unix_seconds: claims.issued_at_unix_seconds,
        expires_at_unix_seconds: claims.expires_at_unix_seconds,
        monotonic_deadline,
    })
}

pub fn verify_terminal(
    claim: VerifiedClaim,
    receipt: &CustodyReceipt,
    checkpoint: &CheckpointEvidence,
    tracker: &mut CheckpointTracker,
    policy: &TrustedCustodyPolicy,
    now_unix_seconds: u64,
) -> Result<VerifiedTerminal, CustodyError> {
    claim.ensure_live(now_unix_seconds)?;
    verify_receipt_signature(receipt, policy)?;
    let claims = &receipt.claims;
    let valid_envelope = match claims.state {
        CustodyState::Committed => claims
            .envelope_sha256
            .as_deref()
            .is_some_and(|digest| is_lower_hex(digest, 64)),
        CustodyState::Burned => claims.envelope_sha256.is_none(),
        CustodyState::Claimed => false,
    };
    if claims.schema_version != CUSTODY_RECEIPT_SCHEMA
        || claims.signature_domain != CUSTODY_SIGNATURE_DOMAIN
        || claims.campaign_digest_sha256 != claim.campaign_digest_sha256
        || claims.approval_receipt_sha256 != claim.approval_receipt_sha256
        || claims.sequence != 2
        || claims.prior_state_receipt_sha256 != claim.claim_receipt_sha256
        || claims.claim_nonce_sha256 != claim.claim_nonce_sha256
        || claims.issued_at_unix_seconds < claim.issued_at_unix_seconds
        || claims.issued_at_unix_seconds > now_unix_seconds
        || claims.expires_at_unix_seconds != claim.expires_at_unix_seconds
        || !valid_envelope
    {
        return Err(CustodyError::TransitionRefused);
    }
    tracker.advance(receipt, checkpoint, policy)?;
    Ok(VerifiedTerminal {
        state: claims.state,
        receipt_sha256: receipt.digest_sha256()?,
        envelope_sha256: claims.envelope_sha256.clone(),
    })
}

/// A signed custody receipt together with the witnessed checkpoint for that transition.
#[derive(Clone, Copy)]
pub struct CustodyTransition<'a> {
    pub receipt: &'a CustodyReceipt,
    pub checkpoint: &'a CheckpointEvidence,
}

/// Verify a complete committed history for post-session audit without creating a live claim.
///
/// Current wall time is deliberately irrelevant: the signed commit must have occurred inside the
/// signed claim interval, but a durable scientific artifact must remain auditable after expiry.
pub fn verify_committed_history(
    approval_receipt: &ApprovalReceipt,
    genesis_checkpoint: &CheckpointEvidence,
    claim: CustodyTransition<'_>,
    commit: CustodyTransition<'_>,
    policy: &TrustedCustodyPolicy,
) -> Result<VerifiedAuditAuthority, CustodyError> {
    let CustodyTransition {
        receipt: claim_receipt,
        checkpoint: claim_checkpoint,
    } = claim;
    let CustodyTransition {
        receipt: commit_receipt,
        checkpoint: commit_checkpoint,
    } = commit;
    let approval = policy.verify_approval(approval_receipt)?;
    let mut tracker = CheckpointTracker::bootstrap(
        genesis_checkpoint,
        approval.campaign_digest_sha256(),
        policy,
    )?;

    verify_receipt_signature(claim_receipt, policy)?;
    let claim = &claim_receipt.claims;
    let lifetime = claim
        .expires_at_unix_seconds
        .checked_sub(claim.issued_at_unix_seconds)
        .ok_or(CustodyError::TimeRefused)?;
    if claim.schema_version != CUSTODY_RECEIPT_SCHEMA
        || claim.signature_domain != CUSTODY_SIGNATURE_DOMAIN
        || claim.campaign_digest_sha256 != approval.campaign_digest_sha256
        || claim.approval_receipt_sha256 != approval.approval_receipt_sha256
        || claim.sequence != 1
        || claim.state != CustodyState::Claimed
        || claim.prior_state_receipt_sha256 != ZERO_DIGEST
        || !is_lower_hex(&claim.claim_nonce_sha256, 64)
        || claim.envelope_sha256.is_some()
        || lifetime == 0
        || lifetime > policy.max_claim_seconds
    {
        return Err(CustodyError::TransitionRefused);
    }
    tracker.advance(claim_receipt, claim_checkpoint, policy)?;

    verify_receipt_signature(commit_receipt, policy)?;
    let commit = &commit_receipt.claims;
    let committed_payload_sha256 = commit
        .envelope_sha256
        .as_deref()
        .filter(|digest| is_lower_hex(digest, 64))
        .ok_or(CustodyError::TransitionRefused)?;
    if commit.schema_version != CUSTODY_RECEIPT_SCHEMA
        || commit.signature_domain != CUSTODY_SIGNATURE_DOMAIN
        || commit.campaign_digest_sha256 != approval.campaign_digest_sha256
        || commit.approval_receipt_sha256 != approval.approval_receipt_sha256
        || commit.sequence != 2
        || commit.state != CustodyState::Committed
        || commit.prior_state_receipt_sha256 != claim_receipt.digest_sha256()?
        || commit.claim_nonce_sha256 != claim.claim_nonce_sha256
        || commit.issued_at_unix_seconds < claim.issued_at_unix_seconds
        || commit.issued_at_unix_seconds >= claim.expires_at_unix_seconds
        || commit.expires_at_unix_seconds != claim.expires_at_unix_seconds
    {
        return Err(CustodyError::TransitionRefused);
    }
    tracker.advance(commit_receipt, commit_checkpoint, policy)?;

    Ok(VerifiedAuditAuthority {
        campaign_digest_sha256: approval.campaign_digest_sha256,
        committed_payload_sha256: committed_payload_sha256.to_owned(),
        lineage: approval.lineage,
        approval_receipt_sha256: approval.approval_receipt_sha256,
        claim_receipt_sha256: claim_receipt.digest_sha256()?,
        commit_receipt_sha256: commit_receipt.digest_sha256()?,
    })
}

/// Recover a terminal commit after transport ambiguity while advancing a tracker that already
/// verified the claim transition. The complete history is independently reverified first.
#[allow(dead_code)]
pub fn verify_recovered_committed_history(
    approval_receipt: &ApprovalReceipt,
    genesis_checkpoint: &CheckpointEvidence,
    claim: CustodyTransition<'_>,
    commit: CustodyTransition<'_>,
    tracker: &mut CheckpointTracker,
    policy: &TrustedCustodyPolicy,
) -> Result<VerifiedAuditAuthority, CustodyError> {
    let authority =
        verify_committed_history(approval_receipt, genesis_checkpoint, claim, commit, policy)?;
    tracker.advance(commit.receipt, commit.checkpoint, policy)?;
    Ok(authority)
}

fn verify_receipt_signature(
    receipt: &CustodyReceipt,
    policy: &TrustedCustodyPolicy,
) -> Result<(), CustodyError> {
    verify_signature(
        &policy.custodian_key,
        CUSTODY_SIGNATURE_DOMAIN,
        &receipt.claims_bytes()?,
        &receipt.signature_hex,
    )
}

fn verify_checkpoint_authentication(
    evidence: &CheckpointEvidence,
    policy: &TrustedCustodyPolicy,
) -> Result<(), CustodyError> {
    let claims = &evidence.checkpoint.claims;
    if claims.schema_version != CHECKPOINT_SCHEMA
        || claims.signature_domain != CHECKPOINT_SIGNATURE_DOMAIN
        || !is_lower_hex(&claims.campaign_digest_sha256, 64)
        || !is_lower_hex(&claims.root_sha256, 64)
        || !is_lower_hex(&claims.prior_checkpoint_sha256, 64)
    {
        return Err(CustodyError::CheckpointRefused);
    }
    verify_signature(
        &policy.custodian_key,
        CHECKPOINT_SIGNATURE_DOMAIN,
        &evidence.checkpoint.claims_bytes()?,
        &evidence.checkpoint.signature_hex,
    )?;
    let checkpoint_digest = evidence.checkpoint_digest()?;
    let mut accepted = BTreeSet::new();
    for witness in &evidence.witness_signatures {
        if !accepted.insert(witness.witness_key_sha256.clone()) {
            return Err(CustodyError::WitnessQuorumRefused);
        }
        let Some(key) = policy
            .witness_keys
            .iter()
            .find(|key| sha256_hex(key.as_bytes()) == witness.witness_key_sha256)
        else {
            return Err(CustodyError::WitnessQuorumRefused);
        };
        verify_signature(
            key,
            WITNESS_SIGNATURE_DOMAIN,
            checkpoint_digest.as_bytes(),
            &witness.signature_hex,
        )
        .map_err(|_| CustodyError::WitnessQuorumRefused)?;
    }
    if accepted.len() < policy.witness_quorum {
        return Err(CustodyError::WitnessQuorumRefused);
    }
    Ok(())
}

fn parse_bounded<T: DeserializeOwned>(bytes: &[u8], max: usize) -> Result<T, CustodyError> {
    if bytes.len() > max {
        return Err(CustodyError::TooLarge);
    }
    preflight_custody_json(bytes)?;
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let value = T::deserialize(&mut deserializer).map_err(|_| CustodyError::Malformed)?;
    deserializer.end().map_err(|_| CustodyError::Malformed)?;
    Ok(value)
}

fn preflight_custody_json(bytes: &[u8]) -> Result<(), CustodyError> {
    const MAX_DEPTH: usize = 16;
    const MAX_ENTRIES: u8 = 16;
    const MAX_STRING_BYTES: usize = 8 * 1024;
    const MAX_SCALAR_BYTES: usize = 512;

    let mut delimiters = [0_u8; MAX_DEPTH];
    let mut entries = [0_u8; MAX_DEPTH];
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut string_len = 0usize;
    let mut scalar_len = 0usize;
    for &byte in bytes {
        if in_string {
            string_len = string_len.saturating_add(1);
            if string_len > MAX_STRING_BYTES {
                return Err(CustodyError::TooLarge);
            }
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
                string_len = 0;
            }
            continue;
        }
        match byte {
            b'"' => {
                in_string = true;
                scalar_len = 0;
            }
            b'[' | b'{' => {
                if depth == MAX_DEPTH {
                    return Err(CustodyError::TooLarge);
                }
                delimiters[depth] = byte;
                entries[depth] = 1;
                depth += 1;
                scalar_len = 0;
            }
            b']' | b'}' => {
                if depth == 0 {
                    return Err(CustodyError::Malformed);
                }
                let expected = if byte == b']' { b'[' } else { b'{' };
                depth -= 1;
                if delimiters[depth] != expected {
                    return Err(CustodyError::Malformed);
                }
                scalar_len = 0;
            }
            b',' => {
                if depth == 0 {
                    return Err(CustodyError::Malformed);
                }
                let index = depth - 1;
                entries[index] = entries[index].saturating_add(1);
                if entries[index] > MAX_ENTRIES {
                    return Err(CustodyError::TooLarge);
                }
                scalar_len = 0;
            }
            b':' | b' ' | b'\n' | b'\r' | b'\t' => scalar_len = 0,
            _ => {
                scalar_len = scalar_len.saturating_add(1);
                if scalar_len > MAX_SCALAR_BYTES {
                    return Err(CustodyError::TooLarge);
                }
            }
        }
    }
    if in_string || depth != 0 {
        return Err(CustodyError::Malformed);
    }
    Ok(())
}

fn canonical_round_trip(input: &[u8], canonical: &[u8]) -> Result<(), CustodyError> {
    (input == canonical)
        .then_some(())
        .ok_or(CustodyError::Malformed)
}

#[allow(dead_code)]
fn parse_key(value: &str) -> Result<VerifyingKey, CustodyError> {
    let bytes = decode_array::<32>(value).ok_or(CustodyError::InvalidPolicy)?;
    VerifyingKey::from_bytes(&bytes).map_err(|_| CustodyError::InvalidPolicy)
}

fn verify_signature(
    key: &VerifyingKey,
    domain: &str,
    payload: &[u8],
    signature_hex: &str,
) -> Result<(), CustodyError> {
    let bytes = decode_array::<64>(signature_hex).ok_or(CustodyError::SignatureRefused)?;
    let signature = Signature::from_bytes(&bytes);
    key.verify_strict(&signature_message(domain, payload), &signature)
        .map_err(|_| CustodyError::SignatureRefused)
}

fn signature_message(domain: &str, payload: &[u8]) -> Vec<u8> {
    let mut message = Vec::with_capacity(domain.len() + 1 + payload.len());
    message.extend_from_slice(domain.as_bytes());
    message.push(0);
    message.extend_from_slice(payload);
    message
}

#[allow(dead_code)]
fn witness_policy_digest(keys: &[VerifyingKey], quorum: usize) -> String {
    let mut key_ids = keys
        .iter()
        .map(|key| sha256_hex(key.as_bytes()))
        .collect::<Vec<_>>();
    key_ids.sort();
    let canonical = serde_json::to_vec(&(quorum, key_ids)).expect("bounded tuple serializes");
    sha256_hex(&canonical)
}

fn genesis_root(campaign_digest: &str) -> String {
    sha256_hex(format!("ratahq/standing-successor/v6/log-genesis\0{campaign_digest}").as_bytes())
}

fn extend_root(previous_root: &str, receipt_digest: &str) -> String {
    sha256_hex(
        format!("ratahq/standing-successor/v6/log-extension\0{previous_root}\0{receipt_digest}")
            .as_bytes(),
    )
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn decode_array<const N: usize>(value: &str) -> Option<[u8; N]> {
    if !is_lower_hex(value, N * 2) {
        return None;
    }
    let mut bytes = [0u8; N];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        bytes[index] = (hex_nibble(pair[0])? << 4) | hex_nibble(pair[1])?;
    }
    Some(bytes)
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn is_lower_hex(value: &str, expected_length: usize) -> bool {
    value.len() == expected_length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
pub mod conformance {
    use std::collections::BTreeMap;

    use ed25519_dalek::{Signer, SigningKey};

    use super::*;

    #[derive(Clone)]
    struct CampaignRecord {
        terminal: Option<(
            CustodyState,
            Option<String>,
            CustodyReceipt,
            CheckpointEvidence,
        )>,
        claim: CustodyReceipt,
        checkpoint: CheckpointEvidence,
    }

    /// Deterministic test-only authority set and append-only conformance custodian.
    pub struct ConformanceCustodian {
        approver: SigningKey,
        custodian: SigningKey,
        witnesses: Vec<SigningKey>,
        records: BTreeMap<String, CampaignRecord>,
    }

    impl Default for ConformanceCustodian {
        fn default() -> Self {
            Self::new()
        }
    }

    impl ConformanceCustodian {
        pub fn new() -> Self {
            Self {
                approver: SigningKey::from_bytes(&[11; 32]),
                custodian: SigningKey::from_bytes(&[22; 32]),
                witnesses: vec![
                    SigningKey::from_bytes(&[33; 32]),
                    SigningKey::from_bytes(&[44; 32]),
                    SigningKey::from_bytes(&[55; 32]),
                ],
                records: BTreeMap::new(),
            }
        }

        pub fn lineage(&self) -> CampaignLineage {
            let witness_keys = self
                .witnesses
                .iter()
                .map(|key| key.verifying_key())
                .collect::<Vec<_>>();
            CampaignLineage::new(
                &"1".repeat(64),
                &"2".repeat(40),
                &"3".repeat(40),
                &"4".repeat(64),
                &"5".repeat(64),
                &"6".repeat(64),
                &"8".repeat(64),
                &"7".repeat(64),
                &sha256_hex(self.approver.verifying_key().as_bytes()),
                &sha256_hex(self.custodian.verifying_key().as_bytes()),
                &witness_policy_digest(&witness_keys, 2),
            )
            .expect("fixed lineage is valid")
        }

        /// A lineage whose scientific identities are caller-supplied while the key digests stay
        /// bound to this conformance authority set.
        #[allow(dead_code)]
        #[allow(clippy::too_many_arguments)]
        pub fn lineage_with_science(
            &self,
            preregistration_fixture_sha256: &str,
            frozen_implementation_commit: &str,
            review_target_commit: &str,
            tracked_review_report_sha256: &str,
            canonical_heldout_cell_set_sha256: &str,
            seed_commitment_sha256: &str,
            match_seed_commitment_manifest_sha256: &str,
            interpretation_manifest_sha256: &str,
        ) -> CampaignLineage {
            let witness_keys = self
                .witnesses
                .iter()
                .map(|key| key.verifying_key())
                .collect::<Vec<_>>();
            CampaignLineage::new(
                preregistration_fixture_sha256,
                frozen_implementation_commit,
                review_target_commit,
                tracked_review_report_sha256,
                canonical_heldout_cell_set_sha256,
                seed_commitment_sha256,
                match_seed_commitment_manifest_sha256,
                interpretation_manifest_sha256,
                &sha256_hex(self.approver.verifying_key().as_bytes()),
                &sha256_hex(self.custodian.verifying_key().as_bytes()),
                &witness_policy_digest(&witness_keys, 2),
            )
            .expect("conformance lineage is valid")
        }

        pub fn policy(&self, lineage: CampaignLineage) -> TrustedCustodyPolicy {
            let witness_hex = self
                .witnesses
                .iter()
                .map(|key| hex(key.verifying_key().as_bytes()))
                .collect::<Vec<_>>();
            // Conformance claims must stay live for a complete synthetic campaign execution on a
            // loaded machine; `VerifiedClaim` also pins a real monotonic deadline from this window.
            // Expiry cases advance the fake clock past the whole hour instead of waiting it out.
            TrustedCustodyPolicy::new(
                &hex(self.approver.verifying_key().as_bytes()),
                &hex(self.custodian.verifying_key().as_bytes()),
                &witness_hex,
                2,
                lineage,
                3_600,
            )
            .expect("fixed policy is valid")
        }

        pub fn approval(&self, lineage: CampaignLineage) -> ApprovalReceipt {
            self.approval_with_disposition(lineage, "APPROVE", 0, 0)
        }

        pub fn approval_with_disposition(
            &self,
            lineage: CampaignLineage,
            verdict: &str,
            blockers: u32,
            majors: u32,
        ) -> ApprovalReceipt {
            let claims = ApprovalClaims {
                schema_version: APPROVAL_SCHEMA.to_owned(),
                signature_domain: APPROVAL_SIGNATURE_DOMAIN.to_owned(),
                lineage,
                verdict: verdict.to_owned(),
                unresolved_blockers: blockers,
                unresolved_majors: majors,
            };
            let bytes = serde_json::to_vec(&ApprovalClaimsWire::from(&claims)).unwrap();
            ApprovalReceipt {
                claims,
                signature_hex: hex(&self
                    .approver
                    .sign(&signature_message(APPROVAL_SIGNATURE_DOMAIN, &bytes))
                    .to_bytes()),
            }
        }

        pub fn genesis(&self, campaign_digest: &str) -> CheckpointEvidence {
            self.checkpoint(
                campaign_digest,
                0,
                &genesis_root(campaign_digest),
                ZERO_DIGEST,
            )
        }

        pub fn claim(
            &mut self,
            approval: &VerifiedApproval,
            nonce_sha256: &str,
            issued_at: u64,
            expires_at: u64,
        ) -> Result<(CustodyReceipt, CheckpointEvidence), CustodyError> {
            if self.records.contains_key(approval.campaign_digest_sha256()) {
                return Err(CustodyError::AlreadyClaimed);
            }
            let receipt = self.receipt(CustodyReceiptClaims {
                schema_version: CUSTODY_RECEIPT_SCHEMA.to_owned(),
                signature_domain: CUSTODY_SIGNATURE_DOMAIN.to_owned(),
                campaign_digest_sha256: approval.campaign_digest_sha256.clone(),
                approval_receipt_sha256: approval.approval_receipt_sha256.clone(),
                sequence: 1,
                state: CustodyState::Claimed,
                prior_state_receipt_sha256: ZERO_DIGEST.to_owned(),
                claim_nonce_sha256: nonce_sha256.to_owned(),
                envelope_sha256: None,
                issued_at_unix_seconds: issued_at,
                expires_at_unix_seconds: expires_at,
            });
            let genesis = self.genesis(approval.campaign_digest_sha256());
            let checkpoint = self.checkpoint(
                approval.campaign_digest_sha256(),
                1,
                &extend_root(
                    &genesis.checkpoint.claims.root_sha256,
                    &receipt.digest_sha256()?,
                ),
                &genesis.checkpoint_digest()?,
            );
            self.records.insert(
                approval.campaign_digest_sha256.clone(),
                CampaignRecord {
                    terminal: None,
                    claim: receipt.clone(),
                    checkpoint: checkpoint.clone(),
                },
            );
            Ok((receipt, checkpoint))
        }

        pub fn commit(
            &mut self,
            campaign_digest: &str,
            envelope_sha256: &str,
            now: u64,
        ) -> Result<(CustodyReceipt, CheckpointEvidence), CustodyError> {
            self.terminal(
                campaign_digest,
                CustodyState::Committed,
                Some(envelope_sha256),
                now,
                true,
            )
        }

        /// Signs a commit receipt at `now` even when that instant is at or after claim expiry.
        ///
        /// Production custodians must not issue this; tests use it to prove late-issued receipts
        /// still refuse historical verification.
        #[allow(dead_code)]
        pub fn commit_issued_at_unchecked(
            &mut self,
            campaign_digest: &str,
            envelope_sha256: &str,
            now: u64,
        ) -> Result<(CustodyReceipt, CheckpointEvidence), CustodyError> {
            self.terminal(
                campaign_digest,
                CustodyState::Committed,
                Some(envelope_sha256),
                now,
                false,
            )
        }

        pub fn burn(
            &mut self,
            campaign_digest: &str,
            now: u64,
        ) -> Result<(CustodyReceipt, CheckpointEvidence), CustodyError> {
            self.terminal(campaign_digest, CustodyState::Burned, None, now, true)
        }

        fn terminal(
            &mut self,
            campaign_digest: &str,
            state: CustodyState,
            envelope: Option<&str>,
            now: u64,
            enforce_claim_liveness: bool,
        ) -> Result<(CustodyReceipt, CheckpointEvidence), CustodyError> {
            let record = self
                .records
                .get(campaign_digest)
                .ok_or(CustodyError::TransitionRefused)?;
            if let Some((existing_state, existing_envelope, receipt, checkpoint)) = &record.terminal
            {
                if *existing_state == state && existing_envelope.as_deref() == envelope {
                    return Ok((receipt.clone(), checkpoint.clone()));
                }
                return Err(CustodyError::RecoveryConflict);
            }
            let claim = record.claim.clone();
            let prior_checkpoint = record.checkpoint.clone();
            if enforce_claim_liveness && now >= claim.claims.expires_at_unix_seconds {
                return Err(CustodyError::TimeRefused);
            }
            let receipt = self.receipt(CustodyReceiptClaims {
                schema_version: CUSTODY_RECEIPT_SCHEMA.to_owned(),
                signature_domain: CUSTODY_SIGNATURE_DOMAIN.to_owned(),
                campaign_digest_sha256: campaign_digest.to_owned(),
                approval_receipt_sha256: claim.claims.approval_receipt_sha256.clone(),
                sequence: 2,
                state,
                prior_state_receipt_sha256: claim.digest_sha256()?,
                claim_nonce_sha256: claim.claims.claim_nonce_sha256.clone(),
                envelope_sha256: envelope.map(str::to_owned),
                issued_at_unix_seconds: now,
                expires_at_unix_seconds: claim.claims.expires_at_unix_seconds,
            });
            let checkpoint = self.checkpoint(
                campaign_digest,
                2,
                &extend_root(
                    &prior_checkpoint.checkpoint.claims.root_sha256,
                    &receipt.digest_sha256()?,
                ),
                &prior_checkpoint.checkpoint_digest()?,
            );
            let record = self.records.get_mut(campaign_digest).unwrap();
            record.terminal = Some((
                state,
                envelope.map(str::to_owned),
                receipt.clone(),
                checkpoint.clone(),
            ));
            Ok((receipt, checkpoint))
        }

        fn receipt(&self, claims: CustodyReceiptClaims) -> CustodyReceipt {
            let bytes = serde_json::to_vec(&CustodyReceiptClaimsWire::from(&claims)).unwrap();
            CustodyReceipt {
                claims,
                signature_hex: hex(&self
                    .custodian
                    .sign(&signature_message(CUSTODY_SIGNATURE_DOMAIN, &bytes))
                    .to_bytes()),
            }
        }

        fn checkpoint(
            &self,
            campaign_digest: &str,
            tree_size: u64,
            root: &str,
            prior_checkpoint: &str,
        ) -> CheckpointEvidence {
            let claims = CheckpointClaims {
                schema_version: CHECKPOINT_SCHEMA.to_owned(),
                signature_domain: CHECKPOINT_SIGNATURE_DOMAIN.to_owned(),
                campaign_digest_sha256: campaign_digest.to_owned(),
                tree_size,
                root_sha256: root.to_owned(),
                prior_checkpoint_sha256: prior_checkpoint.to_owned(),
            };
            let bytes = serde_json::to_vec(&CheckpointClaimsWire::from(&claims)).unwrap();
            let checkpoint = SignedCheckpoint {
                claims,
                signature_hex: hex(&self
                    .custodian
                    .sign(&signature_message(CHECKPOINT_SIGNATURE_DOMAIN, &bytes))
                    .to_bytes()),
            };
            let digest = sha256_hex(&checkpoint.to_json().unwrap());
            let witness_signatures = self
                .witnesses
                .iter()
                .take(2)
                .map(|key| WitnessSignature {
                    witness_key_sha256: sha256_hex(key.verifying_key().as_bytes()),
                    signature_hex: hex(&key
                        .sign(&signature_message(
                            WITNESS_SIGNATURE_DOMAIN,
                            digest.as_bytes(),
                        ))
                        .to_bytes()),
                })
                .collect();
            CheckpointEvidence {
                checkpoint,
                witness_signatures,
            }
        }
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

/// Golden custody vectors for external implementers.
///
/// The checked-in fixture is regenerated here from the deterministic conformance authority set and
/// compared byte-for-byte, so an implementation in any language can reproduce the exact receipt,
/// checkpoint and digest bytes. Every key in it is published test material: the vectors grant no
/// approval, custody, execution or production authority to anyone.
#[cfg(test)]
mod conformance_vectors {
    use ed25519_dalek::SigningKey;

    use super::conformance::ConformanceCustodian;
    use super::*;

    const FIXTURE: &[u8] =
        include_bytes!("../fixtures/standing-successor-v6-conformance-vectors.json");

    const APPROVER_SEED: [u8; 32] = [11; 32];
    const CUSTODIAN_SEED: [u8; 32] = [22; 32];
    const WITNESS_SEEDS: [[u8; 32]; 3] = [[33; 32], [44; 32], [55; 32]];
    const WITNESS_QUORUM: usize = 2;
    const MAX_CLAIM_SECONDS: u64 = 600;
    const CLAIM_ISSUED_AT: u64 = 1_000;
    const CLAIM_EXPIRES_AT: u64 = 1_300;
    const COMMIT_ISSUED_AT: u64 = 1_100;

    #[derive(Serialize)]
    struct ConformanceVectors {
        _comment: Vec<&'static str>,
        schema_version: &'static str,
        protocol: Protocol,
        test_only_keys: TestOnlyKeys,
        campaign: Campaign,
        artifacts: Artifacts,
        digests: Digests,
    }

    #[derive(Serialize)]
    struct Protocol {
        approval_schema: &'static str,
        approval_signature_domain: &'static str,
        custody_receipt_schema: &'static str,
        custody_signature_domain: &'static str,
        checkpoint_schema: &'static str,
        checkpoint_signature_domain: &'static str,
        witness_signature_domain: &'static str,
        canonical_encoding: &'static str,
        signature_message_rule: &'static str,
        witness_signature_message_rule: &'static str,
        campaign_digest_rule: &'static str,
        genesis_root_rule: &'static str,
        extension_root_rule: &'static str,
        checkpoint_chaining_digest_rule: &'static str,
        state_machine: &'static str,
    }

    #[derive(Serialize)]
    struct TestOnlyKeys {
        authority_note: &'static str,
        approver_ed25519_seed_hex: String,
        approver_ed25519_public_key_hex: String,
        custodian_ed25519_seed_hex: String,
        custodian_ed25519_public_key_hex: String,
        witness_ed25519_seeds_hex: Vec<String>,
        witness_ed25519_public_keys_hex: Vec<String>,
        witness_quorum: usize,
        cosigning_witness_public_keys_hex: Vec<String>,
    }

    #[derive(Serialize)]
    struct Campaign {
        lineage: CampaignLineage,
        campaign_digest_sha256: String,
        max_claim_seconds: u64,
        claim_nonce_sha256: String,
        claim_issued_at_unix_seconds: u64,
        claim_expires_at_unix_seconds: u64,
        commit_issued_at_unix_seconds: u64,
        committed_envelope_sha256: String,
        terminal_state: &'static str,
    }

    #[derive(Serialize)]
    struct Artifacts {
        approval_receipt_json: String,
        genesis_checkpoint_json: String,
        claim_receipt_json: String,
        claim_checkpoint_json: String,
        commit_receipt_json: String,
        commit_checkpoint_json: String,
    }

    #[derive(Serialize)]
    struct Digests {
        campaign_digest_sha256: String,
        approval_receipt_sha256: String,
        genesis_checkpoint_evidence_sha256: String,
        genesis_signed_checkpoint_sha256: String,
        claim_receipt_sha256: String,
        claim_checkpoint_evidence_sha256: String,
        claim_signed_checkpoint_sha256: String,
        commit_receipt_sha256: String,
        commit_checkpoint_evidence_sha256: String,
        commit_signed_checkpoint_sha256: String,
    }

    fn hex_of(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn public_key_hex(seed: &[u8; 32]) -> String {
        hex_of(SigningKey::from_bytes(seed).verifying_key().as_bytes())
    }

    fn utf8(bytes: Vec<u8>) -> String {
        String::from_utf8(bytes).expect("canonical custody JSON is UTF-8")
    }

    /// Rebuild every golden artifact from the fixed conformance authority set.
    fn regenerate() -> Vec<u8> {
        let mut custodian = ConformanceCustodian::new();
        let lineage = custodian.lineage();
        let policy = custodian.policy(lineage.clone());
        let approval_receipt = custodian.approval(lineage.clone());
        let approval = policy
            .verify_approval(&approval_receipt)
            .expect("conformance approval verifies");
        let campaign_digest = approval.campaign_digest_sha256().to_owned();
        let claim_nonce = "a".repeat(64);
        let envelope_digest = "b".repeat(64);

        let genesis = custodian.genesis(&campaign_digest);
        let (claim_receipt, claim_checkpoint) = custodian
            .claim(&approval, &claim_nonce, CLAIM_ISSUED_AT, CLAIM_EXPIRES_AT)
            .expect("conformance claim succeeds");
        let (commit_receipt, commit_checkpoint) = custodian
            .commit(&campaign_digest, &envelope_digest, COMMIT_ISSUED_AT)
            .expect("conformance commit succeeds");

        // The published vectors must themselves satisfy the offline verifier.
        let authority = verify_committed_history(
            &approval_receipt,
            &genesis,
            CustodyTransition {
                receipt: &claim_receipt,
                checkpoint: &claim_checkpoint,
            },
            CustodyTransition {
                receipt: &commit_receipt,
                checkpoint: &commit_checkpoint,
            },
            &policy,
        )
        .expect("conformance history verifies");
        assert_eq!(authority.campaign_digest_sha256(), campaign_digest);
        assert_eq!(authority.committed_payload_sha256(), envelope_digest);

        let approval_json = approval_receipt.to_json().expect("approval serializes");
        let genesis_json = genesis.to_json().expect("genesis serializes");
        let claim_receipt_json = claim_receipt.to_json().expect("claim receipt serializes");
        let claim_checkpoint_json = claim_checkpoint
            .to_json()
            .expect("claim checkpoint serializes");
        let commit_receipt_json = commit_receipt.to_json().expect("commit receipt serializes");
        let commit_checkpoint_json = commit_checkpoint
            .to_json()
            .expect("commit checkpoint serializes");

        let vectors = ConformanceVectors {
            _comment: vec![
                "Golden conformance vectors for the RataHQ standing successor v6 custody protocol.",
                "Every private key below is published deterministic test material. This file is not \
                 an approval, a custody authority, an execution authorization or a production \
                 credential, and it cannot be read as granting any of them.",
                "The campaign is synthetic: its lineage digests are fixed repeated-nibble values, \
                 not real preregistration, review, cell-set, seed or manifest identities.",
                "An external implementer regenerates these artifacts from the listed seeds and \
                 campaign parameters and compares byte-for-byte and digest-for-digest.",
                "Regenerated and byte-compared by the unit test \
                 successor_v6_custody::conformance_vectors::conformance_vectors_fixture_is_byte_exact.",
            ],
            schema_version: "ratahq.standing-successor-v6.conformance-vectors.v1",
            protocol: Protocol {
                approval_schema: APPROVAL_SCHEMA,
                approval_signature_domain: APPROVAL_SIGNATURE_DOMAIN,
                custody_receipt_schema: CUSTODY_RECEIPT_SCHEMA,
                custody_signature_domain: CUSTODY_SIGNATURE_DOMAIN,
                checkpoint_schema: CHECKPOINT_SCHEMA,
                checkpoint_signature_domain: CHECKPOINT_SIGNATURE_DOMAIN,
                witness_signature_domain: WITNESS_SIGNATURE_DOMAIN,
                canonical_encoding: "serde_json::to_vec of the declared wire struct: minified UTF-8 \
                                     JSON with fields in declaration order; a parse-equivalent but \
                                     byte-different encoding is refused",
                signature_message_rule: "ed25519 over signature_domain_ascii || 0x00 || \
                                         canonical_claims_json_bytes",
                witness_signature_message_rule: "ed25519 over \
                                                 \"ratahq/standing-successor/v6/checkpoint-witness\" \
                                                 || 0x00 || signed_checkpoint_sha256_lowercase_hex_ascii",
                campaign_digest_rule: "sha256 of the canonical approval claims bytes",
                genesis_root_rule: "sha256 of \
                                    \"ratahq/standing-successor/v6/log-genesis\\0<campaign_digest_hex>\"",
                extension_root_rule: "sha256 of \
                                      \"ratahq/standing-successor/v6/log-extension\\0<previous_root_hex>\\0<receipt_digest_hex>\"",
                checkpoint_chaining_digest_rule: "sha256 of the canonical signed-checkpoint JSON \
                                                  object only, excluding the witness signature array",
                state_machine: "open -> claimed (sequence 1) -> committed or burned (sequence 2); \
                                one campaign digest admits exactly one claim and exactly one \
                                terminal transition",
            },
            test_only_keys: TestOnlyKeys {
                authority_note: "test-only key material; no organization, service or authority is \
                                 represented by these keys",
                approver_ed25519_seed_hex: hex_of(&APPROVER_SEED),
                approver_ed25519_public_key_hex: public_key_hex(&APPROVER_SEED),
                custodian_ed25519_seed_hex: hex_of(&CUSTODIAN_SEED),
                custodian_ed25519_public_key_hex: public_key_hex(&CUSTODIAN_SEED),
                witness_ed25519_seeds_hex: WITNESS_SEEDS.iter().map(|seed| hex_of(seed)).collect(),
                witness_ed25519_public_keys_hex: WITNESS_SEEDS.iter().map(public_key_hex).collect(),
                witness_quorum: WITNESS_QUORUM,
                cosigning_witness_public_keys_hex: WITNESS_SEEDS
                    .iter()
                    .take(WITNESS_QUORUM)
                    .map(public_key_hex)
                    .collect(),
            },
            campaign: Campaign {
                lineage,
                campaign_digest_sha256: campaign_digest.clone(),
                max_claim_seconds: MAX_CLAIM_SECONDS,
                claim_nonce_sha256: claim_nonce,
                claim_issued_at_unix_seconds: CLAIM_ISSUED_AT,
                claim_expires_at_unix_seconds: CLAIM_EXPIRES_AT,
                commit_issued_at_unix_seconds: COMMIT_ISSUED_AT,
                committed_envelope_sha256: envelope_digest,
                terminal_state: "COMMITTED",
            },
            digests: Digests {
                campaign_digest_sha256: campaign_digest,
                approval_receipt_sha256: sha256_hex(&approval_json),
                genesis_checkpoint_evidence_sha256: sha256_hex(&genesis_json),
                genesis_signed_checkpoint_sha256: genesis
                    .checkpoint_digest()
                    .expect("genesis checkpoint digest"),
                claim_receipt_sha256: sha256_hex(&claim_receipt_json),
                claim_checkpoint_evidence_sha256: sha256_hex(&claim_checkpoint_json),
                claim_signed_checkpoint_sha256: claim_checkpoint
                    .checkpoint_digest()
                    .expect("claim checkpoint digest"),
                commit_receipt_sha256: sha256_hex(&commit_receipt_json),
                commit_checkpoint_evidence_sha256: sha256_hex(&commit_checkpoint_json),
                commit_signed_checkpoint_sha256: commit_checkpoint
                    .checkpoint_digest()
                    .expect("commit checkpoint digest"),
            },
            artifacts: Artifacts {
                approval_receipt_json: utf8(approval_json),
                genesis_checkpoint_json: utf8(genesis_json),
                claim_receipt_json: utf8(claim_receipt_json),
                claim_checkpoint_json: utf8(claim_checkpoint_json),
                commit_receipt_json: utf8(commit_receipt_json),
                commit_checkpoint_json: utf8(commit_checkpoint_json),
            },
        };
        let mut bytes = serde_json::to_vec_pretty(&vectors).expect("vectors serialize");
        bytes.push(b'\n');
        bytes
    }

    #[test]
    fn conformance_vectors_fixture_is_byte_exact() {
        assert_eq!(
            regenerate().as_slice(),
            FIXTURE,
            "regenerated conformance vectors diverged from the checked-in fixture"
        );

        // The checked-in bytes must themselves reverify through the public offline verifier.
        let value: serde_json::Value =
            serde_json::from_slice(FIXTURE).expect("fixture is valid JSON");
        let artifact = |name: &str| {
            value["artifacts"][name]
                .as_str()
                .expect("artifact is a JSON string")
                .as_bytes()
                .to_vec()
        };
        let digest = |name: &str| {
            value["digests"][name]
                .as_str()
                .expect("digest is a JSON string")
                .to_owned()
        };

        let approval_json = artifact("approval_receipt_json");
        let genesis_json = artifact("genesis_checkpoint_json");
        let claim_receipt_json = artifact("claim_receipt_json");
        let claim_checkpoint_json = artifact("claim_checkpoint_json");
        let commit_receipt_json = artifact("commit_receipt_json");
        let commit_checkpoint_json = artifact("commit_checkpoint_json");

        for (bytes, name) in [
            (&approval_json, "approval_receipt_sha256"),
            (&genesis_json, "genesis_checkpoint_evidence_sha256"),
            (&claim_receipt_json, "claim_receipt_sha256"),
            (&claim_checkpoint_json, "claim_checkpoint_evidence_sha256"),
            (&commit_receipt_json, "commit_receipt_sha256"),
            (&commit_checkpoint_json, "commit_checkpoint_evidence_sha256"),
        ] {
            assert_eq!(
                sha256_hex(bytes),
                digest(name),
                "digest mismatch for {name}"
            );
        }

        let custodian = ConformanceCustodian::new();
        let policy = custodian.policy(custodian.lineage());
        let authority = verify_committed_history(
            &ApprovalReceipt::from_json(&approval_json).expect("approval parses"),
            &CheckpointEvidence::from_json(&genesis_json).expect("genesis parses"),
            CustodyTransition {
                receipt: &CustodyReceipt::from_json(&claim_receipt_json)
                    .expect("claim receipt parses"),
                checkpoint: &CheckpointEvidence::from_json(&claim_checkpoint_json)
                    .expect("claim checkpoint parses"),
            },
            CustodyTransition {
                receipt: &CustodyReceipt::from_json(&commit_receipt_json)
                    .expect("commit receipt parses"),
                checkpoint: &CheckpointEvidence::from_json(&commit_checkpoint_json)
                    .expect("commit checkpoint parses"),
            },
            &policy,
        )
        .expect("checked-in vectors verify offline");
        assert_eq!(
            authority.campaign_digest_sha256(),
            digest("campaign_digest_sha256")
        );
        assert_eq!(authority.committed_payload_sha256(), "b".repeat(64));
        let (approval_sha256, claim_sha256, commit_sha256) = authority.receipt_sha256s();
        assert_eq!(approval_sha256, digest("approval_receipt_sha256"));
        assert_eq!(claim_sha256, digest("claim_receipt_sha256"));
        assert_eq!(commit_sha256, digest("commit_receipt_sha256"));
    }
}
