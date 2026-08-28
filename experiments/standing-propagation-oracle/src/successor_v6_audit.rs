//! Bounded, self-contained wire package for prospective v6 offline audit.
//!
//! Parsing this package never grants a run capability. Custody verification reconstructs only a
//! historical, read-only authority from the embedded signed receipts and witnessed checkpoints.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    successor_runner::{ExecutedCellBundle, RunnerBinding, SuccessorReport},
    successor_v6_custody::{
        ApprovalReceipt, CheckpointEvidence, CustodyReceipt, TrustedCustodyPolicy,
        VerifiedAuditAuthority, verify_committed_history,
    },
    successor_v6_interpretation::{
        FROZEN_INTERPRETATION_MANIFEST_SHA256, INTERPRETATION_MANIFEST_MAX_BYTES,
        verify_frozen_manifest_bytes,
    },
    successor_world::{
        CanonicalMechanismView, ControlIdentity, EvaluatorControlShell, ImplementationIdentity,
        SplitIdentity,
    },
};

pub const V6_AUDIT_ENVELOPE_SCHEMA: &str = "ratahq.standing-successor-audit-envelope.v6";
pub const V6_AUDIT_ENVELOPE_MAX_BYTES: usize = 64 * 1024 * 1024;
pub const V6_AUDIT_MAX_DEPTH: usize = 64;
pub const V6_AUDIT_MAX_STRING_BYTES: usize = 2 * 1024 * 1024;
pub const V6_AUDIT_MAX_CONTAINER_ENTRIES: usize = 25_000;
pub const V6_AUDIT_MAX_SCALAR_BYTES: usize = 512;
pub const V6_AUDIT_MAX_STRUCTURAL_TOKENS: usize = 1_000_000;
pub const V6_RECEIPT_MAX_BYTES: usize = 64 * 1024;
pub const V6_CHECKPOINT_MAX_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct AuditLineage {
    reviewed_commit: String,
    review_report_sha256: String,
    preregistration_fixture_sha256: String,
    frozen_implementation_commit: String,
    canonical_heldout_cell_set_sha256: String,
    seed_commitment_sha256: String,
    interpretation_manifest_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct AuditPayload {
    campaign_sha256: String,
    lineage: AuditLineage,
    signed_approval_receipt_json: String,
    genesis_checkpoint_json: String,
    signed_claim_receipt_json: String,
    claim_checkpoint_json: String,
    interpretation_manifest_json: String,
    training_bundles: Vec<ExecutedCellBundle>,
    heldout_bundles: Vec<ExecutedCellBundle>,
    report: SuccessorReport,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct CommitProof {
    signed_commit_receipt_json: String,
    commit_checkpoint_json: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct WireAuditEnvelope {
    schema_version: String,
    payload: AuditPayload,
    committed_payload_sha256: String,
    commit_proof: CommitProof,
    canonical_envelope_sha256: String,
}

/// Parsed audit evidence. Its fields remain private so callers cannot construct or mutate a
/// superficially valid package and bypass the bounded parser.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct V6AuditEnvelope(WireAuditEnvelope);

impl V6AuditEnvelope {
    pub fn parse_bounded(bytes: &[u8]) -> Result<Self, OracleError> {
        preflight_json(bytes)?;
        let mut deserializer = serde_json::Deserializer::from_slice(bytes);
        let wire = WireAuditEnvelope::deserialize(&mut deserializer)
            .map_err(|_| invalid("v6 audit envelope failed strict decoding"))?;
        deserializer
            .end()
            .map_err(|_| invalid("v6 audit envelope has trailing data"))?;
        let value = Self(wire);
        value.validate_structural()?;
        Ok(value)
    }

    pub fn campaign_sha256(&self) -> &str {
        &self.0.payload.campaign_sha256
    }

    pub fn canonical_envelope_sha256(&self) -> &str {
        &self.0.canonical_envelope_sha256
    }

    pub fn committed_payload_sha256(&self) -> &str {
        &self.0.committed_payload_sha256
    }

    pub fn signed_receipt_bytes(&self) -> (&[u8], &[u8], &[u8]) {
        (
            self.0.payload.signed_approval_receipt_json.as_bytes(),
            self.0.payload.signed_claim_receipt_json.as_bytes(),
            self.0.commit_proof.signed_commit_receipt_json.as_bytes(),
        )
    }

    pub fn checkpoint_evidence_bytes(&self) -> (&[u8], &[u8], &[u8]) {
        (
            self.0.payload.genesis_checkpoint_json.as_bytes(),
            self.0.payload.claim_checkpoint_json.as_bytes(),
            self.0.commit_proof.commit_checkpoint_json.as_bytes(),
        )
    }

    /// Authenticate the embedded historical custody chain without creating a live run claim.
    pub fn verify_custody(
        &self,
        policy: &TrustedCustodyPolicy,
    ) -> Result<VerifiedAuditAuthority, OracleError> {
        let payload = &self.0.payload;
        let proof = &self.0.commit_proof;
        let approval = ApprovalReceipt::from_json(payload.signed_approval_receipt_json.as_bytes())
            .map_err(custody_refused)?;
        let genesis = CheckpointEvidence::from_json(payload.genesis_checkpoint_json.as_bytes())
            .map_err(custody_refused)?;
        let claim = CustodyReceipt::from_json(payload.signed_claim_receipt_json.as_bytes())
            .map_err(custody_refused)?;
        let claim_checkpoint =
            CheckpointEvidence::from_json(payload.claim_checkpoint_json.as_bytes())
                .map_err(custody_refused)?;
        let commit = CustodyReceipt::from_json(proof.signed_commit_receipt_json.as_bytes())
            .map_err(custody_refused)?;
        let commit_checkpoint =
            CheckpointEvidence::from_json(proof.commit_checkpoint_json.as_bytes())
                .map_err(custody_refused)?;
        let authority = verify_committed_history(
            &approval,
            &genesis,
            &claim,
            &claim_checkpoint,
            &commit,
            &commit_checkpoint,
            policy,
        )
        .map_err(custody_refused)?;
        if authority.campaign_digest_sha256() != payload.campaign_sha256
            || authority.committed_payload_sha256() != self.0.committed_payload_sha256
            || !lineage_matches(&payload.lineage, authority.lineage())
        {
            return Err(invalid(
                "v6 audit payload is not the committed campaign payload",
            ));
        }
        verify_frozen_manifest_bytes(payload.interpretation_manifest_json.as_bytes())
            .map_err(|error| invalid(format!("v6 interpretation manifest refused: {error}")))?;
        Ok(authority)
    }

    /// Authenticate custody and exactly rebuild every execution, calibration, metric, control,
    /// repeat, census and report byte from the committed package. No seed is accepted or derived.
    pub fn verify_exact_recomputation(
        &self,
        policy: &TrustedCustodyPolicy,
    ) -> Result<VerifiedAuditAuthority, OracleError> {
        let authority = self.verify_custody(policy)?;
        let payload = &self.0.payload;
        let binding = RunnerBinding::from_frozen_contract(
            payload.lineage.preregistration_fixture_sha256.clone(),
            ImplementationIdentity::Frozen(payload.lineage.frozen_implementation_commit.clone()),
        )?;
        let training = payload.training_bundles.clone();
        let mut heldout = payload.heldout_bundles.clone();
        for bundle in &mut heldout {
            bundle
                .world
                .restore_committed_audit_provenance(&authority)
                .map_err(invalid)?;
        }
        let repeated = heldout
            .get(8)
            .ok_or_else(|| invalid("v6 frozen repeat cell missing"))?;
        let view = CanonicalMechanismView::from_validated_world(
            &repeated.world.spec.cell,
            &repeated.world,
        )
        .map_err(invalid)?;
        let mut control_cell = view.cell().clone();
        control_cell.control = ControlIdentity::EvaluatorCohortPermutationV1;
        let shell =
            EvaluatorControlShell::exact_cohort_permutation(control_cell, &repeated.world, view)
                .map_err(invalid)?;
        payload.report.validate_committed_audit_against(
            &training, &heldout, &shell, repeated, &binding, &authority,
        )?;
        Ok(authority)
    }

    #[allow(dead_code)]
    pub(crate) fn training_bundles(&self) -> &[ExecutedCellBundle] {
        &self.0.payload.training_bundles
    }

    #[allow(dead_code)]
    pub(crate) fn heldout_bundles(&self) -> &[ExecutedCellBundle] {
        &self.0.payload.heldout_bundles
    }

    #[allow(dead_code)]
    pub(crate) fn report(&self) -> &SuccessorReport {
        &self.0.payload.report
    }

    fn validate_structural(&self) -> Result<(), OracleError> {
        let wire = &self.0;
        let payload = &wire.payload;
        if wire.schema_version != V6_AUDIT_ENVELOPE_SCHEMA
            || !lower_hex(&payload.campaign_sha256, 64)
            || !lower_hex(&wire.committed_payload_sha256, 64)
            || !lower_hex(&wire.canonical_envelope_sha256, 64)
            || !lower_hex(&payload.lineage.reviewed_commit, 40)
            || !lower_hex(&payload.lineage.frozen_implementation_commit, 40)
            || ![
                &payload.lineage.review_report_sha256,
                &payload.lineage.preregistration_fixture_sha256,
                &payload.lineage.canonical_heldout_cell_set_sha256,
                &payload.lineage.seed_commitment_sha256,
                &payload.lineage.interpretation_manifest_sha256,
            ]
            .into_iter()
            .all(|value| lower_hex(value, 64))
        {
            return Err(invalid("v6 audit identity or lineage is malformed"));
        }
        if [
            &payload.signed_approval_receipt_json,
            &payload.signed_claim_receipt_json,
            &wire.commit_proof.signed_commit_receipt_json,
        ]
        .into_iter()
        .any(|receipt| receipt.is_empty() || receipt.len() > V6_RECEIPT_MAX_BYTES)
        {
            return Err(OracleError::Resource(
                "v6 signed receipt exceeds its exact byte cap".into(),
            ));
        }
        if [
            &payload.genesis_checkpoint_json,
            &payload.claim_checkpoint_json,
            &wire.commit_proof.commit_checkpoint_json,
        ]
        .into_iter()
        .any(|checkpoint| checkpoint.is_empty() || checkpoint.len() > V6_CHECKPOINT_MAX_BYTES)
        {
            return Err(OracleError::Resource(
                "v6 checkpoint evidence exceeds its exact byte cap".into(),
            ));
        }
        if payload.interpretation_manifest_json.is_empty()
            || payload.interpretation_manifest_json.len() > INTERPRETATION_MANIFEST_MAX_BYTES
            || payload.lineage.interpretation_manifest_sha256
                != FROZEN_INTERPRETATION_MANIFEST_SHA256
        {
            return Err(invalid("v6 interpretation manifest identity is not frozen"));
        }
        if payload.training_bundles.len() != 20 || payload.heldout_bundles.len() != 20 {
            return Err(invalid("v6 audit package requires exact 20+20 census"));
        }
        if payload
            .training_bundles
            .iter()
            .any(|bundle| bundle.world.spec.cell.pair.split != SplitIdentity::Training)
            || payload
                .heldout_bundles
                .iter()
                .any(|bundle| bundle.world.spec.cell.pair.split != SplitIdentity::HeldOut)
        {
            return Err(invalid("v6 audit package split census changed"));
        }
        if payload.report.training_census.len() != 20
            || payload.report.application_census.len() != 20
            || payload.report.application_split != SplitIdentity::HeldOut
            || payload.report.replacement_preregistration_sha256
                != payload.lineage.preregistration_fixture_sha256
            || payload.report.implementation
                != crate::successor_world::ImplementationIdentity::Frozen(
                    payload.lineage.frozen_implementation_commit.clone(),
                )
        {
            return Err(invalid("v6 report lineage or exact census changed"));
        }
        if wire.committed_payload_sha256 != committed_payload_digest(payload)? {
            return Err(invalid("v6 committed payload digest mismatch"));
        }
        if wire.canonical_envelope_sha256 != canonical_envelope_digest(wire)? {
            return Err(invalid("v6 audit envelope canonical digest mismatch"));
        }
        Ok(())
    }
}

fn committed_payload_digest(payload: &AuditPayload) -> Result<String, OracleError> {
    Ok(sha256(&serde_json::to_vec(payload)?))
}

fn canonical_envelope_digest(value: &WireAuditEnvelope) -> Result<String, OracleError> {
    let mut canonical = value.clone();
    canonical.canonical_envelope_sha256.clear();
    Ok(sha256(&serde_json::to_vec(&canonical)?))
}

fn lineage_matches(
    embedded: &AuditLineage,
    approved: &crate::successor_v6_custody::CampaignLineage,
) -> bool {
    embedded.reviewed_commit == approved.review_target_commit()
        && embedded.review_report_sha256 == approved.tracked_review_report_sha256()
        && embedded.preregistration_fixture_sha256 == approved.preregistration_fixture_sha256()
        && embedded.frozen_implementation_commit == approved.frozen_implementation_commit()
        && embedded.canonical_heldout_cell_set_sha256
            == approved.canonical_heldout_cell_set_sha256()
        && embedded.seed_commitment_sha256 == approved.seed_commitment_sha256()
        && embedded.interpretation_manifest_sha256 == approved.interpretation_manifest_sha256()
}

fn custody_refused(error: crate::successor_v6_custody::CustodyError) -> OracleError {
    OracleError::Refused(format!("v6 custody evidence refused: {error}"))
}

/// Allocation-free lexical guard applied before serde sees an untrusted byte.
///
/// It bounds total input, nesting, every JSON string/scalar, entries per container and total
/// structural tokens. Serde still establishes JSON grammar and typed field/census validity.
fn preflight_json(bytes: &[u8]) -> Result<(), OracleError> {
    preflight_json_with_limits(
        bytes,
        V6_AUDIT_ENVELOPE_MAX_BYTES,
        V6_AUDIT_MAX_DEPTH,
        V6_AUDIT_MAX_STRING_BYTES,
        V6_AUDIT_MAX_CONTAINER_ENTRIES,
        V6_AUDIT_MAX_SCALAR_BYTES,
        V6_AUDIT_MAX_STRUCTURAL_TOKENS,
    )
}

#[allow(clippy::too_many_arguments)]
fn preflight_json_with_limits(
    bytes: &[u8],
    max_bytes: usize,
    max_depth: usize,
    max_string_bytes: usize,
    max_container_entries: usize,
    max_scalar_bytes: usize,
    max_tokens: usize,
) -> Result<(), OracleError> {
    if bytes.len() > max_bytes {
        return Err(OracleError::Resource(
            "v6 audit envelope exceeds exact byte cap".into(),
        ));
    }
    let mut stack: Vec<(u8, usize)> = Vec::with_capacity(max_depth.min(64));
    let mut in_string = false;
    let mut escaped = false;
    let mut string_len = 0usize;
    let mut scalar_len = 0usize;
    let mut tokens = 0usize;
    for &byte in bytes {
        if in_string {
            string_len = string_len.saturating_add(1);
            if string_len > max_string_bytes {
                return Err(OracleError::Resource(
                    "v6 audit JSON string exceeds exact cap".into(),
                ));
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
                string_len = 0;
                scalar_len = 0;
            }
            b'[' | b'{' => {
                tokens = tokens.saturating_add(1);
                if stack.len() >= max_depth || tokens > max_tokens {
                    return Err(OracleError::Resource(
                        "v6 audit JSON nesting/token cap exceeded".into(),
                    ));
                }
                stack.push((byte, 1));
                scalar_len = 0;
            }
            b']' | b'}' => {
                let expected = if byte == b']' { b'[' } else { b'{' };
                if stack.pop().is_none_or(|(opened, _)| opened != expected) {
                    return Err(invalid("v6 audit JSON delimiters are unbalanced"));
                }
                scalar_len = 0;
            }
            b',' => {
                tokens = tokens.saturating_add(1);
                let (_, entries) = stack
                    .last_mut()
                    .ok_or_else(|| invalid("v6 audit JSON comma is outside a container"))?;
                *entries = entries.saturating_add(1);
                if *entries > max_container_entries || tokens > max_tokens {
                    return Err(OracleError::Resource(
                        "v6 audit JSON container/token cap exceeded".into(),
                    ));
                }
                scalar_len = 0;
            }
            b':' | b' ' | b'\n' | b'\r' | b'\t' => scalar_len = 0,
            _ => {
                scalar_len = scalar_len.saturating_add(1);
                if scalar_len > max_scalar_bytes {
                    return Err(OracleError::Resource(
                        "v6 audit JSON scalar exceeds exact cap".into(),
                    ));
                }
            }
        }
    }
    if in_string || !stack.is_empty() {
        return Err(invalid("v6 audit JSON is truncated"));
    }
    Ok(())
}

fn lower_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexical_preflight_refuses_each_cap_before_typed_decode() {
        assert!(preflight_json_with_limits(br#"{"a":1}"#, 6, 8, 8, 8, 8, 32).is_err());
        assert!(preflight_json_with_limits(br#"[[[0]]]"#, 64, 2, 8, 8, 8, 32).is_err());
        assert!(preflight_json_with_limits(br#"{"a":"1234"}"#, 64, 8, 3, 8, 8, 32).is_err());
        assert!(preflight_json_with_limits(br#"[0,1,2]"#, 64, 8, 8, 2, 8, 32).is_err());
        assert!(preflight_json_with_limits(br#"[12345]"#, 64, 8, 8, 8, 4, 32).is_err());
    }

    #[test]
    fn bounded_parser_is_strict_and_never_accepts_incomplete_package() {
        assert!(V6AuditEnvelope::parse_bounded(br#"{}"#).is_err());
        assert!(V6AuditEnvelope::parse_bounded(br#"{}{}"#).is_err());
        assert!(V6AuditEnvelope::parse_bounded(br#"{"unknown":true}"#).is_err());
    }

    #[test]
    fn public_type_has_no_deserialize_constructor() {
        let _parser: fn(&[u8]) -> Result<V6AuditEnvelope, OracleError> =
            V6AuditEnvelope::parse_bounded;
        assert_eq!(V6_AUDIT_ENVELOPE_SCHEMA.len(), 43);
    }
}
