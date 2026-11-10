//! Cross-check: the engine's referral chain (`ratahq_engine::trust::chain`, spec
//! `docs/plans/2026-11-10-trust-math-v2.md` §5) against this oracle's independent
//! clipped-restart iteration, on manifests where the two models coincide.
//!
//! Coincidence conditions, chosen so the oracle's transition matrix equals the engine's `P`:
//! every node is known-independent with its own budget key and the budget 1 for its class; each
//! source's strengths sum to at most 1, so principal budgeting never scales; every edge has its
//! own dependency (class `independent`, discount 1), so dependency allocation keeps each
//! strength; attenuation and time factor are 1; one path id whose authority admits both the
//! anchor and itself as predecessor, so the oracle's path-authority rule never refuses a
//! continuation (the engine has no such rule); every node carries the same clip cap `C`; no
//! convergence epsilon, so the oracle runs exactly `D` steps. Under these conditions the oracle's
//! node values, per-anchor-group atom sums and per-step sinks must equal the engine's exactly.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_engine::trust::chain::{
    ChainInput, ChainLimits, ChainOutput, ChainParameters, Seed, TransitionRow, evaluate,
};
use ratahq_standing_propagation_oracle::{
    execute,
    model::{
        Anchor, ArtifactEnvelope, ControlDisposition, Edge, InputKind, METHOD_FAMILY, Manifest,
        ModeScope, Node, Parameters, ResourceBudget, SCHEMA_VERSION,
    },
    rational::Rational,
};

type EngineRational = ratahq_engine::Rational;

const PATH: &str = "path:referral";
const CLASS: &str = "human";

struct Case {
    name: &'static str,
    nodes: &'static [&'static str],
    edges: &'static [(&'static str, &'static str, i64, i64)],
    anchors: &'static [(&'static str, &'static str, i64)],
    restart: (i64, i64),
    decay: (i64, i64),
    depth: u32,
    clip_cap: (i64, i64),
}

fn oracle_rational((numerator, denominator): (i64, i64)) -> Rational {
    Rational::new(numerator, denominator)
}

fn engine_rational((numerator, denominator): (i64, i64)) -> EngineRational {
    EngineRational::new(numerator, denominator)
}

/// The exact value in the other crate's type, through the shared canonical string.
fn to_engine(value: &Rational) -> EngineRational {
    value
        .to_string()
        .parse()
        .expect("oracle rationals are canonically encoded")
}

fn principal(node: &str) -> String {
    format!("principal:{node}")
}

fn manifest(case: &Case) -> Manifest {
    let nodes = case
        .nodes
        .iter()
        .map(|node| Node {
            coordinate: (*node).into(),
            semantic_class: "member".into(),
            influence_principal: principal(node),
            source_class: CLASS.into(),
            budget_key: principal(node),
            budget_class: CLASS.into(),
            control_disposition: ControlDisposition::KnownIndependent,
            participation_epoch: "epoch:1".into(),
            source_person_provenance_epoch: "epoch:1".into(),
            clip_cap: oracle_rational(case.clip_cap),
        })
        .collect();
    let edges = case
        .edges
        .iter()
        .map(|(source, target, numerator, denominator)| Edge {
            edge_id: format!("edge:{source}->{target}"),
            source: (*source).into(),
            target: (*target).into(),
            edge_type: "referral".into(),
            semantic_path_id: PATH.into(),
            path_authority_digest: "path-authority:referral".into(),
            allowed_predecessor_path_ids: BTreeSet::from(["__anchor__".into(), PATH.into()]),
            dependency_id: format!("dependency:{source}->{target}"),
            dependency_class: "independent".into(),
            affirmative_strength: Rational::new(*numerator, *denominator),
            attenuation: Rational::one(),
            time_factor: Rational::one(),
            influence_principal: principal(source),
            budget_key: principal(source),
            eligible_affirmative: true,
        })
        .collect();
    let anchors = case
        .anchors
        .iter()
        .map(|(node, group, weight)| Anchor {
            node: (*node).into(),
            anchor_group: (*group).into(),
            dependency_id: format!("anchor-dependency:{node}"),
            raw_weight: Rational::new(*weight, 1),
        })
        .collect();
    Manifest {
        schema_version: SCHEMA_VERSION.into(),
        mode: ModeScope::InternalExperiment,
        input_kind: InputKind::Synthetic,
        scenario_id: format!("engine-cross-check:{}", case.name),
        snapshot_digest: format!("snapshot:{}", case.name),
        method_release: "method-release:engine-cross-check".into(),
        method_family: METHOD_FAMILY.into(),
        parameter_set: "parameter-set:engine-cross-check".into(),
        nodes,
        anchors,
        edges,
        parameters: Parameters {
            restart_probability: oracle_rational(case.restart),
            distance_decay: oracle_rational(case.decay),
            max_contributing_depth: case.depth,
            convergence_epsilon: None,
            canonical_principal_budgets: BTreeMap::from([(CLASS.to_string(), Rational::one())]),
            dependency_discounts: BTreeMap::from([("independent".to_string(), Rational::one())]),
        },
        resource_budget: ResourceBudget {
            max_nodes: 1_000,
            max_edges: 1_000,
            max_trace_atoms: 10_000_000,
            max_iterations: 16,
        },
    }
}

fn engine_run(case: &Case) -> ChainOutput<String, String, EngineRational> {
    let mut rows = BTreeMap::<String, Vec<(String, EngineRational)>>::new();
    for (source, target, numerator, denominator) in case.edges {
        rows.entry((*source).into()).or_default().push((
            (*target).into(),
            engine_rational((*numerator, *denominator)),
        ));
    }
    let input = ChainInput {
        members: case.nodes.iter().map(|node| (*node).to_string()).collect(),
        rows: rows
            .into_iter()
            .map(|(source, entries)| TransitionRow { source, entries })
            .collect(),
        seeds: case
            .anchors
            .iter()
            .map(|(node, group, weight)| Seed {
                member: (*node).into(),
                group: (*group).into(),
                raw_weight: EngineRational::from_integer(*weight),
            })
            .collect(),
    };
    let parameters = ChainParameters {
        restart: engine_rational(case.restart),
        decay: engine_rational(case.decay),
        depth: case.depth,
        clip_cap: engine_rational(case.clip_cap),
        quorum: 1,
    };
    let limits = ChainLimits {
        max_members: 1_000,
        max_edges: 1_000,
        max_groups: 16,
    };
    evaluate(&input, &parameters, &limits).expect("engine chain runs")
}

fn sink(envelope: &ArtifactEnvelope, depth: usize, name: &str) -> EngineRational {
    envelope.artifact.iterations[depth]
        .sinks
        .iter()
        .find(|sink| sink.sink == name)
        .map(|sink| to_engine(&sink.value))
        .unwrap_or_else(EngineRational::zero)
}

fn cross_check(case: &Case) -> ChainOutput<String, String, EngineRational> {
    let envelope = execute(&manifest(case)).expect("oracle executes");
    let engine = engine_run(case);

    // The oracle's transition matrix is exactly the engine's P: no budget or dependency scaling.
    let declared: BTreeMap<(String, String), EngineRational> = case
        .edges
        .iter()
        .map(|(source, target, numerator, denominator)| {
            (
                ((*source).into(), (*target).into()),
                engine_rational((*numerator, *denominator)),
            )
        })
        .collect();
    let oracle_matrix: BTreeMap<(String, String), EngineRational> = envelope
        .artifact
        .transition_matrix
        .iter()
        .map(|entry| {
            (
                (entry.source.clone(), entry.target.clone()),
                to_engine(&entry.weight),
            )
        })
        .collect();
    assert_eq!(oracle_matrix, declared, "{}: transition matrix", case.name);
    assert_eq!(envelope.artifact.actual_depth, case.depth);

    let terminal = envelope.artifact.iterations.last().expect("terminal depth");
    for ledger in &terminal.nodes {
        let member = engine.member_index(&ledger.node).expect("same member set");
        assert_eq!(
            engine.standing[member],
            to_engine(&ledger.value),
            "{}: π_{}",
            case.name,
            ledger.node
        );
        let mut by_group = BTreeMap::<String, EngineRational>::new();
        for atom in &ledger.atoms {
            let entry = by_group
                .entry(atom.trace.anchor_group.clone())
                .or_insert_with(EngineRational::zero);
            *entry = &*entry + &to_engine(&atom.mass);
        }
        for (group_index, group) in engine.groups.iter().enumerate() {
            let oracle = by_group.remove(group).unwrap_or_else(EngineRational::zero);
            assert_eq!(
                engine.group_standing[group_index][member], oracle,
                "{}: π^({group})_{}",
                case.name, ledger.node
            );
        }
        assert!(
            by_group.is_empty(),
            "{}: oracle has extra groups",
            case.name
        );
    }

    assert_eq!(engine.steps.len(), envelope.artifact.iterations.len());
    for (depth, step) in engine.steps.iter().enumerate() {
        let iteration = &envelope.artifact.iterations[depth];
        let mass = iteration
            .nodes
            .iter()
            .fold(EngineRational::zero(), |total, ledger| {
                &total + &to_engine(&ledger.value)
            });
        assert_eq!(step.mass, mass, "{}: mass at depth {depth}", case.name);
        assert_eq!(step.distance_sink, sink(&envelope, depth, "distance"));
        assert_eq!(step.row_sink, sink(&envelope, depth, "row"));
        assert_eq!(step.clip_sink, sink(&envelope, depth, "clip"));
    }
    engine
}

#[test]
fn a_chain_matches_the_oracle() {
    cross_check(&Case {
        name: "chain",
        nodes: &["A", "B", "C", "D"],
        edges: &[("A", "B", 1, 2), ("B", "C", 2, 3), ("C", "D", 1, 3)],
        anchors: &[("A", "anchor-group:A", 1)],
        restart: (1, 3),
        decay: (9, 10),
        depth: 4,
        clip_cap: (1, 1),
    });
}

#[test]
fn fan_in_with_a_binding_clip_matches_the_oracle() {
    // ρ·a = 1/9 = C; y_Z = (2/3)(1/9)(1 + 3/4 + 1/2) = 1/6 > C.
    let engine = cross_check(&Case {
        name: "fan-in-clip",
        nodes: &["S1", "S2", "S3", "Z", "W"],
        edges: &[
            ("S1", "Z", 1, 1),
            ("S2", "Z", 3, 4),
            ("S3", "Z", 1, 2),
            ("Z", "W", 1, 2),
        ],
        anchors: &[("S1", "g1", 1), ("S2", "g2", 1), ("S3", "g3", 1)],
        restart: (1, 3),
        decay: (1, 1),
        depth: 3,
        clip_cap: (1, 9),
    });
    assert!(
        engine.steps[1..]
            .iter()
            .all(|step| !step.clip_sink.is_zero()),
        "the clip must bind in every step"
    );
}

#[test]
fn a_cycle_matches_the_oracle() {
    cross_check(&Case {
        name: "cycle",
        nodes: &["A", "B", "C"],
        edges: &[("A", "B", 1, 2), ("B", "A", 1, 3), ("B", "C", 1, 3)],
        anchors: &[("A", "g", 1)],
        restart: (1, 4),
        decay: (1, 1),
        depth: 5,
        clip_cap: (1, 1),
    });
}

#[test]
fn two_anchor_groups_with_shared_reach_match_the_oracle() {
    // Group gb holds two anchors; ρ·max share = (1/2)(1/2) = 1/4 ≤ C.
    cross_check(&Case {
        name: "two-groups",
        nodes: &["A", "B", "B2", "M", "N"],
        edges: &[
            ("A", "M", 1, 2),
            ("B", "M", 1, 2),
            ("B2", "N", 1, 1),
            ("M", "N", 1, 4),
            ("N", "M", 1, 4),
        ],
        anchors: &[("A", "ga", 2), ("B", "gb", 1), ("B2", "gb", 1)],
        restart: (1, 2),
        decay: (4, 5),
        depth: 4,
        clip_cap: (1, 4),
    });
}
