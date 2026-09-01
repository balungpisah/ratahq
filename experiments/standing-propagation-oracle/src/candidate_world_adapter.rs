//! Synthetic-world adapter for the rejected pilot-1 propagation candidate.
//!
//! This module deliberately consumes only the world's mechanism surface:
//! subjects, anchor IDs, evidence records, and synthetic quarantine flags.
//! Evaluator rows, latent labels, utility outcomes, topology annotations, and
//! non-anchor cohort labels are outside this boundary.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError, execute,
    experiment_world::{
        MAX_OBSERVATION_COUNT, MAX_POPULATION_SIZE, ObservationStatus,
        WORLD_ARTIFACT_SCHEMA_VERSION, WORLD_PUBLICATION_STATE, WorldArtifact,
    },
    model::{
        Anchor, ControlDisposition, Edge, InputKind, METHOD_FAMILY, Manifest, ModeScope, Node,
        Parameters, ResourceBudget, SCHEMA_VERSION,
    },
    rational::Rational,
    two_channel_synthetic_execution::HeldoutRunCapability,
};

pub const CANDIDATE_OUTPUT_SCHEMA_VERSION: &str = "ratahq.standing-candidate-world-output.v1";
pub const CANDIDATE_ADAPTER_VERSION: &str = "standing-candidate-world-adapter-v1";
pub const CANDIDATE_METHOD_RELEASE: &str = "method-release:falsification-pilot-v1";
pub const CANDIDATE_PARAMETER_SET: &str = "parameter-set:falsification-pilot-v1";
pub const CANDIDATE_PUBLICATION_STATE: &str = "quarantined-synthetic-experiment";
pub const CANDIDATE_DISPOSITION: &str = "rejected-no-propagation-retained";

pub const CANDIDATE_MAX_NODES: usize = MAX_POPULATION_SIZE as usize;
pub const CANDIDATE_MAX_EDGES: usize = MAX_OBSERVATION_COUNT as usize;
pub const CANDIDATE_MAX_TRACE_ATOMS: usize = 1_000_000;
pub const CANDIDATE_MAX_ITERATIONS: u32 = 8;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateWorldOutput {
    pub schema_version: String,
    pub adapter_version: String,
    pub target: String,
    pub exact_orientation: Rational,
    pub admitted_dependency_trace: Vec<String>,
    pub admitted_dependency_count: usize,
    pub excluded_missing_count: usize,
    pub excluded_negative_count: usize,
    pub oracle_artifact_sha256: String,
    pub publication_state: String,
    pub production_authorized: bool,
    pub candidate_disposition: String,
}

#[derive(Serialize)]
struct MechanismSnapshot<'a> {
    schema_version: &'a str,
    subjects: &'a [String],
    anchors: &'a [String],
    evidence: Vec<CanonicalEvidence<'a>>,
    synthetic: bool,
    population_aggregate_only: bool,
    publication_state: &'a str,
    production_authorized: bool,
}

#[derive(Serialize)]
struct CanonicalEvidence<'a> {
    source_id: &'a str,
    target_id: &'a str,
    dependency_id: &'a str,
    p: u32,
    n: u32,
    status: &'a ObservationStatus,
}

/// Convert the canonical mechanism surface of a synthetic world to the exact,
/// unchanged pilot-1 manifest.
pub fn world_to_candidate_manifest(world: &WorldArtifact) -> Result<Manifest, OracleError> {
    world_to_candidate_manifest_inner(world, false)
}

/// The same adapter behind the consumed synthetic-held-out capability. Keeping this crate-private
/// preserves the public refusal while allowing the one-use custodian to execute its sealed cells.
pub(crate) fn world_to_candidate_manifest_for_heldout(
    world: &WorldArtifact,
    _capability: &HeldoutRunCapability,
) -> Result<Manifest, OracleError> {
    world_to_candidate_manifest_inner(world, true)
}

fn world_to_candidate_manifest_inner(
    world: &WorldArtifact,
    heldout_authorized: bool,
) -> Result<Manifest, OracleError> {
    let mechanism = validate_and_canonicalize(world, heldout_authorized)?;
    let snapshot_digest = mechanism_digest(world, &mechanism)?;

    let nodes = mechanism
        .subjects
        .iter()
        .map(|coordinate| independent_node(coordinate))
        .collect();
    let anchors = mechanism
        .anchors
        .iter()
        .map(|node| Anchor {
            node: node.clone(),
            anchor_group: format!("anchor-group:{node}"),
            dependency_id: format!("anchor-dependency:{node}"),
            raw_weight: Rational::one(),
        })
        .collect();

    let incoming_paths = mechanism.admitted.iter().fold(
        BTreeMap::<&str, BTreeSet<String>>::new(),
        |mut index, record| {
            index
                .entry(record.target_id.as_str())
                .or_default()
                .insert(semantic_path_id(
                    &record.source_id,
                    &record.target_id,
                    &record.dependency_id,
                ));
            index
        },
    );
    let edges = mechanism
        .admitted
        .iter()
        .map(|record| {
            let mut predecessors = BTreeSet::from(["__anchor__".into()]);
            if let Some(incoming) = incoming_paths.get(record.source_id.as_str()) {
                predecessors.extend(incoming.iter().cloned());
            }
            let identity =
                route_identity(&record.source_id, &record.target_id, &record.dependency_id);
            let denominator = u64::from(record.p) + u64::from(record.n);
            Edge {
                edge_id: format!("edge:{identity}"),
                source: record.source_id.clone(),
                target: record.target_id.clone(),
                edge_type: "synthetic-support".into(),
                semantic_path_id: format!("path:{identity}"),
                path_authority_digest: format!("path-authority:{identity}"),
                allowed_predecessor_path_ids: predecessors,
                dependency_id: record.dependency_id.clone(),
                dependency_class: "independent".into(),
                affirmative_strength: Rational::new(i64::from(record.p), denominator as i64),
                attenuation: Rational::one(),
                time_factor: Rational::one(),
                influence_principal: principal(&record.source_id),
                budget_key: principal(&record.source_id),
                eligible_affirmative: true,
            }
        })
        .collect();

    Ok(Manifest {
        schema_version: SCHEMA_VERSION.into(),
        mode: ModeScope::InternalExperiment,
        input_kind: InputKind::Synthetic,
        scenario_id: format!("candidate-world:{snapshot_digest}"),
        snapshot_digest: format!("sha256:{snapshot_digest}"),
        method_release: CANDIDATE_METHOD_RELEASE.into(),
        method_family: METHOD_FAMILY.into(),
        parameter_set: CANDIDATE_PARAMETER_SET.into(),
        nodes,
        anchors,
        edges,
        parameters: Parameters {
            restart_probability: Rational::new(1, 2),
            distance_decay: Rational::one(),
            max_contributing_depth: 2,
            convergence_epsilon: None,
            canonical_principal_budgets: BTreeMap::from([
                ("common-control".into(), Rational::new(1, 2)),
                ("human".into(), Rational::new(1, 2)),
            ]),
            dependency_discounts: BTreeMap::from([("independent".into(), Rational::one())]),
        },
        resource_budget: ResourceBudget {
            max_nodes: CANDIDATE_MAX_NODES,
            max_edges: CANDIDATE_MAX_EDGES,
            max_trace_atoms: CANDIDATE_MAX_TRACE_ATOMS,
            max_iterations: CANDIDATE_MAX_ITERATIONS,
        },
    })
}

/// Execute the candidate and extract one known target's exact terminal value.
pub fn execute_candidate_world(
    world: &WorldArtifact,
    target: &str,
) -> Result<CandidateWorldOutput, OracleError> {
    let mechanism = validate_and_canonicalize(world, false)?;
    if !mechanism
        .subjects
        .binary_search_by(|node| node.as_str().cmp(target))
        .is_ok()
    {
        return Err(OracleError::Invalid(format!("unknown target: {target}")));
    }
    let manifest = world_to_candidate_manifest(world)?;
    let admitted_dependency_trace: Vec<_> = manifest
        .edges
        .iter()
        .map(|edge| edge.dependency_id.clone())
        .collect();
    let envelope = execute(&manifest)?;
    if envelope.artifact.publication_state != "quarantined-internal-experiment"
        || envelope.artifact.production_authorized
    {
        return Err(OracleError::Refused(
            "candidate oracle artifact escaped its experimental quarantine".into(),
        ));
    }
    let exact_orientation = envelope
        .artifact
        .iterations
        .last()
        .and_then(|iteration| iteration.nodes.iter().find(|node| node.node == target))
        .map(|node| node.value.clone())
        .ok_or_else(|| OracleError::Conservation(format!("terminal target {target} missing")))?;

    Ok(CandidateWorldOutput {
        schema_version: CANDIDATE_OUTPUT_SCHEMA_VERSION.into(),
        adapter_version: CANDIDATE_ADAPTER_VERSION.into(),
        target: target.into(),
        exact_orientation,
        admitted_dependency_count: admitted_dependency_trace.len(),
        admitted_dependency_trace,
        excluded_missing_count: mechanism.excluded_missing_count,
        excluded_negative_count: mechanism.excluded_negative_count,
        oracle_artifact_sha256: envelope.artifact_sha256,
        publication_state: CANDIDATE_PUBLICATION_STATE.into(),
        production_authorized: false,
        candidate_disposition: CANDIDATE_DISPOSITION.into(),
    })
}

struct CanonicalMechanism<'a> {
    subjects: Vec<String>,
    anchors: Vec<String>,
    evidence: Vec<&'a crate::experiment_world::EvidenceRecord>,
    admitted: Vec<&'a crate::experiment_world::EvidenceRecord>,
    excluded_missing_count: usize,
    excluded_negative_count: usize,
}

fn validate_and_canonicalize(
    world: &WorldArtifact,
    heldout_authorized: bool,
) -> Result<CanonicalMechanism<'_>, OracleError> {
    // A held-out successor world may reach the rejected Pilot-1 candidate only through the
    // crate-owned sealed run path. This public adapter intentionally has no authority parameter,
    // so an artifact carrying the canonical held-out label must fail before any manifest or
    // candidate output is computed. Training, development, and the runner's private quarantined
    // projection remain available for deterministic synthetic testing.
    if world.spec.split_label == "held-out" && !heldout_authorized {
        return Err(OracleError::Refused(
            "public candidate-world adapter has no held-out run capability".into(),
        ));
    }
    if world.schema_version != WORLD_ARTIFACT_SCHEMA_VERSION {
        return Err(invalid("unsupported world artifact schema version"));
    }
    if !world.synthetic
        || !world.population_aggregate_only
        || world.publication_state != WORLD_PUBLICATION_STATE
        || world.production_authorized
    {
        return Err(OracleError::Refused(
            "world violates the synthetic quarantine boundary".into(),
        ));
    }
    if world.subjects.is_empty() || world.subjects.len() > CANDIDATE_MAX_NODES {
        return Err(resource(format!(
            "subject count must be in 1..={CANDIDATE_MAX_NODES}"
        )));
    }
    if world.evidence.len() > CANDIDATE_MAX_EDGES {
        return Err(resource(format!(
            "evidence count exceeds {CANDIDATE_MAX_EDGES}"
        )));
    }

    let mut subjects = world.subjects.clone();
    subjects.sort();
    if subjects.iter().any(|value| value.trim().is_empty())
        || subjects.windows(2).any(|pair| pair[0] == pair[1])
    {
        return Err(invalid("subjects must be unique nonempty synthetic IDs"));
    }
    let known: BTreeSet<_> = subjects.iter().map(String::as_str).collect();
    let mut anchors = world.cohorts.anchors.clone();
    anchors.sort();
    if anchors.is_empty()
        || anchors
            .iter()
            .any(|anchor| !known.contains(anchor.as_str()))
        || anchors.windows(2).any(|pair| pair[0] == pair[1])
    {
        return Err(invalid("anchors must be unique known subject IDs"));
    }

    let mut evidence: Vec<_> = world.evidence.iter().collect();
    evidence.sort_by(|left, right| {
        (&left.source_id, &left.target_id, &left.dependency_id).cmp(&(
            &right.source_id,
            &right.target_id,
            &right.dependency_id,
        ))
    });
    let mut dependencies = BTreeSet::new();
    let mut excluded_missing_count = 0;
    let mut excluded_negative_count = 0;
    let mut admitted = Vec::new();
    for record in &evidence {
        if !known.contains(record.source_id.as_str())
            || !known.contains(record.target_id.as_str())
            || record.source_id == record.target_id
        {
            return Err(invalid("evidence has an unknown endpoint or self-loop"));
        }
        if record.dependency_id.trim().is_empty()
            || !dependencies.insert(record.dependency_id.as_str())
        {
            return Err(invalid(
                "evidence dependency IDs must be explicit and unique",
            ));
        }
        match record.status {
            ObservationStatus::MissingAccess if record.p == 0 && record.n == 0 => {
                excluded_missing_count += 1;
            }
            ObservationStatus::Present
                if record.p.checked_add(record.n).is_some_and(|sum| sum > 0) =>
            {
                if record.p > 0 {
                    admitted.push(*record);
                } else {
                    excluded_negative_count += 1;
                }
            }
            _ => return Err(invalid("evidence mass disagrees with observation status")),
        }
    }

    Ok(CanonicalMechanism {
        subjects,
        anchors,
        evidence,
        admitted,
        excluded_missing_count,
        excluded_negative_count,
    })
}

fn mechanism_digest(
    world: &WorldArtifact,
    mechanism: &CanonicalMechanism<'_>,
) -> Result<String, OracleError> {
    let canonical = MechanismSnapshot {
        schema_version: &world.schema_version,
        subjects: &mechanism.subjects,
        anchors: &mechanism.anchors,
        evidence: mechanism
            .evidence
            .iter()
            .map(|record| CanonicalEvidence {
                source_id: &record.source_id,
                target_id: &record.target_id,
                dependency_id: &record.dependency_id,
                p: record.p,
                n: record.n,
                status: &record.status,
            })
            .collect(),
        synthetic: world.synthetic,
        population_aggregate_only: world.population_aggregate_only,
        publication_state: &world.publication_state,
        production_authorized: world.production_authorized,
    };
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&canonical)?)
    ))
}

fn independent_node(coordinate: &str) -> Node {
    let principal = principal(coordinate);
    Node {
        coordinate: coordinate.into(),
        semantic_class: "synthetic-claim".into(),
        influence_principal: principal.clone(),
        source_class: "human".into(),
        budget_key: principal,
        budget_class: "human".into(),
        control_disposition: ControlDisposition::KnownIndependent,
        participation_epoch: format!("participation:{coordinate}"),
        source_person_provenance_epoch: format!("provenance:{coordinate}"),
        clip_cap: Rational::one(),
    }
}

fn principal(coordinate: &str) -> String {
    format!("principal:{coordinate}")
}

fn route_identity(source: &str, target: &str, dependency: &str) -> String {
    format!("{source}:{target}:{dependency}")
}

fn semantic_path_id(source: &str, target: &str, dependency: &str) -> String {
    format!("path:{}", route_identity(source, target, dependency))
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(message.into())
}

fn resource(message: impl Into<String>) -> OracleError {
    OracleError::Resource(message.into())
}
