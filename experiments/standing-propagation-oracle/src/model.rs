use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::rational::Rational;

pub const SCHEMA_VERSION: &str = "ratahq.standing-oracle.synthetic.v1";
pub const METHOD_FAMILY: &str = "ContextualTypedLipschiTrust-Exp-1";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModeScope {
    InternalExperiment,
    Common,
    RecipientRelative,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum InputKind {
    Synthetic,
    LawfulReplay,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: String,
    pub mode: ModeScope,
    pub input_kind: InputKind,
    pub scenario_id: String,
    pub snapshot_digest: String,
    pub method_release: String,
    pub method_family: String,
    pub parameter_set: String,
    pub nodes: Vec<Node>,
    pub anchors: Vec<Anchor>,
    pub edges: Vec<Edge>,
    pub parameters: Parameters,
    pub resource_budget: ResourceBudget,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub coordinate: String,
    pub semantic_class: String,
    pub influence_principal: String,
    pub source_class: String,
    pub budget_key: String,
    pub budget_class: String,
    pub control_disposition: ControlDisposition,
    pub participation_epoch: String,
    pub source_person_provenance_epoch: String,
    pub clip_cap: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ControlDisposition {
    KnownIndependent,
    KnownCommonControl {
        control_group_key: String,
        control_epoch: String,
    },
    ProvisionalOrContested {
        identity_resolution_case: String,
        case_epoch: String,
    },
    AuthorizedOpaqueGroup {
        opaque_control_key: String,
        control_epoch: String,
    },
    UnknownOrUnavailable {
        reason_class: String,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub node: String,
    pub anchor_group: String,
    pub dependency_id: String,
    pub raw_weight: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub edge_id: String,
    pub source: String,
    pub target: String,
    pub edge_type: String,
    pub semantic_path_id: String,
    pub path_authority_digest: String,
    pub allowed_predecessor_path_ids: BTreeSet<String>,
    pub dependency_id: String,
    pub dependency_class: String,
    pub affirmative_strength: Rational,
    pub attenuation: Rational,
    pub time_factor: Rational,
    pub influence_principal: String,
    pub budget_key: String,
    pub eligible_affirmative: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Parameters {
    pub restart_probability: Rational,
    pub distance_decay: Rational,
    pub max_contributing_depth: u32,
    pub convergence_epsilon: Option<Rational>,
    pub canonical_principal_budgets: BTreeMap<String, Rational>,
    pub dependency_discounts: BTreeMap<String, Rational>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceBudget {
    pub max_nodes: usize,
    pub max_edges: usize,
    pub max_trace_atoms: usize,
    pub max_iterations: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct RouteKey {
    pub budget_key: String,
    pub influence_principal: String,
    pub control_disposition: ControlDisposition,
    pub source: String,
    pub target: String,
    pub edge_type: String,
    pub semantic_path_id: String,
    pub path_authority_digest: String,
    pub allowed_predecessor_path_ids: BTreeSet<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct SourceHop {
    pub source: String,
    pub target: String,
    pub influence_principal: String,
    pub control_disposition: ControlDisposition,
    pub budget_key: String,
    pub source_participation_epoch: String,
    pub source_person_provenance_epoch: String,
    pub dependency_id: String,
    pub dependency_class: String,
    pub edge_type: String,
    pub semantic_path_id: String,
    pub path_authority_digest: String,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct TraceKey {
    pub anchor_group: String,
    pub hops: Vec<SourceHop>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WeightedRoute {
    pub dependency_id: String,
    pub dependency_class: String,
    pub route: RouteKey,
    pub source_participation_epoch: String,
    pub source_person_provenance_epoch: String,
    pub retained_weight: Rational,
    pub dependency_allocation: Rational,
    pub discounted_weight: Rational,
    pub principal_budgeted_weight: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DependencySink {
    pub dependency_id: String,
    pub copy_loss: Rational,
    pub allocation_loss: Rational,
    pub discount_loss: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PrincipalBudgetSink {
    pub budget_key: String,
    pub budget_class: String,
    pub input_mass: Rational,
    pub allocated_mass: Rational,
    pub clipped_mass: Rational,
    pub unused_budget: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TraceAtom {
    pub mass: Rational,
    pub trace: TraceKey,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NodeLedger {
    pub node: String,
    pub value: Rational,
    pub anchor_origin: Rational,
    pub depth_positive: Rational,
    pub atoms: Vec<TraceAtom>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SinkLedger {
    pub sink: String,
    pub value: Rational,
    pub anchor_origin: Rational,
    pub depth_positive: Rational,
    pub atoms: Vec<TraceAtom>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct IterationArtifact {
    pub depth: u32,
    pub nodes: Vec<NodeLedger>,
    pub sinks: Vec<SinkLedger>,
    pub delta_l1: Rational,
    pub residual_bound: Rational,
    pub conservation_left: Rational,
    pub conservation_right: Rational,
    pub full_mass: Rational,
    pub anchor_origin: Rational,
    pub depth_positive: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MatrixEntry {
    pub source: String,
    pub target: String,
    pub weight: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StopReason {
    Epsilon,
    HardDepth,
    AnchorOnlyComparator,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OracleArtifact {
    pub schema_version: String,
    pub scenario_id: String,
    pub snapshot_digest: String,
    pub method_release: String,
    pub method_family: String,
    pub parameter_set: String,
    pub mode: ModeScope,
    pub publication_state: String,
    pub production_authorized: bool,
    pub anchor_vector: BTreeMap<String, Rational>,
    pub routes: Vec<WeightedRoute>,
    pub dependency_sinks: Vec<DependencySink>,
    pub principal_budget_sinks: Vec<PrincipalBudgetSink>,
    pub transition_matrix: Vec<MatrixEntry>,
    pub contraction_l1: Rational,
    pub iterations: Vec<IterationArtifact>,
    pub stop_reason: StopReason,
    pub actual_depth: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ArtifactEnvelope {
    pub artifact_sha256: String,
    pub artifact: OracleArtifact,
}
