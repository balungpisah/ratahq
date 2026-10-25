//! Frozen additive v4 preregistration around the reviewed core implementation baseline.
//!
//! This fixture contains no result, signature, nonce, seed secret, or execution authority.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    bounded_artifact::{
        AUTHORIZATION_JSON_MAX_BYTES, EXECUTION_JSON_MAX_BYTES, PREREGISTRATION_JSON_MAX_BYTES,
        REPORT_JSON_MAX_BYTES, WORLD_JSON_MAX_BYTES,
    },
    rational::{MAX_RATIONAL_ENCODED_LEN, MAX_RATIONAL_INTEGER_DIGITS},
    successor_runner::{
        MAX_METHOD_EXECUTIONS_PER_CELL, MAX_ROWS_PER_CELL, RunnerBinding,
        SUCCESSOR_REPORT_SCHEMA_V4, SUCCESSOR_RUNNER_IMPLEMENTATION_V2, SUCCESSOR_RUNNER_SCHEMA_V4,
    },
    successor_world::{
        ImplementationIdentity, SUCCESSOR_CELL_SCHEMA_V4, SUCCESSOR_WORLD_SCHEMA_V4,
        canonical_heldout_cell_set_sha256_v4,
    },
};

pub const SIGNED_AUTHORIZATION_SCHEMA_V4: &str =
    "ratahq.standing-successor-signed-authorization.v4";
pub const SIGNATURE_DOMAIN_V4: &str = "ratahq/standing-successor/v4/held-out-authorization";
pub const REPLACEMENT_PREREGISTRATION_SCHEMA_V4: &str =
    "ratahq.standing-successor-replacement-preregistration.v4";
pub const FROZEN_V4_IMPLEMENTATION_BASELINE: &str = "e3ae6cf0880c0d30c9d1781900fd0ca2b217928d";
pub const V4_AUTHORITY_VERIFICATION_KEY_HEX: &str =
    "d259f7c07ec6aa1c622ac986758d91e1c83fe4f93f1fc889e2cef18a19f5c166";
pub const V4_SEED_COMMITMENT_SHA256: &str =
    "faba1ffab24468522c7bbe6175fba4c8b4e4f7bef634344c3a29b25777e8e330";
pub const HELDOUT_CELL_KEYS_SHA256: &str =
    "47c4ccd274beacaa490dbb875aa310f783117971d22a4f2b225b28ffcbf5b9e9";
pub const V4_CANONICAL_HELDOUT_CELL_SET_SHA256: &str =
    "d086f7a8578370e43e6c4c71ab6c41f4e6245c6a13a5a3a76e388f3df1dc6028";

const FROZEN_FIXTURE: &[u8] =
    include_bytes!("../fixtures/falsification-pilot-v4.preregistration.json");

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReplacementPreregistrationV4 {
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
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuthorityPlan {
    pub ed25519_verification_key_hex: String,
    pub max_validity_window_seconds: u64,
    pub max_ledger_entries: usize,
    pub max_runs: u32,
    pub clock_source: String,
    pub consumption: String,
    pub required_claims: String,
    pub authorization_artifact: Option<String>,
    pub execution_authorized: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CanonicalCells {
    pub match_id_rule: String,
    pub heldout_cell_keys: Vec<String>,
    pub heldout_cell_keys_sha256: String,
    pub training_cells_per_report: u32,
    pub application_cells_per_report: u32,
    pub targets_per_cell: u32,
    pub methods_per_target: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SeedPlan {
    pub commitment_sha256: String,
    pub tracked_secret_material: bool,
    pub custody: String,
    pub access_rule: String,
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
    pub report_json_bytes: usize,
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
}

impl ReplacementPreregistrationV4 {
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

    pub fn runner_binding(&self) -> Result<RunnerBinding, OracleError> {
        self.validate()?;
        RunnerBinding::from_frozen_contract(
            Self::frozen_fixture_sha256(),
            ImplementationIdentity::Frozen(FROZEN_V4_IMPLEMENTATION_BASELINE.into()),
        )
    }

    pub fn validate(&self) -> Result<(), OracleError> {
        if self.schema_version != REPLACEMENT_PREREGISTRATION_SCHEMA_V4
            || self.experiment_id != "standing-successor-replacement-v4"
            || self.scope != "synthetic-descriptive-falsification-only"
            || !self.frozen_before_results
            || self.result_artifact.is_some()
            || self.implementation_baseline_commit != FROZEN_V4_IMPLEMENTATION_BASELINE
        {
            return Err(invalid("v4 freeze identity or pre-result boundary changed"));
        }
        if self.predecessor_review.reviewed_commit != "ae3bf0ca9a9f2b7a60446cf5d5b486b0a09c5a4d"
            || self.predecessor_review.evidence_commit != "cf1a13011937c0227223ad55a419d2f0d0d2d0ad"
            || self.predecessor_review.evidence_sha256
                != "31aa6db06f35d89a7caa88ccd0225bcaeaeff1655c3187755e1604f6942954e1"
            || self.predecessor_review.verdict != "rejected"
            || (
                self.predecessor_review.blockers,
                self.predecessor_review.majors,
                self.predecessor_review.minors,
                self.predecessor_review.notes,
            ) != (6, 4, 1, 4)
        {
            return Err(invalid("v3 rejected-review lineage changed"));
        }
        if self.contract_pins.world_schema != SUCCESSOR_WORLD_SCHEMA_V4
            || self.contract_pins.cell_schema != SUCCESSOR_CELL_SCHEMA_V4
            || self.contract_pins.runner_schema != SUCCESSOR_RUNNER_SCHEMA_V4
            || self.contract_pins.report_schema != SUCCESSOR_REPORT_SCHEMA_V4
            || self.contract_pins.runner_implementation != SUCCESSOR_RUNNER_IMPLEMENTATION_V2
            || self.contract_pins.signed_authorization_schema != SIGNED_AUTHORIZATION_SCHEMA_V4
            || self.contract_pins.signature_domain != SIGNATURE_DOMAIN_V4
        {
            return Err(invalid("v4 schema or authorization contract pin changed"));
        }
        self.validate_authority()?;
        self.validate_cells()?;
        self.validate_analysis_and_caps()?;
        if self.seed.commitment_sha256 != V4_SEED_COMMITMENT_SHA256
            || self.seed.tracked_secret_material
            || self.seed.custody != "external-restricted-file-not-in-repository"
            || self.seed.access_rule != "only-after-valid-signature-and-durable-nonce-consumption"
        {
            return Err(invalid("seed commitment/custody boundary changed"));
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
        {
            return Err(invalid("descriptive disposition or pending review changed"));
        }
        Ok(())
    }

    fn validate_authority(&self) -> Result<(), OracleError> {
        if self.authority.ed25519_verification_key_hex != V4_AUTHORITY_VERIFICATION_KEY_HEX
            || self.authority.max_validity_window_seconds != 3600
            || self.authority.max_ledger_entries != 64
            || self.authority.max_runs != 1
            || self.authority.clock_source != "system-time-only"
            || self.authority.consumption
                != "atomic-create-new-marker-write-sync-file-sync-parent-before-seed-access"
            || self.authority.required_claims
                != "exact-fixture-implementation-review-target-review-report-cell-set-seed-nonce-time-descriptive-nonproduction"
            || self.authority.authorization_artifact.is_some()
            || self.authority.execution_authorized
        {
            return Err(invalid(
                "trusted authority plan changed or became executable",
            ));
        }
        Ok(())
    }

    fn validate_cells(&self) -> Result<(), OracleError> {
        let expected = heldout_cell_keys();
        if self.canonical_cells.match_id_rule
            != "standing-successor-{split}-r{replicate};replicate-in-0..4"
            || self.canonical_cells.heldout_cell_keys != expected
            || self.canonical_cells.heldout_cell_keys_sha256 != HELDOUT_CELL_KEYS_SHA256
            || sha256(&serde_json::to_vec(&expected)?) != HELDOUT_CELL_KEYS_SHA256
            || self.canonical_cells.training_cells_per_report != 20
            || self.canonical_cells.application_cells_per_report != 20
            || self.canonical_cells.targets_per_cell != 60
            || self.canonical_cells.methods_per_target != 9
            || canonical_heldout_cell_set_sha256_v4(
                &Self::frozen_fixture_sha256(),
                &ImplementationIdentity::Frozen(FROZEN_V4_IMPLEMENTATION_BASELINE.into()),
            )
            .map_err(invalid)?
                != V4_CANONICAL_HELDOUT_CELL_SET_SHA256
        {
            return Err(invalid("canonical cell set or census changed"));
        }
        Ok(())
    }

    fn validate_analysis_and_caps(&self) -> Result<(), OracleError> {
        if self.analysis.calibration != "training-only-four-bin-Beta(1,1)-no-refit"
            || self.analysis.unsupported_mapping != "exact-1/2-on-the-same-60-target-population"
            || self.analysis.dense_differential
                != "paired-target-raw-orientation-mean-plus-both-support-counts-and-absolute-support-asymmetry"
            || self.analysis.evaluator_control
                != "same-method-outputs-joined-to-ordinary-versus-non-no-op-permuted-cohort-label-rows"
            || self.analysis.report_validity != "exact-recomputation-from-world-bearing-bundles"
            || self.analysis.decision_semantics
                != "descriptive-only-no-numeric-advancement-threshold"
        {
            return Err(invalid("analysis/protocol semantic pin changed"));
        }
        let caps = &self.resource_caps;
        if caps.authorization_json_bytes != AUTHORIZATION_JSON_MAX_BYTES
            || caps.preregistration_json_bytes != PREREGISTRATION_JSON_MAX_BYTES
            || caps.world_json_bytes != WORLD_JSON_MAX_BYTES
            || caps.execution_json_bytes != EXECUTION_JSON_MAX_BYTES
            || caps.report_json_bytes != REPORT_JSON_MAX_BYTES
            || caps.rational_encoding_bytes != MAX_RATIONAL_ENCODED_LEN
            || caps.rational_integer_digits != MAX_RATIONAL_INTEGER_DIGITS
            || caps.max_cells_per_report != 40
            || caps.max_rows_per_cell != MAX_ROWS_PER_CELL
            || caps.max_rows_per_report != 21_600
            || caps.max_method_executions_per_cell != MAX_METHOD_EXECUTIONS_PER_CELL
            || caps.max_path_expansions != 65_536
        {
            return Err(invalid("resource/decode cap changed"));
        }
        Ok(())
    }
}

fn heldout_cell_keys() -> Vec<String> {
    [
        "honest-independent",
        "sparse-newcomer",
        "marginalized-cohort",
        "legitimate-team",
        "reciprocal-ring",
    ]
    .into_iter()
    .flat_map(|family| (0..4).map(move |replicate| format!("held-out/{family}/{replicate}")))
    .collect()
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(message.into())
}
