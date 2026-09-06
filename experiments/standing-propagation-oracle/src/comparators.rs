use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{OracleError, rational::Rational};

pub const COMPARATOR_INPUT_SCHEMA: &str = "ratahq.standing-comparator-input.v1";
pub const COMPARATOR_OUTPUT_SCHEMA: &str = "ratahq.standing-comparator-output.v1";
pub const COMPARATOR_METHOD_VERSION: &str = "standing-comparator-exact-v1";
pub const COMPARATOR_PUBLICATION_STATE: &str = "quarantined-synthetic-experiment";
pub const MAX_COMPARATOR_NODES: usize = 10_000;
pub const MAX_COMPARATOR_OBSERVATIONS: usize = 100_000;
pub const MAX_PPR_ITERATIONS: u32 = 64;
pub const MAX_PATH_DEPTH: u32 = 8;
/// Identifies the deterministic execution policy independently of the v1
/// comparator input/output schemas and formula version.
///
/// Replacement-run lineage must bind this value together with
/// [`MAX_PATH_EXPANSIONS`] so executions cannot silently use different work
/// limits while claiming the same policy. Changing the ceiling or accounting
/// rule requires a new policy version.
pub const COMPARATOR_EXECUTION_POLICY_VERSION: &str = "standing-comparator-execution-policy-v1";
/// Hard ceiling on BoundedDepthPath traversal expansions.
///
/// One expansion is charged immediately before inspecting an admitted
/// outgoing edge from a reached DFS search state. Edges subsequently rejected
/// by the simple-path or repeated-dependency guards still count. The search
/// refuses before inspecting expansion `MAX_PATH_EXPANSIONS + 1`.
pub const MAX_PATH_EXPANSIONS: usize = 65_536;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ComparatorMethod {
    ZeroStart,
    DirectEvidenceOnly,
    BayesianDirect,
    NoPropagationEvidenceSummary,
    SimpleEligibleAggregate,
    PlainPprEigenTrust,
    BoundedDepthPath,
}

impl ComparatorMethod {
    pub const ALL: [Self; 7] = [
        Self::ZeroStart,
        Self::DirectEvidenceOnly,
        Self::BayesianDirect,
        Self::NoPropagationEvidenceSummary,
        Self::SimpleEligibleAggregate,
        Self::PlainPprEigenTrust,
        Self::BoundedDepthPath,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::ZeroStart => "ZeroStart",
            Self::DirectEvidenceOnly => "DirectEvidenceOnly",
            Self::BayesianDirect => "BayesianDirect",
            Self::NoPropagationEvidenceSummary => "NoPropagationEvidenceSummary",
            Self::SimpleEligibleAggregate => "SimpleEligibleAggregate",
            Self::PlainPprEigenTrust => "PlainPPR-EigenTrust",
            Self::BoundedDepthPath => "BoundedDepthPath",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ComparatorAnchor {
    pub node: String,
    pub weight: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DirectObservation {
    pub source: String,
    pub target: String,
    pub positive: Rational,
    pub negative: Rational,
    pub missing_reason: Option<String>,
    pub eligible_affirmative: bool,
    pub dependency_id: String,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ComparatorParameters {
    pub restart_probability: Option<Rational>,
    pub ppr_iterations: Option<u32>,
    pub max_path_depth: Option<u32>,
}

impl ComparatorParameters {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn ppr(restart_probability: Rational, ppr_iterations: u32) -> Self {
        Self {
            restart_probability: Some(restart_probability),
            ppr_iterations: Some(ppr_iterations),
            max_path_depth: None,
        }
    }

    pub fn bounded_path(max_path_depth: u32) -> Self {
        Self {
            restart_probability: None,
            ppr_iterations: None,
            max_path_depth: Some(max_path_depth),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ComparatorInput {
    pub schema_version: String,
    pub method: ComparatorMethod,
    pub nodes: Vec<String>,
    pub anchors: Vec<ComparatorAnchor>,
    pub focal_observer: String,
    pub target_node: String,
    pub observations: Vec<DirectObservation>,
    pub parameters: ComparatorParameters,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ComparatorOutput {
    pub schema_version: String,
    pub method: ComparatorMethod,
    pub method_id: String,
    pub method_version: String,
    pub focal_observer: String,
    pub target_node: String,
    pub orientation: Option<Rational>,
    pub uncertainty: Rational,
    pub p_total: Rational,
    pub n_total: Rational,
    pub abstained: bool,
    pub missing_reason_counts: BTreeMap<String, u64>,
    pub dependency_trace: Vec<String>,
    pub selected_path_nodes: Vec<String>,
    pub publication_state: String,
    pub production_authorized: bool,
}

#[derive(Clone)]
struct CanonicalInput {
    method: ComparatorMethod,
    nodes: Vec<String>,
    anchors: Vec<ComparatorAnchor>,
    focal_observer: String,
    target_node: String,
    observations: Vec<DirectObservation>,
    parameters: ComparatorParameters,
}

#[derive(Clone)]
struct Admitted<'a> {
    observation: &'a DirectObservation,
    quality: Rational,
}

#[derive(Clone, Debug)]
struct PathChoice {
    score: Rational,
    nodes: Vec<String>,
    dependencies: Vec<String>,
    observations: Vec<DirectObservation>,
}

pub fn run(input: &ComparatorInput) -> Result<ComparatorOutput, OracleError> {
    let canonical = validate_and_canonicalize(input)?;
    match canonical.method {
        ComparatorMethod::ZeroStart => zero_start(&canonical),
        ComparatorMethod::DirectEvidenceOnly => direct_evidence_only(&canonical),
        ComparatorMethod::BayesianDirect => bayesian_direct(&canonical),
        ComparatorMethod::NoPropagationEvidenceSummary => {
            no_propagation_evidence_summary(&canonical)
        }
        ComparatorMethod::SimpleEligibleAggregate => simple_eligible_aggregate(&canonical),
        ComparatorMethod::PlainPprEigenTrust => plain_ppr_eigentrust(&canonical),
        ComparatorMethod::BoundedDepthPath => bounded_depth_path(&canonical),
    }
}

pub fn run_all(inputs: &[ComparatorInput]) -> Result<Vec<ComparatorOutput>, OracleError> {
    let mut by_method = BTreeMap::new();
    for input in inputs {
        if by_method.insert(input.method, input).is_some() {
            return Err(invalid("run_all received a duplicate comparator method"));
        }
    }
    let mut reference = None;
    for method in ComparatorMethod::ALL {
        let input = by_method
            .get(&method)
            .ok_or_else(|| invalid("run_all requires exactly one input per method"))?;
        let canonical = validate_and_canonicalize(input)?;
        if let Some(reference) = &reference {
            if !same_world(reference, &canonical) {
                return Err(invalid(
                    "run_all comparator inputs must describe one identical canonical world",
                ));
            }
        } else {
            reference = Some(canonical);
        }
    }
    ComparatorMethod::ALL
        .into_iter()
        .map(|method| {
            let input = by_method
                .get(&method)
                .ok_or_else(|| invalid("run_all requires exactly one input per method"))?;
            run(input)
        })
        .collect()
}

fn validate_and_canonicalize(input: &ComparatorInput) -> Result<CanonicalInput, OracleError> {
    if input.schema_version != COMPARATOR_INPUT_SCHEMA {
        return Err(invalid("unexpected comparator input schema"));
    }
    if input.focal_observer.trim().is_empty() || input.target_node.trim().is_empty() {
        return Err(invalid("focal observer and target node must be nonempty"));
    }
    if input.nodes.len() > MAX_COMPARATOR_NODES {
        return Err(invalid("node count exceeds the comparator resource cap"));
    }
    if input.observations.len() > MAX_COMPARATOR_OBSERVATIONS {
        return Err(invalid(
            "observation count exceeds the comparator resource cap",
        ));
    }

    let mut nodes = input.nodes.clone();
    if nodes.iter().any(|node| node.trim().is_empty()) {
        return Err(invalid("node identifiers must be nonempty"));
    }
    nodes.sort();
    if nodes.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(invalid("node identifiers must be unique"));
    }
    let node_set = nodes.iter().cloned().collect::<BTreeSet<_>>();
    if !node_set.contains(&input.focal_observer) || !node_set.contains(&input.target_node) {
        return Err(invalid("focal observer or target node is unknown"));
    }

    let mut anchors = input.anchors.clone();
    anchors.sort_by(|left, right| left.node.cmp(&right.node));
    for anchor in &anchors {
        if !node_set.contains(&anchor.node) {
            return Err(invalid("anchor refers to an unknown node"));
        }
        if !anchor.weight.checked_unit_interval() {
            return Err(invalid("anchor weight must be in the unit interval"));
        }
    }
    if anchors.windows(2).any(|pair| pair[0].node == pair[1].node) {
        return Err(invalid("anchor nodes must be unique"));
    }
    if !anchors.is_empty()
        && Rational::sum(anchors.iter().map(|anchor| &anchor.weight)) != Rational::one()
    {
        return Err(invalid("anchor weights must sum exactly to one"));
    }

    let mut by_dependency = BTreeMap::<String, DirectObservation>::new();
    for observation in &input.observations {
        validate_observation(observation, &node_set)?;
        match by_dependency.get(&observation.dependency_id) {
            Some(existing) if existing != observation => {
                return Err(invalid(&format!(
                    "dependency {} has conflicting observation payloads",
                    observation.dependency_id
                )));
            }
            Some(_) => {}
            None => {
                by_dependency.insert(observation.dependency_id.clone(), observation.clone());
            }
        }
    }
    let observations = by_dependency.into_values().collect::<Vec<_>>();
    validate_parameters(input.method, &input.parameters, &anchors)?;

    Ok(CanonicalInput {
        method: input.method,
        nodes,
        anchors,
        focal_observer: input.focal_observer.clone(),
        target_node: input.target_node.clone(),
        observations,
        parameters: input.parameters.clone(),
    })
}

fn validate_observation(
    observation: &DirectObservation,
    nodes: &BTreeSet<String>,
) -> Result<(), OracleError> {
    if observation.dependency_id.trim().is_empty() {
        return Err(invalid("dependency identifier must be nonempty"));
    }
    if !nodes.contains(&observation.source) || !nodes.contains(&observation.target) {
        return Err(invalid("observation refers to an unknown node"));
    }
    if observation.positive.is_negative() || observation.negative.is_negative() {
        return Err(invalid("evidence values must be nonnegative"));
    }
    if let Some(reason) = &observation.missing_reason {
        if reason.trim().is_empty() {
            return Err(invalid("missing reason must be nonempty"));
        }
        if !observation.positive.is_zero() || !observation.negative.is_zero() {
            return Err(invalid("missing observations cannot carry evidence"));
        }
        if observation.eligible_affirmative {
            return Err(invalid(
                "missing observations cannot be eligible affirmative",
            ));
        }
    }
    Ok(())
}

fn validate_parameters(
    method: ComparatorMethod,
    parameters: &ComparatorParameters,
    anchors: &[ComparatorAnchor],
) -> Result<(), OracleError> {
    match method {
        ComparatorMethod::PlainPprEigenTrust => {
            let alpha = parameters
                .restart_probability
                .as_ref()
                .ok_or_else(|| invalid("PPR requires restart_probability"))?;
            if alpha.is_zero() || !alpha.checked_unit_interval() {
                return Err(invalid("PPR restart_probability must be in (0,1]"));
            }
            if parameters.ppr_iterations == Some(0) || parameters.ppr_iterations.is_none() {
                return Err(invalid("PPR ppr_iterations must be positive"));
            }
            if parameters.ppr_iterations > Some(MAX_PPR_ITERATIONS) {
                return Err(invalid("PPR iterations exceed the resource cap"));
            }
            if parameters.max_path_depth.is_some() {
                return Err(invalid("PPR does not accept max_path_depth"));
            }
            if anchors.is_empty() {
                return Err(invalid("PPR requires a nonempty anchor distribution"));
            }
        }
        ComparatorMethod::BoundedDepthPath => {
            if parameters.max_path_depth == Some(0) || parameters.max_path_depth.is_none() {
                return Err(invalid("bounded path max_path_depth must be positive"));
            }
            if parameters.max_path_depth > Some(MAX_PATH_DEPTH) {
                return Err(invalid("bounded path depth exceeds the resource cap"));
            }
            if parameters.restart_probability.is_some() || parameters.ppr_iterations.is_some() {
                return Err(invalid("bounded path accepts only max_path_depth"));
            }
            if anchors.is_empty() {
                return Err(invalid("bounded path requires anchors"));
            }
        }
        _ => {
            if parameters != &ComparatorParameters::none() {
                return Err(invalid("nonparameterized comparator received parameters"));
            }
        }
    }
    Ok(())
}

fn same_world(left: &CanonicalInput, right: &CanonicalInput) -> bool {
    left.nodes == right.nodes
        && left.anchors == right.anchors
        && left.focal_observer == right.focal_observer
        && left.target_node == right.target_node
        && left.observations == right.observations
}

fn zero_start(input: &CanonicalInput) -> Result<ComparatorOutput, OracleError> {
    output(
        input,
        None,
        Rational::one(),
        Rational::zero(),
        Rational::zero(),
        true,
        BTreeMap::new(),
        Vec::new(),
        Vec::new(),
    )
}

fn direct_evidence_only(input: &CanonicalInput) -> Result<ComparatorOutput, OracleError> {
    let admitted = focal_admitted(input);
    let (p, n, dependencies) = totals(&admitted);
    let total = &p + &n;
    let orientation = if total.is_zero() {
        None
    } else {
        Some(&p / &total)
    };
    let uncertainty = uncertainty(&p, &n);
    output(
        input,
        orientation,
        uncertainty,
        p,
        n,
        total.is_zero(),
        focal_missing_counts(input),
        dependencies,
        Vec::new(),
    )
}

fn bayesian_direct(input: &CanonicalInput) -> Result<ComparatorOutput, OracleError> {
    let admitted = focal_admitted(input);
    let (p, n, dependencies) = totals(&admitted);
    let total = &p + &n;
    let (orientation, uncertainty) = if total.is_zero() {
        (None, Rational::one())
    } else {
        let denominator = &total + &Rational::new(2, 1);
        (
            Some(&(&p + &Rational::one()) / &denominator),
            &Rational::new(2, 1) / &denominator,
        )
    };
    output(
        input,
        orientation,
        uncertainty,
        p,
        n,
        total.is_zero(),
        focal_missing_counts(input),
        dependencies,
        Vec::new(),
    )
}

fn no_propagation_evidence_summary(
    input: &CanonicalInput,
) -> Result<ComparatorOutput, OracleError> {
    let admitted = focal_admitted(input);
    let (p, n, dependencies) = totals(&admitted);
    let uncertainty = uncertainty(&p, &n);
    output(
        input,
        None,
        uncertainty,
        p,
        n,
        true,
        focal_missing_counts(input),
        dependencies,
        Vec::new(),
    )
}

fn simple_eligible_aggregate(input: &CanonicalInput) -> Result<ComparatorOutput, OracleError> {
    let admitted = target_admitted(input);
    let (p, n, dependencies) = totals(&admitted);
    let orientation = if admitted.is_empty() {
        None
    } else {
        let quality_sum = Rational::sum(admitted.iter().map(|item| &item.quality));
        Some(&quality_sum / &Rational::new(admitted.len() as i64, 1))
    };
    output(
        input,
        orientation,
        uncertainty(&p, &n),
        p,
        n,
        admitted.is_empty(),
        target_missing_counts(input),
        dependencies,
        Vec::new(),
    )
}

fn plain_ppr_eigentrust(input: &CanonicalInput) -> Result<ComparatorOutput, OracleError> {
    let admitted = graph_admitted(input);
    let (p, n, dependencies) = totals(&admitted);
    let anchor_distribution = input
        .anchors
        .iter()
        .map(|anchor| (anchor.node.clone(), anchor.weight.clone()))
        .collect::<BTreeMap<_, _>>();
    let mut row_weights = BTreeMap::<String, BTreeMap<String, Rational>>::new();
    for item in &admitted {
        let row = row_weights
            .entry(item.observation.source.clone())
            .or_default();
        let weight = row
            .entry(item.observation.target.clone())
            .or_insert_with(Rational::zero);
        *weight = &*weight + &item.quality;
    }

    let alpha = input
        .parameters
        .restart_probability
        .as_ref()
        .ok_or_else(|| invalid("validated PPR alpha is absent"))?;
    let one_minus_alpha = &Rational::one() - alpha;
    let mut vector = input
        .nodes
        .iter()
        .map(|node| {
            (
                node.clone(),
                anchor_distribution
                    .get(node)
                    .cloned()
                    .unwrap_or_else(Rational::zero),
            )
        })
        .collect::<BTreeMap<_, _>>();

    for _ in 0..input.parameters.ppr_iterations.unwrap_or(0) {
        let mut walked = input
            .nodes
            .iter()
            .map(|node| (node.clone(), Rational::zero()))
            .collect::<BTreeMap<_, _>>();
        for source in &input.nodes {
            let source_mass = vector.get(source).cloned().unwrap_or_else(Rational::zero);
            if let Some(row) = row_weights.get(source) {
                let row_total = Rational::sum(row.values());
                if row_total.is_zero() {
                    distribute(&mut walked, &anchor_distribution, &source_mass);
                } else {
                    for (target, weight) in row {
                        let transition = weight / &row_total;
                        add_mass(&mut walked, target, &(&source_mass * &transition));
                    }
                }
            } else {
                distribute(&mut walked, &anchor_distribution, &source_mass);
            }
        }
        vector = input
            .nodes
            .iter()
            .map(|node| {
                let anchor_mass = anchor_distribution
                    .get(node)
                    .cloned()
                    .unwrap_or_else(Rational::zero);
                let walked_mass = walked.get(node).cloned().unwrap_or_else(Rational::zero);
                (
                    node.clone(),
                    &(&anchor_mass * alpha) + &(&walked_mass * &one_minus_alpha),
                )
            })
            .collect();
    }

    output(
        input,
        vector.get(&input.target_node).cloned(),
        uncertainty(&p, &n),
        p,
        n,
        false,
        all_missing_counts(input),
        dependencies,
        Vec::new(),
    )
}

fn bounded_depth_path(input: &CanonicalInput) -> Result<ComparatorOutput, OracleError> {
    let admitted = graph_admitted(input);
    let mut outgoing = BTreeMap::<String, Vec<Admitted<'_>>>::new();
    for item in admitted {
        outgoing
            .entry(item.observation.source.clone())
            .or_default()
            .push(item);
    }
    for edges in outgoing.values_mut() {
        edges.sort_by(|left, right| {
            (&left.observation.target, &left.observation.dependency_id)
                .cmp(&(&right.observation.target, &right.observation.dependency_id))
        });
    }

    let max_depth = input
        .parameters
        .max_path_depth
        .ok_or_else(|| invalid("validated path depth is absent"))? as usize;
    let mut best = None;
    let mut expansions = 0;
    for anchor in &input.anchors {
        let mut nodes = vec![anchor.node.clone()];
        let mut dependencies = Vec::new();
        let mut path_observations = Vec::new();
        search_paths(
            input,
            &outgoing,
            &anchor.node,
            max_depth,
            anchor.weight.clone(),
            &mut nodes,
            &mut dependencies,
            &mut path_observations,
            &mut best,
            &mut expansions,
            MAX_PATH_EXPANSIONS,
        )?;
    }

    if let Some(path) = best {
        let refs = path
            .observations
            .iter()
            .map(|observation| Admitted {
                quality: quality(observation).unwrap_or_else(Rational::zero),
                observation,
            })
            .collect::<Vec<_>>();
        let (p, n, _) = totals(&refs);
        Ok(output(
            input,
            Some(path.score),
            uncertainty(&p, &n),
            p,
            n,
            false,
            all_missing_counts(input),
            path.dependencies,
            path.nodes,
        )?)
    } else {
        Ok(output(
            input,
            None,
            Rational::one(),
            Rational::zero(),
            Rational::zero(),
            true,
            all_missing_counts(input),
            Vec::new(),
            Vec::new(),
        )?)
    }
}

#[allow(clippy::too_many_arguments)]
fn search_paths(
    input: &CanonicalInput,
    outgoing: &BTreeMap<String, Vec<Admitted<'_>>>,
    current: &str,
    remaining: usize,
    score: Rational,
    nodes: &mut Vec<String>,
    dependencies: &mut Vec<String>,
    observations: &mut Vec<DirectObservation>,
    best: &mut Option<PathChoice>,
    expansions: &mut usize,
    expansion_limit: usize,
) -> Result<(), OracleError> {
    if remaining == 0 {
        return Ok(());
    }
    let Some(edges) = outgoing.get(current) else {
        return Ok(());
    };
    for edge in edges {
        if *expansions == expansion_limit {
            return Err(invalid("path expansion count exceeds the resource cap"));
        }
        *expansions += 1;
        if nodes.contains(&edge.observation.target)
            || dependencies.contains(&edge.observation.dependency_id)
        {
            continue;
        }
        nodes.push(edge.observation.target.clone());
        dependencies.push(edge.observation.dependency_id.clone());
        observations.push(edge.observation.clone());
        let next_score = &score * &edge.quality;
        if edge.observation.target == input.target_node {
            let candidate = PathChoice {
                score: next_score.clone(),
                nodes: nodes.clone(),
                dependencies: dependencies.clone(),
                observations: observations.clone(),
            };
            if better_path(&candidate, best.as_ref()) {
                *best = Some(candidate);
            }
        } else {
            search_paths(
                input,
                outgoing,
                &edge.observation.target,
                remaining - 1,
                next_score,
                nodes,
                dependencies,
                observations,
                best,
                expansions,
                expansion_limit,
            )?;
        }
        nodes.pop();
        dependencies.pop();
        observations.pop();
    }
    Ok(())
}

fn better_path(candidate: &PathChoice, current: Option<&PathChoice>) -> bool {
    match current {
        None => true,
        Some(current) if candidate.score != current.score => candidate.score > current.score,
        Some(current) => {
            (&candidate.nodes, &candidate.dependencies) < (&current.nodes, &current.dependencies)
        }
    }
}

fn focal_admitted(input: &CanonicalInput) -> Vec<Admitted<'_>> {
    input
        .observations
        .iter()
        .filter(|observation| {
            observation.source == input.focal_observer && observation.target == input.target_node
        })
        .filter_map(|observation| {
            quality(observation).map(|quality| Admitted {
                observation,
                quality,
            })
        })
        .collect()
}

fn all_admitted(input: &CanonicalInput) -> Vec<Admitted<'_>> {
    input
        .observations
        .iter()
        .filter_map(|observation| {
            quality(observation).map(|quality| Admitted {
                observation,
                quality,
            })
        })
        .collect()
}

fn graph_admitted(input: &CanonicalInput) -> Vec<Admitted<'_>> {
    all_admitted(input)
        .into_iter()
        .filter(|item| !item.quality.is_zero())
        .collect()
}

fn target_admitted(input: &CanonicalInput) -> Vec<Admitted<'_>> {
    input
        .observations
        .iter()
        .filter(|observation| observation.target == input.target_node)
        .filter_map(|observation| {
            quality(observation).map(|quality| Admitted {
                observation,
                quality,
            })
        })
        .collect()
}

fn quality(observation: &DirectObservation) -> Option<Rational> {
    if !observation.eligible_affirmative || observation.missing_reason.is_some() {
        return None;
    }
    let total = &observation.positive + &observation.negative;
    if total.is_zero() {
        None
    } else {
        Some(&observation.positive / &total)
    }
}

fn totals(admitted: &[Admitted<'_>]) -> (Rational, Rational, Vec<String>) {
    (
        Rational::sum(admitted.iter().map(|item| &item.observation.positive)),
        Rational::sum(admitted.iter().map(|item| &item.observation.negative)),
        admitted
            .iter()
            .map(|item| item.observation.dependency_id.clone())
            .collect(),
    )
}

fn uncertainty(p: &Rational, n: &Rational) -> Rational {
    &Rational::one() / &(&(&p.clone() + n) + &Rational::one())
}

fn focal_missing_counts(input: &CanonicalInput) -> BTreeMap<String, u64> {
    missing_counts(input.observations.iter().filter(|observation| {
        observation.source == input.focal_observer && observation.target == input.target_node
    }))
}

fn target_missing_counts(input: &CanonicalInput) -> BTreeMap<String, u64> {
    missing_counts(
        input
            .observations
            .iter()
            .filter(|observation| observation.target == input.target_node),
    )
}

fn all_missing_counts(input: &CanonicalInput) -> BTreeMap<String, u64> {
    missing_counts(input.observations.iter())
}

fn missing_counts<'a>(
    observations: impl IntoIterator<Item = &'a DirectObservation>,
) -> BTreeMap<String, u64> {
    let mut counts = BTreeMap::new();
    for observation in observations {
        if let Some(reason) = &observation.missing_reason {
            *counts.entry(reason.clone()).or_insert(0) += 1;
        }
    }
    counts
}

#[allow(clippy::too_many_arguments)]
fn output(
    input: &CanonicalInput,
    orientation: Option<Rational>,
    uncertainty: Rational,
    p_total: Rational,
    n_total: Rational,
    abstained: bool,
    missing_reason_counts: BTreeMap<String, u64>,
    dependency_trace: Vec<String>,
    selected_path_nodes: Vec<String>,
) -> Result<ComparatorOutput, OracleError> {
    if let Some(orientation) = &orientation {
        require_encodable(orientation, "comparator orientation")?;
    }
    require_encodable(&uncertainty, "comparator uncertainty")?;
    require_encodable(&p_total, "comparator p_total")?;
    require_encodable(&n_total, "comparator n_total")?;
    Ok(ComparatorOutput {
        schema_version: COMPARATOR_OUTPUT_SCHEMA.into(),
        method: input.method,
        method_id: input.method.id().into(),
        method_version: COMPARATOR_METHOD_VERSION.into(),
        focal_observer: input.focal_observer.clone(),
        target_node: input.target_node.clone(),
        orientation,
        uncertainty,
        p_total,
        n_total,
        abstained,
        missing_reason_counts,
        dependency_trace,
        selected_path_nodes,
        publication_state: COMPARATOR_PUBLICATION_STATE.into(),
        production_authorized: false,
    })
}

fn require_encodable(value: &Rational, context: &str) -> Result<(), OracleError> {
    if value.is_encodable() {
        Ok(())
    } else {
        Err(OracleError::DerivedValueUnencodable {
            context: context.into(),
        })
    }
}

fn distribute(
    destination: &mut BTreeMap<String, Rational>,
    distribution: &BTreeMap<String, Rational>,
    mass: &Rational,
) {
    for (node, weight) in distribution {
        add_mass(destination, node, &(mass * weight));
    }
}

fn add_mass(destination: &mut BTreeMap<String, Rational>, node: &str, mass: &Rational) {
    let value = destination
        .entry(node.to_owned())
        .or_insert_with(Rational::zero);
    *value = &*value + mass;
}

fn invalid(message: &str) -> OracleError {
    OracleError::Invalid(format!("comparator contract: {message}"))
}
