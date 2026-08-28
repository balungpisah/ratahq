//! Frozen additive v5 preregistration and its sole public held-out entry point.
//!
//! The fixture contains no result, signature, nonce, seed secret, or execution authority.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    bounded_artifact::{
        AUTHORIZATION_JSON_MAX_BYTES, EXECUTION_JSON_MAX_BYTES, PREREGISTRATION_JSON_MAX_BYTES,
        REPORT_JSON_MAX_BYTES, WORLD_JSON_MAX_BYTES,
    },
    comparators::MAX_PATH_EXPANSIONS,
    rational::{MAX_RATIONAL_ENCODED_LEN, MAX_RATIONAL_INTEGER_DIGITS},
    successor_authority::{SIGNATURE_DOMAIN, SIGNED_AUTHORIZATION_SCHEMA},
    successor_runner::{
        MAX_COMBINED_CELLS, MAX_METHOD_EXECUTIONS_PER_CELL, MAX_ROWS_PER_CELL, MAX_TOTAL_ROWS,
        SUCCESSOR_REPORT_SCHEMA, SUCCESSOR_RUNNER_IMPLEMENTATION, SUCCESSOR_RUNNER_SCHEMA,
    },
    successor_v5_run::{FrozenRunPolicy, HELDOUT_RUN_ENVELOPE_SCHEMA, HeldOutRunPaths, run_once},
    successor_world::{
        ImplementationIdentity, SUCCESSOR_CELL_SCHEMA, SUCCESSOR_WORLD_SCHEMA,
        canonical_heldout_cell_set_sha256,
    },
};

pub const REPLACEMENT_PREREGISTRATION_SCHEMA_V5: &str =
    "ratahq.standing-successor-replacement-preregistration.v5";
pub const FROZEN_V5_IMPLEMENTATION_BASELINE: &str = "b19d47b64154f3732d23fba21fd3165e22deda5b";
pub const V5_AUTHORITY_VERIFICATION_KEY_HEX: &str =
    "d259f7c07ec6aa1c622ac986758d91e1c83fe4f93f1fc889e2cef18a19f5c166";
pub const V5_SEED_COMMITMENT_SHA256: &str =
    "faba1ffab24468522c7bbe6175fba4c8b4e4f7bef634344c3a29b25777e8e330";
pub const V5_LEDGER_CANONICAL_PATH: &str =
    "/Users/laptopdp/.local/share/ratahq/standing-successor-v5-ledger";
pub const V5_LEDGER_NAMESPACE_SHA256: &str =
    "0af8e06a0117db5fb670141113b6b4a9cd85f577ac53daeb5f67fad7ca264272";
pub const V5_AUTHORITY_POLICY: &str = "ratahq/standing-successor/v5/policy|key=d259f7c07ec6aa1c622ac986758d91e1c83fe4f93f1fc889e2cef18a19f5c166|ledger=0af8e06a0117db5fb670141113b6b4a9cd85f577ac53daeb5f67fad7ca264272|max-window=3600|max-entries=64|max-runs=1|consume-before-seed|signed-review-evidence|descriptive-only|no-production";
pub const V5_AUTHORITY_POLICY_SHA256: &str =
    "875dc542d1bf1335443a1bdbca966d075de2ea5c9f160d28dba962acf4157f7d";
pub const HELDOUT_CELL_KEYS_SHA256: &str =
    "47c4ccd274beacaa490dbb875aa310f783117971d22a4f2b225b28ffcbf5b9e9";

const FROZEN_FIXTURE: &[u8] =
    include_bytes!("../fixtures/falsification-pilot-v5.preregistration.json");

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReplacementPreregistrationV5 {
    pub schema_version: String,
    pub experiment_id: String,
    pub scope: String,
    pub frozen_before_results: bool,
    pub result_artifact: Option<String>,
    pub implementation_baseline_commit: String,
    pub predecessor_review: PredecessorReview,
    pub contract_pins: ContractPins,
    pub authority: AuthorityPlan,
    pub canonical_cells: CanonicalCells,
    pub seed: SeedPlan,
    pub orchestration: OrchestrationPlan,
    pub analysis: AnalysisPlan,
    pub resource_caps: ResourceCaps,
    pub disposition: Disposition,
    pub review: ReviewPlan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PredecessorReview {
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
pub struct ContractPins {
    pub world_schema: String,
    pub cell_schema: String,
    pub runner_schema: String,
    pub report_schema: String,
    pub runner_implementation: String,
    pub signed_authorization_schema: String,
    pub signature_domain: String,
    pub envelope_schema: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuthorityPlan {
    pub ed25519_verification_key_hex: String,
    pub ledger_canonical_path: String,
    pub ledger_namespace_sha256: String,
    pub authority_policy: String,
    pub authority_policy_sha256: String,
    pub max_validity_window_seconds: u64,
    pub max_ledger_entries: usize,
    pub max_runs: u32,
    pub clock_source: String,
    pub consumption: String,
    pub review_evidence_source: String,
    pub authorization_artifact: Option<String>,
    pub execution_authorized: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CanonicalCells {
    pub match_id_rule: String,
    pub heldout_cell_keys: Vec<String>,
    pub heldout_cell_keys_sha256: String,
    pub heldout_cell_set_derivation: String,
    pub training_cells_per_report: u32,
    pub application_cells_per_report: u32,
    pub targets_per_cell: u32,
    pub methods_per_target: u32,
    pub evaluator_control_cell: String,
    pub deterministic_repeat_cell: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SeedPlan {
    pub commitment_sha256: String,
    pub tracked_secret_material: bool,
    pub custody: String,
    pub access_rule: String,
    pub runtime_provenance: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OrchestrationPlan {
    pub owning_api: String,
    pub order: String,
    pub failure_semantics: String,
    pub output_semantics: String,
    pub output_overwrite: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisPlan {
    pub calibration: String,
    pub unsupported_mapping: String,
    pub dense_differential: String,
    pub evaluator_control: String,
    pub report_validity: String,
    pub decision_semantics: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceCaps {
    pub authorization_json_bytes: usize,
    pub preregistration_json_bytes: usize,
    pub world_json_bytes: usize,
    pub execution_json_bytes: usize,
    pub report_and_envelope_json_bytes: usize,
    pub seed_file_bytes: usize,
    pub rational_encoding_bytes: usize,
    pub rational_integer_digits: usize,
    pub max_cells_per_report: usize,
    pub max_rows_per_cell: usize,
    pub max_rows_per_report: usize,
    pub max_method_executions_per_cell: usize,
    pub max_path_expansions: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Disposition {
    pub interpretation: String,
    pub candidate_status: String,
    pub no_propagation_status: String,
    pub candidate_advancement_authorized: bool,
    pub production_authorized: bool,
    pub advancement_rule: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewPlan {
    pub exact_target_review_status: String,
    pub required_unresolved_blockers: u32,
    pub required_unresolved_majors: u32,
    pub seed_access_before_authorization: bool,
    pub authorization_before_approving_review: bool,
}

impl ReplacementPreregistrationV5 {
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

    pub fn canonical_heldout_cell_set_sha256(&self) -> Result<String, OracleError> {
        self.validate()?;
        canonical_heldout_cell_set_sha256(
            &Self::frozen_fixture_sha256(),
            &ImplementationIdentity::Frozen(FROZEN_V5_IMPLEMENTATION_BASELINE.into()),
        )
        .map_err(invalid)
    }

    pub fn validate(&self) -> Result<(), OracleError> {
        if self.schema_version != REPLACEMENT_PREREGISTRATION_SCHEMA_V5
            || self.experiment_id != "standing-successor-replacement-v5"
            || self.scope != "synthetic-descriptive-falsification-only"
            || !self.frozen_before_results
            || self.result_artifact.is_some()
            || self.implementation_baseline_commit != FROZEN_V5_IMPLEMENTATION_BASELINE
        {
            return Err(invalid("v5 freeze identity or pre-result boundary changed"));
        }
        if self.predecessor_review.reviewed_commit != "41e1694e588b5201e0d8f297f01be4ffdd65eb8e"
            || self.predecessor_review.evidence_commit != "ab6a41e848aa98e9866a805aa06bb2e079a2a3b0"
            || self.predecessor_review.evidence_sha256
                != "b3a6b429ebdb2a422ecee881552572965fdc25e4bcf838e61576d9c919fb3161"
            || self.predecessor_review.verdict != "rejected"
            || (
                self.predecessor_review.blockers,
                self.predecessor_review.majors,
                self.predecessor_review.minors,
                self.predecessor_review.notes,
            ) != (6, 4, 0, 1)
        {
            return Err(invalid("v4 rejected-review lineage changed"));
        }
        self.validate_pins()?;
        self.validate_authority()?;
        self.validate_cells()?;
        self.validate_execution_contract()?;
        Ok(())
    }

    fn validate_pins(&self) -> Result<(), OracleError> {
        if self.contract_pins.world_schema != SUCCESSOR_WORLD_SCHEMA
            || self.contract_pins.cell_schema != SUCCESSOR_CELL_SCHEMA
            || self.contract_pins.runner_schema != SUCCESSOR_RUNNER_SCHEMA
            || self.contract_pins.report_schema != SUCCESSOR_REPORT_SCHEMA
            || self.contract_pins.runner_implementation != SUCCESSOR_RUNNER_IMPLEMENTATION
            || self.contract_pins.signed_authorization_schema != SIGNED_AUTHORIZATION_SCHEMA
            || self.contract_pins.signature_domain != SIGNATURE_DOMAIN
            || self.contract_pins.envelope_schema != HELDOUT_RUN_ENVELOPE_SCHEMA
        {
            return Err(invalid("v5 schema or implementation pin changed"));
        }
        Ok(())
    }

    fn validate_authority(&self) -> Result<(), OracleError> {
        if self.authority.ed25519_verification_key_hex != V5_AUTHORITY_VERIFICATION_KEY_HEX
            || self.authority.ledger_canonical_path != V5_LEDGER_CANONICAL_PATH
            || self.authority.ledger_namespace_sha256 != V5_LEDGER_NAMESPACE_SHA256
            || self.authority.authority_policy != V5_AUTHORITY_POLICY
            || self.authority.authority_policy_sha256 != V5_AUTHORITY_POLICY_SHA256
            || sha256(self.authority.ledger_canonical_path.as_bytes())
                != self.authority.ledger_namespace_sha256
            || sha256(self.authority.authority_policy.as_bytes())
                != self.authority.authority_policy_sha256
            || self.authority.max_validity_window_seconds != 3_600
            || self.authority.max_ledger_entries != 64
            || self.authority.max_runs != 1
            || self.authority.clock_source != "system-time-only-rechecked-through-finalization"
            || self.authority.consumption
                != "stable-handle-create-new-marker-write-sync-file-sync-parent-before-seed-open"
            || self.authority.review_evidence_source
                != "signed-claims-under-frozen-verification-key"
            || self.authority.authorization_artifact.is_some()
            || self.authority.execution_authorized
        {
            return Err(invalid("v5 sealed authority policy changed"));
        }
        Ok(())
    }

    fn validate_cells(&self) -> Result<(), OracleError> {
        let expected = [
            "honest-independent",
            "sparse-newcomer",
            "marginalized-cohort",
            "legitimate-team",
            "reciprocal-ring",
        ]
        .into_iter()
        .flat_map(|family| (0..4).map(move |replicate| format!("held-out/{family}/{replicate}")))
        .collect::<Vec<_>>();
        if self.canonical_cells.match_id_rule
            != "standing-successor-{split}-r{replicate};replicate-in-0..4"
            || self.canonical_cells.heldout_cell_keys != expected
            || sha256(&serde_json::to_vec(
                &self.canonical_cells.heldout_cell_keys,
            )?) != HELDOUT_CELL_KEYS_SHA256
            || self.canonical_cells.heldout_cell_keys_sha256 != HELDOUT_CELL_KEYS_SHA256
            || self.canonical_cells.heldout_cell_set_derivation
                != "sha256-canonical-ordered-v5-cell-identities-from-fixture-digest-and-implementation"
            || (
                self.canonical_cells.training_cells_per_report,
                self.canonical_cells.application_cells_per_report,
                self.canonical_cells.targets_per_cell,
                self.canonical_cells.methods_per_target,
            ) != (20, 20, 60, 9)
            || self.canonical_cells.evaluator_control_cell != "held-out/marginalized-cohort/0"
            || self.canonical_cells.deterministic_repeat_cell != "held-out/marginalized-cohort/0"
        {
            return Err(invalid(
                "v5 exact cell census or control coordinate changed",
            ));
        }
        Ok(())
    }

    fn validate_execution_contract(&self) -> Result<(), OracleError> {
        if self.seed.commitment_sha256 != V5_SEED_COMMITMENT_SHA256
            || self.seed.tracked_secret_material
            || self.seed.custody != "external-restricted-file-not-in-repository"
            || self.seed.access_rule
                != "only-inside-consumed-live-session-after-signature-ledger-and-policy-validation"
            || self.seed.runtime_provenance
                != "opaque-nonserializable-auth-digest-seed-commitment-cell-and-match-seed"
            || self.orchestration.owning_api
                != "replacement_preregistration_v5::execute_one_descriptive_heldout"
            || self.orchestration.order
                != "bounded-auth-load->fixed-policy-ledger-open->signature-check->durable-consume->bounded-seed-open->exact-20-training-plus-20-heldout->exact-recompute->session-validation->no-clobber-envelope-persist"
            || self.orchestration.failure_semantics
                != "any-post-consumption-failure-burns-nonce-closed"
            || self.orchestration.output_semantics
                != "one-world-bearing-envelope-authoritative-only-during-owning-live-session"
            || self.orchestration.output_overwrite
            || self.analysis.calibration != "training-only-fixed-four-bin-beta-1-1"
            || self.analysis.unsupported_mapping
                != "exact-one-half-for-full-population-loss-plus-separate-coverage"
            || self.analysis.dense_differential
                != "matched-full-60-target-raw-orientation-means-plus-support-difference"
            || self.analysis.evaluator_control
                != "absolute-change-in-cohort-labeled-proposition-brier-loss-v1-on-ordinary-vs-permuted-label-joins"
            || self.analysis.report_validity
                != "exact-world-bearing-recomputation-under-owning-live-session-only"
            || self.analysis.decision_semantics
                != "descriptive-falsification-only-no-threshold-promotion"
        {
            return Err(invalid(
                "v5 seed, orchestration, or analysis contract changed",
            ));
        }
        if self.resource_caps.authorization_json_bytes != AUTHORIZATION_JSON_MAX_BYTES
            || self.resource_caps.preregistration_json_bytes != PREREGISTRATION_JSON_MAX_BYTES
            || self.resource_caps.world_json_bytes != WORLD_JSON_MAX_BYTES
            || self.resource_caps.execution_json_bytes != EXECUTION_JSON_MAX_BYTES
            || self.resource_caps.report_and_envelope_json_bytes != REPORT_JSON_MAX_BYTES
            || self.resource_caps.seed_file_bytes != 65
            || self.resource_caps.rational_encoding_bytes != MAX_RATIONAL_ENCODED_LEN
            || self.resource_caps.rational_integer_digits != MAX_RATIONAL_INTEGER_DIGITS
            || self.resource_caps.max_cells_per_report != MAX_COMBINED_CELLS
            || self.resource_caps.max_rows_per_cell != MAX_ROWS_PER_CELL
            || self.resource_caps.max_rows_per_report != MAX_TOTAL_ROWS
            || self.resource_caps.max_method_executions_per_cell != MAX_METHOD_EXECUTIONS_PER_CELL
            || self.resource_caps.max_path_expansions != MAX_PATH_EXPANSIONS
        {
            return Err(invalid("v5 resource caps changed"));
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
            return Err(invalid("v5 disposition or pending-review boundary changed"));
        }
        Ok(())
    }
}

/// Sole public held-out entry point. It remains unusable until the frozen ledger exists and an
/// approving-review authorization signed by the frozen key is supplied.
pub fn execute_one_descriptive_heldout(paths: &HeldOutRunPaths) -> Result<String, OracleError> {
    let preregistration = ReplacementPreregistrationV5::from_frozen_fixture()?;
    preregistration.validate()?;
    let policy = FrozenRunPolicy::new(
        V5_AUTHORITY_VERIFICATION_KEY_HEX,
        ReplacementPreregistrationV5::frozen_fixture_sha256(),
        FROZEN_V5_IMPLEMENTATION_BASELINE,
        preregistration.canonical_heldout_cell_set_sha256()?,
        V5_SEED_COMMITMENT_SHA256,
        V5_AUTHORITY_POLICY_SHA256,
        V5_LEDGER_NAMESPACE_SHA256,
        PathBuf::from(V5_LEDGER_CANONICAL_PATH),
        preregistration.authority.max_validity_window_seconds,
        preregistration.authority.max_ledger_entries,
    );
    run_once(policy, paths)
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(message.into())
}
