use std::{
    collections::{BTreeMap, BTreeSet},
    str::FromStr,
};

use pretty_assertions::assert_eq;
use ratahq_standing_propagation_oracle::{
    OracleError, execute,
    model::{
        Anchor, ControlDisposition, Edge, InputKind, METHOD_FAMILY, Manifest, ModeScope, Node,
        Parameters, ResourceBudget, SCHEMA_VERSION, StopReason,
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
