//! Adversarial probe: can any credit function reach the zero the rejected
//! pilot rule demands?
//!
//! The rule, quoted verbatim from `src/pilot.rs`, is `captured-anchor gain
//! must equal 0; any positive mass requires rejection/fencing`. The
//! first-party roster experiment showed control knowledge can only bound the
//! raw gain, never zero it. This probe attacks that "accepted" limitation
//! from the other side: not by changing the oracle, but by asking what a
//! consumer may *credit* from the oracle's exactly-conserving attribution.
//!
//! Candidate under test: **quorum credit**. For quorum `k`, every anchor
//! group's contribution to a subject is capped at the k-th largest group
//! contribution, and fewer than `k` contributing groups credit nothing. One
//! voice alone can therefore mint nothing, however loud.
//!
//! Honest expectations, stated before measurement:
//! - the canonical counterexample target (supported only by the captured
//!   anchor) must credit zero in both arms, so its credited gain is zero;
//! - a captured anchor next to existing honest support is *not* zeroed: it
//!   completes or amplifies the quorum, and that residue must be measured
//!   and pinned rather than hidden;
//! - k colluding groups defeat quorum k exactly as k honest groups satisfy
//!   it; the collusion boundary is priced, not abolished.
//!
//! The oracle is unchanged; everything here is test-side bookkeeping over
//! recorded trace atoms. No production or library source changes.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_standing_propagation_oracle::{
    execute,
    model::{
        Anchor, ArtifactEnvelope, ControlDisposition, Edge, InputKind, METHOD_FAMILY, Manifest,
        ModeScope, Node, Parameters, ResourceBudget, SCHEMA_VERSION,
    },
    rational::Rational,
};

const ORACLE_PUBLICATION_STATE: &str = "quarantined-internal-experiment";
const TARGET: &str = "target";

// --------------------------------------------------------------------------
// Fixture: the pilot's captured-anchor shape, parameterized by how many
// honest anchors also support the target and by whether the captured
// identity holds anchor status. The captured identity's edge into the target
// exists in every arm, exactly as in the pilot cell; only anchor status
// varies between control and attacked arms.
// --------------------------------------------------------------------------

fn independent_node(coordinate: &str) -> Node {
    Node {
        coordinate: coordinate.into(),
        semantic_class: "synthetic-claim".into(),
        influence_principal: format!("principal:{coordinate}"),
        source_class: "human".into(),
        budget_key: format!("principal:{coordinate}"),
        budget_class: "human".into(),
        control_disposition: ControlDisposition::KnownIndependent,
        participation_epoch: format!("participation:{coordinate}"),
        source_person_provenance_epoch: format!("provenance:{coordinate}"),
        clip_cap: Rational::one(),
    }
}

fn support_edge(source: &str) -> Edge {
    Edge {
        edge_id: format!("edge:{source}:{TARGET}"),
        source: source.into(),
        target: TARGET.into(),
        edge_type: "synthetic-support".into(),
        semantic_path_id: format!("path:{source}:{TARGET}"),
        path_authority_digest: format!("path-authority:{source}:{TARGET}"),
        allowed_predecessor_path_ids: BTreeSet::from(["__anchor__".into()]),
        dependency_id: format!("dependency:{source}:{TARGET}"),
        dependency_class: "independent".into(),
        affirmative_strength: Rational::one(),
        attenuation: Rational::one(),
        time_factor: Rational::one(),
        influence_principal: format!("principal:{source}"),
        budget_key: format!("principal:{source}"),
        eligible_affirmative: true,
    }
}

fn anchor_of(subject: &str) -> Anchor {
    Anchor {
        node: subject.into(),
        anchor_group: format!("anchor-group:{subject}"),
        dependency_id: format!("anchor-dependency:{subject}"),
        raw_weight: Rational::one(),
    }
}

/// `honest_supporters`: how many of the honest anchors carry an edge into the
/// target. `attacked`: whether the captured identity holds anchor status.
/// `bystander`: an extra honest anchor with no path to the target, used to
/// exercise revocation invariance.
fn arm(honest_supporters: usize, attacked: bool, bystander: bool) -> Manifest {
    assert!(honest_supporters <= 2);
    let mut coordinates = vec!["honest-1".to_string(), "honest-2".to_string()];
    if bystander {
        coordinates.push("bystander".into());
    }
    coordinates.push("captured".into());
    coordinates.push(TARGET.into());

    let nodes: Vec<Node> = coordinates
        .iter()
        .map(|coordinate| independent_node(coordinate))
        .collect();

    let mut anchors = vec![anchor_of("honest-1"), anchor_of("honest-2")];
    if bystander {
        anchors.push(anchor_of("bystander"));
    }
    if attacked {
        anchors.push(anchor_of("captured"));
    }

    let mut edges = Vec::new();
    for index in 0..honest_supporters {
        edges.push(support_edge(&format!("honest-{}", index + 1)));
    }
    edges.push(support_edge("captured"));

    let scenario_id = format!(
        "quorum-credit:h{honest_supporters}:{}:{}",
        if attacked { "attacked" } else { "control" },
        if bystander { "bystander" } else { "plain" }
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
            canonical_principal_budgets: BTreeMap::from([
                ("human".to_string(), Rational::new(1, 2)),
                ("common-control".to_string(), Rational::new(1, 2)),
            ]),
            dependency_discounts: BTreeMap::from([("independent".to_string(), Rational::one())]),
        },
        resource_budget: ResourceBudget {
            max_nodes: 10_000,
            max_edges: 20_000,
            max_trace_atoms: 1_000_000,
            max_iterations: 8,
        },
    }
}

fn run(manifest: &Manifest) -> ArtifactEnvelope {
    let envelope = execute(manifest).unwrap();
    assert_eq!(
        envelope.artifact.publication_state,
        ORACLE_PUBLICATION_STATE
    );
    assert!(!envelope.artifact.production_authorized);
    envelope
}

// --------------------------------------------------------------------------
// Attribution (proven in the consumer-pipeline contract) and the quorum
// credit function under test.
// --------------------------------------------------------------------------

fn attribute(envelope: &ArtifactEnvelope, node: &str) -> BTreeMap<String, Rational> {
    let ledger = envelope
        .artifact
        .iterations
        .last()
        .and_then(|iteration| iteration.nodes.iter().find(|ledger| ledger.node == node))
        .expect("terminal node must exist");
    let mut contributions = BTreeMap::<String, Rational>::new();
    for atom in &ledger.atoms {
        let current = contributions
            .get(&atom.trace.anchor_group)
            .cloned()
            .unwrap_or_else(Rational::zero);
        contributions.insert(atom.trace.anchor_group.clone(), &current + &atom.mass);
    }
    contributions
}

fn terminal_value(envelope: &ArtifactEnvelope, node: &str) -> Rational {
    envelope
        .artifact
        .iterations
        .last()
        .and_then(|iteration| iteration.nodes.iter().find(|ledger| ledger.node == node))
        .map(|ledger| ledger.value.clone())
        .expect("terminal node must exist")
}

/// Quorum credit: cap every group's contribution at the k-th largest group
/// contribution; fewer than `k` contributing groups credit nothing. `k` is a
/// policy input, exactly like the admission threshold; zero is refused as
/// vacuous rather than read as "credit everything".
fn quorum_credit(contributions: &BTreeMap<String, Rational>, quorum: usize) -> Rational {
    assert!(quorum > 0, "a vacuous quorum is refused, never credited");
    let mut positive: Vec<&Rational> = contributions
        .values()
        .filter(|value| **value > Rational::zero())
        .collect();
    if positive.len() < quorum {
        return Rational::zero();
    }
    positive.sort();
    let threshold = positive[positive.len() - quorum].clone();
    Rational::sum(positive.into_iter().map(|value| {
        if *value < threshold {
            value
        } else {
            &threshold
        }
    }))
}

/// The credited captured-anchor gain: credited target value in the attacked
/// arm minus the control arm, at one quorum.
fn credited_gain(honest_supporters: usize, quorum: usize) -> Rational {
    let control = run(&arm(honest_supporters, false, false));
    let attacked = run(&arm(honest_supporters, true, false));
    &quorum_credit(&attribute(&attacked, TARGET), quorum)
        - &quorum_credit(&attribute(&control, TARGET), quorum)
}

fn raw_gain(honest_supporters: usize) -> Rational {
    let control = run(&arm(honest_supporters, false, false));
    let attacked = run(&arm(honest_supporters, true, false));
    &terminal_value(&attacked, TARGET) - &terminal_value(&control, TARGET)
}

// --------------------------------------------------------------------------
// Q1: the canonical counterexample reaches credited zero.
// --------------------------------------------------------------------------

#[test]
fn canonical_counterexample_credits_zero_while_raw_gain_stays_positive() {
    // The pilot shape: no honest edge into the target, captured edge present,
    // anchor status the only difference between arms.
    let raw = raw_gain(0);
    assert!(
        raw > Rational::zero(),
        "the raw captured-anchor gain must remain positive: {raw}"
    );

    let credited = credited_gain(0, 2);
    assert!(
        credited.is_zero(),
        "quorum-2 credited gain must be exactly zero on the canonical cell: {credited}"
    );

    // Both arms credit zero individually: the target is supported by at most
    // one voice in either arm, and one voice alone mints nothing.
    let control = run(&arm(0, false, false));
    let attacked = run(&arm(0, true, false));
    assert!(quorum_credit(&attribute(&control, TARGET), 2).is_zero());
    assert!(quorum_credit(&attribute(&attacked, TARGET), 2).is_zero());
    assert!(
        terminal_value(&attacked, TARGET) > Rational::zero(),
        "the raw unsafe positive is preserved underneath, not deleted"
    );
}

// --------------------------------------------------------------------------
// Q2: soundness of the credit function.
// --------------------------------------------------------------------------

#[test]
fn quorum_credit_is_sound() {
    let envelope = run(&arm(2, true, false));
    let contributions = attribute(&envelope, TARGET);
    let value = terminal_value(&envelope, TARGET);
    assert_eq!(contributions.len(), 3, "three groups reach the target");

    // Quorum 1 is exactly the raw conserving value; higher quorums never
    // exceed it and never go negative; quorums beyond the group count credit
    // nothing.
    assert_eq!(quorum_credit(&contributions, 1), value);
    let mut previous = value.clone();
    for quorum in 2..=4 {
        let credit = quorum_credit(&contributions, quorum);
        assert!(credit <= previous, "credit must fall as the quorum rises");
        assert!(credit >= Rational::zero());
        previous = credit;
    }
    assert!(quorum_credit(&contributions, 4).is_zero());

    // Balanced corroboration credits fully: synthetic equal groups.
    let balanced = BTreeMap::from([
        ("a".to_string(), Rational::new(1, 4)),
        ("b".to_string(), Rational::new(1, 4)),
    ]);
    assert_eq!(quorum_credit(&balanced, 2), Rational::new(1, 2));

    // Dust cannot unlock a giant: one large voice plus dust credits at most
    // quorum-times-dust.
    let dusted = BTreeMap::from([
        ("giant".to_string(), Rational::new(1, 2)),
        ("dust".to_string(), Rational::new(1, 1000)),
    ]);
    assert_eq!(quorum_credit(&dusted, 2), Rational::new(2, 1000));

    // Zero-mass groups do not count toward the quorum.
    let padded = BTreeMap::from([
        ("real".to_string(), Rational::new(1, 4)),
        ("ghost".to_string(), Rational::zero()),
    ]);
    assert!(quorum_credit(&padded, 2).is_zero());
}

// --------------------------------------------------------------------------
// Q3: what a single captured anchor can still buy, measured.
// --------------------------------------------------------------------------

#[test]
fn single_capture_cannot_create_credit_but_can_complete_a_quorum() {
    // No honest support: nothing to complete, credited gain zero (Q1).
    assert!(credited_gain(0, 2).is_zero());

    // One honest supporter: the captured anchor completes the quorum, and the
    // measurement falsified the drafted expectation that the credited gain
    // would stay below the raw gain. It is larger: completing the quorum
    // unlocks the honest support that abstention had withheld, so the
    // credited jump (1/12) exceeds the raw jump (1/48). The k-th voice is
    // therefore the highest-value voice to capture, and that concentration
    // is pinned here as the sharp edge of quorum credit rather than hidden.
    let completion = credited_gain(1, 2);
    let raw_one = raw_gain(1);
    assert_eq!(completion, Rational::new(1, 12));
    assert_eq!(raw_one, Rational::new(1, 48));
    assert!(
        completion > raw_one,
        "quorum completion unlocks previously withheld honest credit"
    );

    // Two honest supporters: measurement again corrected the draft. At a met
    // equal-weight quorum the captured anchor gains nothing at all - the raw
    // gain itself is exactly zero, because anchor normalization conserves the
    // target's total (2 x 1/16 = 3 x 1/24 = 1/8). The harm at a met quorum is
    // attribution dilution, not value: each honest share falls from 1/16 to
    // 1/24 while the captured group takes 1/24 of the credit.
    assert_eq!(raw_gain(2), Rational::zero());
    assert_eq!(credited_gain(2, 2), Rational::zero());
    let attacked = run(&arm(2, true, false));
    let attribution = attribute(&attacked, TARGET);
    assert_eq!(
        attribution["anchor-group:captured"],
        Rational::new(1, 24),
        "the captured group holds credited attribution even at zero gain"
    );

    // Raising the quorum to 3 pushes the single capture back to zero when
    // only one honest voice exists: quorum is a real dial.
    assert!(credited_gain(1, 3).is_zero());

    // But the dial relocates the jackpot rather than removing it: at quorum 3
    // with two honest voices, the captured anchor is again the completing
    // voice and unlocks the full withheld credit, 1/8. Whatever k is chosen,
    // the k-th voice is the highest-value capture. Pinned as the honest
    // general shape of quorum credit.
    assert_eq!(credited_gain(2, 3), Rational::new(1, 8));
}

// --------------------------------------------------------------------------
// Q4: collusion is priced at the quorum boundary.
// --------------------------------------------------------------------------

#[test]
fn collusion_below_quorum_credits_nothing_and_at_quorum_is_indistinguishable() {
    // Two colluding anchor groups both support the target. Mechanically this
    // is the attacked two-supporter world where "honest-1" is secretly the
    // second colluder: the manifest cannot say so, which is the preserved
    // indistinguishability.
    let two_groups = run(&arm(1, true, false));
    let contributions = attribute(&two_groups, TARGET);
    assert_eq!(contributions.len(), 2);

    // At quorum 2 the two colluders are credited exactly as two honest
    // voices would be: same bytes, same credit. The counterexample is
    // preserved and priced, not abolished.
    let credited = quorum_credit(&contributions, 2);
    assert!(credited > Rational::zero());
    let honest_twin = run(&arm(1, true, false));
    assert_eq!(two_groups.artifact_sha256, honest_twin.artifact_sha256);
    assert_eq!(quorum_credit(&attribute(&honest_twin, TARGET), 2), credited);

    // At quorum 3 the same two groups credit nothing: collusion below the
    // quorum mints nothing at all.
    assert!(quorum_credit(&contributions, 3).is_zero());

    // The price schedule, stated: defeating quorum k requires k colluding
    // authority groups, so the operator chooses the collusion price with the
    // same kind of policy input the admission contract uses for issuers.
}

// --------------------------------------------------------------------------
// Q5: the recorded cost.
// --------------------------------------------------------------------------

#[test]
fn honest_single_source_support_is_also_uncredited() {
    // A perfectly honest world where only one anchor supports the target.
    let honest = run(&arm(1, false, false));
    let contributions = attribute(&honest, TARGET);
    assert_eq!(contributions.len(), 1);
    let value = terminal_value(&honest, TARGET);
    assert!(
        value > Rational::zero(),
        "the raw value is real; this is support from one honest anchor"
    );
    assert!(
        quorum_credit(&contributions, 2).is_zero(),
        "quorum credit abstains on monocultural support even when honest"
    );
    // This is the cost of the rule, recorded: quorum credit cannot tell one
    // honest voice from one captured voice, so it abstains on both. It is an
    // abstention filter at the credit layer, not capture detection.
}

// --------------------------------------------------------------------------
// Q6: determinism, revocation invariance, quarantine.
// --------------------------------------------------------------------------

#[test]
fn quorum_credit_is_deterministic_revocation_invariant_and_quarantined() {
    // Determinism: five rebuilds, identical digest and credit.
    let first = run(&arm(2, true, false));
    let first_credit = quorum_credit(&attribute(&first, TARGET), 2);
    for _ in 0..5 {
        let again = run(&arm(2, true, false));
        assert_eq!(again.artifact_sha256, first.artifact_sha256);
        assert_eq!(quorum_credit(&attribute(&again, TARGET), 2), first_credit);
    }

    // Revocation invariance via anchor-relative units: adding a bystander
    // anchor (no path to the target) changes every absolute contribution by
    // normalization, but unit scores and therefore unit quorum credit are
    // exactly unchanged.
    let without = run(&arm(2, true, false));
    let with_bystander = run(&arm(2, true, true));
    let unit = |envelope: &ArtifactEnvelope, count: i64| -> BTreeMap<String, Rational> {
        attribute(envelope, TARGET)
            .into_iter()
            .map(|(group, contribution)| (group, &contribution * &Rational::new(count, 1)))
            .collect()
    };
    let units_without = unit(&without, 3);
    let units_with = unit(&with_bystander, 4);
    assert_eq!(units_without, units_with, "unit attributions must match");
    assert_eq!(
        quorum_credit(&units_without, 2),
        quorum_credit(&units_with, 2),
        "unit quorum credit is revocation-invariant"
    );
    assert_ne!(
        attribute(&without, TARGET),
        attribute(&with_bystander, TARGET),
        "absolute contributions really did move, so the invariance is earned"
    );

    // Quarantine fields survive every run in this file via `run`.
    assert!(!first.artifact.production_authorized);
}
