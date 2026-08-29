//! Frozen additive v6 preregistration for the claimed-campaign protocol.
//!
//! The fixture freezes every locally determinable v6 identity: schemas, signature domains,
//! resource caps, the exact cell census, the frozen interpretation manifest digest, and the
//! owning-path orchestration order. It deliberately contains no result, key, receipt, nonce,
//! seed secret, custody endpoint, or execution authority: every external identity slot must be
//! absent, and validation refuses a fixture that fills one in. Real approver/custodian/witness
//! keys can only arrive later inside an independently signed approval lineage.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    replacement_preregistration_v5::HELDOUT_CELL_KEYS_SHA256,
    successor_runner::{
        SUCCESSOR_REPORT_SCHEMA, SUCCESSOR_RUNNER_IMPLEMENTATION, SUCCESSOR_RUNNER_SCHEMA,
    },
    successor_v6_audit::{
        V6_AUDIT_ENVELOPE_MAX_BYTES, V6_AUDIT_ENVELOPE_SCHEMA, V6_CHECKPOINT_MAX_BYTES,
        V6_RECEIPT_MAX_BYTES,
    },
    successor_v6_custody::{
        APPROVAL_SCHEMA, APPROVAL_SIGNATURE_DOMAIN, CHECKPOINT_SCHEMA, CHECKPOINT_SIGNATURE_DOMAIN,
        CUSTODY_RECEIPT_SCHEMA, CUSTODY_SIGNATURE_DOMAIN, WITNESS_SIGNATURE_DOMAIN,
    },
    successor_v6_execution::{
        EXECUTION_JOB_IDENTITY_SCHEMA, EXECUTION_LEASE_MAX_BYTES, EXECUTION_LEASE_SCHEMA,
        EXECUTION_TERMINAL_MAX_BYTES, EXECUTION_TERMINAL_SCHEMA, JOB_IDENTITY_DIGEST_DOMAIN,
    },
    successor_v6_interpretation::{
        FROZEN_INTERPRETATION_MANIFEST_SHA256, INTERPRETATION_MANIFEST_MAX_BYTES,
        SUCCESSOR_V6_INTERPRETATION_SCHEMA,
    },
    successor_v6_trust_anchor::{
        TRUST_ANCHOR_CANDIDATE_MAX_BYTES, TRUST_ANCHOR_CANDIDATE_SCHEMA,
        TRUST_ANCHOR_PAYLOAD_DIGEST_DOMAIN, TRUST_ANCHOR_PAYLOAD_SCHEMA, TRUST_ANCHOR_PROOF_DOMAIN,
    },
    successor_world::{
        MATCH_SEED_COMMITMENT_DOMAIN, MATCH_SEED_COMMITMENT_MANIFEST_SCHEMA, SUCCESSOR_CELL_SCHEMA,
        SUCCESSOR_WORLD_SCHEMA,
    },
};

pub const REPLACEMENT_PREREGISTRATION_SCHEMA_V6: &str =
    "ratahq.standing-successor-replacement-preregistration.v6";
pub const FROZEN_V6_IMPLEMENTATION_BASELINE: &str = "a6fe9d9500a5a46b3a15580954b47d60e813049d";
pub const V6_PREDECESSOR_REVIEW_TARGET: &str = "5a00ba1d79abee82a1024c66a62a93b589bf1717";
pub const V6_PREDECESSOR_REVIEW_EVIDENCE_COMMIT: &str = "677e3faa367d2417fc1d849096f7766f8f695fa2";
pub const V6_PREDECESSOR_REVIEW_EVIDENCE_SHA256: &str =
    "414eeca5a18f5ed9f3aa4f5418a1e6519483a72bcb8169be4f0dc7d97b92b063";

const FROZEN_FIXTURE: &[u8] =
    include_bytes!("../fixtures/falsification-pilot-v6.preregistration.json");

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReplacementPreregistrationV6 {
    pub schema_version: String,
    pub experiment_id: String,
    pub scope: String,
    pub frozen_before_results: bool,
    pub result_artifact: Option<String>,
    pub implementation_baseline_commit: String,
    pub predecessor_review: PredecessorReviewV6,
    pub contract_pins: ContractPinsV6,
    pub custody_protocol: CustodyProtocolV6,
    pub execution_wire: ExecutionWireV6,
    pub trust_anchor: TrustAnchorV6,
    pub audit_package: AuditPackageV6,
    pub orchestration: OrchestrationV6,
    pub external_identities: ExternalIdentitiesV6,
    pub seed: SeedPlanV6,
    pub disposition: DispositionV6,
    pub review: ReviewPlanV6,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PredecessorReviewV6 {
    pub reviewed_commit: String,
    pub evidence_commit: String,
    pub evidence_sha256: String,
    pub verdict: String,
    pub blockers: u32,
    pub majors: u32,
    pub minors: u32,
    pub notes: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContractPinsV6 {
    pub world_schema: String,
    pub cell_schema: String,
    pub runner_schema: String,
    pub report_schema: String,
    pub runner_implementation: String,
    pub match_seed_commitment_manifest_schema: String,
    pub match_seed_commitment_domain: String,
    pub interpretation_schema: String,
    pub interpretation_manifest_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CustodyProtocolV6 {
    pub approval_schema: String,
    pub approval_signature_domain: String,
    pub custody_receipt_schema: String,
    pub custody_signature_domain: String,
    pub checkpoint_schema: String,
    pub checkpoint_signature_domain: String,
    pub witness_signature_domain: String,
    pub witness_quorum_minimum: u32,
    pub custody_model: String,
    pub single_use_rule: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExecutionWireV6 {
    pub job_identity_schema: String,
    pub lease_schema: String,
    pub terminal_schema: String,
    pub job_identity_digest_domain: String,
    pub lease_max_bytes: usize,
    pub terminal_max_bytes: usize,
    pub verification_status: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrustAnchorV6 {
    pub candidate_schema: String,
    pub payload_schema: String,
    pub payload_digest_domain: String,
    pub proof_domain: String,
    pub candidate_max_bytes: usize,
    pub minimum_witnesses: u32,
    pub witness_quorum_minimum: u32,
    pub independence_status: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuditPackageV6 {
    pub envelope_schema: String,
    pub envelope_max_bytes: usize,
    pub receipt_max_bytes: usize,
    pub checkpoint_max_bytes: usize,
    pub interpretation_manifest_max_bytes: usize,
    pub heldout_cell_keys_sha256: String,
    pub heldout_cell_set_derivation: String,
    pub training_cells_per_report: u32,
    pub application_cells_per_report: u32,
    pub targets_per_cell: u32,
    pub methods_per_target: u32,
    pub evaluator_control_cell: String,
    pub deterministic_repeat_cell: String,
    pub offline_validity: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OrchestrationV6 {
    pub owning_api: String,
    pub order: String,
    pub commit_phase: String,
    pub failure_semantics: String,
    pub recovery_semantics: String,
    pub report_identity_rule: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalIdentitiesV6 {
    pub approver_ed25519_key_hex: Option<String>,
    pub custodian_ed25519_key_hex: Option<String>,
    pub witness_ed25519_keys_hex: Vec<String>,
    pub custody_service_endpoint: Option<String>,
    pub execution_provider: Option<String>,
    pub execution_authorized: bool,
    pub keys_status: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SeedPlanV6 {
    pub commitment_source: String,
    pub tracked_secret_material: bool,
    pub access_rule: String,
    pub runtime_provenance: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DispositionV6 {
    pub interpretation: String,
    pub candidate_status: String,
    pub no_propagation_status: String,
    pub candidate_advancement_authorized: bool,
    pub production_authorized: bool,
    pub advancement_rule: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewPlanV6 {
    pub exact_target_review_status: String,
    pub required_unresolved_blockers: u32,
    pub required_unresolved_majors: u32,
    pub seed_access_before_authorization: bool,
    pub authorization_before_approving_review: bool,
}

impl ReplacementPreregistrationV6 {
    pub fn from_frozen_fixture() -> Result<Self, OracleError> {
        crate::bounded_artifact::parse_bounded_json(
            FROZEN_FIXTURE,
            crate::bounded_artifact::ArtifactClass::Preregistration,
        )
        .map_err(|error| invalid(error.to_string()))
    }

    pub fn frozen_fixture_bytes() -> &'static [u8] {
        FROZEN_FIXTURE
    }

    pub fn frozen_fixture_sha256() -> String {
        sha256(FROZEN_FIXTURE)
    }

    pub fn validate(&self) -> Result<(), OracleError> {
        if self.schema_version != REPLACEMENT_PREREGISTRATION_SCHEMA_V6
            || self.experiment_id != "standing-successor-replacement-v6"
            || self.scope != "synthetic-descriptive-falsification-only"
            || !self.frozen_before_results
            || self.result_artifact.is_some()
            || self.implementation_baseline_commit != FROZEN_V6_IMPLEMENTATION_BASELINE
        {
            return Err(invalid("v6 freeze identity or pre-result boundary changed"));
        }
        if self.predecessor_review.reviewed_commit != V6_PREDECESSOR_REVIEW_TARGET
            || self.predecessor_review.evidence_commit != V6_PREDECESSOR_REVIEW_EVIDENCE_COMMIT
            || self.predecessor_review.evidence_sha256 != V6_PREDECESSOR_REVIEW_EVIDENCE_SHA256
            || self.predecessor_review.verdict != "rejected"
            || (
                self.predecessor_review.blockers,
                self.predecessor_review.majors,
                self.predecessor_review.minors,
                self.predecessor_review.notes,
            ) != (5, 6, 2, 3)
        {
            return Err(invalid("v6 rejected-review lineage changed"));
        }
        self.validate_pins()?;
        self.validate_protocols()?;
        self.validate_audit_package()?;
        self.validate_orchestration()?;
        self.validate_external_absence()?;
        Ok(())
    }

    fn validate_pins(&self) -> Result<(), OracleError> {
        if self.contract_pins.world_schema != SUCCESSOR_WORLD_SCHEMA
            || self.contract_pins.cell_schema != SUCCESSOR_CELL_SCHEMA
            || self.contract_pins.runner_schema != SUCCESSOR_RUNNER_SCHEMA
            || self.contract_pins.report_schema != SUCCESSOR_REPORT_SCHEMA
            || self.contract_pins.runner_implementation != SUCCESSOR_RUNNER_IMPLEMENTATION
            || self.contract_pins.match_seed_commitment_manifest_schema
                != MATCH_SEED_COMMITMENT_MANIFEST_SCHEMA
            || self.contract_pins.match_seed_commitment_domain != MATCH_SEED_COMMITMENT_DOMAIN
            || self.contract_pins.interpretation_schema != SUCCESSOR_V6_INTERPRETATION_SCHEMA
            || self.contract_pins.interpretation_manifest_sha256
                != FROZEN_INTERPRETATION_MANIFEST_SHA256
        {
            return Err(invalid("v6 schema or implementation pin changed"));
        }
        Ok(())
    }

    fn validate_protocols(&self) -> Result<(), OracleError> {
        if self.custody_protocol.approval_schema != APPROVAL_SCHEMA
            || self.custody_protocol.approval_signature_domain != APPROVAL_SIGNATURE_DOMAIN
            || self.custody_protocol.custody_receipt_schema != CUSTODY_RECEIPT_SCHEMA
            || self.custody_protocol.custody_signature_domain != CUSTODY_SIGNATURE_DOMAIN
            || self.custody_protocol.checkpoint_schema != CHECKPOINT_SCHEMA
            || self.custody_protocol.checkpoint_signature_domain != CHECKPOINT_SIGNATURE_DOMAIN
            || self.custody_protocol.witness_signature_domain != WITNESS_SIGNATURE_DOMAIN
            || self.custody_protocol.witness_quorum_minimum != 2
            || self.custody_protocol.custody_model
                != "independently-administered-append-only-campaign-log"
            || self.custody_protocol.single_use_rule
                != "campaign-global-open-claimed-then-committed-or-burned"
        {
            return Err(invalid("v6 custody protocol identity changed"));
        }
        if self.execution_wire.job_identity_schema != EXECUTION_JOB_IDENTITY_SCHEMA
            || self.execution_wire.lease_schema != EXECUTION_LEASE_SCHEMA
            || self.execution_wire.terminal_schema != EXECUTION_TERMINAL_SCHEMA
            || self.execution_wire.job_identity_digest_domain != JOB_IDENTITY_DIGEST_DOMAIN
            || self.execution_wire.lease_max_bytes != EXECUTION_LEASE_MAX_BYTES
            || self.execution_wire.terminal_max_bytes != EXECUTION_TERMINAL_MAX_BYTES
            || self.execution_wire.verification_status
                != "unverified-until-external-provider-authority"
        {
            return Err(invalid("v6 execution wire identity changed"));
        }
        if self.trust_anchor.candidate_schema != TRUST_ANCHOR_CANDIDATE_SCHEMA
            || self.trust_anchor.payload_schema != TRUST_ANCHOR_PAYLOAD_SCHEMA
            || self.trust_anchor.payload_digest_domain != TRUST_ANCHOR_PAYLOAD_DIGEST_DOMAIN
            || self.trust_anchor.proof_domain != TRUST_ANCHOR_PROOF_DOMAIN
            || self.trust_anchor.candidate_max_bytes != TRUST_ANCHOR_CANDIDATE_MAX_BYTES
            || self.trust_anchor.minimum_witnesses != 3
            || self.trust_anchor.witness_quorum_minimum != 2
            || self.trust_anchor.independence_status != "unverified-self-assertion"
        {
            return Err(invalid("v6 trust-anchor candidate identity changed"));
        }
        Ok(())
    }

    fn validate_audit_package(&self) -> Result<(), OracleError> {
        if self.audit_package.envelope_schema != V6_AUDIT_ENVELOPE_SCHEMA
            || self.audit_package.envelope_max_bytes != V6_AUDIT_ENVELOPE_MAX_BYTES
            || self.audit_package.receipt_max_bytes != V6_RECEIPT_MAX_BYTES
            || self.audit_package.checkpoint_max_bytes != V6_CHECKPOINT_MAX_BYTES
            || self.audit_package.interpretation_manifest_max_bytes
                != INTERPRETATION_MANIFEST_MAX_BYTES
            || self.audit_package.heldout_cell_keys_sha256 != HELDOUT_CELL_KEYS_SHA256
            || self.audit_package.heldout_cell_set_derivation
                != "sha256-canonical-ordered-v5-cell-identities-from-fixture-digest-and-implementation"
            || (
                self.audit_package.training_cells_per_report,
                self.audit_package.application_cells_per_report,
                self.audit_package.targets_per_cell,
                self.audit_package.methods_per_target,
            ) != (20, 20, 60, 9)
            || self.audit_package.evaluator_control_cell != "held-out/marginalized-cohort/0"
            || self.audit_package.deterministic_repeat_cell != "held-out/marginalized-cohort/0"
            || self.audit_package.offline_validity
                != "bounded-parse-plus-exact-committed-payload-recomputation-without-seed"
        {
            return Err(invalid("v6 audit package or exact cell census changed"));
        }
        Ok(())
    }

    fn validate_orchestration(&self) -> Result<(), OracleError> {
        if self.orchestration.owning_api != "successor_v6_run::run_claimed_campaign"
            || self.orchestration.order
                != "approval-verify->tracker-bootstrap->claim-verify->lineage-binding->seed-verify->match-seed-manifest-check->exact-20-training-plus-20-claimed-heldout->analyze->assemble-prepared-payload"
            || self.orchestration.commit_phase
                != "external-payload-digest-commit->verify-terminal->finalize-proof-bearing-envelope->local-replica"
            || self.orchestration.failure_semantics
                != "any-failure-refuses-without-partial-authority"
            || self.orchestration.recovery_semantics
                != "ambiguous-external-commit-idempotently-recoverable-without-live-claim"
            || self.orchestration.report_identity_rule
                != "claimed-campaign-report-byte-identical-to-committed-audit-recomputation"
        {
            return Err(invalid("v6 owning-path orchestration contract changed"));
        }
        Ok(())
    }

    fn validate_external_absence(&self) -> Result<(), OracleError> {
        if self.external_identities.approver_ed25519_key_hex.is_some()
            || self.external_identities.custodian_ed25519_key_hex.is_some()
            || !self.external_identities.witness_ed25519_keys_hex.is_empty()
            || self.external_identities.custody_service_endpoint.is_some()
            || self.external_identities.execution_provider.is_some()
            || self.external_identities.execution_authorized
            || self.external_identities.keys_status != "absent-until-independent-organizations-sign"
        {
            return Err(OracleError::Refused(
                "v6 fixture must not carry any external identity or authority".into(),
            ));
        }
        if self.seed.commitment_source != "signed-approval-lineage-only"
            || self.seed.tracked_secret_material
            || self.seed.access_rule != "only-inside-one-live-verified-claim-window"
            || self.seed.runtime_provenance
                != "claimed-campaign-provenance-then-committed-audit-provenance-on-verification"
        {
            return Err(invalid("v6 seed custody contract changed"));
        }
        if self.disposition.interpretation != "descriptive-only"
            || self.disposition.candidate_status != "rejected"
            || self.disposition.no_propagation_status != "retained"
            || self.disposition.candidate_advancement_authorized
            || self.disposition.production_authorized
            || self.disposition.advancement_rule.is_some()
            || self.review.exact_target_review_status != "pending"
            || self.review.required_unresolved_blockers != 0
            || self.review.required_unresolved_majors != 0
            || self.review.seed_access_before_authorization
            || self.review.authorization_before_approving_review
        {
            return Err(invalid("v6 disposition or pending-review boundary changed"));
        }
        Ok(())
    }
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(message.into())
}
