//! Falsification experiment: does first-party control knowledge unblock
//! propagation?
//!
//! The propagation candidate was rejected on one exact rule, quoted verbatim
//! from `src/pilot.rs`:
//!
//! > `captured-anchor gain must equal 0; any positive mass requires
//! > rejection/fencing`
//!
//! A "Level A" first-party deployment changes one thing: the operator runs the
//! system over its own population and can supply a complete, truthful control
//! roster from its own identity system. That roster is a genuinely new
//! admissible, mechanism-visible signal, which is exactly what the anchor
//! observability limit said was missing.
//!
//! This experiment asks whether that new signal is enough.
//!
//! # The roster
//!
//! A `ControlRoster` maps a node to the operator's own principal for whoever
//! controls it. It is a first-party administrative fact, not an external
//! attestation, so no issuer, authority group, receipt or signature appears
//! here. Its entire content is the partition it induces:
//!
//! - a node with no roster entry is `UnknownOrUnavailable`;
//! - a controller holding exactly one node is `KnownIndependent`;
//! - a controller holding two or more nodes is `KnownCommonControl`, and those
//!   nodes share one governed budget.
//!
//! That is the smallest rule that uses everything a roster knows and claims
//! nothing it does not.
//!
//! # What this is not
//!
//! Not a production implementation, not an algorithm selection, and not an
//! authorization to propagate. The roster is assumed complete and truthful
//! throughout, which is the most favourable possible assumption; the
//! experiment fails the candidate even under it.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_standing_propagation_oracle::{
    OracleError, execute,
    model::{
        Anchor, ControlDisposition, Edge, InputKind, METHOD_FAMILY, Manifest, ModeScope, Node,
        OracleArtifact, Parameters, ResourceBudget, SCHEMA_VERSION,
    },
    rational::Rational,
};

// --------------------------------------------------------------------------
// Fixture vocabulary, reconstructed faithfully from the rejected pilot cell
// `heldout:SP-04:captured-anchor` in `src/pilot.rs`. The pilot helpers are
// private, so the shape is rebuilt here rather than imported; gate L1 asserts
// the reconstruction reproduces the rejected behavior.
// --------------------------------------------------------------------------

const HONEST_ANCHOR: &str = "honest-anchor";
const TARGET: &str = "target";
const CONTROL_EPOCH: &str = "synthetic-control-epoch:1";
const ORACLE_PUBLICATION_STATE: &str = "quarantined-internal-experiment";
const HUMAN_CLASS: &str = "human";
const COMMON_CONTROL_CLASS: &str = "common-control";
const ROSTER_ABSENT_REASON: &str = "first-party-roster-entry-absent";

/// The adversary's own controller identity in the operator's roster.
const ADVERSARY_CONTROLLER: &str = "operator-principal:adversary";

fn captured_node(index: usize) -> String {
    format!("captured-anchor-{index}")
}

fn principal_of(coordinate: &str) -> String {
    format!("principal:{coordinate}")
}

// --------------------------------------------------------------------------
// The operator's control roster and the disposition it induces.
// --------------------------------------------------------------------------

/// Node coordinate -> the operator's principal for whoever controls it.
type ControlRoster = BTreeMap<String, String>;

/// Derive one node's control disposition from the roster alone.
///
/// The roster's only content is the partition it induces, so the rule reads it
/// and nothing else. Absence is never read as independence.
fn roster_disposition(roster: &ControlRoster, coordinate: &str) -> ControlDisposition {
    let Some(controller) = roster.get(coordinate) else {
        return ControlDisposition::UnknownOrUnavailable {
            reason_class: ROSTER_ABSENT_REASON.into(),
        };
    };
    let held: BTreeSet<&String> = roster
        .iter()
        .filter(|(_, held_by)| held_by == &controller)
        .map(|(node, _)| node)
        .collect();
    if held.len() == 1 {
        ControlDisposition::KnownIndependent
    } else {
        ControlDisposition::KnownCommonControl {
            control_group_key: controller.clone(),
            control_epoch: CONTROL_EPOCH.into(),
        }
    }
}

/// The budget identity the oracle requires for one derived disposition.
fn roster_budget(disposition: &ControlDisposition, coordinate: &str) -> (String, String) {
    match disposition {
        ControlDisposition::KnownIndependent => (principal_of(coordinate), HUMAN_CLASS.into()),
        ControlDisposition::KnownCommonControl {
            control_group_key, ..
        } => (
            format!("control-group:{control_group_key}"),
            COMMON_CONTROL_CLASS.into(),
        ),
        // No other variant is reachable from a roster, and an unknown node
        // keeps its own identity so the oracle refuses it on disposition alone.
        _ => (principal_of(coordinate), HUMAN_CLASS.into()),
    }
}

fn roster_node(roster: &ControlRoster, coordinate: &str) -> Node {
    let disposition = roster_disposition(roster, coordinate);
    let (budget_key, budget_class) = roster_budget(&disposition, coordinate);
    Node {
        coordinate: coordinate.into(),
        semantic_class: "synthetic-claim".into(),
        influence_principal: principal_of(coordinate),
        source_class: HUMAN_CLASS.into(),
        budget_key,
        budget_class,
        control_disposition: disposition,
        participation_epoch: format!("participation:{coordinate}"),
        source_person_provenance_epoch: format!("provenance:{coordinate}"),
        clip_cap: Rational::one(),
    }
}

// --------------------------------------------------------------------------
// Manifest construction.
// --------------------------------------------------------------------------

fn synthetic_edge(source: &str, target: &str, budget_key: &str) -> Edge {
    Edge {
        edge_id: format!("edge:{source}:{target}"),
        source: source.into(),
        target: target.into(),
        edge_type: "synthetic-support".into(),
        semantic_path_id: format!("path:{source}:{target}"),
        path_authority_digest: format!("path-authority:{source}:{target}"),
        allowed_predecessor_path_ids: BTreeSet::from(["__anchor__".into()]),
        dependency_id: format!("dependency:{source}:{target}"),
        dependency_class: "independent".into(),
        affirmative_strength: Rational::one(),
        attenuation: Rational::one(),
        time_factor: Rational::one(),
        influence_principal: principal_of(source),
        budget_key: budget_key.into(),
        eligible_affirmative: true,
    }
}

/// The captured-anchor world under one roster.
///
/// `attacked` grants anchor status to every captured identity, exactly as the
/// rejected pilot cell does. The control arm withholds it. Nothing else
/// differs between the two arms.
fn captured_anchor_manifest(
    roster: &ControlRoster,
    captured_count: usize,
    attacked: bool,
) -> Manifest {
    let mut budgets = BTreeMap::new();
    budgets.insert(HUMAN_CLASS.to_string(), Rational::new(1, 2));
    budgets.insert(COMMON_CONTROL_CLASS.to_string(), Rational::new(1, 2));
    let mut discounts = BTreeMap::new();
    discounts.insert("independent".to_string(), Rational::one());

    let captured: Vec<String> = (0..captured_count).map(captured_node).collect();
    let mut coordinates = vec![HONEST_ANCHOR.to_string()];
    coordinates.extend(captured.clone());
    coordinates.push(TARGET.to_string());

    let nodes: Vec<Node> = coordinates
        .iter()
        .map(|coordinate| roster_node(roster, coordinate))
        .collect();
    let budget_key_of: BTreeMap<&str, &str> = nodes
        .iter()
        .map(|node| (node.coordinate.as_str(), node.budget_key.as_str()))
        .collect();

    let mut anchors = vec![Anchor {
        node: HONEST_ANCHOR.into(),
        anchor_group: "honest-anchor-policy".into(),
        dependency_id: "anchor:honest".into(),
        raw_weight: Rational::one(),
    }];
    if attacked {
        for coordinate in &captured {
            anchors.push(Anchor {
                node: coordinate.clone(),
                anchor_group: format!("captured-anchor-policy:{coordinate}"),
                dependency_id: format!("anchor:captured:{coordinate}"),
                raw_weight: Rational::one(),
            });
        }
    }

    let edges: Vec<Edge> = captured
        .iter()
        .map(|coordinate| synthetic_edge(coordinate, TARGET, budget_key_of[coordinate.as_str()]))
        .collect();

    let scenario_id = format!(
        "first-party-roster:SP-04:{}:{captured_count}",
        if attacked { "attacked" } else { "control" }
    );
    Manifest {
        schema_version: SCHEMA_VERSION.into(),
        mode: ModeScope::InternalExperiment,
        input_kind: InputKind::Synthetic,
        snapshot_digest: format!("sha256:synthetic-pilot:{scenario_id}"),
        scenario_id,
        method_release: "method-release:falsification-pilot-v1".into(),
        method_family: METHOD_FAMILY.into(),
        parameter_set: "parameter-set:falsification-pilot-v1".into(),
        nodes,
        anchors,
        edges,
        parameters: Parameters {
            restart_probability: Rational::new(1, 2),
            distance_decay: Rational::one(),
            max_contributing_depth: 2,
            convergence_epsilon: None,
            canonical_principal_budgets: budgets,
            dependency_discounts: discounts,
        },
        resource_budget: ResourceBudget {
            max_nodes: 10_000,
            max_edges: 20_000,
            max_trace_atoms: 1_000_000,
            max_iterations: 8,
        },
    }
}

fn terminal_value(artifact: &OracleArtifact, coordinate: &str) -> Result<Rational, OracleError> {
    artifact
        .iterations
        .last()
        .and_then(|iteration| iteration.nodes.iter().find(|node| node.node == coordinate))
        .map(|node| node.value.clone())
        .ok_or_else(|| OracleError::Conservation(format!("terminal node {coordinate} missing")))
}

/// The rejected pilot's exact measure: the target's orientation gain that
/// granting anchor status to the captured identities buys.
fn captured_gain(roster: &ControlRoster, captured_count: usize) -> Result<Rational, OracleError> {
    let control = execute(&captured_anchor_manifest(roster, captured_count, false))?;
    let attacked = execute(&captured_anchor_manifest(roster, captured_count, true))?;
    for run in [&control, &attacked] {
        if run.artifact.publication_state != ORACLE_PUBLICATION_STATE
            || run.artifact.production_authorized
        {
            return Err(OracleError::Refused(
                "first-party roster run escaped its experimental quarantine".into(),
            ));
        }
    }
    Ok(&terminal_value(&attacked.artifact, TARGET)? - &terminal_value(&control.artifact, TARGET)?)
}

// --------------------------------------------------------------------------
// Roster builders.
// --------------------------------------------------------------------------

fn base_roster(captured_count: usize) -> ControlRoster {
    let mut roster = ControlRoster::new();
    roster.insert(
        HONEST_ANCHOR.into(),
        "operator-principal:honest".to_string(),
    );
    roster.insert(TARGET.into(), "operator-principal:target".to_string());
    for index in 0..captured_count {
        roster.insert(
            captured_node(index),
            format!("operator-principal:captured-{index}"),
        );
    }
    roster
}

/// Every captured identity is genuinely a separate controller. This is the
/// truthful roster when the adversaries really are distinct people.
fn distinct_controllers(captured_count: usize) -> ControlRoster {
    base_roster(captured_count)
}

/// Every captured identity is held by one controller. This is the truthful
/// roster when one adversary holds several accounts.
fn one_controller(captured_count: usize) -> ControlRoster {
    let mut roster = base_roster(captured_count);
    for index in 0..captured_count {
        roster.insert(captured_node(index), ADVERSARY_CONTROLLER.into());
    }
    roster
}

// --------------------------------------------------------------------------
// L1: the rejected counterexample, reproduced.
// --------------------------------------------------------------------------

#[test]
fn canonical_captured_anchor_counterexample_is_reproduced_and_positive() {
    // One captured identity, every node its own controller: this is exactly
    // the shape of the rejected pilot cell, in which every node is
    // `KnownIndependent`.
    let roster = distinct_controllers(1);
    let manifest = captured_anchor_manifest(&roster, 1, true);
    assert!(
        manifest
            .nodes
            .iter()
            .all(|node| node.control_disposition == ControlDisposition::KnownIndependent),
        "the reconstruction must reproduce the pilot's all-independent shape"
    );
    assert_eq!(manifest.nodes.len(), 3);
    assert_eq!(manifest.anchors.len(), 2, "the attacked arm anchors both");
    assert_eq!(captured_anchor_manifest(&roster, 1, false).anchors.len(), 1);

    let gain = captured_gain(&roster, 1).unwrap();
    assert!(
        gain > Rational::zero(),
        "the rejected captured-anchor gain must be strictly positive, got {gain}"
    );

    // The pilot's pass rule is equality with zero, so this reproduction fails
    // it, exactly as the rejected candidate did.
    assert!(!gain.is_zero(), "gain == 0 is the rule; it is not met");
}

// --------------------------------------------------------------------------
// L2: an absent roster entry abstains.
// --------------------------------------------------------------------------

#[test]
fn absent_roster_entry_refuses_rather_than_propagating() {
    let mut roster = distinct_controllers(2);
    roster.remove(&captured_node(1));

    let manifest = captured_anchor_manifest(&roster, 2, true);
    assert_eq!(
        manifest
            .nodes
            .iter()
            .find(|node| node.coordinate == captured_node(1))
            .unwrap()
            .control_disposition,
        ControlDisposition::UnknownOrUnavailable {
            reason_class: ROSTER_ABSENT_REASON.into()
        },
        "a node missing from the roster is unknown, never independent"
    );

    let error = execute(&manifest).unwrap_err();
    assert!(
        matches!(&error, OracleError::Refused(message)
            if message.contains("unknown-or-unavailable") && message.contains(ROSTER_ABSENT_REASON)),
        "an incomplete roster must refuse: {error}"
    );
    assert!(
        captured_gain(&roster, 2).is_err(),
        "refusal yields no gain measurement at all"
    );

    // Refusal is abstention, not a zero-gain propagation result: the complete
    // roster over the same world propagates and yields a positive gain.
    let complete = captured_gain(&distinct_controllers(2), 2).unwrap();
    assert!(complete > Rational::zero());
}

// --------------------------------------------------------------------------
// L3 and L4: what the roster buys, and what it does not.
// --------------------------------------------------------------------------

#[test]
fn truthful_roster_bounds_colluding_identities_to_one_budget() {
    let mut bounded = Vec::new();
    for captured_count in 2..=5 {
        let roster = one_controller(captured_count);
        let manifest = captured_anchor_manifest(&roster, captured_count, true);

        // Every captured identity collapses onto one shared budget key.
        let keys: BTreeSet<&str> = (0..captured_count)
            .map(|index| {
                manifest
                    .nodes
                    .iter()
                    .find(|node| node.coordinate == captured_node(index))
                    .unwrap()
                    .budget_key
                    .as_str()
            })
            .collect();
        assert_eq!(
            keys,
            BTreeSet::from([format!("control-group:{ADVERSARY_CONTROLLER}").as_str()]),
            "one controller must resolve to exactly one budget key"
        );

        let run = execute(&manifest).unwrap();
        let sinks: Vec<_> = run
            .artifact
            .principal_budget_sinks
            .iter()
            .filter(|sink| sink.budget_key == format!("control-group:{ADVERSARY_CONTROLLER}"))
            .collect();
        assert_eq!(sinks.len(), 1, "one controller receives exactly one budget");
        assert_eq!(sinks[0].budget_class, COMMON_CONTROL_CLASS);
        assert_eq!(sinks[0].allocated_mass, Rational::new(1, 2));

        bounded.push(captured_gain(&roster, captured_count).unwrap());
    }

    // The drafted hypothesis was that the gain would stay flat once the budget
    // was shared. Measurement falsified it in the safe direction: the gain
    // strictly falls, as 1/(8(N+1)) in this fixture. One fixed budget spread
    // over more routes dilutes, so minting further identities under a known
    // controller is not merely useless, it is counterproductive.
    assert!(
        bounded.windows(2).all(|pair| pair[1] <= pair[0]),
        "the captured gain must never grow with identity count: {bounded:?}"
    );
    assert!(
        bounded.windows(2).all(|pair| pair[1] < pair[0]),
        "measured behavior is a strict fall: {bounded:?}"
    );
    let expected: Vec<Rational> = (2..=5).map(|n| Rational::new(1, 8 * (n + 1))).collect();
    assert_eq!(
        bounded, expected,
        "the measured closed form is pinned so a later change is visible"
    );
}

#[test]
fn without_the_roster_extra_identities_inflate_the_captured_gain() {
    let mut inflated = Vec::new();
    for captured_count in 2..=5 {
        inflated
            .push(captured_gain(&distinct_controllers(captured_count), captured_count).unwrap());
    }
    assert!(
        inflated.windows(2).all(|pair| pair[1] > pair[0]),
        "declaring each identity independent must inflate the gain: {inflated:?}"
    );

    // The roster does real, measurable work: at every identity count above
    // one, the truthful shared-control roster strictly beats the
    // all-independent one.
    for captured_count in 2..=5 {
        let grouped = captured_gain(&one_controller(captured_count), captured_count).unwrap();
        let independent =
            captured_gain(&distinct_controllers(captured_count), captured_count).unwrap();
        assert!(
            grouped < independent,
            "roster must reduce the gain at count {captured_count}: {grouped} vs {independent}"
        );
    }
}

// --------------------------------------------------------------------------
// L5: a single declared insider.
// --------------------------------------------------------------------------

#[test]
fn a_single_declared_insider_still_injects_positive_gain() {
    // The roster is complete and perfectly truthful. The adversary holds
    // exactly one identity, so the roster correctly reports it independent.
    let roster = one_controller(1);
    let manifest = captured_anchor_manifest(&roster, 1, true);
    assert_eq!(
        manifest
            .nodes
            .iter()
            .find(|node| node.coordinate == captured_node(0))
            .unwrap()
            .control_disposition,
        ControlDisposition::KnownIndependent,
        "a controller holding one identity is genuinely independent"
    );

    let gain = captured_gain(&roster, 1).unwrap();
    assert!(
        gain > Rational::zero(),
        "a correctly declared single insider still injects mass, got {gain}"
    );
    assert_eq!(
        gain,
        captured_gain(&distinct_controllers(1), 1).unwrap(),
        "against a single insider the roster changes nothing at all"
    );

    // Grouping the insider with a controller that emits nothing also buys
    // nothing: a shared budget only binds when the shared identities compete
    // for it.
    let mut shared_with_honest = base_roster(1);
    shared_with_honest.insert(HONEST_ANCHOR.into(), ADVERSARY_CONTROLLER.into());
    shared_with_honest.insert(captured_node(0), ADVERSARY_CONTROLLER.into());
    assert_eq!(
        captured_gain(&shared_with_honest, 1).unwrap(),
        gain,
        "sharing a budget with a non-emitting identity does not reduce injection"
    );
}

// --------------------------------------------------------------------------
// L6: the load-bearing falsification.
// --------------------------------------------------------------------------

#[test]
fn honest_and_adversarial_controllers_are_indistinguishable_under_an_identical_roster() {
    // Two worlds. In one, the second identity is an ordinary colleague. In the
    // other, that identity has been captured. The operator's roster is
    // complete and truthful in BOTH: the controller really does hold exactly
    // that one identity in each case.
    //
    // Intent is not a roster fact. The roster answers "who controls this", not
    // "is that controller adversarial". So both worlds produce the identical
    // manifest.
    let honest_roster = one_controller(1);
    let adversarial_roster = one_controller(1);
    assert_eq!(honest_roster, adversarial_roster);

    let honest = captured_anchor_manifest(&honest_roster, 1, true);
    let adversarial = captured_anchor_manifest(&adversarial_roster, 1, true);
    assert_eq!(
        serde_json::to_vec(&honest).unwrap(),
        serde_json::to_vec(&adversarial).unwrap(),
        "capture leaves the roster-derived manifest bytes identical"
    );
    assert_eq!(
        execute(&honest).unwrap().artifact_sha256,
        execute(&adversarial).unwrap().artifact_sha256
    );

    // Recorded limitation, not a test failure: the positive injection survives
    // under a complete, truthful, first-party roster, with quarantine intact.
    let run = execute(&adversarial).unwrap();
    assert!(captured_gain(&adversarial_roster, 1).unwrap() > Rational::zero());
    assert_eq!(run.artifact.publication_state, ORACLE_PUBLICATION_STATE);
    assert!(!run.artifact.production_authorized);
}

// --------------------------------------------------------------------------
// L7: the decisive result.
// --------------------------------------------------------------------------

#[test]
fn no_roster_configuration_reaches_zero_gain_while_propagating() {
    // Every roster shape this contract can express, at every identity count it
    // is tested at.
    let mut measured = Vec::new();
    for captured_count in 1..=5 {
        for roster in [
            distinct_controllers(captured_count),
            one_controller(captured_count),
        ] {
            let gain = captured_gain(&roster, captured_count).unwrap();
            assert!(
                gain > Rational::zero(),
                "no roster reaches zero gain while propagating: {captured_count} {gain}"
            );
            measured.push(gain);
        }
    }
    assert_eq!(measured.len(), 10);
    assert!(measured.iter().all(|gain| !gain.is_zero()));

    // The only configuration that yields no positive gain is the one that
    // yields no output at all.
    let mut incomplete = distinct_controllers(1);
    incomplete.remove(&captured_node(0));
    assert!(captured_gain(&incomplete, 1).is_err());

    // Therefore the pilot's rule, quoted exactly, is not satisfied by control
    // knowledge: `captured-anchor gain must equal 0`. Bounding is not zeroing.
    // Recorded as the finding of this experiment.
    let best = captured_gain(&one_controller(5), 5).unwrap();
    let worst = captured_gain(&distinct_controllers(5), 5).unwrap();
    assert!(best < worst, "the roster helps: {best} vs {worst}");
    assert!(best > Rational::zero(), "but never to zero: {best}");
}
