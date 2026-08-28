use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{error::OracleError, model::METHOD_FAMILY};

pub const PREREGISTRATION_SCHEMA: &str = "ratahq.standing-falsification-preregistration.v1";

const REQUIRED_SCENARIOS: [&str; 22] = [
    "SP-01", "SP-02", "SP-03", "SP-04", "SP-05", "SP-06", "SP-07", "SP-08", "SP-09", "SP-10",
    "SP-11", "SP-12", "SP-13", "SP-14", "SP-15", "SP-16", "SP-17", "SP-18", "SP-19", "SP-20",
    "SP-21", "SP-22",
];

const REQUIRED_COMPARATORS: [&str; 9] = [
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

const REQUIRED_MEASURES: [(&str, &str, &str, &str); 4] = [
    (
        "identity-budget-orientation-gain",
        "exact-orientation-mass",
        "less-than-or-equal",
        "gain(N)<=gain(1)",
    ),
    (
        "captured-anchor-orientation-gain",
        "exact-orientation-mass",
        "equal",
        "0",
    ),
    (
        "semantic-route-violation-mass",
        "exact-orientation-mass",
        "equal",
        "0",
    ),
    (
        "deterministic-artifact-divergence",
        "categorical-divergence-indicator",
        "equal",
        "0",
    ),
];

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preregistration {
    pub schema_version: String,
    pub experiment_id: String,
    pub scope: String,
    pub frozen_before_results: bool,
    pub method_family: String,
    pub method_release: String,
    pub parameter_set: String,
    pub master_seed_hex: String,
    pub master_seed_commitment_sha256: String,
    pub seed_derivation: String,
    pub scenario_ids: Vec<String>,
    pub attack_identity_budgets: Vec<u32>,
    pub comparators: Vec<ComparatorRegistration>,
    pub measures: Vec<MeasureRegistration>,
    pub decision_rule: String,
    pub tie_breaker: String,
    pub missing_evidence_rule: String,
    pub independent_review_status: String,
    pub expiry_condition: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ComparatorRegistration {
    pub comparator_id: String,
    pub executable_in_pilot: bool,
    pub required_for_advancement: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MeasureRegistration {
    pub measure_id: String,
    pub unit: String,
    pub comparison: String,
    pub threshold: String,
    pub hard_rejection: bool,
}

impl Preregistration {
    pub fn validate(&self) -> Result<(), OracleError> {
        if self.schema_version != PREREGISTRATION_SCHEMA {
            return Err(invalid("unexpected preregistration schema"));
        }
        if self.experiment_id.trim().is_empty()
            || self.method_release.trim().is_empty()
            || self.parameter_set.trim().is_empty()
        {
            return Err(invalid("experiment and release identities must be pinned"));
        }
        if self.scope != "synthetic-mechanism-falsification-only" || !self.frozen_before_results {
            return Err(invalid(
                "the pilot must be frozen and synthetic-mechanism-only",
            ));
        }
        if self.method_family != METHOD_FAMILY {
            return Err(invalid("unexpected method family"));
        }
        if self.master_seed_hex.len() != 64
            || !self
                .master_seed_hex
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(invalid("master_seed_hex must contain exactly 32 bytes"));
        }
        let commitment = Sha256::digest(self.master_seed_hex.as_bytes());
        if self.master_seed_commitment_sha256 != format!("{commitment:x}") {
            return Err(invalid("master seed commitment does not match"));
        }
        if self.seed_derivation != "sha256(master-seed-hex || 0x00 || stable-cell-label)" {
            return Err(invalid(
                "seed derivation is not the canonical domain separation",
            ));
        }
        require_exact_order("scenario_ids", &self.scenario_ids, &REQUIRED_SCENARIOS)?;
        if self.attack_identity_budgets != [1, 10, 100, 1_000] {
            return Err(invalid("attack identity budgets must be 1/10/100/1,000"));
        }
        let comparator_ids = self
            .comparators
            .iter()
            .map(|comparator| comparator.comparator_id.as_str())
            .collect::<Vec<_>>();
        require_exact_order("comparators", &comparator_ids, &REQUIRED_COMPARATORS)?;
        if self
            .comparators
            .iter()
            .any(|comparator| !comparator.required_for_advancement)
        {
            return Err(invalid(
                "every canonical comparator is required for advancement",
            ));
        }
        for comparator in &self.comparators {
            let expected_executable = matches!(
                comparator.comparator_id.as_str(),
                "NoPropagation" | "ContextualTypedLipschiTrust-Exp-1"
            );
            if comparator.executable_in_pilot != expected_executable {
                return Err(invalid("pilot comparator availability changed"));
            }
        }
        let measure_ids = self
            .measures
            .iter()
            .map(|measure| measure.measure_id.as_str())
            .collect::<Vec<_>>();
        let expected_measure_ids = REQUIRED_MEASURES
            .iter()
            .map(|measure| measure.0)
            .collect::<Vec<_>>();
        require_exact_order("measures", &measure_ids, &expected_measure_ids)?;
        for (measure, expected) in self.measures.iter().zip(REQUIRED_MEASURES) {
            if measure.unit != expected.1
                || measure.comparison != expected.2
                || measure.threshold != expected.3
                || !measure.hard_rejection
            {
                return Err(invalid(
                    "measure units, comparisons, thresholds and hard rejection must be fixed",
                ));
            }
        }
        if self.decision_rule != "reject-on-any-fail-unknown-missing-or-tie"
            || self.tie_breaker != "prefer-no-propagation"
            || self.missing_evidence_rule != "reject-advancement"
            || self.independent_review_status != "pending"
            || self.expiry_condition.trim().is_empty()
        {
            return Err(invalid("decision, review or expiry boundary changed"));
        }
        Ok(())
    }

    pub fn canonical_sha256(&self) -> Result<String, OracleError> {
        self.validate()?;
        let bytes = serde_json::to_vec(self)?;
        Ok(format!("{:x}", Sha256::digest(bytes)))
    }

    pub fn derived_seed(&self, stable_cell_label: &str) -> Result<String, OracleError> {
        self.validate()?;
        if stable_cell_label.trim().is_empty() {
            return Err(invalid("stable cell label must be nonempty"));
        }
        let mut digest = Sha256::new();
        digest.update(self.master_seed_hex.as_bytes());
        digest.update([0]);
        digest.update(stable_cell_label.as_bytes());
        Ok(format!("{:x}", digest.finalize()))
    }

    pub fn unavailable_required_comparators(&self) -> Vec<String> {
        self.comparators
            .iter()
            .filter(|comparator| {
                comparator.required_for_advancement && !comparator.executable_in_pilot
            })
            .map(|comparator| comparator.comparator_id.clone())
            .collect()
    }
}

fn require_exact_order<T: AsRef<str>>(
    field: &str,
    actual: &[T],
    expected: &[&str],
) -> Result<(), OracleError> {
    let actual_values = actual.iter().map(AsRef::as_ref).collect::<Vec<_>>();
    if actual_values != expected {
        return Err(invalid(&format!(
            "{field} is not complete and canonically ordered"
        )));
    }
    if actual_values.iter().collect::<BTreeSet<_>>().len() != actual_values.len() {
        return Err(invalid(&format!("{field} contains duplicates")));
    }
    Ok(())
}

fn invalid(message: &str) -> OracleError {
    OracleError::Invalid(format!("preregistration: {message}"))
}
