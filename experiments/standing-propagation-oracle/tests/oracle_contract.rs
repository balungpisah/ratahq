use std::{
    collections::{BTreeMap, BTreeSet},
    str::FromStr,
};

use pretty_assertions::assert_eq;
use ratahq_standing_propagation_oracle::{
    OracleError,
    comparators::{
        COMPARATOR_INPUT_SCHEMA, ComparatorAnchor, ComparatorInput, ComparatorMethod,
        ComparatorParameters, DirectObservation, run,
    },
    execute,
    model::{
        Anchor, ControlDisposition, Edge, InputKind, METHOD_FAMILY, Manifest, ModeScope, Node,
        OracleArtifact, Parameters, ResourceBudget, SCHEMA_VERSION, StopReason,
    },
    rational::Rational,
};

fn q(value: &str) -> Rational {
    Rational::from_str(value).unwrap()
}

fn node(coordinate: &str, principal: &str, budget_key: &str, cap: &str) -> Node {
    let (budget_class, control_disposition) = if principal == budget_key {
        ("human", ControlDisposition::KnownIndependent)
    } else {
        (
            "common-control",
            ControlDisposition::KnownCommonControl {
                control_group_key: budget_key.into(),
                control_epoch: "synthetic-control-epoch:1".into(),
            },
        )
    };
    Node {
        coordinate: coordinate.into(),
        semantic_class: "synthetic-claim".into(),
        influence_principal: principal.into(),
        source_class: "human".into(),
        budget_key: budget_key.into(),
        budget_class: budget_class.into(),
        control_disposition,
        participation_epoch: format!("participation:{coordinate}"),
        source_person_provenance_epoch: format!("provenance:{coordinate}"),
        clip_cap: q(cap),
    }
}

fn edge(id: &str, source: &str, target: &str, dependency: &str) -> Edge {
    Edge {
        edge_id: id.into(),
        source: source.into(),
        target: target.into(),
        edge_type: "synthetic-support".into(),
        semantic_path_id: format!("path:{source}:{target}"),
        path_authority_digest: format!("path-authority:{source}:{target}"),
        allowed_predecessor_path_ids: BTreeSet::from(["__anchor__".into()]),
        dependency_id: dependency.into(),
        dependency_class: "independent".into(),
        affirmative_strength: q("1"),
        attenuation: q("1"),
        time_factor: q("1"),
        influence_principal: format!("principal:{source}"),
        budget_key: format!("principal:{source}"),
        eligible_affirmative: true,
    }
}

fn base_manifest() -> Manifest {
    let mut budgets = BTreeMap::new();
    budgets.insert("human".into(), q("1/2"));
    budgets.insert("common-control".into(), q("1/2"));
    let mut discounts = BTreeMap::new();
    discounts.insert("independent".into(), q("1"));
    Manifest {
        schema_version: SCHEMA_VERSION.into(),
        mode: ModeScope::InternalExperiment,
        input_kind: InputKind::Synthetic,
        scenario_id: "fixture:one-hop".into(),
        snapshot_digest: "sha256:synthetic-snapshot-v1".into(),
        method_release: "method-release:offline-v1".into(),
        method_family: METHOD_FAMILY.into(),
        parameter_set: "parameter-set:fixture-v1".into(),
        nodes: vec![
            node("a", "principal:a", "principal:a", "1"),
            node("t", "principal:t", "principal:t", "1"),
        ],
        anchors: vec![Anchor {
            node: "a".into(),
            anchor_group: "synthetic-anchor".into(),
            dependency_id: "anchor-dependency".into(),
            raw_weight: q("1"),
        }],
        edges: vec![edge("edge:a:t", "a", "t", "dependency:a:t")],
        parameters: Parameters {
            restart_probability: q("1/2"),
            distance_decay: q("1"),
            max_contributing_depth: 2,
            convergence_epsilon: None,
            canonical_principal_budgets: budgets,
            dependency_discounts: discounts,
        },
        resource_budget: ResourceBudget {
            max_nodes: 10_000,
            max_edges: 100_000,
            max_trace_atoms: 1_000_000,
            max_iterations: 100,
        },
    }
}

fn node_value(
    artifact: &ratahq_standing_propagation_oracle::model::OracleArtifact,
    depth: usize,
    coordinate: &str,
) -> Rational {
    artifact.iterations[depth]
        .nodes
        .iter()
        .find(|node| node.node == coordinate)
        .unwrap()
        .value
        .clone()
}

#[test]
fn exact_one_hop_recurrence_and_conservation() {
    let result = execute(&base_manifest()).unwrap();
    assert!(!result.artifact.production_authorized);
    assert_eq!(
        result.artifact.publication_state,
        "quarantined-internal-experiment"
    );
    assert_eq!(result.artifact.contraction_l1, q("1/4"));
    assert_eq!(node_value(&result.artifact, 0, "a"), q("1/2"));
    assert_eq!(node_value(&result.artifact, 1, "t"), q("1/8"));
    assert_eq!(node_value(&result.artifact, 2, "t"), q("1/8"));
    for iteration in &result.artifact.iterations {
        assert_eq!(iteration.conservation_left, iteration.conservation_right);
        assert_eq!(
            iteration.full_mass,
            &iteration.anchor_origin + &iteration.depth_positive
        );
    }
}

#[test]
fn same_principal_does_not_splice_distinct_semantic_rows() {
    let mut manifest = base_manifest();
    manifest.scenario_id = "fixture:no-splice".into();
    manifest.nodes = vec![
        node("a", "human:1", "human:1", "1"),
        node("claim-1", "human:1", "human:1", "1"),
        node("claim-2", "human:1", "human:1", "1"),
        node("t", "human:2", "human:2", "1"),
    ];
    manifest.anchors[0].node = "a".into();
    let mut first = edge("edge:a:c1", "a", "claim-1", "dependency:1");
    first.influence_principal = "human:1".into();
    first.budget_key = "human:1".into();
    let mut second = edge("edge:c2:t", "claim-2", "t", "dependency:2");
    second.influence_principal = "human:1".into();
    second.budget_key = "human:1".into();
    manifest.edges = vec![first, second];
    let result = execute(&manifest).unwrap();
    assert_eq!(node_value(&result.artifact, 2, "t"), q("0"));
}

#[test]
fn multi_hop_requires_explicit_path_continuation_authority() {
    let mut manifest = base_manifest();
    manifest.scenario_id = "fixture:path-authority".into();
    manifest.nodes = vec![
        node("a", "principal:a", "principal:a", "1"),
        node("b", "principal:b", "principal:b", "1"),
        node("t", "principal:t", "principal:t", "1"),
    ];
    let first = edge("edge:a:b", "a", "b", "dependency:a:b");
    let mut second = edge("edge:b:t", "b", "t", "dependency:b:t");
    second.allowed_predecessor_path_ids = BTreeSet::from([first.semantic_path_id.clone()]);
    manifest.edges = vec![first.clone(), second.clone()];
    let result = execute(&manifest).unwrap();
    assert!(node_value(&result.artifact, 2, "t") > q("0"));

    second.allowed_predecessor_path_ids = BTreeSet::from(["path:unrelated".into()]);
    manifest.edges = vec![first, second];
    assert!(
        execute(&manifest)
            .unwrap_err()
            .to_string()
            .contains("forbids continuation")
    );
}

#[test]
fn copied_dependency_and_shared_principal_budget_cannot_amplify() {
    let mut manifest = base_manifest();
    manifest.scenario_id = "fixture:copy-and-budget".into();
    manifest.nodes = vec![
        node("s1", "human:1", "human:1", "1"),
        node("s2", "human:1", "human:1", "1"),
        node("s3", "human:1", "human:1", "1"),
        node("t", "human:2", "human:2", "1"),
    ];
    manifest.anchors[0].node = "s1".into();
    let mut e1 = edge("edge:1", "s1", "t", "copied");
    let mut e1_copy = edge("edge:1-copy", "s1", "t", "copied");
    let mut e2 = edge("edge:2", "s2", "t", "independent:2");
    let mut e3 = edge("edge:3", "s3", "t", "independent:3");
    for edge in [&mut e1, &mut e1_copy, &mut e2, &mut e3] {
        edge.influence_principal = "human:1".into();
        edge.budget_key = "human:1".into();
    }
    manifest.edges = vec![e1, e1_copy, e2, e3];
    let result = execute(&manifest).unwrap();
    let total = Rational::sum(
        result
            .artifact
            .routes
            .iter()
            .map(|route| &route.principal_budgeted_weight),
    );
    assert_eq!(total, q("1/2"));
    let copied = result
        .artifact
        .dependency_sinks
        .iter()
        .find(|sink| sink.dependency_id == "copied")
        .unwrap();
    assert_eq!(copied.copy_loss, q("1"));
}

#[test]
fn successor_epochs_share_one_principal_budget() {
    let mut manifest = base_manifest();
    manifest.scenario_id = "fixture:successor-epochs".into();
    manifest.nodes = vec![
        node("epoch-1", "human:permanent", "human:permanent", "1"),
        node("epoch-2", "human:permanent", "human:permanent", "1"),
        node("historical", "human:permanent", "human:permanent", "1"),
        node("t", "human:target", "human:target", "1"),
    ];
    manifest.anchors[0].node = "epoch-1".into();
    manifest.edges = ["epoch-1", "epoch-2", "historical"]
        .into_iter()
        .enumerate()
        .map(|(index, source)| {
            let mut edge = edge(
                &format!("edge:{index}"),
                source,
                "t",
                &format!("dependency:{index}"),
            );
            edge.influence_principal = "human:permanent".into();
            edge.budget_key = "human:permanent".into();
            edge
        })
        .collect();
    let result = execute(&manifest).unwrap();
    let sink = result
        .artifact
        .principal_budget_sinks
        .iter()
        .find(|sink| sink.budget_key == "human:permanent")
        .unwrap();
    assert_eq!(sink.input_mass, q("3"));
    assert_eq!(sink.allocated_mass, q("1/2"));
    assert_eq!(sink.clipped_mass, q("5/2"));
}

#[test]
fn target_clipping_preserves_depth_positive_lineage() {
    let mut manifest = base_manifest();
    manifest.nodes[1].clip_cap = q("1/16");
    let result = execute(&manifest).unwrap();
    let iteration = &result.artifact.iterations[1];
    assert_eq!(node_value(&result.artifact, 1, "t"), q("1/16"));
    let clip = iteration
        .sinks
        .iter()
        .find(|sink| sink.sink == "clip")
        .unwrap();
    assert_eq!(clip.value, q("1/16"));
    assert_eq!(clip.anchor_origin, q("0"));
    assert_eq!(clip.depth_positive, q("1/16"));
    assert_eq!(clip.atoms[0].trace.hops.len(), 1);
}

#[test]
fn canonical_artifact_is_independent_of_input_order() {
    let manifest = base_manifest();
    let expected = execute(&manifest).unwrap();
    let mut reordered = manifest;
    reordered.nodes.reverse();
    reordered.edges.reverse();
    reordered.anchors.reverse();
    let actual = execute(&reordered).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn epsilon_stops_at_first_eligible_depth() {
    let mut manifest = base_manifest();
    manifest.parameters.convergence_epsilon = Some(q("1"));
    let result = execute(&manifest).unwrap();
    assert_eq!(result.artifact.stop_reason, StopReason::Epsilon);
    assert_eq!(result.artifact.actual_depth, 1);
}

#[test]
fn rho_one_is_an_anchor_only_comparator() {
    let mut manifest = base_manifest();
    manifest.parameters.restart_probability = q("1");
    let result = execute(&manifest).unwrap();
    assert_eq!(
        result.artifact.stop_reason,
        StopReason::AnchorOnlyComparator
    );
    assert_eq!(result.artifact.actual_depth, 0);
    assert_eq!(result.artifact.iterations.len(), 1);
}

#[test]
fn refuses_person_facing_replay_and_ineligible_inputs() {
    let mut common = base_manifest();
    common.mode = ModeScope::Common;
    assert!(execute(&common).unwrap_err().to_string().contains("Common"));

    let mut replay = base_manifest();
    replay.input_kind = InputKind::LawfulReplay;
    assert!(
        execute(&replay)
            .unwrap_err()
            .to_string()
            .contains("synthetic")
    );

    let mut adverse = base_manifest();
    adverse.edges[0].eligible_affirmative = false;
    assert!(
        execute(&adverse)
            .unwrap_err()
            .to_string()
            .contains("eligible affirmative")
    );
}

#[test]
fn refuses_principal_budget_splitting_and_resource_overrun() {
    let mut split = base_manifest();
    split
        .nodes
        .push(node("alias", "principal:a", "budget:alias", "1"));
    assert!(execute(&split).unwrap_err().to_string().contains("split"));

    let mut limited = base_manifest();
    limited.resource_budget.max_nodes = 1;
    assert!(
        execute(&limited)
            .unwrap_err()
            .to_string()
            .contains("max_nodes")
    );

    let mut depth_limited = base_manifest();
    depth_limited.resource_budget.max_iterations = 1;
    assert!(
        execute(&depth_limited)
            .unwrap_err()
            .to_string()
            .contains("max_iterations")
    );

    let mut trace_limited = base_manifest();
    trace_limited.resource_budget.max_trace_atoms = 1;
    assert!(
        execute(&trace_limited)
            .unwrap_err()
            .to_string()
            .contains("cumulative trace atoms")
    );
}

#[test]
fn refuses_unknown_control_anchor_cap_conflict_and_unknown_json_fields() {
    let mut unknown_control = base_manifest();
    unknown_control.nodes[0].control_disposition = ControlDisposition::UnknownOrUnavailable {
        reason_class: "authority-absent".into(),
    };
    assert!(
        execute(&unknown_control)
            .unwrap_err()
            .to_string()
            .contains("unknown-or-unavailable")
    );

    let mut cap_conflict = base_manifest();
    cap_conflict.nodes[0].clip_cap = q("1/4");
    assert!(
        execute(&cap_conflict)
            .unwrap_err()
            .to_string()
            .contains("restart anchor mass")
    );

    let mut serialized = serde_json::to_value(base_manifest()).unwrap();
    serialized
        .as_object_mut()
        .unwrap()
        .insert("runtime_override".into(), serde_json::json!(true));
    assert!(serde_json::from_value::<Manifest>(serialized).is_err());
}

/// The public execution seam must return a typed `Invalid` refusal and no
/// artifact for any manifest that designates the same node as an anchor more
/// than once, whatever the second entry changes.
fn assert_duplicate_anchor_refusal(manifest: &Manifest) {
    let error = execute(manifest).unwrap_err();
    assert!(
        matches!(error, OracleError::Invalid(_)),
        "a duplicate anchor designation must be a typed Invalid refusal: {error}"
    );
    assert!(
        error
            .to_string()
            .contains("duplicate anchor designation for node a"),
        "the refusal must carry the stable duplicate-designation message: {error}"
    );
}

#[test]
fn refuses_duplicate_anchor_designation_for_one_node() {
    // An identical second entry refuses; execute returns no artifact.
    let mut identical = base_manifest();
    identical.anchors.push(identical.anchors[0].clone());
    assert_duplicate_anchor_refusal(&identical);

    // The same node under a different anchor-group label refuses.
    let mut relabeled = base_manifest();
    relabeled.anchors.push(Anchor {
        anchor_group: "synthetic-anchor:second-label".into(),
        ..relabeled.anchors[0].clone()
    });
    assert_duplicate_anchor_refusal(&relabeled);

    // The same node under a different dependency ID refuses.
    let mut redeped = base_manifest();
    redeped.anchors.push(Anchor {
        dependency_id: "anchor-dependency:second".into(),
        ..redeped.anchors[0].clone()
    });
    assert_duplicate_anchor_refusal(&redeped);

    // The same node with a different raw weight refuses: no silent
    // max-weight selection.
    let mut reweighted = base_manifest();
    reweighted.anchors.push(Anchor {
        raw_weight: q("1/4"),
        ..reweighted.anchors[0].clone()
    });
    assert_duplicate_anchor_refusal(&reweighted);

    // Reordering the two entries refuses with the same error class and message.
    let mut reordered = base_manifest();
    let first = reordered.anchors[0].clone();
    reordered.anchors = vec![
        Anchor {
            anchor_group: "synthetic-anchor:second-label".into(),
            ..first.clone()
        },
        first,
    ];
    assert_duplicate_anchor_refusal(&reordered);
}

#[test]
fn distinct_anchor_nodes_remain_accepted_and_conserved() {
    // Two genuinely distinct anchor nodes execute through the public seam
    // with exact conserved normalization and quarantine intact.
    let mut manifest = base_manifest();
    manifest
        .nodes
        .push(node("b", "principal:b", "principal:b", "1"));
    manifest.anchors.push(Anchor {
        node: "b".into(),
        anchor_group: "synthetic-anchor:b".into(),
        dependency_id: "anchor-dependency:b".into(),
        raw_weight: q("1"),
    });
    let result = execute(&manifest).unwrap();
    assert!(!result.artifact.production_authorized);
    assert_eq!(
        result.artifact.publication_state,
        "quarantined-internal-experiment"
    );
    assert_eq!(result.artifact.anchor_vector["a"], q("1/2"));
    assert_eq!(result.artifact.anchor_vector["b"], q("1/2"));
    assert_eq!(
        Rational::sum(result.artifact.anchor_vector.values()),
        q("1")
    );

    // The canonical one-anchor manifest still executes to its pinned shape.
    let canonical = execute(&base_manifest()).unwrap();
    assert_eq!(canonical.artifact.contraction_l1, q("1/4"));
    assert_eq!(canonical.artifact.anchor_vector["a"], q("1"));
    assert_eq!(node_value(&canonical.artifact, 0, "a"), q("1/2"));
    assert_eq!(node_value(&canonical.artifact, 1, "t"), q("1/8"));
}

fn unit_with_denominator_digits(digits: usize) -> Rational {
    format!("1/1{}", "0".repeat(digits.saturating_sub(1)))
        .parse()
        .unwrap()
}

fn pow_int(base: i64, exponent: u32) -> Rational {
    let factor = Rational::new(base, 1);
    let mut value = Rational::one();
    for _ in 0..exponent {
        value = &value * &factor;
    }
    value
}

#[test]
fn remediation_research_01_composed_edge_factors_and_comparator_output() {
    let below = unit_with_denominator_digits(63);
    let at = unit_with_denominator_digits(64);
    assert!(below.is_encodable());
    assert!(at.is_encodable());

    let mut encodable = base_manifest();
    encodable.edges[0].affirmative_strength = below;
    let produced = execute(&encodable).unwrap();
    let json = serde_json::to_string(&produced.artifact).unwrap();
    let decoded: OracleArtifact = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, produced.artifact);
    assert!(
        decoded
            .routes
            .iter()
            .all(|route| route.retained_weight.is_encodable())
    );

    let mut at_manifest = base_manifest();
    at_manifest.edges[0].affirmative_strength = at.clone();
    match execute(&at_manifest) {
        Ok(produced) => {
            let json = serde_json::to_string(&produced.artifact).unwrap();
            let decoded: OracleArtifact = serde_json::from_str(&json).unwrap();
            assert_eq!(decoded, produced.artifact);
        }
        Err(OracleError::DerivedValueUnencodable { context }) => {
            assert!(!context.is_empty());
        }
        other => panic!("at-boundary execute must round-trip or refuse, got {other:?}"),
    }

    let mut immediate_65_digits = base_manifest();
    immediate_65_digits.edges[0].affirmative_strength = at.clone();
    immediate_65_digits.edges[0].attenuation = Rational::new(1, 10);
    match execute(&immediate_65_digits) {
        Err(OracleError::DerivedValueUnencodable { context }) => {
            assert!(!context.is_empty());
        }
        other => panic!("65-digit derived output must not claim replayable success: {other:?}"),
    }

    let mut composed = base_manifest();
    composed.edges[0].affirmative_strength = at.clone();
    composed.edges[0].attenuation = at;
    match execute(&composed) {
        Err(OracleError::DerivedValueUnencodable { context }) => {
            assert!(!context.is_empty());
        }
        other => panic!("expected typed encoding refusal, got {other:?}"),
    }

    let mut comparator = ComparatorInput {
        schema_version: COMPARATOR_INPUT_SCHEMA.into(),
        method: ComparatorMethod::DirectEvidenceOnly,
        nodes: vec!["observer".into(), "anchor".into(), "target".into()],
        anchors: vec![ComparatorAnchor {
            node: "anchor".into(),
            weight: Rational::one(),
        }],
        focal_observer: "observer".into(),
        target_node: "target".into(),
        observations: vec![
            DirectObservation {
                source: "observer".into(),
                target: "target".into(),
                dependency_id: "dep-ten".into(),
                positive: &Rational::one() / &pow_int(10, 63),
                negative: Rational::zero(),
                eligible_affirmative: true,
                missing_reason: None,
            },
            DirectObservation {
                source: "observer".into(),
                target: "target".into(),
                dependency_id: "dep-seven".into(),
                positive: &Rational::one() / &pow_int(7, 63),
                negative: Rational::zero(),
                eligible_affirmative: true,
                missing_reason: None,
            },
        ],
        parameters: ComparatorParameters::none(),
    };
    match run(&comparator) {
        Err(OracleError::DerivedValueUnencodable { context }) => {
            assert!(context.contains("comparator"));
        }
        other => panic!("expected comparator encoding refusal, got {other:?}"),
    }

    comparator.observations.truncate(1);
    let output = run(&comparator).unwrap();
    assert!(output.p_total.is_encodable());
    assert_eq!(
        serde_json::from_str::<ratahq_standing_propagation_oracle::comparators::ComparatorOutput>(
            &serde_json::to_string(&output).unwrap()
        )
        .unwrap(),
        output
    );
}

fn grouped_node(
    coordinate: &str,
    principal: &str,
    budget_key: &str,
    budget_class: &str,
    disposition: ControlDisposition,
) -> Node {
    Node {
        coordinate: coordinate.into(),
        semantic_class: "synthetic-claim".into(),
        influence_principal: principal.into(),
        source_class: "human".into(),
        budget_key: budget_key.into(),
        budget_class: budget_class.into(),
        control_disposition: disposition,
        participation_epoch: format!("participation:{coordinate}"),
        source_person_provenance_epoch: format!("provenance:{coordinate}"),
        clip_cap: q("1"),
    }
}

#[derive(Clone, Copy)]
enum GroupKind {
    Common,
    Provisional,
    Opaque,
}

fn group_class(kind: GroupKind) -> &'static str {
    match kind {
        GroupKind::Common => "common-control",
        GroupKind::Provisional => "provisional-or-contested",
        GroupKind::Opaque => "authorized-opaque-control",
    }
}

fn group_disposition(kind: GroupKind, group: &str, epoch: &str) -> ControlDisposition {
    match kind {
        GroupKind::Common => ControlDisposition::KnownCommonControl {
            control_group_key: group.into(),
            control_epoch: epoch.into(),
        },
        GroupKind::Provisional => ControlDisposition::ProvisionalOrContested {
            identity_resolution_case: group.into(),
            case_epoch: epoch.into(),
        },
        GroupKind::Opaque => ControlDisposition::AuthorizedOpaqueGroup {
            opaque_control_key: group.into(),
            control_epoch: epoch.into(),
        },
    }
}

fn two_principal_group_manifest(
    kind: GroupKind,
    budget_a: &str,
    budget_b: &str,
    epoch_a: &str,
    epoch_b: &str,
) -> Manifest {
    let class = group_class(kind);
    let mut manifest = base_manifest();
    manifest
        .parameters
        .canonical_principal_budgets
        .insert(class.into(), q("1/2"));
    manifest.nodes.extend([
        grouped_node(
            "g1",
            "principal:g1",
            budget_a,
            class,
            group_disposition(kind, "shared-group", epoch_a),
        ),
        grouped_node(
            "g2",
            "principal:g2",
            budget_b,
            class,
            group_disposition(kind, "shared-group", epoch_b),
        ),
    ]);
    manifest
}

fn assert_group_split_refused(manifest: Manifest) {
    let error = execute(&manifest).unwrap_err().to_string();
    assert!(
        error.contains("split across budget keys"),
        "unexpected refusal: {error}"
    );
}

fn assert_group_accepted(manifest: Manifest) {
    execute(&manifest).unwrap();
}

#[test]
fn remediation_research_02_group_cannot_split_budget_across_keys() {
    const EPOCH: &str = "synthetic-control-epoch:1";
    for kind in [GroupKind::Common, GroupKind::Provisional, GroupKind::Opaque] {
        let split = two_principal_group_manifest(kind, "budget:alpha", "budget:beta", EPOCH, EPOCH);
        assert_group_split_refused(split.clone());

        let mut permuted = split;
        let last = permuted.nodes.len();
        permuted.nodes.swap(last - 2, last - 1);
        assert_group_split_refused(permuted);

        assert_group_accepted(two_principal_group_manifest(
            kind,
            "control-group:shared-group",
            "control-group:shared-group",
            EPOCH,
            EPOCH,
        ));
        assert_group_accepted(two_principal_group_manifest(
            kind,
            "shared-group",
            "shared-group",
            EPOCH,
            EPOCH,
        ));
        assert_group_accepted(two_principal_group_manifest(
            kind,
            "budget:alpha",
            "budget:beta",
            EPOCH,
            "synthetic-control-epoch:2",
        ));
    }
}

// ---------------------------------------------------------------------------------------------
// RESEARCH-05: legacy resource bounds cannot be raised by their own input and are charged
// before expensive expansion.
// ---------------------------------------------------------------------------------------------

#[test]
fn remediation_research_05_declared_budget_intersects_implementation_ceilings() {
    use ratahq_standing_propagation_oracle::oracle::{
        MAX_EDGES_CEILING, MAX_ITERATIONS_CEILING, MAX_NODES_CEILING, MAX_TRACE_ATOMS_CEILING,
        effective_resource_budget,
    };

    let mut inflated = base_manifest();
    inflated.resource_budget = ResourceBudget {
        max_nodes: MAX_NODES_CEILING + 1,
        max_edges: MAX_EDGES_CEILING + 1,
        max_trace_atoms: MAX_TRACE_ATOMS_CEILING + 1,
        max_iterations: MAX_ITERATIONS_CEILING + 1,
    };
    assert_eq!(
        effective_resource_budget(&inflated),
        ResourceBudget {
            max_nodes: MAX_NODES_CEILING,
            max_edges: MAX_EDGES_CEILING,
            max_trace_atoms: MAX_TRACE_ATOMS_CEILING,
            max_iterations: MAX_ITERATIONS_CEILING,
        }
    );
    let modest = base_manifest();
    assert_eq!(
        effective_resource_budget(&modest),
        modest.resource_budget.clone()
    );

    // An input that declares one more iteration than the ceiling and asks for that depth is
    // refused against the ceiling, not against its own declaration.
    let mut deep = inflated.clone();
    deep.parameters.max_contributing_depth = MAX_ITERATIONS_CEILING + 1;
    let error = execute(&deep).unwrap_err().to_string();
    assert!(
        error.contains("max_iterations") && error.contains("ceiling"),
        "{error}"
    );

    // Node count is refused before any per-node validation or route construction runs.
    let mut crowded = inflated;
    crowded.nodes = (0..=MAX_NODES_CEILING)
        .map(|index| {
            let coordinate = format!("n{index}");
            node(&coordinate, "principal:a", "principal:a", "1")
        })
        .collect();
    let error = execute(&crowded).unwrap_err().to_string();
    assert!(
        error.contains("max_nodes") && error.contains("ceiling"),
        "{error}"
    );
}

#[test]
fn remediation_research_05_identifier_bytes_boundary() {
    use ratahq_standing_propagation_oracle::oracle::MAX_IDENTIFIER_BYTES;

    let at_cap = "t".repeat(MAX_IDENTIFIER_BYTES);
    let mut accepted = base_manifest();
    accepted.nodes[1].coordinate = at_cap.clone();
    accepted.edges[0].target = at_cap;
    assert!(execute(&accepted).is_ok());

    let over_cap = "t".repeat(MAX_IDENTIFIER_BYTES + 1);
    let mut node_refused = base_manifest();
    node_refused.nodes[1].coordinate = over_cap.clone();
    node_refused.edges[0].target = over_cap.clone();
    let error = execute(&node_refused).unwrap_err();
    assert!(matches!(error, OracleError::Resource(_)), "{error}");
    assert!(error.to_string().contains("identifier ceiling"), "{error}");

    let mut edge_refused = base_manifest();
    edge_refused.edges[0].edge_id = over_cap.clone();
    let error = edge_refused_error(&edge_refused);
    assert!(
        error.contains("edge edge_id") && error.contains("identifier ceiling"),
        "{error}"
    );

    let mut predecessor_refused = base_manifest();
    predecessor_refused.edges[0]
        .allowed_predecessor_path_ids
        .insert(over_cap.clone());
    let error = edge_refused_error(&predecessor_refused);
    assert!(error.contains("allowed_predecessor_path_id"), "{error}");

    let mut pinned_refused = base_manifest();
    pinned_refused.scenario_id = over_cap;
    let error = execute(&pinned_refused).unwrap_err().to_string();
    assert!(
        error.contains("scenario_id") && error.contains("identifier ceiling"),
        "{error}"
    );
}

fn edge_refused_error(manifest: &Manifest) -> String {
    let error = execute(manifest).unwrap_err();
    assert!(matches!(error, OracleError::Resource(_)), "{error}");
    error.to_string()
}

#[test]
fn remediation_research_05_bounded_manifest_reader_boundary() {
    use ratahq_standing_propagation_oracle::bounded_artifact::{
        ArtifactClass, BoundedArtifactError, MANIFEST_JSON_MAX_BYTES, load_bounded_json,
        parse_bounded_json,
    };

    let encoded = serde_json::to_vec(&base_manifest()).unwrap();
    assert!(encoded.len() < MANIFEST_JSON_MAX_BYTES);

    // Exactly at the cap: trailing whitespace keeps the document valid and strict.
    let mut at_cap = encoded.clone();
    at_cap.resize(MANIFEST_JSON_MAX_BYTES, b' ');
    let decoded: Manifest = parse_bounded_json(&at_cap, ArtifactClass::Manifest).unwrap();
    assert_eq!(decoded, base_manifest());

    // One byte over the cap is refused before any decoding.
    let mut over_cap = at_cap;
    over_cap.push(b' ');
    let error = parse_bounded_json::<Manifest>(&over_cap, ArtifactClass::Manifest).unwrap_err();
    assert!(
        matches!(
            error,
            BoundedArtifactError::TooLarge {
                class: ArtifactClass::Manifest,
                cap: MANIFEST_JSON_MAX_BYTES
            }
        ),
        "{error}"
    );
    drop(over_cap);

    // The file path the CLI takes: a regular file loads, a symbolic link is refused.
    let directory = std::env::temp_dir().join(format!(
        "ratahq-research-05-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("manifest.json");
    std::fs::write(&path, &encoded).unwrap();
    let loaded: Manifest = load_bounded_json(&path, ArtifactClass::Manifest).unwrap();
    assert_eq!(loaded, base_manifest());
    let link = directory.join("manifest-link.json");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    let error = load_bounded_json::<Manifest>(&link, ArtifactClass::Manifest).unwrap_err();
    assert!(matches!(error, BoundedArtifactError::Symlink), "{error}");
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn remediation_research_05_expansion_work_is_charged_before_insertion() {
    // The one-hop fixture at depth 2 performs exactly 19 charged expansion steps: depth 0
    // restart (1); depth 1 restart (1), anchor atom distance/row/route (3), clip pass over two
    // node atoms (4); depth 2 restart (1), two source atoms (3 + 2), clip pass (4).
    let mut sufficient = base_manifest();
    sufficient.resource_budget.max_trace_atoms = 19;
    assert!(execute(&sufficient).is_ok());

    let mut short_by_one = base_manifest();
    short_by_one.resource_budget.max_trace_atoms = 18;
    let error = execute(&short_by_one).unwrap_err();
    assert!(matches!(error, OracleError::Resource(_)), "{error}");
    assert!(
        error
            .to_string()
            .contains("charged before expansion exceed max_trace_atoms 18"),
        "{error}"
    );

    // A budget that only fits depth 0 refuses inside the first expansion, before the
    // depth-1 maps exist to be counted.
    let mut depth_zero_only = base_manifest();
    depth_zero_only.resource_budget.max_trace_atoms = 3;
    let error = execute(&depth_zero_only).unwrap_err().to_string();
    assert!(error.contains("charged before expansion"), "{error}");
}
