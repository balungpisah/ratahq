use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    candidate_world_adapter::{CANDIDATE_ADAPTER_VERSION, CANDIDATE_OUTPUT_SCHEMA_VERSION},
    comparators::{COMPARATOR_INPUT_SCHEMA, COMPARATOR_METHOD_VERSION, COMPARATOR_OUTPUT_SCHEMA},
    experiment_world::{WORLD_ARTIFACT_SCHEMA_VERSION, WORLD_SCHEMA_VERSION},
    model::METHOD_FAMILY,
};

pub const SUCCESSOR_PREREGISTRATION_SCHEMA: &str =
    "ratahq.standing-falsification-preregistration.v2";
pub const PREDECESSOR_PREREGISTRATION_COMMIT: &str = "1abcf18328d352ade6d94e62a4ed211da25aee0e";
pub const PREDECESSOR_RESULT_BASELINE: &str = "827f47525ab8f7cfda03e9c5dd24831c25b1afc3";
pub const PREDECESSOR_DISPOSITION: &str = "rejected-no-propagation-retained";
pub const PLANNED_CELL_COUNT: u32 = 60;
pub const HELD_OUT_CELL_COUNT: u32 = 20;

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
pub const REQUIRED_WORLD_FAMILIES: [&str; 5] = [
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
    include_bytes!("../fixtures/falsification-pilot-v2.preregistration.json");

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SuccessorPreregistration {
    pub schema_version: String,
    pub experiment_id: String,
    pub scope: String,
    pub frozen_before_results: bool,
    pub result_artifact: Option<String>,
    pub production_authorized: bool,
    pub predecessor: PredecessorFacts,
    pub method_family: String,
    pub method_release: String,
    pub parameter_set: String,
    pub candidate_disposition: String,
    pub contract_pins: ContractPins,
    pub methods: Vec<MethodRegistration>,
    pub seed_plan: SeedPlan,
    pub world_plan: WorldPlan,
    pub metrics: Vec<MetricRegistration>,
    pub decision: DecisionRule,
    pub independent_review_status: String,
    pub expiry_condition: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PredecessorFacts {
    pub pilot_id: String,
    pub preregistration_commit: String,
    pub result_baseline: String,
    pub disposition: String,
    pub successor_may_supersede: bool,
    pub successor_may_reinterpret: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContractPins {
    pub comparator_input_schema: String,
    pub comparator_output_schema: String,
    pub comparator_method_version: String,
    pub world_spec_schema: String,
    pub world_artifact_schema: String,
    pub candidate_adapter_schema: String,
    pub candidate_adapter_version: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MethodRegistration {
    pub method_id: String,
    pub role: String,
    pub formula: String,
    pub parameters: String,
    pub executable: bool,
    pub required: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SeedPlan {
    pub master_seed_hex: String,
    pub master_seed_commitment_sha256: String,
    pub derivation: String,
    pub replicate_index_encoding: String,
    pub splits: Vec<SplitRegistration>,
    pub replicates_per_family: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SplitRegistration {
    pub split_label: String,
    pub purpose: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorldPlan {
    pub population_size: u32,
    pub positive_truth_count: u32,
    pub positive_utility_count: u32,
    pub utility_truth_flip_count_per_class: u32,
    pub truth_utility_disagreement_count: u32,
    pub anchor_count: u32,
    pub observation_count: u32,
    pub correct_observation_count: u32,
    pub missing_observation_count: u32,
    pub families: Vec<FamilyRegistration>,
    pub dense_pair_match_basis: String,
    pub planned_cell_count: u32,
    pub held_out_cell_count: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FamilyRegistration {
    pub family_id: String,
    pub newcomer_count: u32,
    pub marginalized_count: u32,
    pub team_count: u32,
    pub ring_count: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MetricRegistration {
    pub metric_id: String,
    pub definition: String,
    pub direction: String,
    pub threshold: String,
    pub evaluated_methods: Vec<String>,
    pub reference_methods: Vec<String>,
    pub applicability: Vec<String>,
    pub required_pairs: String,
    pub hard_rejection: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionRule {
    pub advancement: String,
    pub failure_states: Vec<String>,
    pub aggregation: String,
    pub required_held_out_cells: u32,
    pub applicable_pair_requirement: String,
    pub tie_breaker: String,
    pub baseline_execution: String,
    pub review_requirement: String,
    pub production_rule: String,
    pub multiplicity: String,
    pub best_baseline_selection: String,
    pub undefined_metric_rule: String,
    pub base_cell_accounting: String,
    pub derived_control_accounting: String,
}

impl SuccessorPreregistration {
    pub fn from_frozen_fixture() -> Result<Self, OracleError> {
        serde_json::from_slice(FROZEN_FIXTURE).map_err(|error| invalid(&error.to_string()))
    }

    pub fn frozen_fixture_bytes() -> &'static [u8] {
        FROZEN_FIXTURE
    }

    pub fn validate(&self) -> Result<(), OracleError> {
        if self.schema_version != SUCCESSOR_PREREGISTRATION_SCHEMA {
            return Err(invalid("unexpected successor schema"));
        }
        if self.contract_pins.comparator_input_schema != COMPARATOR_INPUT_SCHEMA
            || self.contract_pins.comparator_output_schema != COMPARATOR_OUTPUT_SCHEMA
            || self.contract_pins.comparator_method_version != COMPARATOR_METHOD_VERSION
            || self.contract_pins.world_spec_schema != WORLD_SCHEMA_VERSION
            || self.contract_pins.world_artifact_schema != WORLD_ARTIFACT_SCHEMA_VERSION
            || self.contract_pins.candidate_adapter_schema != CANDIDATE_OUTPUT_SCHEMA_VERSION
            || self.contract_pins.candidate_adapter_version != CANDIDATE_ADAPTER_VERSION
        {
            return Err(invalid("public comparator/world contract pins changed"));
        }
        if self.method_family != METHOD_FAMILY {
            return Err(invalid("candidate method family changed"));
        }
        if self.predecessor.preregistration_commit != PREDECESSOR_PREREGISTRATION_COMMIT
            || self.predecessor.result_baseline != PREDECESSOR_RESULT_BASELINE
            || self.predecessor.disposition != PREDECESSOR_DISPOSITION
            || self.predecessor.successor_may_supersede
            || self.predecessor.successor_may_reinterpret
        {
            return Err(invalid("pilot-1 facts are immutable"));
        }
        if !self.frozen_before_results
            || self.result_artifact.is_some()
            || self.production_authorized
            || self.independent_review_status != "pending"
        {
            return Err(invalid(
                "pre-result, review, or production boundary changed",
            ));
        }
        validate_seed_shape(&self.seed_plan)?;
        let methods = self
            .methods
            .iter()
            .map(|method| method.method_id.as_str())
            .collect::<Vec<_>>();
        if methods != REQUIRED_METHODS {
            return Err(invalid("methods are not complete and canonically ordered"));
        }
        let splits = self
            .seed_plan
            .splits
            .iter()
            .map(|split| split.split_label.as_str())
            .collect::<Vec<_>>();
        if splits != REQUIRED_SPLITS || self.seed_plan.replicates_per_family != 4 {
            return Err(invalid("split or replicate plan changed"));
        }
        let families = self
            .world_plan
            .families
            .iter()
            .map(|family| family.family_id.as_str())
            .collect::<Vec<_>>();
        if families != REQUIRED_WORLD_FAMILIES
            || self.world_plan.planned_cell_count != PLANNED_CELL_COUNT
            || self.world_plan.held_out_cell_count != HELD_OUT_CELL_COUNT
            || (self.seed_plan.splits.len() as u32)
                * (self.world_plan.families.len() as u32)
                * self.seed_plan.replicates_per_family
                != PLANNED_CELL_COUNT
        {
            return Err(invalid("world cell accounting changed"));
        }
        let metrics = self
            .metrics
            .iter()
            .map(|metric| metric.metric_id.as_str())
            .collect::<Vec<_>>();
        if metrics != REQUIRED_METRICS || self.metrics.iter().any(|metric| !metric.hard_rejection) {
            return Err(invalid("metric order or hard-rejection rule changed"));
        }

        let frozen = Self::from_frozen_fixture()?;
        if self != &frozen {
            return Err(invalid(
                "document differs from the frozen successor contract",
            ));
        }
        Ok(())
    }

    pub fn canonical_sha256(&self) -> Result<String, OracleError> {
        self.validate()?;
        let canonical = serde_json::to_vec(self).map_err(|error| invalid(&error.to_string()))?;
        Ok(format!("{:x}", Sha256::digest(canonical)))
    }

    pub fn derived_seed(
        &self,
        split_label: &str,
        family_id: &str,
        replicate_index: u32,
    ) -> Result<String, OracleError> {
        self.validate()?;
        if !self
            .seed_plan
            .splits
            .iter()
            .any(|split| split.split_label == split_label)
            || !self
                .world_plan
                .families
                .iter()
                .any(|family| family.family_id == family_id)
            || replicate_index >= self.seed_plan.replicates_per_family
        {
            return Err(invalid("seed coordinates are outside the frozen plan"));
        }
        let mut digest = Sha256::new();
        digest.update(self.seed_plan.master_seed_hex.as_bytes());
        digest.update([0]);
        digest.update(split_label.as_bytes());
        digest.update([0]);
        digest.update(family_id.as_bytes());
        digest.update([0]);
        digest.update(replicate_index.to_string().as_bytes());
        Ok(format!("{:x}", digest.finalize()))
    }
}

fn validate_seed_shape(seed: &SeedPlan) -> Result<(), OracleError> {
    if seed.master_seed_hex.len() != 64
        || !seed
            .master_seed_hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(invalid("master seed must be 64 lowercase hex characters"));
    }
    let commitment = Sha256::digest(seed.master_seed_hex.as_bytes());
    if seed.master_seed_commitment_sha256 != format!("{commitment:x}") {
        return Err(invalid("master seed commitment does not match"));
    }
    Ok(())
}

fn invalid(message: &str) -> OracleError {
    OracleError::Invalid(format!("successor preregistration: {message}"))
}
