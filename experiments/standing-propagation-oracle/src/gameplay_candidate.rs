//! Candidate/comparator execution boundary for source-frozen gameplay development cells.
//!
//! This module does not create held-out or production evidence. It ensures that a
//! gameplay cell claiming to evaluate the candidate actually executes
//! `ContextualTypedLipschiTrust-Exp-1` and the mandatory comparators from one
//! canonical synthetic world.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    candidate_world_adapter::world_to_candidate_manifest,
    comparators::{self, ComparatorMethod, ComparatorOutput, ComparatorParameters},
    execute,
    experiment_world::WorldArtifact,
    gameplay_control::{self, DerivedControl},
    model::{ControlDisposition, METHOD_FAMILY, Manifest, NodeLedger},
    rational::Rational,
    social_parameter_selection::{apply_parameters, credit},
    two_channel_passport::selected_gameplay_orientation,
};

pub const GAMEPLAY_EXECUTION_SCHEMA: &str = "ratahq.standing-gameplay-execution.development.v3";
pub const THRESHOLD_PROVENANCE: &str = "source-frozen-development-diagnostic";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssuranceDisposition {
    Supported,
    Contested,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LifecycleTreatment {
    #[default]
    Active,
    ExitAndReenter,
    Revoke,
    Delete,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameplayPolicy {
    pub assurance: AssuranceDisposition,
    pub lifecycle_treatment: LifecycleTreatment,
    pub lifecycle_subjects: BTreeSet<String>,
    pub known_common_control: BTreeMap<String, String>,
    pub unknown_control: BTreeMap<String, String>,
    pub dependency_time_factors: BTreeMap<String, Rational>,
    pub same_epoch_dependencies: BTreeSet<String>,
}

impl Default for GameplayPolicy {
    fn default() -> Self {
        Self {
            assurance: AssuranceDisposition::Supported,
            lifecycle_treatment: LifecycleTreatment::Active,
            lifecycle_subjects: BTreeSet::new(),
            known_common_control: BTreeMap::new(),
            unknown_control: BTreeMap::new(),
            dependency_time_factors: BTreeMap::new(),
            same_epoch_dependencies: BTreeSet::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CandidateExecutionState {
    Executed,
    AbstainedAssurance,
    RefusedUnknownControl,
    RefusedInactiveControl,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComparatorExecution {
    pub method: ComparatorMethod,
    pub input_sha256: String,
    pub output_sha256: String,
    pub output: ComparatorOutput,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameplayExecution {
    pub schema_version: String,
    pub threshold_provenance: String,
    pub method_family: String,
    pub parameter_set_id: String,
    pub confidence_policy_id: String,
    pub target: String,
    pub canonical_world_sha256: String,
    pub policy_sha256: String,
    pub control_authority_history_sha256: String,
    pub candidate_manifest_sha256: String,
    pub candidate_artifact_sha256: Option<String>,
    pub candidate_raw_orientation: Option<Rational>,
    pub candidate_contextual_orientation: Option<Rational>,
    pub candidate_state: CandidateExecutionState,
    pub excluded_same_epoch_count: usize,
    pub comparators: Vec<ComparatorExecution>,
    pub production_authorized: bool,
}

/// Test-only count of development executions actually performed, so a report's stored
/// executions can be compared with the work done (RESEARCH-07).
#[cfg(test)]
pub(crate) static DEVELOPMENT_EXECUTIONS_PERFORMED: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

pub fn execute_development_world(
    world: &WorldArtifact,
    target: &str,
    policy: &GameplayPolicy,
) -> Result<GameplayExecution, OracleError> {
    #[cfg(test)]
    DEVELOPMENT_EXECUTIONS_PERFORMED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    if world.spec.split_label == "held-out" {
        return Err(OracleError::Refused(
            "gameplay development adapter has no held-out capability".into(),
        ));
    }
    let policy_sha256 = digest(policy)?;
    let mut manifest = world_to_candidate_manifest(world)?;
    let canonical_world_sha256 = digest(&manifest)?;
    let (selected_parameters, selected_confidence, _) =
        selected_gameplay_orientation(&world.spec.family, &Rational::zero())?;
    apply_parameters(&mut manifest, &selected_parameters);
    let applied = apply_policy(&mut manifest, policy)?;
    let excluded_same_epoch_count = applied.excluded_same_epoch_count;
    let candidate_manifest_sha256 = digest(&manifest)?;

    let (candidate_state, candidate_artifact_sha256, candidate_raw_orientation) =
        if policy.assurance != AssuranceDisposition::Supported {
            (CandidateExecutionState::AbstainedAssurance, None, None)
        } else if let Some(refusal) = applied.control_refusal {
            (refusal, None, None)
        } else {
            let envelope = execute(&manifest)?;
            let terminal = envelope
                .artifact
                .iterations
                .last()
                .and_then(|iteration| iteration.nodes.iter().find(|node| node.node == target))
                .ok_or_else(|| OracleError::Invalid("candidate omitted gameplay target".into()))?;
            (
                CandidateExecutionState::Executed,
                Some(envelope.artifact_sha256),
                Some(candidate_credit(terminal, selected_parameters.credit_rule)),
            )
        };
    let candidate_contextual_orientation = candidate_raw_orientation
        .as_ref()
        .map(|raw| selected_gameplay_orientation(&world.spec.family, raw))
        .transpose()?
        .and_then(|(_, _, orientation)| orientation);

    let comparators = ComparatorMethod::ALL
        .into_iter()
        .map(|method| execute_comparator(world, target, policy, method))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(GameplayExecution {
        schema_version: GAMEPLAY_EXECUTION_SCHEMA.into(),
        threshold_provenance: THRESHOLD_PROVENANCE.into(),
        method_family: METHOD_FAMILY.into(),
        parameter_set_id: selected_parameters.parameter_set_id,
        confidence_policy_id: selected_confidence.policy_id,
        target: target.into(),
        canonical_world_sha256,
        policy_sha256,
        control_authority_history_sha256: applied.control_authority_history_sha256,
        candidate_manifest_sha256,
        candidate_artifact_sha256,
        candidate_raw_orientation,
        candidate_contextual_orientation,
        candidate_state,
        excluded_same_epoch_count,
        comparators,
        production_authorized: false,
    })
}

fn candidate_credit(
    ledger: &NodeLedger,
    rule: crate::social_parameter_selection::CreditRule,
) -> Rational {
    credit(ledger, rule)
}

pub(crate) fn apply_policy_to_manifest(
    manifest: &mut Manifest,
    policy: &GameplayPolicy,
) -> Result<usize, OracleError> {
    let applied = apply_policy(manifest, policy)?;
    if applied.control_refusal.is_some() {
        return Err(OracleError::Refused(
            "authenticated gameplay authority refused unknown control".into(),
        ));
    }
    Ok(applied.excluded_same_epoch_count)
}

struct AppliedPolicy {
    excluded_same_epoch_count: usize,
    control_authority_history_sha256: String,
    control_refusal: Option<CandidateExecutionState>,
}

fn apply_policy(
    manifest: &mut Manifest,
    policy: &GameplayPolicy,
) -> Result<AppliedPolicy, OracleError> {
    let known_nodes = manifest
        .nodes
        .iter()
        .map(|node| node.coordinate.clone())
        .collect::<BTreeSet<_>>();
    let authority = gameplay_control::derive(
        &known_nodes,
        &policy.known_common_control,
        &policy.unknown_control,
        policy.lifecycle_treatment,
        &policy.lifecycle_subjects,
    )?;
    if let Some(control_refusal) = authority.refusal {
        return Ok(AppliedPolicy {
            excluded_same_epoch_count: 0,
            control_authority_history_sha256: authority.history_sha256,
            control_refusal: Some(control_refusal),
        });
    }
    for node in &mut manifest.nodes {
        match authority.dispositions.get(&node.coordinate) {
            Some(DerivedControl::Independent) => {}
            Some(DerivedControl::Common { budget_key }) => {
                node.budget_key = budget_key.clone();
                node.budget_class = "common-control".into();
                node.control_disposition = ControlDisposition::KnownCommonControl {
                    control_group_key: budget_key.clone(),
                    control_epoch: "gameplay-development-epoch-1".into(),
                };
            }
            None => {
                return Err(OracleError::Invalid(
                    "authenticated authority omitted a gameplay node".into(),
                ));
            }
        }
    }
    for edge in &mut manifest.edges {
        let source = manifest
            .nodes
            .iter()
            .find(|node| node.coordinate == edge.source)
            .expect("candidate adapter emitted an edge with a known source");
        edge.budget_key = source.budget_key.clone();
        if let Some(time_factor) = policy.dependency_time_factors.get(&edge.dependency_id) {
            edge.time_factor = time_factor.clone();
        }
    }
    let before = manifest.edges.len();
    manifest
        .edges
        .retain(|edge| !policy.same_epoch_dependencies.contains(&edge.dependency_id));
    Ok(AppliedPolicy {
        excluded_same_epoch_count: before - manifest.edges.len(),
        control_authority_history_sha256: authority.history_sha256,
        control_refusal: None,
    })
}

fn execute_comparator(
    world: &WorldArtifact,
    target: &str,
    policy: &GameplayPolicy,
    method: ComparatorMethod,
) -> Result<ComparatorExecution, OracleError> {
    let parameters = match method {
        ComparatorMethod::PlainPprEigenTrust => ComparatorParameters::ppr(Rational::new(1, 2), 8),
        ComparatorMethod::BoundedDepthPath => ComparatorParameters::bounded_path(2),
        _ => ComparatorParameters::none(),
    };
    let focal = world
        .cohorts
        .anchors
        .iter()
        .min()
        .ok_or_else(|| OracleError::Invalid("gameplay world has no anchor".into()))?;
    let mut input = world
        .comparator_input(method, focal, target, parameters)
        .map_err(|error| OracleError::Invalid(error.into()))?;
    for observation in &mut input.observations {
        if policy
            .same_epoch_dependencies
            .contains(&observation.dependency_id)
            || policy
                .dependency_time_factors
                .get(&observation.dependency_id)
                .is_some_and(Rational::is_zero)
        {
            observation.eligible_affirmative = false;
            observation.missing_reason = Some("gameplay-policy-excluded".into());
            observation.positive = Rational::zero();
            observation.negative = Rational::zero();
        }
    }
    input.nodes.sort();
    input
        .anchors
        .sort_by(|left, right| left.node.cmp(&right.node));
    input.observations.sort_by(|left, right| {
        (&left.source, &left.target, &left.dependency_id).cmp(&(
            &right.source,
            &right.target,
            &right.dependency_id,
        ))
    });
    let input_sha256 = digest(&input)?;
    let output = comparators::run(&input)?;
    let output_sha256 = digest(&output)?;
    Ok(ComparatorExecution {
        method,
        input_sha256,
        output_sha256,
        output,
    })
}

fn digest<T: Serialize>(value: &T) -> Result<String, OracleError> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}
