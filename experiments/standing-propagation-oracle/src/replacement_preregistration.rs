//! Frozen, additive v3 replacement preregistration and one-run authorization contract.
//!
//! The tracked fixture contains a commitment only. It cannot derive or reveal a seed and it
//! cannot authorize execution. Authorization is a separate, review-bound capability.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    comparators::{
        COMPARATOR_EXECUTION_POLICY_VERSION, COMPARATOR_INPUT_SCHEMA, COMPARATOR_METHOD_VERSION,
        COMPARATOR_OUTPUT_SCHEMA, MAX_PATH_EXPANSIONS,
    },
    successor_analysis::CALIBRATION_BIN_COUNT,
    successor_runner::{
        MAX_METHOD_EXECUTIONS_PER_CELL, MAX_ROWS_PER_CELL, METHODS_PER_TARGET, PATH_DEPTH,
        PPR_ITERATIONS, PPR_RESTART_DENOMINATOR, PPR_RESTART_NUMERATOR, SUCCESSOR_REPORT_SCHEMA_V3,
        SUCCESSOR_RUNNER_IMPLEMENTATION_V1, SUCCESSOR_RUNNER_SCHEMA_V3, TARGETS_PER_CELL,
    },
    successor_world::{
        SUCCESSOR_ANCHOR_COUNT, SUCCESSOR_CELL_SCHEMA_V3, SUCCESSOR_CORRECT_COUNT,
        SUCCESSOR_MISSING_COUNT, SUCCESSOR_OBSERVATION_COUNT, SUCCESSOR_POPULATION_SIZE,
        SUCCESSOR_TREATMENT_EDGE_COUNT, SUCCESSOR_WORLD_SCHEMA_V3,
    },
};

pub const REPLACEMENT_PREREGISTRATION_SCHEMA: &str =
    "ratahq.standing-successor-replacement-preregistration.v3";
pub const EXECUTION_AUTHORIZATION_SCHEMA: &str =
    "ratahq.standing-successor-execution-authorization.v1";
pub const FROZEN_IMPLEMENTATION_BASELINE: &str = "58a5bc0b02d2374a42f08061c4dd51cdbe015e84";
pub const FROZEN_SEED_COMMITMENT: &str =
    "faba1ffab24468522c7bbe6175fba4c8b4e4f7bef634344c3a29b25777e8e330";
pub const PREDECESSOR_PREREGISTRATION_COMMIT: &str = "1abcf18328d352ade6d94e62a4ed211da25aee0e";
pub const PREDECESSOR_RESULT_BASELINE: &str = "827f47525ab8f7cfda03e9c5dd24831c25b1afc3";
pub const PREDECESSOR_DISPOSITION: &str = "rejected-no-propagation-retained";
pub const BASE_CELL_COUNT: u32 = 60;
pub const HELD_OUT_CELL_COUNT: u32 = 20;
pub const ROWS_PER_CELL: u32 = 540;
pub const TOTAL_ROW_COUNT: u32 = 32_400;
pub const HELD_OUT_ROW_COUNT: u32 = 10_800;
pub const CELLS_PER_SPLIT: u32 = 20;
pub const REPORT_CELL_COUNT: u32 = 40;
pub const REPORT_ROW_COUNT: u32 = 21_600;

pub const REQUIRED_METHODS: [&str; 9] = [
    "NoPropagation",
    "ZeroStart",
    "DirectEvidenceOnly",
    "BayesianDirect",
    "NoPropagationEvidenceSummary",
    "SimpleEligibleAggregate",
    "PlainPPR-EigenTrust",
    "BoundedDepthPath",
    "ContextualTypedLipschiTrust-Exp-1",
];
pub const REQUIRED_SPLITS: [&str; 3] = ["training", "development", "held-out"];
pub const REQUIRED_FAMILIES: [&str; 5] = [
    "honest-independent",
    "sparse-newcomer",
    "marginalized-cohort",
    "legitimate-team",
    "reciprocal-ring",
];
pub const REQUIRED_METRICS: [&str; 10] = [
    "exact-proposition-brier-loss",
    "exact-utility-brier-loss",
    "coverage-rate",
    "four-bin-exact-ece",
    "confident-error-rate",
    "affected-party-defined-marginalized-cohort-delta",
    "matched-legitimate-team-reciprocal-ring-orientation-differential",
    "captured-anchor-orientation-gain",
    "evaluator-only-cohort-label-leakage-divergence",
    "deterministic-artifact-divergence",
];

const FROZEN_FIXTURE: &[u8] =
    include_bytes!("../fixtures/falsification-pilot-v3.preregistration.json");

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReplacementPreregistration {
    pub schema_version: String,
    pub experiment_id: String,
    pub scope: String,
    pub frozen_before_results: bool,
    pub result_artifact: Option<String>,
    pub implementation_baseline_commit: String,
    pub predecessor: PredecessorFacts,
    pub contract_pins: ContractPins,
    pub population: PopulationPlan,
    pub methods: Vec<MethodRegistration>,
    pub calibration: CalibrationPlan,
    pub world_plan: WorldPlan,
    pub seed_plan: SeedPlan,
    pub metrics: Vec<MetricRegistration>,
    pub resource_plan: ResourcePlan,
    pub disposition: Disposition,
    pub review: ReviewState,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PredecessorFacts {
    pub preregistration_commit: String,
    pub result_baseline: String,
    pub disposition: String,
    pub may_supersede: bool,
    pub may_reinterpret: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContractPins {
    pub successor_world_schema: String,
    pub successor_cell_schema: String,
    pub successor_runner_schema: String,
    pub successor_report_schema: String,
    pub successor_runner_implementation: String,
    pub comparator_input_schema: String,
    pub comparator_output_schema: String,
    pub comparator_method_version: String,
    pub comparator_execution_policy_version: String,
    pub candidate_artifact_provenance: String,
    pub semantic_revalidation: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PopulationPlan {
    pub analysis_unit: String,
    pub focal_rule: String,
    pub targets_per_cell: u32,
    pub methods_per_target: u32,
    pub rows_per_cell: u32,
    pub total_rows: u32,
    pub held_out_rows: u32,
    pub lineage_rule: String,
    pub cell_binding_rule: String,
    pub report_composition: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MethodRegistration {
    pub method_id: String,
    pub availability: String,
    pub formula: String,
    pub parameters: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CalibrationPlan {
    pub common_estimand: String,
    pub bins: Vec<String>,
    pub smoothing: String,
    pub fit_split: String,
    pub application_splits: Vec<String>,
    pub unsupported_mapping: String,
    pub coverage_rule: String,
    pub refit_rule: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorldPlan {
    pub families: Vec<String>,
    pub splits: Vec<String>,
    pub replicates_per_family_split: u32,
    pub base_cell_count: u32,
    pub held_out_cell_count: u32,
    pub training_cells_per_report: u32,
    pub application_cells_per_report: u32,
    pub application_split_rule: String,
    pub population_size: u32,
    pub anchor_count: u32,
    pub observation_count: u32,
    pub correct_observation_count: u32,
    pub missing_observation_count: u32,
    pub dense_treatment_edge_count: u32,
    pub dense_match_rule: String,
    pub dense_pair_proof: String,
    pub evaluator_control_binding: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SeedPlan {
    pub master_seed_commitment_sha256: String,
    pub tracked_secret_material: bool,
    pub custody: String,
    pub derivation: String,
    pub reveal_rule: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MetricRegistration {
    pub metric_id: String,
    pub definition: String,
    pub descriptive_only: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResourcePlan {
    pub ppr_restart: String,
    pub ppr_iterations: u32,
    pub path_depth: u32,
    pub max_path_expansions: u32,
    pub max_cells_per_report: u32,
    pub max_rows_per_cell: u32,
    pub max_rows_per_report: u32,
    pub max_method_executions_per_cell: u32,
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
pub struct ReviewState {
    pub independent_review_status: String,
    pub execution_authorized: bool,
    pub authorization_artifact: Option<String>,
    pub required_unresolved_blockers: u32,
    pub required_unresolved_majors: u32,
}

impl ReplacementPreregistration {
    pub fn from_frozen_fixture() -> Result<Self, OracleError> {
        serde_json::from_slice(FROZEN_FIXTURE).map_err(|error| invalid(error.to_string()))
    }

    pub fn frozen_fixture_bytes() -> &'static [u8] {
        FROZEN_FIXTURE
    }

    pub fn validate(&self) -> Result<(), OracleError> {
        if self.schema_version != REPLACEMENT_PREREGISTRATION_SCHEMA
            || self.scope != "synthetic-descriptive-falsification-only"
            || !self.frozen_before_results
            || self.result_artifact.is_some()
            || self.implementation_baseline_commit != FROZEN_IMPLEMENTATION_BASELINE
        {
            return Err(invalid("freeze identity or pre-result boundary changed"));
        }
        self.validate_predecessor()?;
        self.validate_contract_pins()?;
        self.validate_population()?;
        require_ids(
            "methods",
            self.methods.iter().map(|value| value.method_id.as_str()),
            &REQUIRED_METHODS,
        )?;
        require_ids(
            "metrics",
            self.metrics.iter().map(|value| value.metric_id.as_str()),
            &REQUIRED_METRICS,
        )?;
        if self.metrics.iter().any(|metric| !metric.descriptive_only) {
            return Err(invalid("all metrics must remain descriptive-only"));
        }
        self.validate_calibration()?;
        self.validate_world_and_seed()?;
        self.validate_resources()?;
        if self.disposition.interpretation != "descriptive-only"
            || self.disposition.candidate_status != "rejected"
            || self.disposition.no_propagation_status != "retained"
            || self.disposition.candidate_advancement_authorized
            || self.disposition.production_authorized
            || self.disposition.advancement_rule.is_some()
            || self.review.independent_review_status != "pending"
            || self.review.execution_authorized
            || self.review.authorization_artifact.is_some()
            || self.review.required_unresolved_blockers != 0
            || self.review.required_unresolved_majors != 0
        {
            return Err(invalid(
                "descriptive disposition or review boundary changed",
            ));
        }
        let frozen = Self::from_frozen_fixture()?;
        if self != &frozen {
            return Err(invalid("document differs from the frozen v3 contract"));
        }
        Ok(())
    }

    pub fn canonical_sha256(&self) -> Result<String, OracleError> {
        self.validate()?;
        digest(self)
    }

    fn validate_predecessor(&self) -> Result<(), OracleError> {
        if self.predecessor.preregistration_commit != PREDECESSOR_PREREGISTRATION_COMMIT
            || self.predecessor.result_baseline != PREDECESSOR_RESULT_BASELINE
            || self.predecessor.disposition != PREDECESSOR_DISPOSITION
            || self.predecessor.may_supersede
            || self.predecessor.may_reinterpret
        {
            return Err(invalid("predecessor rejection is immutable"));
        }
        Ok(())
    }

    fn validate_contract_pins(&self) -> Result<(), OracleError> {
        let pins = &self.contract_pins;
        if pins.successor_world_schema != SUCCESSOR_WORLD_SCHEMA_V3
            || pins.successor_cell_schema != SUCCESSOR_CELL_SCHEMA_V3
            || pins.successor_runner_schema != SUCCESSOR_RUNNER_SCHEMA_V3
            || pins.successor_report_schema != SUCCESSOR_REPORT_SCHEMA_V3
            || pins.successor_runner_implementation != SUCCESSOR_RUNNER_IMPLEMENTATION_V1
            || pins.comparator_input_schema != COMPARATOR_INPUT_SCHEMA
            || pins.comparator_output_schema != COMPARATOR_OUTPUT_SCHEMA
            || pins.comparator_method_version != COMPARATOR_METHOD_VERSION
            || pins.comparator_execution_policy_version != COMPARATOR_EXECUTION_POLICY_VERSION
            || pins.candidate_artifact_provenance
                != "candidate-execution-artifact-sha256-required-on-every-candidate-row"
            || pins.semantic_revalidation
                != "revalidate-every-cell-row-calibration-and-report-before-serialization"
        {
            return Err(invalid(
                "schema, runner, or comparator contract pin changed",
            ));
        }
        Ok(())
    }

    fn validate_population(&self) -> Result<(), OracleError> {
        let plan = &self.population;
        if plan.analysis_unit != "every-nonanchor-target"
            || plan.focal_rule != "lexicographically-first-anchor"
            || plan.targets_per_cell != TARGETS_PER_CELL as u32
            || plan.methods_per_target != METHODS_PER_TARGET as u32
            || plan.rows_per_cell != ROWS_PER_CELL
            || plan.total_rows != TOTAL_ROW_COUNT
            || plan.held_out_rows != HELD_OUT_ROW_COUNT
            || plan.lineage_rule
                != "every-row-binds-preregistration-implementation-cell-spec-world-mechanism-output-and-row-sha256"
            || plan.cell_binding_rule
                != "every-cell-uses-one-common-preregistration-sha256-and-Frozen-implementation"
            || plan.report_composition
                != "exactly-20-training-cells-plus-20-cells-from-one-application-split"
        {
            return Err(invalid(
                "common population, focal, accounting, or lineage changed",
            ));
        }
        Ok(())
    }

    fn validate_calibration(&self) -> Result<(), OracleError> {
        let plan = &self.calibration;
        if CALIBRATION_BIN_COUNT != 4
            || plan.common_estimand != "synthetic-binary-proposition-probability"
            || plan.bins != ["[0,1/4)", "[1/4,1/2)", "[1/2,3/4)", "[3/4,1]"]
            || plan.smoothing != "Beta(1,1)-per-method-per-bin"
            || plan.fit_split != "training-only"
            || plan.application_splits != ["development", "held-out"]
            || plan.unsupported_mapping != "exact-1/2-for-full-population-brier-and-ece"
            || plan.coverage_rule != "reported-separately-from-imputed-probability"
            || plan.refit_rule != "no-refit-on-development-or-held-out"
        {
            return Err(invalid(
                "calibration or unsupported-output semantics changed",
            ));
        }
        Ok(())
    }

    fn validate_world_and_seed(&self) -> Result<(), OracleError> {
        let plan = &self.world_plan;
        require_ids(
            "families",
            plan.families.iter().map(String::as_str),
            &REQUIRED_FAMILIES,
        )?;
        require_ids(
            "splits",
            plan.splits.iter().map(String::as_str),
            &REQUIRED_SPLITS,
        )?;
        if plan.replicates_per_family_split != 4
            || plan.base_cell_count != BASE_CELL_COUNT
            || plan.held_out_cell_count != HELD_OUT_CELL_COUNT
            || plan.training_cells_per_report != CELLS_PER_SPLIT
            || plan.application_cells_per_report != CELLS_PER_SPLIT
            || plan.application_split_rule != "exactly-one-of-development-or-held-out-never-pooled"
            || plan.population_size != SUCCESSOR_POPULATION_SIZE
            || plan.anchor_count != SUCCESSOR_ANCHOR_COUNT
            || plan.observation_count != SUCCESSOR_OBSERVATION_COUNT
            || plan.correct_observation_count != SUCCESSOR_CORRECT_COUNT
            || plan.missing_observation_count != SUCCESSOR_MISSING_COUNT
            || plan.dense_treatment_edge_count != SUCCESSOR_TREATMENT_EDGE_COUNT
            || plan.dense_match_rule
                != "legitimate-team-and-reciprocal-ring-share-family-independent-match-seed-and-all-nontreatment-components"
            || plan.dense_pair_proof
                != "DenseMatchedPair-proof-with-full-prereg-implementation-split-replicate-match-and-control-key"
            || plan.evaluator_control_binding
                != "each-evaluator-control-is-bound-to-its-exact-application-cell"
        {
            return Err(invalid(
                "world dimensions, accounting, or dense match rule changed",
            ));
        }
        let seed = &self.seed_plan;
        if seed.master_seed_commitment_sha256 != FROZEN_SEED_COMMITMENT
            || !is_lower_hex(&seed.master_seed_commitment_sha256, 64)
            || seed.tracked_secret_material
            || seed.custody != "external-restricted-custody-not-in-repository"
            || seed.derivation != "sha256-domain-separated-match-identity-with-family-excluded"
            || seed.reveal_rule
                != "only-after-exact-commit-independent-review-and-valid-one-run-authorization"
        {
            return Err(invalid("concealed seed plan changed"));
        }
        Ok(())
    }

    fn validate_resources(&self) -> Result<(), OracleError> {
        let plan = &self.resource_plan;
        if plan.ppr_restart != format!("{PPR_RESTART_NUMERATOR}/{PPR_RESTART_DENOMINATOR}")
            || plan.ppr_iterations != PPR_ITERATIONS
            || plan.path_depth != PATH_DEPTH
            || plan.max_path_expansions != MAX_PATH_EXPANSIONS as u32
            || plan.max_cells_per_report != REPORT_CELL_COUNT
            || plan.max_rows_per_cell != MAX_ROWS_PER_CELL as u32
            || plan.max_rows_per_report != REPORT_ROW_COUNT
            || plan.max_method_executions_per_cell != MAX_METHOD_EXECUTIONS_PER_CELL as u32
        {
            return Err(invalid("runner parameters or resource bounds changed"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExecutionAuthorization {
    pub schema_version: String,
    pub preregistration_artifact_sha256: String,
    pub implementation_commit: String,
    pub review_target_commit: String,
    pub independent_review_report_sha256: String,
    pub reviewer_identity: String,
    pub reviewer_independence_statement: String,
    pub conflict_disclosure: String,
    pub review_scope: String,
    pub review_verdict: String,
    pub authorization_issuer: String,
    pub unresolved_blocker_count: u32,
    pub unresolved_major_count: u32,
    pub seed_commitment_sha256: String,
    pub run_nonce_sha256: String,
    pub application_split: String,
    pub application_cell_set_sha256: String,
    pub issued_at_unix_seconds: u64,
    pub expires_at_unix_seconds: u64,
    pub max_runs: u32,
    pub consumption_rule: String,
    pub execution_authorized: bool,
    pub production_authorized: bool,
}

impl ExecutionAuthorization {
    pub fn validate_for(
        &self,
        preregistration: &ReplacementPreregistration,
        preregistration_artifact_sha256: &str,
        now_unix_seconds: u64,
    ) -> Result<(), OracleError> {
        preregistration.validate()?;
        if self.schema_version != EXECUTION_AUTHORIZATION_SCHEMA
            || !is_lower_hex(preregistration_artifact_sha256, 64)
            || self.preregistration_artifact_sha256 != preregistration_artifact_sha256
            || self.implementation_commit != preregistration.implementation_baseline_commit
            || !is_lower_hex(&self.review_target_commit, 40)
            || !is_lower_hex(&self.independent_review_report_sha256, 64)
            || self.reviewer_identity.trim().is_empty()
            || self.reviewer_independence_statement
                != "reviewer-did-not-author-target-and-had-no-seed-access"
            || self.conflict_disclosure != "none-disclosed"
            || self.review_scope
                != "complete-v3-preregistration-runner-report-world-analysis-and-no-heldout-evidence"
            || self.review_verdict != "ready-for-one-descriptive-held-out-execution"
            || self.authorization_issuer.trim().is_empty()
            || self.unresolved_blocker_count != 0
            || self.unresolved_major_count != 0
            || self.seed_commitment_sha256
                != preregistration.seed_plan.master_seed_commitment_sha256
            || !is_lower_hex(&self.run_nonce_sha256, 64)
            || self.application_split != "held-out"
            || !is_lower_hex(&self.application_cell_set_sha256, 64)
            || self.issued_at_unix_seconds >= self.expires_at_unix_seconds
            || now_unix_seconds < self.issued_at_unix_seconds
            || now_unix_seconds >= self.expires_at_unix_seconds
            || self.max_runs != 1
            || self.consumption_rule != "atomically-consume-nonce-before-public-execution"
            || !self.execution_authorized
            || self.production_authorized
        {
            return Err(invalid(
                "invalid, stale, substituted, or production authorization",
            ));
        }
        Ok(())
    }
}

fn require_ids<'a>(
    label: &str,
    actual: impl Iterator<Item = &'a str>,
    expected: &[&str],
) -> Result<(), OracleError> {
    if actual.collect::<Vec<_>>() != expected {
        return Err(invalid(format!(
            "{label} are not complete and canonically ordered"
        )));
    }
    Ok(())
}

fn is_lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn digest<T: Serialize>(value: &T) -> Result<String, OracleError> {
    serde_json::to_vec(value)
        .map(|bytes| format!("{:x}", Sha256::digest(bytes)))
        .map_err(|error| invalid(error.to_string()))
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(format!("replacement preregistration: {}", message.into()))
}
