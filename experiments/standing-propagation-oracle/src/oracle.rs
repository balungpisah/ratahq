use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};

use crate::{
    error::OracleError,
    model::{
        Anchor, ArtifactEnvelope, DependencySink, IterationArtifact, METHOD_FAMILY, Manifest,
        MatrixEntry, ModeScope, Node, NodeLedger, OracleArtifact, PrincipalBudgetSink, RouteKey,
        SCHEMA_VERSION, SinkLedger, SourceHop, StopReason, TraceAtom, TraceKey, WeightedRoute,
    },
    rational::Rational,
};

type AtomMap = BTreeMap<TraceKey, Rational>;
type NodeAtoms = BTreeMap<String, AtomMap>;
type AnchorVector = BTreeMap<String, Rational>;
type NormalizedAnchors = Vec<(Anchor, Rational)>;
type TransitionBuild = (
    Vec<MatrixEntry>,
    BTreeMap<String, Rational>,
    BTreeMap<String, Vec<WeightedRoute>>,
);

#[derive(Clone)]
struct RetainedRoute {
    dependency_id: String,
    dependency_class: String,
    route: RouteKey,
    source_participation_epoch: String,
    source_person_provenance_epoch: String,
    retained_weight: Rational,
}

struct DependencyGroup {
    dependency_class: String,
    original_sum: Rational,
    routes: BTreeMap<RouteKey, Rational>,
}

/// Immutable implementation ceilings for the legacy raw oracle. A manifest's own
/// `resource_budget` is intersected with these values by [`effective_resource_budget`]; no
/// input can raise them. They bound work and retained state, not correctness.
pub const MAX_NODES_CEILING: usize = 100_000;
pub const MAX_EDGES_CEILING: usize = 1_000_000;
pub const MAX_TRACE_ATOMS_CEILING: usize = 10_000_000;
pub const MAX_ITERATIONS_CEILING: u32 = 10_000;
/// Longest identifier (node coordinate, edge id, key, class, epoch, digest) the oracle admits.
pub const MAX_IDENTIFIER_BYTES: usize = 256;

/// The budget the oracle actually enforces: each declared value intersected with its ceiling.
pub fn effective_resource_budget(manifest: &Manifest) -> crate::model::ResourceBudget {
    let declared = &manifest.resource_budget;
    crate::model::ResourceBudget {
        max_nodes: declared.max_nodes.min(MAX_NODES_CEILING),
        max_edges: declared.max_edges.min(MAX_EDGES_CEILING),
        max_trace_atoms: declared.max_trace_atoms.min(MAX_TRACE_ATOMS_CEILING),
        max_iterations: declared.max_iterations.min(MAX_ITERATIONS_CEILING),
    }
}

/// Expansion work charged *before* an expanded atom is built or inserted, so a manifest cannot
/// force allocation of a map that only a later check would refuse.
struct TraceWorkBudget {
    maximum: usize,
    charged: usize,
}

impl TraceWorkBudget {
    fn new(maximum: usize) -> Self {
        Self {
            maximum,
            charged: 0,
        }
    }

    fn charge(&mut self, atoms: usize) -> Result<(), OracleError> {
        self.charged = self.charged.checked_add(atoms).ok_or_else(|| {
            OracleError::Resource("trace work accounting overflowed the host size".into())
        })?;
        if self.charged > self.maximum {
            return Err(OracleError::Resource(format!(
                "{} cumulative trace atoms charged before expansion exceed max_trace_atoms {}",
                self.charged, self.maximum
            )));
        }
        Ok(())
    }
}

fn require_identifier_bytes(name: &str, value: &str) -> Result<(), OracleError> {
    if value.len() > MAX_IDENTIFIER_BYTES {
        return Err(OracleError::Resource(format!(
            "{name} is {} bytes and exceeds the {MAX_IDENTIFIER_BYTES}-byte identifier ceiling",
            value.len()
        )));
    }
    Ok(())
}

pub fn execute(manifest: &Manifest) -> Result<ArtifactEnvelope, OracleError> {
    let node_index = validate(manifest)?;
    let (anchor_vector, anchor_entries) = build_anchors(manifest, &node_index)?;
    validate_anchor_caps(manifest, &node_index, &anchor_vector)?;
    let (mut routes, dependency_sinks) = build_dependency_routes(manifest, &node_index)?;
    let principal_budget_sinks = apply_principal_budgets(manifest, &node_index, &mut routes)?;
    let (transition_matrix, row_sums, routes_by_source) = build_transition(&routes)?;
    let contraction_l1 = contraction(manifest, &node_index)?;
    let (iterations, stop_reason, actual_depth) = iterate(
        manifest,
        &node_index,
        &anchor_entries,
        &row_sums,
        &routes_by_source,
        &contraction_l1,
    )?;

    let artifact = OracleArtifact {
        schema_version: SCHEMA_VERSION.into(),
        scenario_id: manifest.scenario_id.clone(),
        snapshot_digest: manifest.snapshot_digest.clone(),
        method_release: manifest.method_release.clone(),
        method_family: manifest.method_family.clone(),
        parameter_set: manifest.parameter_set.clone(),
        mode: manifest.mode.clone(),
        publication_state: "quarantined-internal-experiment".into(),
        production_authorized: false,
        anchor_vector,
        routes,
        dependency_sinks,
        principal_budget_sinks,
        transition_matrix,
        contraction_l1,
        iterations,
        stop_reason,
        actual_depth,
    };
    require_artifact_encodable(&artifact)?;
    let canonical = serde_json::to_vec(&artifact)?;
    let digest = Sha256::digest(canonical);
    Ok(ArtifactEnvelope {
        artifact_sha256: format!("{digest:x}"),
        artifact,
    })
}

fn validate(manifest: &Manifest) -> Result<BTreeMap<String, Node>, OracleError> {
    if manifest.schema_version != SCHEMA_VERSION {
        return Err(OracleError::Invalid(format!(
            "schema_version must be {SCHEMA_VERSION}"
        )));
    }
    if manifest.mode != ModeScope::InternalExperiment {
        return Err(OracleError::Refused(
            "only internal-experiment mode is executable; Common and recipient-relative remain disabled"
                .into(),
        ));
    }
    if manifest.input_kind != crate::model::InputKind::Synthetic {
        return Err(OracleError::Refused(
            "only visibly synthetic inputs are authorized; lawful replay needs separate authority"
                .into(),
        ));
    }
    if manifest.method_family != METHOD_FAMILY {
        return Err(OracleError::Invalid(format!(
            "method_family must be {METHOD_FAMILY}"
        )));
    }
    for (name, value) in [
        ("scenario_id", &manifest.scenario_id),
        ("snapshot_digest", &manifest.snapshot_digest),
        ("method_release", &manifest.method_release),
        ("parameter_set", &manifest.parameter_set),
    ] {
        if value.trim().is_empty() {
            return Err(OracleError::Invalid(format!("{name} must be pinned")));
        }
        require_identifier_bytes(name, value)?;
    }
    if manifest.nodes.is_empty() {
        return Err(OracleError::Invalid("at least one node is required".into()));
    }
    let budget = effective_resource_budget(manifest);
    if manifest.nodes.len() > budget.max_nodes {
        return Err(OracleError::Resource(format!(
            "{} nodes exceed max_nodes {} (declared {}, ceiling {MAX_NODES_CEILING})",
            manifest.nodes.len(),
            budget.max_nodes,
            manifest.resource_budget.max_nodes
        )));
    }
    if manifest.edges.len() > budget.max_edges {
        return Err(OracleError::Resource(format!(
            "{} edges exceed max_edges {} (declared {}, ceiling {MAX_EDGES_CEILING})",
            manifest.edges.len(),
            budget.max_edges,
            manifest.resource_budget.max_edges
        )));
    }
    if budget.max_trace_atoms == 0 {
        return Err(OracleError::Invalid(
            "max_trace_atoms must be positive".into(),
        ));
    }
    if budget.max_iterations == 0
        || manifest.parameters.max_contributing_depth > budget.max_iterations
    {
        return Err(OracleError::Resource(format!(
            "max_contributing_depth {} exceeds max_iterations {} (declared {}, ceiling \
             {MAX_ITERATIONS_CEILING})",
            manifest.parameters.max_contributing_depth,
            budget.max_iterations,
            manifest.resource_budget.max_iterations
        )));
    }
    for (name, value) in manifest
        .parameters
        .canonical_principal_budgets
        .keys()
        .map(|key| ("canonical_principal_budgets key", key))
        .chain(
            manifest
                .parameters
                .dependency_discounts
                .keys()
                .map(|key| ("dependency_discounts key", key)),
        )
    {
        require_identifier_bytes(name, value)?;
    }

    let mut nodes = BTreeMap::new();
    let mut principal_accounting = BTreeMap::<String, (String, String)>::new();
    let mut budget_classes = BTreeMap::<String, String>::new();
    let mut grouped_budgets = BTreeMap::<GroupedControlIdentity, String>::new();
    for node in &manifest.nodes {
        for (name, value) in [
            ("coordinate", &node.coordinate),
            ("semantic_class", &node.semantic_class),
            ("influence_principal", &node.influence_principal),
            ("source_class", &node.source_class),
            ("budget_key", &node.budget_key),
            ("budget_class", &node.budget_class),
            ("participation_epoch", &node.participation_epoch),
            (
                "source_person_provenance_epoch",
                &node.source_person_provenance_epoch,
            ),
        ] {
            if value.trim().is_empty() {
                return Err(OracleError::Invalid(format!(
                    "node {} has empty {name}",
                    node.coordinate
                )));
            }
            require_identifier_bytes(&format!("node {name}"), value)?;
        }
        require_positive_unit(&node.clip_cap, "node clip_cap")?;
        if nodes
            .insert(node.coordinate.clone(), node.clone())
            .is_some()
        {
            return Err(OracleError::Invalid(format!(
                "duplicate semantic coordinate {}",
                node.coordinate
            )));
        }
        match principal_accounting.insert(
            node.influence_principal.clone(),
            (node.source_class.clone(), node.budget_key.clone()),
        ) {
            Some(existing) if existing != (node.source_class.clone(), node.budget_key.clone()) => {
                return Err(OracleError::Invalid(format!(
                    "principal {} is split across source classes or budget keys",
                    node.influence_principal
                )));
            }
            _ => {}
        }
        match budget_classes.insert(node.budget_key.clone(), node.budget_class.clone()) {
            Some(existing) if existing != node.budget_class => {
                return Err(OracleError::Invalid(format!(
                    "budget key {} has conflicting budget classes",
                    node.budget_key
                )));
            }
            _ => {}
        }
        match &node.control_disposition {
            crate::model::ControlDisposition::KnownIndependent => {
                if node.budget_key != node.influence_principal
                    || node.budget_class != node.source_class
                {
                    return Err(OracleError::Invalid(format!(
                        "known-independent node {} must use its principal as budget key and source class as budget class",
                        node.coordinate
                    )));
                }
            }
            crate::model::ControlDisposition::KnownCommonControl {
                control_group_key,
                control_epoch,
            } => {
                require_group_fields(
                    &node.coordinate,
                    control_group_key,
                    control_epoch,
                    &node.budget_class,
                    "common-control",
                )?;
                bind_grouped_budget(
                    &mut grouped_budgets,
                    GroupedControlIdentity::Common {
                        group: control_group_key.clone(),
                        epoch: control_epoch.clone(),
                    },
                    &node.budget_key,
                    &node.coordinate,
                )?;
            }
            crate::model::ControlDisposition::ProvisionalOrContested {
                identity_resolution_case,
                case_epoch,
            } => {
                require_group_fields(
                    &node.coordinate,
                    identity_resolution_case,
                    case_epoch,
                    &node.budget_class,
                    "provisional-or-contested",
                )?;
                bind_grouped_budget(
                    &mut grouped_budgets,
                    GroupedControlIdentity::Provisional {
                        case: identity_resolution_case.clone(),
                        epoch: case_epoch.clone(),
                    },
                    &node.budget_key,
                    &node.coordinate,
                )?;
            }
            crate::model::ControlDisposition::AuthorizedOpaqueGroup {
                opaque_control_key,
                control_epoch,
            } => {
                require_group_fields(
                    &node.coordinate,
                    opaque_control_key,
                    control_epoch,
                    &node.budget_class,
                    "authorized-opaque-control",
                )?;
                bind_grouped_budget(
                    &mut grouped_budgets,
                    GroupedControlIdentity::Opaque {
                        key: opaque_control_key.clone(),
                        epoch: control_epoch.clone(),
                    },
                    &node.budget_key,
                    &node.coordinate,
                )?;
            }
            crate::model::ControlDisposition::UnknownOrUnavailable { reason_class } => {
                require_identifier_bytes(
                    &format!("node {} reason_class", node.coordinate),
                    reason_class,
                )?;
                return Err(OracleError::Refused(format!(
                    "node {} has unknown-or-unavailable control: {}",
                    node.coordinate, reason_class
                )));
            }
        }
    }

    validate_parameters(manifest, &nodes)?;
    if manifest.anchors.is_empty() {
        return Err(OracleError::Invalid("anchor set must be nonempty".into()));
    }
    let mut anchor_nodes = BTreeSet::new();
    for anchor in &manifest.anchors {
        if !nodes.contains_key(&anchor.node) {
            return Err(OracleError::Invalid(format!(
                "anchor {} references unknown node {}",
                anchor.anchor_group, anchor.node
            )));
        }
        if !anchor_nodes.insert(anchor.node.clone()) {
            return Err(OracleError::Invalid(format!(
                "duplicate anchor designation for node {}",
                anchor.node
            )));
        }
        if anchor.anchor_group.is_empty() || anchor.dependency_id.is_empty() {
            return Err(OracleError::Invalid(
                "anchor group and dependency must be explicit".into(),
            ));
        }
        require_identifier_bytes("anchor node", &anchor.node)?;
        require_identifier_bytes("anchor_group", &anchor.anchor_group)?;
        require_identifier_bytes("anchor dependency_id", &anchor.dependency_id)?;
        require_positive(&anchor.raw_weight, "anchor raw_weight")?;
    }

    let mut edge_ids = BTreeSet::new();
    let mut dependency_classes = BTreeMap::<String, String>::new();
    for edge in &manifest.edges {
        if !edge_ids.insert(edge.edge_id.clone()) {
            return Err(OracleError::Invalid(format!(
                "duplicate edge_id {}",
                edge.edge_id
            )));
        }
        for (name, value) in [
            ("edge_id", &edge.edge_id),
            ("edge_type", &edge.edge_type),
            ("semantic_path_id", &edge.semantic_path_id),
            ("path_authority_digest", &edge.path_authority_digest),
            ("dependency_id", &edge.dependency_id),
            ("dependency_class", &edge.dependency_class),
            ("influence_principal", &edge.influence_principal),
            ("budget_key", &edge.budget_key),
        ] {
            require_identifier_bytes(&format!("edge {name}"), value)?;
        }
        for predecessor in &edge.allowed_predecessor_path_ids {
            require_identifier_bytes("edge allowed_predecessor_path_id", predecessor)?;
        }
        if !edge.eligible_affirmative {
            return Err(OracleError::Refused(format!(
                "edge {} is not an already eligible affirmative edge",
                edge.edge_id
            )));
        }
        let source = nodes.get(&edge.source).ok_or_else(|| {
            OracleError::Invalid(format!("edge {} has unknown source", edge.edge_id))
        })?;
        if !nodes.contains_key(&edge.target) {
            return Err(OracleError::Invalid(format!(
                "edge {} has unknown target",
                edge.edge_id
            )));
        }
        if edge.source == edge.target {
            return Err(OracleError::Refused(format!(
                "edge {} is a terminal self-cycle",
                edge.edge_id
            )));
        }
        if edge.influence_principal != source.influence_principal
            || edge.budget_key != source.budget_key
        {
            return Err(OracleError::Invalid(format!(
                "edge {} influence accounting does not match its semantic source node",
                edge.edge_id
            )));
        }
        for (name, value) in [
            ("affirmative_strength", &edge.affirmative_strength),
            ("attenuation", &edge.attenuation),
            ("time_factor", &edge.time_factor),
        ] {
            require_unit(value, name)?;
        }
        if edge.edge_type.is_empty()
            || edge.semantic_path_id.is_empty()
            || edge.path_authority_digest.is_empty()
            || edge.dependency_id.is_empty()
            || edge.dependency_class.is_empty()
        {
            return Err(OracleError::Invalid(format!(
                "edge {} has an empty typed route field",
                edge.edge_id
            )));
        }
        if edge.allowed_predecessor_path_ids.is_empty()
            || edge
                .allowed_predecessor_path_ids
                .iter()
                .any(|path| path.trim().is_empty())
        {
            return Err(OracleError::Invalid(format!(
                "edge {} has no complete path-continuation authority",
                edge.edge_id
            )));
        }
        match dependency_classes.insert(edge.dependency_id.clone(), edge.dependency_class.clone()) {
            Some(existing) if existing != edge.dependency_class => {
                return Err(OracleError::Invalid(format!(
                    "dependency {} has conflicting classes",
                    edge.dependency_id
                )));
            }
            _ => {}
        }
        let discount = manifest
            .parameters
            .dependency_discounts
            .get(&edge.dependency_class)
            .ok_or_else(|| {
                OracleError::Invalid(format!(
                    "dependency class {} has no governed discount",
                    edge.dependency_class
                ))
            })?;
        require_unit(discount, "dependency discount")?;
        if edge.dependency_class == "independent" && discount != &Rational::one() {
            return Err(OracleError::Invalid(
                "independent dependency discount must equal 1".into(),
            ));
        }
    }
    Ok(nodes)
}

fn validate_parameters(
    manifest: &Manifest,
    nodes: &BTreeMap<String, Node>,
) -> Result<(), OracleError> {
    let parameters = &manifest.parameters;
    require_positive_unit(&parameters.restart_probability, "restart_probability")?;
    require_positive_unit(&parameters.distance_decay, "distance_decay")?;
    if parameters.max_contributing_depth == 0 {
        return Err(OracleError::Invalid(
            "max_contributing_depth must be positive".into(),
        ));
    }
    if let Some(epsilon) = &parameters.convergence_epsilon
        && epsilon.is_negative()
    {
        return Err(OracleError::Invalid(
            "convergence_epsilon must be nonnegative or disabled".into(),
        ));
    }
    for (class, budget) in &parameters.canonical_principal_budgets {
        require_positive_unit(budget, &format!("principal budget {class}"))?;
    }
    for node in nodes.values() {
        if !parameters
            .canonical_principal_budgets
            .contains_key(&node.budget_class)
        {
            return Err(OracleError::Invalid(format!(
                "node {} budget class {} has no governed budget",
                node.coordinate, node.budget_class
            )));
        }
    }
    Ok(())
}

fn build_anchors(
    manifest: &Manifest,
    nodes: &BTreeMap<String, Node>,
) -> Result<(AnchorVector, NormalizedAnchors), OracleError> {
    let mut retained = BTreeMap::<(String, String, String), Anchor>::new();
    for anchor in &manifest.anchors {
        let key = (
            anchor.node.clone(),
            anchor.anchor_group.clone(),
            anchor.dependency_id.clone(),
        );
        retained
            .entry(key)
            .and_modify(|existing| {
                if anchor.raw_weight > existing.raw_weight {
                    *existing = anchor.clone();
                }
            })
            .or_insert_with(|| anchor.clone());
    }
    let total = Rational::sum(retained.values().map(|anchor| &anchor.raw_weight));
    require_positive(&total, "retained anchor total")?;
    let mut vector = nodes
        .keys()
        .map(|coordinate| (coordinate.clone(), Rational::zero()))
        .collect::<BTreeMap<_, _>>();
    let mut entries = Vec::new();
    for anchor in retained.into_values() {
        let normalized = &anchor.raw_weight / &total;
        let current = vector.get(&anchor.node).expect("validated anchor node");
        vector.insert(anchor.node.clone(), current + &normalized);
        entries.push((anchor, normalized));
    }
    if Rational::sum(vector.values()) != Rational::one() {
        return Err(OracleError::Conservation(
            "normalized anchors do not sum to one".into(),
        ));
    }
    Ok((vector, entries))
}

fn validate_anchor_caps(
    manifest: &Manifest,
    nodes: &BTreeMap<String, Node>,
    anchors: &BTreeMap<String, Rational>,
) -> Result<(), OracleError> {
    for (coordinate, anchor) in anchors {
        let restart_anchor = &manifest.parameters.restart_probability * anchor;
        if restart_anchor > nodes[coordinate].clip_cap {
            return Err(OracleError::Invalid(format!(
                "node {coordinate} clip cap is below its restart anchor mass"
            )));
        }
    }
    Ok(())
}

fn build_dependency_routes(
    manifest: &Manifest,
    nodes: &BTreeMap<String, Node>,
) -> Result<(Vec<WeightedRoute>, Vec<DependencySink>), OracleError> {
    let mut groups = BTreeMap::<String, DependencyGroup>::new();
    for edge in &manifest.edges {
        let z = &(&edge.affirmative_strength * &edge.attenuation) * &edge.time_factor;
        let route = RouteKey {
            budget_key: edge.budget_key.clone(),
            influence_principal: edge.influence_principal.clone(),
            control_disposition: nodes[&edge.source].control_disposition.clone(),
            source: edge.source.clone(),
            target: edge.target.clone(),
            edge_type: edge.edge_type.clone(),
            semantic_path_id: edge.semantic_path_id.clone(),
            path_authority_digest: edge.path_authority_digest.clone(),
            allowed_predecessor_path_ids: edge.allowed_predecessor_path_ids.clone(),
        };
        let group = groups
            .entry(edge.dependency_id.clone())
            .or_insert_with(|| DependencyGroup {
                dependency_class: edge.dependency_class.clone(),
                original_sum: Rational::zero(),
                routes: BTreeMap::new(),
            });
        group.original_sum = &group.original_sum + &z;
        group
            .routes
            .entry(route)
            .and_modify(|retained| {
                if z > *retained {
                    *retained = z.clone();
                }
            })
            .or_insert(z);
    }

    let mut retained_routes = Vec::new();
    let mut sinks = Vec::new();
    for (dependency_id, group) in groups {
        let retained_sum = Rational::sum(group.routes.values());
        let maximum = group
            .routes
            .values()
            .max()
            .cloned()
            .unwrap_or_else(Rational::zero);
        let discount = &manifest.parameters.dependency_discounts[&group.dependency_class];
        let discounted_total = &maximum * discount;
        sinks.push(DependencySink {
            dependency_id: dependency_id.clone(),
            copy_loss: &group.original_sum - &retained_sum,
            allocation_loss: &retained_sum - &maximum,
            discount_loss: &maximum - &discounted_total,
        });
        for (route, retained_weight) in group.routes {
            retained_routes.push(RetainedRoute {
                dependency_id: dependency_id.clone(),
                dependency_class: group.dependency_class.clone(),
                source_participation_epoch: nodes[&route.source].participation_epoch.clone(),
                source_person_provenance_epoch: nodes[&route.source]
                    .source_person_provenance_epoch
                    .clone(),
                route,
                retained_weight,
            });
        }
    }

    let mut weighted = Vec::with_capacity(retained_routes.len());
    for retained in retained_routes {
        weighted.push(WeightedRoute {
            dependency_id: retained.dependency_id,
            dependency_class: retained.dependency_class,
            route: retained.route,
            source_participation_epoch: retained.source_participation_epoch,
            source_person_provenance_epoch: retained.source_person_provenance_epoch,
            retained_weight: retained.retained_weight,
            dependency_allocation: Rational::zero(),
            discounted_weight: Rational::zero(),
            principal_budgeted_weight: Rational::zero(),
        });
    }
    let mut by_dependency = BTreeMap::<String, Vec<usize>>::new();
    for (index, route) in weighted.iter().enumerate() {
        by_dependency
            .entry(route.dependency_id.clone())
            .or_default()
            .push(index);
    }
    for indices in by_dependency.values() {
        let total = Rational::sum(
            indices
                .iter()
                .map(|index| &weighted[*index].retained_weight),
        );
        let maximum = indices
            .iter()
            .map(|index| &weighted[*index].retained_weight)
            .max()
            .cloned()
            .unwrap_or_else(Rational::zero);
        for index in indices {
            let allocation = if total.is_zero() {
                Rational::zero()
            } else {
                &maximum * &(&weighted[*index].retained_weight / &total)
            };
            let discount =
                &manifest.parameters.dependency_discounts[&weighted[*index].dependency_class];
            weighted[*index].dependency_allocation = allocation.clone();
            weighted[*index].discounted_weight = &allocation * discount;
        }
    }
    weighted.sort_by(|left, right| {
        (&left.dependency_id, &left.route).cmp(&(&right.dependency_id, &right.route))
    });
    Ok((weighted, sinks))
}

fn apply_principal_budgets(
    manifest: &Manifest,
    nodes: &BTreeMap<String, Node>,
    routes: &mut [WeightedRoute],
) -> Result<Vec<PrincipalBudgetSink>, OracleError> {
    let mut indices_by_budget = BTreeMap::<String, Vec<usize>>::new();
    for (index, route) in routes.iter().enumerate() {
        indices_by_budget
            .entry(route.route.budget_key.clone())
            .or_default()
            .push(index);
    }
    let mut sinks = Vec::new();
    for (budget_key, indices) in indices_by_budget {
        let mut classes = BTreeSet::new();
        for index in &indices {
            classes.insert(nodes[&routes[*index].route.source].budget_class.clone());
        }
        if classes.len() != 1 {
            return Err(OracleError::Invalid(format!(
                "budget key {budget_key} resolves to conflicting budget classes"
            )));
        }
        let budget_class = classes.into_iter().next().expect("one budget class");
        let budget = &manifest.parameters.canonical_principal_budgets[&budget_class];
        let input = Rational::sum(
            indices
                .iter()
                .map(|index| &routes[*index].discounted_weight),
        );
        let scale = if input.is_zero() {
            Rational::zero()
        } else {
            Rational::one().min_ref(&(budget / &input))
        };
        for index in &indices {
            routes[*index].principal_budgeted_weight = &routes[*index].discounted_weight * &scale;
        }
        let allocated = Rational::sum(
            indices
                .iter()
                .map(|index| &routes[*index].principal_budgeted_weight),
        );
        sinks.push(PrincipalBudgetSink {
            budget_key,
            budget_class,
            input_mass: input.clone(),
            allocated_mass: allocated.clone(),
            clipped_mass: &input - &allocated,
            unused_budget: budget - &allocated,
        });
    }
    Ok(sinks)
}

fn build_transition(routes: &[WeightedRoute]) -> Result<TransitionBuild, OracleError> {
    let mut matrix = BTreeMap::<(String, String), Rational>::new();
    let mut rows = BTreeMap::<String, Rational>::new();
    let mut routes_by_source = BTreeMap::<String, Vec<WeightedRoute>>::new();
    for route in routes {
        let key = (route.route.source.clone(), route.route.target.clone());
        let current = matrix.get(&key).cloned().unwrap_or_else(Rational::zero);
        matrix.insert(key, &current + &route.principal_budgeted_weight);
        let row = rows
            .get(&route.route.source)
            .cloned()
            .unwrap_or_else(Rational::zero);
        rows.insert(
            route.route.source.clone(),
            &row + &route.principal_budgeted_weight,
        );
        routes_by_source
            .entry(route.route.source.clone())
            .or_default()
            .push(route.clone());
    }
    for (source, sum) in &rows {
        if sum > &Rational::one() {
            return Err(OracleError::Conservation(format!(
                "transition row {source} exceeds one"
            )));
        }
    }
    let entries = matrix
        .into_iter()
        .map(|((source, target), weight)| MatrixEntry {
            source,
            target,
            weight,
        })
        .collect();
    Ok((entries, rows, routes_by_source))
}

fn contraction(
    manifest: &Manifest,
    nodes: &BTreeMap<String, Node>,
) -> Result<Rational, OracleError> {
    let maximum_budget = nodes
        .values()
        .map(|node| &manifest.parameters.canonical_principal_budgets[&node.budget_class])
        .max()
        .cloned()
        .ok_or_else(|| OracleError::Invalid("at least one principal budget is required".into()))?;
    let one_minus_restart = &Rational::one() - &manifest.parameters.restart_probability;
    let contraction = &(&one_minus_restart * &manifest.parameters.distance_decay) * &maximum_budget;
    if manifest.parameters.restart_probability < Rational::one() && contraction >= Rational::one() {
        return Err(OracleError::Invalid(
            "the declared operator is not an L1 contraction".into(),
        ));
    }
    Ok(contraction)
}

fn iterate(
    manifest: &Manifest,
    nodes: &BTreeMap<String, Node>,
    anchor_entries: &[(Anchor, Rational)],
    row_sums: &BTreeMap<String, Rational>,
    routes_by_source: &BTreeMap<String, Vec<WeightedRoute>>,
    contraction: &Rational,
) -> Result<(Vec<IterationArtifact>, StopReason, u32), OracleError> {
    let rho = &manifest.parameters.restart_probability;
    let delta = &manifest.parameters.distance_decay;
    let one_minus_rho = &Rational::one() - rho;
    let one_minus_delta = &Rational::one() - delta;
    let transition_factor = &one_minus_rho * delta;
    let distance_factor = &one_minus_rho * &one_minus_delta;

    let max_trace_atoms = effective_resource_budget(manifest).max_trace_atoms;
    let mut work = TraceWorkBudget::new(max_trace_atoms);
    work.charge(anchor_entries.len())?;
    let mut current = restart_atoms(anchor_entries, rho);
    let mut consumed_trace_atoms = 0;
    enforce_trace_budget(&current, &[], max_trace_atoms, &mut consumed_trace_atoms)?;
    let initial_node_ledgers = node_ledgers(nodes, &current);
    let initial_full = Rational::sum(initial_node_ledgers.iter().map(|node| &node.value));
    if initial_full != *rho {
        return Err(OracleError::Conservation(
            "depth-zero restart mass does not equal rho".into(),
        ));
    }
    let (initial_anchor, initial_depth) = origin_totals_for_nodes(&initial_node_ledgers);
    let mut artifacts = vec![IterationArtifact {
        depth: 0,
        nodes: initial_node_ledgers,
        sinks: vec![],
        delta_l1: Rational::zero(),
        residual_bound: Rational::zero(),
        conservation_left: initial_full.clone(),
        conservation_right: rho.clone(),
        full_mass: initial_full,
        anchor_origin: initial_anchor,
        depth_positive: initial_depth,
    }];

    if rho == &Rational::one() {
        return Ok((artifacts, StopReason::AnchorOnlyComparator, 0));
    }

    let mut stop_reason = StopReason::HardDepth;
    let mut actual_depth = 0;
    for depth in 1..=manifest.parameters.max_contributing_depth {
        let previous_values = values(&current);
        work.charge(anchor_entries.len())?;
        let mut y = restart_atoms(anchor_entries, rho);
        let (distance_atoms, row_atoms) = propagate_depth(
            &current,
            row_sums,
            routes_by_source,
            &transition_factor,
            &distance_factor,
            &mut y,
            &mut work,
        )?;
        let (next, clip_atoms) = clip_node_atoms(nodes, y, &mut work)?;

        let sinks = vec![
            sink_ledger("direct-experience-transition", AtomMap::new()),
            sink_ledger("distance", distance_atoms),
            sink_ledger("row", row_atoms),
            sink_ledger("clip", clip_atoms),
        ];
        enforce_trace_budget(&next, &sinks, max_trace_atoms, &mut consumed_trace_atoms)?;
        let ledgers = node_ledgers(nodes, &next);
        let node_total = Rational::sum(ledgers.iter().map(|node| &node.value));
        let sink_total = Rational::sum(sinks.iter().map(|sink| &sink.value));
        let left = &node_total + &sink_total;
        let previous_total = Rational::sum(previous_values.values());
        let right = rho + &(&one_minus_rho * &previous_total);
        if left != right {
            return Err(OracleError::Conservation(format!(
                "depth {depth}: {left} != {right}"
            )));
        }
        let next_values = values(&next);
        let delta_l1 = l1_delta(nodes.keys(), &previous_values, &next_values);
        let residual_bound = if contraction.is_zero() {
            Rational::zero()
        } else {
            &(contraction * &delta_l1) / &(&Rational::one() - contraction)
        };
        let (node_anchor, node_depth) = origin_totals_for_nodes(&ledgers);
        let sink_anchor = Rational::sum(sinks.iter().map(|sink| &sink.anchor_origin));
        let sink_depth = Rational::sum(sinks.iter().map(|sink| &sink.depth_positive));
        let anchor_origin = &node_anchor + &sink_anchor;
        let depth_positive = &node_depth + &sink_depth;
        let full_mass = &anchor_origin + &depth_positive;
        if full_mass != left {
            return Err(OracleError::Conservation(format!(
                "depth {depth}: F_L != A_L + D_L"
            )));
        }
        artifacts.push(IterationArtifact {
            depth,
            nodes: ledgers,
            sinks,
            delta_l1: delta_l1.clone(),
            residual_bound,
            conservation_left: left,
            conservation_right: right,
            full_mass,
            anchor_origin,
            depth_positive,
        });
        current = next;
        actual_depth = depth;
        if manifest
            .parameters
            .convergence_epsilon
            .as_ref()
            .is_some_and(|epsilon| &delta_l1 <= epsilon)
        {
            stop_reason = StopReason::Epsilon;
            break;
        }
    }
    Ok((artifacts, stop_reason, actual_depth))
}

/// Propagate one depth in source, trace, and route order, charging work before expansion.
fn propagate_depth(
    current: &NodeAtoms,
    row_sums: &BTreeMap<String, Rational>,
    routes_by_source: &BTreeMap<String, Vec<WeightedRoute>>,
    transition_factor: &Rational,
    distance_factor: &Rational,
    y: &mut NodeAtoms,
    work: &mut TraceWorkBudget,
) -> Result<(AtomMap, AtomMap), OracleError> {
    let mut distance_atoms = AtomMap::new();
    let mut row_atoms = AtomMap::new();
    for (source, atoms) in current {
        let source_routes = routes_by_source
            .get(source)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        for (trace, mass) in atoms {
            work.charge(1)?;
            add_atom(&mut distance_atoms, trace.clone(), mass * distance_factor);
            let row_sum = row_sums.get(source).cloned().unwrap_or_else(Rational::zero);
            let missing_row = &Rational::one() - &row_sum;
            work.charge(1)?;
            add_atom(
                &mut row_atoms,
                trace.clone(),
                &(mass * transition_factor) * &missing_row,
            );
            for route in source_routes {
                if route.principal_budgeted_weight.is_zero() {
                    continue;
                }
                let predecessor = trace
                    .hops
                    .last()
                    .map(|hop| hop.semantic_path_id.as_str())
                    .unwrap_or("__anchor__");
                if !route
                    .route
                    .allowed_predecessor_path_ids
                    .contains(predecessor)
                {
                    return Err(OracleError::Refused(format!(
                        "path authority {} forbids continuation {} -> {}",
                        route.route.path_authority_digest,
                        predecessor,
                        route.route.semantic_path_id
                    )));
                }
                work.charge(1)?;
                let mut next_trace = trace.clone();
                next_trace.hops.push(source_hop(route));
                let propagated = &(mass * transition_factor) * &route.principal_budgeted_weight;
                add_node_atom(y, &route.route.target, next_trace, propagated);
            }
        }
    }
    Ok((distance_atoms, row_atoms))
}

/// Clip each coordinate proportionally, retaining trace order in both node and sink ledgers.
fn clip_node_atoms(
    nodes: &BTreeMap<String, Node>,
    mut y: NodeAtoms,
    work: &mut TraceWorkBudget,
) -> Result<(NodeAtoms, AtomMap), OracleError> {
    let mut clip_atoms = AtomMap::new();
    let mut next = NodeAtoms::new();
    for coordinate in nodes.keys() {
        let atoms = y.remove(coordinate).unwrap_or_default();
        let pre_clip = Rational::sum(atoms.values());
        let cap = &nodes[coordinate].clip_cap;
        let kept = pre_clip.min_ref(cap);
        let scale = if pre_clip.is_zero() {
            Rational::zero()
        } else {
            &kept / &pre_clip
        };
        let lost_scale = &Rational::one() - &scale;
        let mut kept_atoms = AtomMap::new();
        for (trace, mass) in atoms {
            work.charge(2)?;
            add_atom(&mut kept_atoms, trace.clone(), &mass * &scale);
            add_atom(&mut clip_atoms, trace, &mass * &lost_scale);
        }
        next.insert(coordinate.clone(), kept_atoms);
    }
    Ok((next, clip_atoms))
}

fn restart_atoms(anchor_entries: &[(Anchor, Rational)], rho: &Rational) -> NodeAtoms {
    let mut atoms = NodeAtoms::new();
    for (anchor, normalized) in anchor_entries {
        add_node_atom(
            &mut atoms,
            &anchor.node,
            TraceKey {
                anchor_group: anchor.anchor_group.clone(),
                hops: vec![],
            },
            rho * normalized,
        );
    }
    atoms
}

fn source_hop(route: &WeightedRoute) -> SourceHop {
    SourceHop {
        source: route.route.source.clone(),
        target: route.route.target.clone(),
        influence_principal: route.route.influence_principal.clone(),
        control_disposition: route.route.control_disposition.clone(),
        budget_key: route.route.budget_key.clone(),
        source_participation_epoch: route.source_participation_epoch.clone(),
        source_person_provenance_epoch: route.source_person_provenance_epoch.clone(),
        dependency_id: route.dependency_id.clone(),
        dependency_class: route.dependency_class.clone(),
        edge_type: route.route.edge_type.clone(),
        semantic_path_id: route.route.semantic_path_id.clone(),
        path_authority_digest: route.route.path_authority_digest.clone(),
    }
}

fn require_group_fields(
    coordinate: &str,
    key: &str,
    epoch: &str,
    budget_class: &str,
    required_class: &str,
) -> Result<(), OracleError> {
    if key.trim().is_empty() || epoch.trim().is_empty() {
        return Err(OracleError::Invalid(format!(
            "node {coordinate} has an incomplete control disposition"
        )));
    }
    require_identifier_bytes(&format!("node {coordinate} control key"), key)?;
    require_identifier_bytes(&format!("node {coordinate} control_epoch"), epoch)?;
    if budget_class != required_class {
        return Err(OracleError::Invalid(format!(
            "node {coordinate} control disposition requires budget class {required_class}"
        )));
    }
    Ok(())
}

fn add_node_atom(atoms: &mut NodeAtoms, node: &str, trace: TraceKey, mass: Rational) {
    add_atom(atoms.entry(node.into()).or_default(), trace, mass);
}

fn add_atom(atoms: &mut AtomMap, trace: TraceKey, mass: Rational) {
    if mass.is_zero() {
        return;
    }
    let existing = atoms.get(&trace).cloned().unwrap_or_else(Rational::zero);
    atoms.insert(trace, &existing + &mass);
}

fn node_ledgers(nodes: &BTreeMap<String, Node>, atoms: &NodeAtoms) -> Vec<NodeLedger> {
    nodes
        .keys()
        .map(|coordinate| {
            let atom_map = atoms.get(coordinate).cloned().unwrap_or_default();
            let (anchor_origin, depth_positive) = origin_totals(&atom_map);
            NodeLedger {
                node: coordinate.clone(),
                value: &anchor_origin + &depth_positive,
                anchor_origin,
                depth_positive,
                atoms: trace_atoms(atom_map),
            }
        })
        .collect()
}

fn sink_ledger(sink: &str, atoms: AtomMap) -> SinkLedger {
    let (anchor_origin, depth_positive) = origin_totals(&atoms);
    SinkLedger {
        sink: sink.into(),
        value: &anchor_origin + &depth_positive,
        anchor_origin,
        depth_positive,
        atoms: trace_atoms(atoms),
    }
}

fn trace_atoms(atoms: AtomMap) -> Vec<TraceAtom> {
    atoms
        .into_iter()
        .map(|(trace, mass)| TraceAtom { mass, trace })
        .collect()
}

fn origin_totals(atoms: &AtomMap) -> (Rational, Rational) {
    let mut anchor = Rational::zero();
    let mut depth = Rational::zero();
    for (trace, mass) in atoms {
        if trace.hops.is_empty() {
            anchor = &anchor + mass;
        } else {
            depth = &depth + mass;
        }
    }
    (anchor, depth)
}

fn origin_totals_for_nodes(nodes: &[NodeLedger]) -> (Rational, Rational) {
    (
        Rational::sum(nodes.iter().map(|node| &node.anchor_origin)),
        Rational::sum(nodes.iter().map(|node| &node.depth_positive)),
    )
}

fn values(atoms: &NodeAtoms) -> BTreeMap<String, Rational> {
    atoms
        .iter()
        .map(|(node, atom_map)| (node.clone(), Rational::sum(atom_map.values())))
        .collect()
}

fn l1_delta<'a>(
    nodes: impl Iterator<Item = &'a String>,
    previous: &BTreeMap<String, Rational>,
    next: &BTreeMap<String, Rational>,
) -> Rational {
    nodes.fold(Rational::zero(), |total, node| {
        let before = previous.get(node).cloned().unwrap_or_else(Rational::zero);
        let after = next.get(node).cloned().unwrap_or_else(Rational::zero);
        &total + &(&after - &before).abs()
    })
}

fn enforce_trace_budget(
    nodes: &NodeAtoms,
    sinks: &[SinkLedger],
    maximum: usize,
    consumed: &mut usize,
) -> Result<(), OracleError> {
    let count = nodes.values().map(BTreeMap::len).sum::<usize>()
        + sinks.iter().map(|sink| sink.atoms.len()).sum::<usize>();
    *consumed = consumed.checked_add(count).ok_or_else(|| {
        OracleError::Resource("trace atom accounting overflowed the host size".into())
    })?;
    if *consumed > maximum {
        return Err(OracleError::Resource(format!(
            "{} cumulative trace atoms exceed max_trace_atoms {maximum}",
            *consumed
        )));
    }
    Ok(())
}

fn require_unit(value: &Rational, name: &str) -> Result<(), OracleError> {
    if !value.checked_unit_interval() {
        return Err(OracleError::Invalid(format!("{name} must be in [0,1]")));
    }
    Ok(())
}

fn require_positive(value: &Rational, name: &str) -> Result<(), OracleError> {
    if value <= &Rational::zero() {
        return Err(OracleError::Invalid(format!("{name} must be positive")));
    }
    Ok(())
}

fn require_positive_unit(value: &Rational, name: &str) -> Result<(), OracleError> {
    require_unit(value, name)?;
    require_positive(value, name)
}

#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
enum GroupedControlIdentity {
    Common { group: String, epoch: String },
    Provisional { case: String, epoch: String },
    Opaque { key: String, epoch: String },
}

fn bind_grouped_budget(
    grouped_budgets: &mut BTreeMap<GroupedControlIdentity, String>,
    identity: GroupedControlIdentity,
    budget_key: &str,
    coordinate: &str,
) -> Result<(), OracleError> {
    match grouped_budgets.get(&identity) {
        Some(existing) if existing != budget_key => {
            return Err(OracleError::Invalid(format!(
                "declared control group for node {coordinate} is split across budget keys"
            )));
        }
        Some(_) => {}
        None => {
            grouped_budgets.insert(identity, budget_key.into());
        }
    }
    Ok(())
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

fn require_artifact_encodable(artifact: &OracleArtifact) -> Result<(), OracleError> {
    require_encodable(&artifact.contraction_l1, "contraction_l1")?;
    for weight in artifact.anchor_vector.values() {
        require_encodable(weight, "anchor vector")?;
    }
    for route in &artifact.routes {
        require_encodable(&route.retained_weight, "retained route weight")?;
        require_encodable(&route.dependency_allocation, "dependency allocation")?;
        require_encodable(&route.discounted_weight, "discounted weight")?;
        require_encodable(
            &route.principal_budgeted_weight,
            "principal-budgeted weight",
        )?;
    }
    for sink in &artifact.dependency_sinks {
        require_encodable(&sink.copy_loss, "dependency copy loss")?;
        require_encodable(&sink.allocation_loss, "dependency allocation loss")?;
        require_encodable(&sink.discount_loss, "dependency discount loss")?;
    }
    for sink in &artifact.principal_budget_sinks {
        require_encodable(&sink.input_mass, "principal budget input mass")?;
        require_encodable(&sink.allocated_mass, "principal budget allocated mass")?;
        require_encodable(&sink.clipped_mass, "principal budget clipped mass")?;
        require_encodable(&sink.unused_budget, "principal unused budget")?;
    }
    for entry in &artifact.transition_matrix {
        require_encodable(&entry.weight, "transition matrix weight")?;
    }
    for iteration in &artifact.iterations {
        require_encodable(&iteration.delta_l1, "iteration delta_l1")?;
        require_encodable(&iteration.residual_bound, "iteration residual bound")?;
        require_encodable(&iteration.conservation_left, "iteration conservation left")?;
        require_encodable(
            &iteration.conservation_right,
            "iteration conservation right",
        )?;
        require_encodable(&iteration.full_mass, "iteration full mass")?;
        require_encodable(&iteration.anchor_origin, "iteration anchor origin")?;
        require_encodable(&iteration.depth_positive, "iteration depth positive")?;
        for ledger in &iteration.nodes {
            require_encodable(&ledger.value, "node ledger value")?;
            require_encodable(&ledger.anchor_origin, "node ledger anchor origin")?;
            require_encodable(&ledger.depth_positive, "node ledger depth positive")?;
            for atom in &ledger.atoms {
                require_encodable(&atom.mass, "trace atom mass")?;
            }
        }
        for sink in &iteration.sinks {
            require_encodable(&sink.value, "sink ledger value")?;
            require_encodable(&sink.anchor_origin, "sink ledger anchor origin")?;
            require_encodable(&sink.depth_positive, "sink ledger depth positive")?;
            for atom in &sink.atoms {
                require_encodable(&atom.mass, "sink trace atom mass")?;
            }
        }
    }
    Ok(())
}
