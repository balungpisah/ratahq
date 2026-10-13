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
        ApprovalReceipt, CheckpointEvidence, CustodyReceipt, CustodyTransition,
        TrustedCustodyPolicy, VerifiedAuditAuthority, verify_committed_history,
    },
    successor_v6_interpretation::{
        FROZEN_INTERPRETATION_MANIFEST_SHA256, INTERPRETATION_MANIFEST_MAX_BYTES,
        verify_frozen_manifest_bytes,
    },
    successor_world::{
        CanonicalMechanismView, ControlIdentity, EvaluatorControlShell, ImplementationIdentity,
        MatchSeedCommitmentManifest, SplitIdentity,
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
    match_seed_commitment_manifest_sha256: String,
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
    match_seed_commitment_manifest: MatchSeedCommitmentManifest,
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

/// Opaque scientific payload eligible for external commitment.
///
/// It deliberately excludes terminal commit evidence, so its digest is noncircular. Construction
/// remains crate-private and will belong to the single frozen v6 run owner.
pub struct PreparedV6AuditPayload(AuditPayload);

impl PreparedV6AuditPayload {
    /// Assemble the one scientific payload of a claimed campaign. This is the frozen owning v6
    /// construction path: every binding identity comes from the verified claim/approval pair, and
    /// the supplied receipt bytes must hash byte-exactly to the receipts that verification
    /// consumed. Checkpoint blobs are canonical-parsed here and fully re-authenticated against
    /// policy at finalize; the embedded interpretation manifest is always the exact frozen
    /// canonical byte sequence.
    #[allow(dead_code)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn assemble(
        claim: &crate::successor_v6_custody::VerifiedClaim,
        approval: &crate::successor_v6_custody::VerifiedApproval,
        signed_approval_receipt_json: &[u8],
        genesis_checkpoint_json: &[u8],
        signed_claim_receipt_json: &[u8],
        claim_checkpoint_json: &[u8],
        match_seed_commitment_manifest: MatchSeedCommitmentManifest,
        training_bundles: Vec<ExecutedCellBundle>,
        heldout_bundles: Vec<ExecutedCellBundle>,
        report: SuccessorReport,
    ) -> Result<Self, OracleError> {
        if claim.campaign_digest_sha256() != approval.campaign_digest_sha256() {
            return Err(OracleError::Refused(
                "v6 payload assembly requires one matching claim/approval pair".into(),
            ));
        }
        // Hash the exact supplied bytes: a parse-equivalent but byte-different receipt variant
        // must refuse, so the committed payload digest is a function of the verified bytes.
        ApprovalReceipt::from_json(signed_approval_receipt_json).map_err(custody_refused)?;
        if sha256(signed_approval_receipt_json) != approval.approval_receipt_sha256() {
            return Err(OracleError::Refused(
                "supplied approval receipt bytes are not the verified approval receipt".into(),
            ));
        }
        CheckpointEvidence::from_json(genesis_checkpoint_json).map_err(custody_refused)?;
        CustodyReceipt::from_json(signed_claim_receipt_json).map_err(custody_refused)?;
        if sha256(signed_claim_receipt_json) != claim.claim_receipt_sha256() {
            return Err(OracleError::Refused(
                "supplied claim receipt bytes are not the verified claim receipt".into(),
            ));
        }
        CheckpointEvidence::from_json(claim_checkpoint_json).map_err(custody_refused)?;
        let lineage = approval.lineage();
        let interpretation_manifest_json = canonical_utf8(
            &crate::successor_v6_interpretation::frozen_interpretation_manifest().canonical_bytes(),
            "v6 frozen interpretation manifest is not UTF-8",
        )?;
        let payload = AuditPayload {
            campaign_sha256: claim.campaign_digest_sha256().to_owned(),
            lineage: AuditLineage {
                reviewed_commit: lineage.review_target_commit().to_owned(),
                review_report_sha256: lineage.tracked_review_report_sha256().to_owned(),
                preregistration_fixture_sha256: lineage.preregistration_fixture_sha256().to_owned(),
                frozen_implementation_commit: lineage.frozen_implementation_commit().to_owned(),
                canonical_heldout_cell_set_sha256: lineage
                    .canonical_heldout_cell_set_sha256()
                    .to_owned(),
                seed_commitment_sha256: lineage.seed_commitment_sha256().to_owned(),
                match_seed_commitment_manifest_sha256: lineage
                    .match_seed_commitment_manifest_sha256()
                    .to_owned(),
                interpretation_manifest_sha256: lineage.interpretation_manifest_sha256().to_owned(),
            },
            signed_approval_receipt_json: canonical_utf8(
                signed_approval_receipt_json,
                "v6 approval receipt is not UTF-8",
            )?,
            genesis_checkpoint_json: canonical_utf8(
                genesis_checkpoint_json,
                "v6 genesis checkpoint is not UTF-8",
            )?,
            signed_claim_receipt_json: canonical_utf8(
                signed_claim_receipt_json,
                "v6 claim receipt is not UTF-8",
            )?,
            claim_checkpoint_json: canonical_utf8(
                claim_checkpoint_json,
                "v6 claim checkpoint is not UTF-8",
            )?,
            interpretation_manifest_json,
            match_seed_commitment_manifest,
            training_bundles,
            heldout_bundles,
            report,
        };
        validate_payload_structural(&payload)?;
        Ok(Self(payload))
    }

    pub fn committed_payload_sha256(&self) -> Result<String, OracleError> {
        committed_payload_digest(&self.0)
    }

    pub fn campaign_sha256(&self) -> &str {
        &self.0.campaign_sha256
    }

    pub(crate) fn custody_history_bytes(&self) -> (&[u8], &[u8], &[u8], &[u8]) {
        (
            self.0.signed_approval_receipt_json.as_bytes(),
            self.0.genesis_checkpoint_json.as_bytes(),
            self.0.signed_claim_receipt_json.as_bytes(),
            self.0.claim_checkpoint_json.as_bytes(),
        )
    }

    /// Attach detached terminal proof and verify the resulting self-contained envelope.
    ///
    /// Failure returns this exact prepared payload to the publication owner. That makes it
    /// impossible for post-dispatch proof processing to destroy the only recoverable payload.
    pub(crate) fn finalize_recoverable(
        self,
        signed_commit_receipt_json: &[u8],
        commit_checkpoint_json: &[u8],
        policy: &TrustedCustodyPolicy,
    ) -> Result<(V6AuditEnvelope, VerifiedAuditAuthority), Box<(Self, OracleError)>> {
        let committed_payload_sha256 = match committed_payload_digest(&self.0) {
            Ok(digest) => digest,
            Err(error) => return Err(Box::new((self, error))),
        };
        let signed_commit_receipt_json =
            match canonical_utf8(signed_commit_receipt_json, "v6 commit receipt is not UTF-8") {
                Ok(json) => json,
                Err(error) => return Err(Box::new((self, error))),
            };
        let commit_checkpoint_json =
            match canonical_utf8(commit_checkpoint_json, "v6 commit checkpoint is not UTF-8") {
                Ok(json) => json,
                Err(error) => return Err(Box::new((self, error))),
            };
        let mut wire = WireAuditEnvelope {
            schema_version: V6_AUDIT_ENVELOPE_SCHEMA.to_owned(),
            payload: self.0,
            committed_payload_sha256,
            commit_proof: CommitProof {
                signed_commit_receipt_json,
                commit_checkpoint_json,
            },
            canonical_envelope_sha256: String::new(),
        };
        wire.canonical_envelope_sha256 = match canonical_envelope_digest(&wire) {
            Ok(digest) => digest,
            Err(error) => return Err(Box::new((Self(wire.payload), error))),
        };
        let envelope = V6AuditEnvelope(wire);
        if let Err(error) = envelope.validate_structural() {
            return Err(Box::new((Self(envelope.0.payload), error)));
        }
        let authority = match envelope.verify_custody(policy) {
            Ok(authority) => authority,
            Err(error) => return Err(Box::new((Self(envelope.0.payload), error))),
        };
        Ok((envelope, authority))
    }
}

impl V6AuditEnvelope {
    pub fn parse_bounded(bytes: &[u8]) -> Result<Self, OracleError> {
        preflight_json(bytes)?;
        preflight_exact_wire_caps(bytes)?;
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

    pub fn canonical_bytes(&self) -> Result<Vec<u8>, OracleError> {
        // This proof-bearing envelope, not the interpretation manifest by itself, is the canonical
        // disclosure artifact: it carries every report output plus its interpretation and custody.
        Ok(serde_json::to_vec(&self.0)?)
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
            CustodyTransition {
                receipt: &claim,
                checkpoint: &claim_checkpoint,
            },
            CustodyTransition {
                receipt: &commit,
                checkpoint: &commit_checkpoint,
            },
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
                .restore_committed_audit_provenance(
                    &authority,
                    &payload.match_seed_commitment_manifest,
                )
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
        validate_payload_structural(payload)?;
        if wire.schema_version != V6_AUDIT_ENVELOPE_SCHEMA
            || !lower_hex(&wire.committed_payload_sha256, 64)
            || !lower_hex(&wire.canonical_envelope_sha256, 64)
        {
            return Err(invalid("v6 audit identity or lineage is malformed"));
        }
        let receipt = &wire.commit_proof.signed_commit_receipt_json;
        if receipt.is_empty() || receipt.len() > V6_RECEIPT_MAX_BYTES {
            return Err(OracleError::Resource(
                "v6 signed receipt exceeds its exact byte cap".into(),
            ));
        }
        let checkpoint = &wire.commit_proof.commit_checkpoint_json;
        if checkpoint.is_empty() || checkpoint.len() > V6_CHECKPOINT_MAX_BYTES {
            return Err(OracleError::Resource(
                "v6 checkpoint evidence exceeds its exact byte cap".into(),
            ));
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

fn validate_payload_structural(payload: &AuditPayload) -> Result<(), OracleError> {
    if !lower_hex(&payload.campaign_sha256, 64)
        || !lower_hex(&payload.lineage.reviewed_commit, 40)
        || !lower_hex(&payload.lineage.frozen_implementation_commit, 40)
        || ![
            &payload.lineage.review_report_sha256,
            &payload.lineage.preregistration_fixture_sha256,
            &payload.lineage.canonical_heldout_cell_set_sha256,
            &payload.lineage.seed_commitment_sha256,
            &payload.lineage.match_seed_commitment_manifest_sha256,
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
        || payload.lineage.interpretation_manifest_sha256 != FROZEN_INTERPRETATION_MANIFEST_SHA256
    {
        return Err(invalid("v6 interpretation manifest identity is not frozen"));
    }
    if payload
        .match_seed_commitment_manifest
        .canonical_sha256()
        .map_err(invalid)?
        != payload.lineage.match_seed_commitment_manifest_sha256
    {
        return Err(invalid(
            "v6 match-seed commitment manifest identity changed",
        ));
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
    Ok(())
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
        && embedded.match_seed_commitment_manifest_sha256
            == approved.match_seed_commitment_manifest_sha256()
        && embedded.interpretation_manifest_sha256 == approved.interpretation_manifest_sha256()
}

fn custody_refused(error: crate::successor_v6_custody::CustodyError) -> OracleError {
    OracleError::Refused(format!("v6 custody evidence refused: {error}"))
}

fn canonical_utf8(bytes: &[u8], message: &str) -> Result<String, OracleError> {
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|_| invalid(message))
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

fn preflight_exact_wire_caps(bytes: &[u8]) -> Result<(), OracleError> {
    for (field, cap) in [
        ("signed_approval_receipt_json", V6_RECEIPT_MAX_BYTES),
        ("genesis_checkpoint_json", V6_CHECKPOINT_MAX_BYTES),
        ("signed_claim_receipt_json", V6_RECEIPT_MAX_BYTES),
        ("claim_checkpoint_json", V6_CHECKPOINT_MAX_BYTES),
        (
            "interpretation_manifest_json",
            INTERPRETATION_MANIFEST_MAX_BYTES,
        ),
        ("signed_commit_receipt_json", V6_RECEIPT_MAX_BYTES),
        ("commit_checkpoint_json", V6_CHECKPOINT_MAX_BYTES),
    ] {
        preflight_canonical_string_field(bytes, field, cap)?;
    }
    preflight_canonical_array_len(bytes, "training_bundles", 20)?;
    preflight_canonical_array_len(bytes, "heldout_bundles", 20)?;
    Ok(())
}

fn preflight_canonical_string_field(
    bytes: &[u8],
    field: &str,
    cap: usize,
) -> Result<(), OracleError> {
    let marker = format!("\"{field}\":\"");
    let start = unique_marker_start(bytes, marker.as_bytes(), marker.len())?;
    let mut escaped = false;
    let mut raw_len = 0usize;
    for &byte in &bytes[start..] {
        if escaped {
            escaped = false;
            raw_len += 1;
        } else if byte == b'\\' {
            escaped = true;
            raw_len += 1;
        } else if byte == b'"' {
            return Ok(());
        } else {
            raw_len += 1;
        }
        if raw_len > cap {
            return Err(OracleError::Resource(format!(
                "v6 audit field {field} exceeds its predecode cap"
            )));
        }
    }
    Err(invalid("v6 audit bounded string is truncated"))
}

fn preflight_canonical_array_len(
    bytes: &[u8],
    field: &str,
    exact_len: usize,
) -> Result<(), OracleError> {
    let marker = format!("\"{field}\":[");
    let start = unique_marker_start(bytes, marker.as_bytes(), marker.len())?;
    let mut depth = 1usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut count = 0usize;
    let mut element_open = false;
    for &byte in &bytes[start..] {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => {
                in_string = true;
                if depth == 1 {
                    element_open = true;
                }
            }
            b'[' | b'{' => {
                if depth == 1 {
                    element_open = true;
                }
                depth += 1;
            }
            b']' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| invalid("v6 audit census nesting underflow"))?;
                if depth == 0 {
                    if element_open {
                        count += 1;
                    }
                    return (count == exact_len)
                        .then_some(())
                        .ok_or_else(|| invalid("v6 audit census length changed before decode"));
                }
            }
            b'}' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| invalid("v6 audit census nesting underflow"))?;
            }
            b',' if depth == 1 => {
                if !element_open {
                    return Err(invalid("v6 audit census has an empty element"));
                }
                count += 1;
                if count >= exact_len {
                    return Err(invalid("v6 audit census exceeds exact predecode cap"));
                }
                element_open = false;
            }
            b' ' | b'\n' | b'\r' | b'\t' => {}
            _ if depth == 1 => element_open = true,
            _ => {}
        }
    }
    Err(invalid("v6 audit census is truncated"))
}

fn unique_marker_start(bytes: &[u8], marker: &[u8], offset: usize) -> Result<usize, OracleError> {
    let mut matches = bytes
        .windows(marker.len())
        .enumerate()
        .filter_map(|(index, window)| (window == marker).then_some(index + offset));
    let first = matches
        .next()
        .ok_or_else(|| invalid("v6 audit wire omits a canonical bounded field"))?;
    if matches.next().is_some() {
        return Err(invalid("v6 audit wire repeats a canonical bounded field"));
    }
    Ok(first)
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

    fn exact_wire_preflight_fixture(training_len: usize, heldout_len: usize) -> Vec<u8> {
        let array = |len: usize| std::iter::repeat_n("{}", len).collect::<Vec<_>>().join(",");
        format!(
            concat!(
                "{{\"signed_approval_receipt_json\":\"a\",",
                "\"genesis_checkpoint_json\":\"g\",",
                "\"signed_claim_receipt_json\":\"c\",",
                "\"claim_checkpoint_json\":\"q\",",
                "\"interpretation_manifest_json\":\"i\",",
                "\"signed_commit_receipt_json\":\"m\",",
                "\"commit_checkpoint_json\":\"k\",",
                "\"training_bundles\":[{}],",
                "\"heldout_bundles\":[{}]}}"
            ),
            array(training_len),
            array(heldout_len)
        )
        .into_bytes()
    }

    #[test]
    fn lexical_preflight_refuses_each_cap_before_typed_decode() {
        assert!(preflight_json_with_limits(br#"{"a":1}"#, 6, 8, 8, 8, 8, 32).is_err());
        assert!(preflight_json_with_limits(br#"[[[0]]]"#, 64, 2, 8, 8, 8, 32).is_err());
        assert!(preflight_json_with_limits(br#"{"a":"1234"}"#, 64, 8, 3, 8, 8, 32).is_err());
        assert!(preflight_json_with_limits(br#"[0,1,2]"#, 64, 8, 8, 2, 8, 32).is_err());
        assert!(preflight_json_with_limits(br#"[12345]"#, 64, 8, 8, 8, 4, 32).is_err());
    }

    #[test]
    fn exact_wire_preflight_enforces_nested_blob_and_census_caps() {
        let canonical_shape = exact_wire_preflight_fixture(20, 20);
        preflight_exact_wire_caps(&canonical_shape).unwrap();

        let oversized = format!(
            concat!(
                "{{\"signed_approval_receipt_json\":\"{}\",",
                "\"genesis_checkpoint_json\":\"g\",",
                "\"signed_claim_receipt_json\":\"c\",",
                "\"claim_checkpoint_json\":\"q\",",
                "\"interpretation_manifest_json\":\"i\",",
                "\"signed_commit_receipt_json\":\"m\",",
                "\"commit_checkpoint_json\":\"k\",",
                "\"training_bundles\":[{}],",
                "\"heldout_bundles\":[{}]}}"
            ),
            "a".repeat(V6_RECEIPT_MAX_BYTES + 1),
            std::iter::repeat_n("{}", 20).collect::<Vec<_>>().join(","),
            std::iter::repeat_n("{}", 20).collect::<Vec<_>>().join(",")
        );
        assert!(matches!(
            preflight_exact_wire_caps(oversized.as_bytes()),
            Err(OracleError::Resource(_))
        ));

        assert!(preflight_exact_wire_caps(&exact_wire_preflight_fixture(21, 20)).is_err());
        assert!(preflight_exact_wire_caps(&exact_wire_preflight_fixture(20, 19)).is_err());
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
