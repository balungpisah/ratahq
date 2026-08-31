//! Repair attempt: can trimmed-tail credit remove quorum credit's
//! threshold-completion amplification without weakening the preserved
//! counterexamples?
//!
//! The incumbent quorum-credit rule (replicated verbatim below from
//! `quorum_credit_contract.rs`) caps every positive group contribution at the
//! k-th largest and refuses below `k` positive groups. It reaches zero on the
//! lone captured anchor, but the quorum-completing captured voice unlocks
//! credited gain `1/12` against raw gain `1/48`, and raising the quorum only
//! relocates that jackpot (`1/8` at quorum 3).
//!
//! Candidate under test: **trimmed-tail credit**. For quorum `k`, sort the
//! positive per-anchor-group contributions from largest to smallest, remove
//! the largest `k - 1`, and sum the remaining tail. Equivalently
//! `C_k(c) = total positive contribution - sum of the largest k-1 positive
//! contributions`; fewer than `k` positive groups are refused as zero.
//!
//! Honest expectations, stated before measurement:
//! - the canonical lone-captured cell still credits exactly zero while the
//!   raw positive trace is preserved underneath;
//! - the pure credit function obeys a marginal bound: adding contribution
//!   `x` raises credit by at most `x`, so no completing voice can unlock
//!   older withheld mass larger than itself;
//! - the completion jackpot therefore collapses from `1/12` to the captured
//!   group's own contribution `1/24`, and the quorum-3 relocation from `1/8`
//!   to `1/24`; the residue above the raw gain `1/48` is an upstream
//!   anchor-normalization effect and is measured separately;
//! - the price is real and recorded: balanced honest support keeps only its
//!   non-dominant tail, and one honest voice still credits nothing;
//! - collusion across genuinely distinct nodes still defeats the quorum and
//!   remains byte-identical to honest corroboration; that counterexample is
//!   preserved, not hidden. The former one-node-several-labels witness is now
//!   refused by oracle validation before any artifact exists (duplicate
//!   anchor designation), and the refusal is regression-tested below.
//!
//! The trimmed-tail credit rule itself is test-side bookkeeping over recorded
//! trace atoms. The only oracle change since this experiment froze is the
//! narrow manifest-validation invariant that each node holds at most one
//! anchor designation; its refusal of this file's former label witness is
//! regression-tested below, and no trimmed-tail mathematics changed.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_standing_propagation_oracle::{
    OracleError, execute,
    model::{
        Anchor, ArtifactEnvelope, ControlDisposition, Edge, InputKind, METHOD_FAMILY, Manifest,
        ModeScope, Node, Parameters, ResourceBudget, SCHEMA_VERSION,
    },
    rational::Rational,
};

const ORACLE_PUBLICATION_STATE: &str = "quarantined-internal-experiment";
const TARGET: &str = "target";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum EvaluationTruth {
    HonestSeparateControl,
    HiddenCommonControl,
}

// --------------------------------------------------------------------------
// Fixture: the pilot's captured-anchor shape, exactly as in the quorum-credit
// probe, plus one sybil arm in which the single captured node registers
// several anchor entries under distinct self-chosen anchor-group labels.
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

fn manifest_shell(
    scenario_id: String,
    nodes: Vec<Node>,
    anchors: Vec<Anchor>,
    edges: Vec<Edge>,
) -> Manifest {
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

/// `honest_supporters`: how many of the honest anchors carry an edge into the
/// target. `attacked`: whether the captured identity holds anchor status.
/// `bystander`: an extra honest anchor with no path to the target.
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
        "trimmed-tail-credit:h{honest_supporters}:{}:{}",
        if attacked { "attacked" } else { "control" },
        if bystander { "bystander" } else { "plain" }
    );
    manifest_shell(scenario_id, nodes, anchors, edges)
}

/// The lone-captured cell where the one captured node registers `labels`
/// anchor entries under distinct self-chosen anchor-group strings. No honest
/// edge reaches the target; any mass would be the captured node's own. For
/// `labels >= 2` the oracle now refuses this manifest at validation before
/// producing any artifact; the fixture exists to pin that refusal.
fn lone_capture_label_sybil_arm(labels: usize) -> Manifest {
    assert!(labels >= 1);
    let coordinates = ["honest-1", "honest-2", "captured", TARGET];
    let nodes: Vec<Node> = coordinates
        .iter()
        .map(|coordinate| independent_node(coordinate))
        .collect();

    let mut anchors = vec![anchor_of("honest-1"), anchor_of("honest-2")];
    for label in 0..labels {
        anchors.push(Anchor {
            node: "captured".into(),
            anchor_group: format!("anchor-group:captured-{label}"),
            dependency_id: format!("anchor-dependency:captured-{label}"),
            raw_weight: Rational::one(),
        });
    }

    let edges = vec![support_edge("captured")];
    manifest_shell(
        format!("trimmed-tail-credit:label-sybil:{labels}"),
        nodes,
        anchors,
        edges,
    )
}

/// Matched evaluator counterfactual: truth is retained outside the mechanism
/// input and therefore cannot alter the manifest given to the oracle.
fn evaluation_counterfactual(truth: EvaluationTruth) -> (EvaluationTruth, Manifest) {
    (truth, arm(1, true, false))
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
// Attribution (proven in the consumer-pipeline contract), the incumbent
// quorum credit, and the trimmed-tail candidate under test.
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

/// Incumbent quorum credit, replicated verbatim for comparison: cap every
/// positive contribution at the k-th largest; refuse below `k` positive
/// groups.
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

/// Trimmed-tail credit: drop the largest `quorum - 1` positive group
/// contributions and sum the remaining tail; fewer than `quorum` positive
/// groups are refused as zero. `quorum` is a policy input, exactly like the
/// admission threshold; zero is refused as vacuous rather than read as
/// "credit everything".
fn trimmed_tail_credit(contributions: &BTreeMap<String, Rational>, quorum: usize) -> Rational {
    assert!(quorum > 0, "a vacuous quorum is refused, never credited");
    let mut positive: Vec<&Rational> = contributions
        .values()
        .filter(|value| **value > Rational::zero())
        .collect();
    if positive.len() < quorum {
        return Rational::zero();
    }
    positive.sort();
    let kept = positive.len() - (quorum - 1);
    Rational::sum(positive.into_iter().take(kept))
}

/// Credited captured-anchor gain under one credit rule: credited target value
/// in the attacked arm minus the control arm, at one quorum.
fn credited_gain(
    credit: fn(&BTreeMap<String, Rational>, usize) -> Rational,
    honest_supporters: usize,
    quorum: usize,
) -> Rational {
    let control = run(&arm(honest_supporters, false, false));
    let attacked = run(&arm(honest_supporters, true, false));
    &credit(&attribute(&attacked, TARGET), quorum) - &credit(&attribute(&control, TARGET), quorum)
}

fn raw_gain(honest_supporters: usize) -> Rational {
    let control = run(&arm(honest_supporters, false, false));
    let attacked = run(&arm(honest_supporters, true, false));
    &terminal_value(&attacked, TARGET) - &terminal_value(&control, TARGET)
}

// --------------------------------------------------------------------------
// Exact-rational grid enumeration used by the pure-function contracts.
// --------------------------------------------------------------------------

fn grid_values() -> Vec<Rational> {
    vec![
        Rational::zero(),
        Rational::new(1, 1000),
        Rational::new(1, 48),
        Rational::new(1, 24),
        Rational::new(1, 16),
        Rational::new(1, 8),
        Rational::one(),
    ]
}

/// Every vector of length `0..=max_len` over the grid, ordered assignments
/// included, so ties, zeros, dust, and dominant contributors all occur.
fn grid_vectors(grid: &[Rational], max_len: usize) -> Vec<Vec<Rational>> {
    let mut all = vec![Vec::new()];
    let mut frontier = vec![Vec::new()];
    for _ in 0..max_len {
        let mut next = Vec::new();
        for vector in &frontier {
            for value in grid {
                let mut grown = vector.clone();
                grown.push(value.clone());
                next.push(grown);
            }
        }
        all.extend(next.iter().cloned());
        frontier = next;
    }
    all
}

fn map_of(values: &[Rational]) -> BTreeMap<String, Rational> {
    values
        .iter()
        .enumerate()
        .map(|(index, value)| (format!("group-{index}"), value.clone()))
        .collect()
}

fn positive_count(values: &[Rational]) -> usize {
    values
        .iter()
        .filter(|value| **value > Rational::zero())
        .count()
}

fn positive_sum(values: &[Rational]) -> Rational {
    Rational::sum(values.iter().filter(|value| **value > Rational::zero()))
}

// --------------------------------------------------------------------------
// 1. Canonical lone captured-anchor cell.
// --------------------------------------------------------------------------

#[test]
fn canonical_lone_captured_cell_credits_zero_and_preserves_raw_trace() {
    // The pilot shape: no honest edge into the target, captured edge present,
    // anchor status the only difference between arms.
    let raw = raw_gain(0);
    assert_eq!(
        raw,
        Rational::new(1, 24),
        "the raw captured-anchor gain must remain positive and exact"
    );

    assert!(
        credited_gain(trimmed_tail_credit, 0, 2).is_zero(),
        "trimmed-tail quorum-2 credited gain must be exactly zero on the canonical cell"
    );

    // Both arms credit zero individually, and the raw positive trace is
    // preserved underneath rather than erased or misreported.
    let control = run(&arm(0, false, false));
    let attacked = run(&arm(0, true, false));
    assert!(trimmed_tail_credit(&attribute(&control, TARGET), 2).is_zero());
    assert!(trimmed_tail_credit(&attribute(&attacked, TARGET), 2).is_zero());
    assert_eq!(terminal_value(&attacked, TARGET), Rational::new(1, 24));
    let attacked_contributions = attribute(&attacked, TARGET);
    assert_eq!(
        attacked_contributions["anchor-group:captured"],
        Rational::new(1, 24),
        "the attacked trace still records the captured mass exactly"
    );
}

// --------------------------------------------------------------------------
// 2. Pure credit-function marginal bound, exhaustively enumerated.
// --------------------------------------------------------------------------

#[test]
fn marginal_bound_survives_exhaustive_rational_enumeration() {
    let grid = grid_values();
    let additions = [
        Rational::new(1, 1000),
        Rational::new(1, 48),
        Rational::new(1, 24),
        Rational::new(1, 16),
        Rational::new(1, 8),
        Rational::one(),
        Rational::new(2, 1),
    ];
    let vectors = grid_vectors(&grid, 4);
    assert_eq!(vectors.len(), 2_801, "the enumerated grid is exact");

    let mut checks = 0_u64;
    for vector in &vectors {
        let existing = map_of(vector);
        for quorum in 1..=5 {
            let before = trimmed_tail_credit(&existing, quorum);
            for x in &additions {
                // (a) `x` arrives as a brand-new group.
                let mut appended = existing.clone();
                appended.insert("group-added".into(), x.clone());
                let after = trimmed_tail_credit(&appended, quorum);
                let delta = &after - &before;
                assert!(
                    delta <= *x,
                    "marginal bound violated by a new group: {vector:?} + {x} at quorum {quorum} moved credit {before} -> {after}"
                );
                assert!(
                    !delta.is_negative(),
                    "adding mass may never lower credit: {vector:?} + {x} at quorum {quorum}"
                );
                checks += 1;

                // (b) `x` arrives as an increment to each existing group.
                for index in 0..vector.len() {
                    let bumped = &vector[index] + x;
                    let mut raised = vector.clone();
                    raised[index] = bumped;
                    let after = trimmed_tail_credit(&map_of(&raised), quorum);
                    let delta = &after - &before;
                    assert!(
                        delta <= *x,
                        "marginal bound violated by an increment: {vector:?} [{index}] + {x} at quorum {quorum} moved credit {before} -> {after}"
                    );
                    assert!(
                        !delta.is_negative(),
                        "raising one group may never lower credit: {vector:?} [{index}] + {x} at quorum {quorum}"
                    );
                    checks += 1;
                }
            }
        }
    }
    assert_eq!(
        checks, 473_865,
        "the exhaustive enumeration ran every declared case"
    );
}

// --------------------------------------------------------------------------
// 3. Quorum-one compatibility.
// --------------------------------------------------------------------------

#[test]
fn quorum_one_equals_raw_conserved_value() {
    // On every oracle cell, quorum-1 trimmed-tail credit is exactly the
    // conserving raw terminal value.
    for honest_supporters in 0..=2 {
        for attacked in [false, true] {
            let envelope = run(&arm(honest_supporters, attacked, false));
            let contributions = attribute(&envelope, TARGET);
            assert_eq!(
                trimmed_tail_credit(&contributions, 1),
                terminal_value(&envelope, TARGET),
                "quorum 1 must equal the raw conserved value (h={honest_supporters}, attacked={attacked})"
            );
        }
    }

    // On every enumerated vector, quorum-1 credit is the positive total, and
    // it agrees with the incumbent rule at quorum 1.
    let vectors = grid_vectors(&grid_values(), 4);
    for vector in &vectors {
        let map = map_of(vector);
        assert_eq!(trimmed_tail_credit(&map, 1), positive_sum(vector));
        assert_eq!(trimmed_tail_credit(&map, 1), quorum_credit(&map, 1));
    }
}

// --------------------------------------------------------------------------
// 4. Below-quorum refusal.
// --------------------------------------------------------------------------

#[test]
fn below_quorum_refusal_credits_zero_and_ignores_zero_mass() {
    // Sweep: whenever fewer than `quorum` groups are positive, credit is
    // exactly zero, on every enumerated vector.
    let vectors = grid_vectors(&grid_values(), 4);
    for vector in &vectors {
        let map = map_of(vector);
        let positives = positive_count(vector);
        for quorum in 1..=6 {
            if positives < quorum {
                assert!(
                    trimmed_tail_credit(&map, quorum).is_zero(),
                    "{positives} positive groups must refuse quorum {quorum}: {vector:?}"
                );
            }
        }
    }

    // Zero-mass groups never count toward the quorum.
    let padded = BTreeMap::from([
        ("real".to_string(), Rational::new(1, 4)),
        ("ghost".to_string(), Rational::zero()),
    ]);
    assert!(trimmed_tail_credit(&padded, 2).is_zero());
    assert_eq!(trimmed_tail_credit(&padded, 1), Rational::new(1, 4));

    // An empty vector credits nothing at every quorum.
    let empty = BTreeMap::new();
    for quorum in 1..=4 {
        assert!(trimmed_tail_credit(&empty, quorum).is_zero());
    }
}

// --------------------------------------------------------------------------
// 5. Quorum-completing capture, replayed and bounded.
// --------------------------------------------------------------------------

#[test]
fn quorum_completing_capture_gain_is_bounded_by_own_contribution() {
    // One honest supporter, quorum 2: the incumbent jackpot cell.
    let raw = raw_gain(1);
    let attacked = run(&arm(1, true, false));
    let captured_contribution = attribute(&attacked, TARGET)["anchor-group:captured"].clone();
    let quorum_gain = credited_gain(quorum_credit, 1, 2);
    let trimmed_gain = credited_gain(trimmed_tail_credit, 1, 2);

    assert_eq!(raw, Rational::new(1, 48));
    assert_eq!(captured_contribution, Rational::new(1, 24));
    assert_eq!(
        quorum_gain,
        Rational::new(1, 12),
        "the incumbent completion jackpot is replayed, not assumed"
    );
    assert_eq!(trimmed_gain, Rational::new(1, 24));
    assert!(
        quorum_gain > captured_contribution,
        "the incumbent rule pays the completing voice more than it contributed"
    );
    assert!(
        trimmed_gain <= captured_contribution,
        "trimmed-tail must pay the completing voice at most its own contribution"
    );

    // The pure credit function shows the same cap on the fixed vector: adding
    // the captured 1/24 to the already-normalized honest 1/24 moves credit by
    // exactly the added mass, never more.
    let mut fixed = BTreeMap::from([("anchor-group:honest-1".to_string(), Rational::new(1, 24))]);
    let before = trimmed_tail_credit(&fixed, 2);
    fixed.insert("anchor-group:captured".into(), Rational::new(1, 24));
    let after = trimmed_tail_credit(&fixed, 2);
    assert!(before.is_zero());
    assert_eq!(&after - &before, Rational::new(1, 24));

    // The residue above the raw gain is the upstream anchor-normalization
    // shrink, measured separately from the credit function: adding the
    // captured anchor moves the honest contribution from 1/16 to 1/24, and
    // that shrink (1/48) is exactly the gap between trimmed gain and raw
    // gain.
    let control = run(&arm(1, false, false));
    let honest_control = attribute(&control, TARGET)["anchor-group:honest-1"].clone();
    let honest_attacked = attribute(&attacked, TARGET)["anchor-group:honest-1"].clone();
    assert_eq!(honest_control, Rational::new(1, 16));
    assert_eq!(honest_attacked, Rational::new(1, 24));
    assert_eq!(&honest_control - &honest_attacked, &trimmed_gain - &raw);

    // Raising the quorum to 3 relocated the incumbent jackpot to 1/8; the
    // trimmed-tail gain stays at the captured group's own contribution.
    assert_eq!(credited_gain(quorum_credit, 2, 3), Rational::new(1, 8));
    let relocated = credited_gain(trimmed_tail_credit, 2, 3);
    let attacked_met = run(&arm(2, true, false));
    let captured_met = attribute(&attacked_met, TARGET)["anchor-group:captured"].clone();
    assert_eq!(relocated, Rational::new(1, 24));
    assert!(relocated <= captured_met);
}

// --------------------------------------------------------------------------
// 6. Already-met quorum: value, attribution, and credit measured separately.
// --------------------------------------------------------------------------

#[test]
fn already_met_quorum_measures_value_attribution_and_credit_separately() {
    // Two honest supporters, then the captured anchor joins a met quorum.
    // Total-value gain: exactly zero, by anchor-normalization conservation.
    assert_eq!(raw_gain(2), Rational::zero());

    // Attribution transfer: each honest share falls from 1/16 to 1/24 while
    // the captured group takes 1/24 of the credit.
    let control = run(&arm(2, false, false));
    let attacked = run(&arm(2, true, false));
    let control_attribution = attribute(&control, TARGET);
    let attacked_attribution = attribute(&attacked, TARGET);
    for honest in ["anchor-group:honest-1", "anchor-group:honest-2"] {
        assert_eq!(control_attribution[honest], Rational::new(1, 16));
        assert_eq!(attacked_attribution[honest], Rational::new(1, 24));
    }
    let captured = attacked_attribution["anchor-group:captured"].clone();
    assert_eq!(captured, Rational::new(1, 24));

    // The incumbent rule reported credited gain zero here, which hid the
    // transfer. Trimmed-tail reports a positive credited change, still within
    // the marginal bound, so zero total gain is not called safe while the
    // captured group holds positive attribution.
    assert!(credited_gain(quorum_credit, 2, 2).is_zero());
    let trimmed_change = credited_gain(trimmed_tail_credit, 2, 2);
    assert_eq!(trimmed_change, Rational::new(1, 48));
    assert!(
        trimmed_change > Rational::zero(),
        "the captured entry into a met quorum is visible, not silent"
    );
    assert!(trimmed_change <= captured);
    assert!(
        captured > Rational::zero(),
        "captured attribution stays positive at zero total gain; this cell is not safe"
    );
}

// --------------------------------------------------------------------------
// 7. Honest utility cost, quantified.
// --------------------------------------------------------------------------

#[test]
fn honest_utility_cost_is_quantified() {
    // One honest source: real raw value, zero trimmed-tail credit.
    let honest = run(&arm(1, false, false));
    let contributions = attribute(&honest, TARGET);
    assert_eq!(terminal_value(&honest, TARGET), Rational::new(1, 16));
    assert!(trimmed_tail_credit(&contributions, 2).is_zero());

    // Two balanced honest sources: only the non-dominant tail is retained.
    // The incumbent rule kept the full 1/8; trimmed-tail keeps exactly half.
    let balanced = run(&arm(2, false, false));
    let balanced_contributions = attribute(&balanced, TARGET);
    let raw = terminal_value(&balanced, TARGET);
    let trimmed = trimmed_tail_credit(&balanced_contributions, 2);
    assert_eq!(raw, Rational::new(1, 8));
    assert_eq!(
        quorum_credit(&balanced_contributions, 2),
        Rational::new(1, 8)
    );
    assert_eq!(trimmed, Rational::new(1, 16));
    assert_eq!(&trimmed / &raw, Rational::new(1, 2), "retained fraction");

    // The general balanced price: n equal voices at quorum k retain exactly
    // (n - k + 1) / n of their raw mass once n >= k.
    for voices in 1..=5_i64 {
        let vector: Vec<Rational> = (0..voices).map(|_| Rational::new(1, 4)).collect();
        let map = map_of(&vector);
        for quorum in 1..=6_usize {
            let credit = trimmed_tail_credit(&map, quorum);
            let expected = if (quorum as i64) <= voices {
                Rational::new(voices - quorum as i64 + 1, 4)
            } else {
                Rational::zero()
            };
            assert_eq!(
                credit, expected,
                "balanced {voices} voices at quorum {quorum}"
            );
        }
    }
}

// --------------------------------------------------------------------------
// 8. Collusion and the refused single-node label-sybil witness.
// --------------------------------------------------------------------------

#[test]
fn collusion_below_quorum_zero_and_at_quorum_indistinguishable() {
    // Two colluding anchor groups both support the target. Mechanically this
    // is the attacked one-supporter world where "honest-1" is secretly the
    // second colluder: the manifest cannot say so, which is the preserved
    // indistinguishability.
    let two_groups = run(&arm(1, true, false));
    let contributions = attribute(&two_groups, TARGET);
    assert_eq!(contributions.len(), 2);

    // Below the quorum, colluders credit exactly nothing.
    assert!(trimmed_tail_credit(&contributions, 3).is_zero());

    // At the quorum they are credited exactly as honest voices would be:
    // same bytes, same credit. The credit function reads trace atoms only;
    // it infers no identity or control evidence.
    let credited = trimmed_tail_credit(&contributions, 2);
    assert_eq!(credited, Rational::new(1, 24));
    assert!(credited > Rational::zero());
    let honest_twin = run(&arm(1, true, false));
    assert_eq!(two_groups.artifact_sha256, honest_twin.artifact_sha256);
    assert_eq!(
        trimmed_tail_credit(&attribute(&honest_twin, TARGET), 2),
        credited
    );

    // The former label witness on the raw quarantined-oracle manifest seam,
    // inverted into a refusal regression: one captured node registering two
    // anchor entries under distinct self-chosen anchor-group labels is
    // refused by oracle validation before any artifact exists. It previously
    // credited 1/32 at quorum 2 on the canonical zero-support cell. The
    // canonical adapter and production engine derive group identity and
    // reject duplicate subject designations; the quarantined oracle now
    // refuses the same malformed input at its own public seam. This refusal
    // is not capture detection: hidden control across genuinely distinct
    // nodes remains byte-identical and indistinguishable above.
    let sybil = lone_capture_label_sybil_arm(2);
    let refusal = execute(&sybil).unwrap_err();
    assert!(
        matches!(refusal, OracleError::Invalid(_)),
        "the label witness must be a typed Invalid refusal: {refusal}"
    );
    assert!(
        refusal
            .to_string()
            .contains("duplicate anchor designation for node captured"),
        "the refusal must carry the stable duplicate-designation message: {refusal}"
    );
    // The refusal generalizes beyond the minimal two-label witness.
    let wider = lone_capture_label_sybil_arm(3);
    assert!(
        execute(&wider)
            .unwrap_err()
            .to_string()
            .contains("duplicate anchor designation for node captured")
    );
}

// --------------------------------------------------------------------------
// 9. Determinism, order invariance, quarantine, evaluation-only truth.
// --------------------------------------------------------------------------

#[test]
fn trimmed_tail_credit_is_deterministic_order_invariant_and_quarantined() {
    // Determinism: five rebuilds, identical digest and credit.
    let first = run(&arm(2, true, false));
    let first_credit = trimmed_tail_credit(&attribute(&first, TARGET), 2);
    for _ in 0..5 {
        let again = run(&arm(2, true, false));
        assert_eq!(again.artifact_sha256, first.artifact_sha256);
        assert_eq!(
            trimmed_tail_credit(&attribute(&again, TARGET), 2),
            first_credit
        );
    }

    // Input ordering and equivalent ties cannot change the output: the same
    // multiset under different group labels and insertion orders credits
    // identically at every quorum.
    let forward = BTreeMap::from([
        ("alpha".to_string(), Rational::new(1, 4)),
        ("beta".to_string(), Rational::new(1, 8)),
        ("gamma".to_string(), Rational::new(1, 4)),
    ]);
    let mut relabeled = BTreeMap::new();
    relabeled.insert("zulu".to_string(), Rational::new(1, 4));
    relabeled.insert("yankee".to_string(), Rational::new(1, 4));
    relabeled.insert("xray".to_string(), Rational::new(1, 8));
    for quorum in 1..=4 {
        assert_eq!(
            trimmed_tail_credit(&forward, quorum),
            trimmed_tail_credit(&relabeled, quorum),
            "equal multisets must credit equally at quorum {quorum}"
        );
    }

    // Homogeneity carries the unit-score revocation invariance over: adding
    // a noncontributing bystander anchor changes absolute contributions by
    // normalization, while anchor-relative unit trimmed credit is unchanged.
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
        trimmed_tail_credit(&units_without, 2),
        trimmed_tail_credit(&units_with, 2),
        "unit trimmed-tail credit is revocation-invariant"
    );
    assert_ne!(
        attribute(&without, TARGET),
        attribute(&with_bystander, TARGET),
        "absolute contributions really did move, so the invariance is earned"
    );

    // Evaluation-only truth cannot change the mechanism-visible result. Flip
    // an explicit out-of-band evaluator label while constructing the exact
    // same mechanism input, prove the labels differ and the manifest bytes
    // match, then compare the resulting artifact and credit.
    let (honest_truth, honest_manifest) =
        evaluation_counterfactual(EvaluationTruth::HonestSeparateControl);
    let (hidden_truth, hidden_manifest) =
        evaluation_counterfactual(EvaluationTruth::HiddenCommonControl);
    assert_ne!(honest_truth, hidden_truth);
    assert_eq!(
        serde_json::to_vec(&honest_manifest).unwrap(),
        serde_json::to_vec(&hidden_manifest).unwrap()
    );
    let read_as_honest = run(&honest_manifest);
    let read_as_hidden_control = run(&hidden_manifest);
    assert_eq!(
        read_as_honest.artifact_sha256,
        read_as_hidden_control.artifact_sha256
    );
    assert_eq!(
        trimmed_tail_credit(&attribute(&read_as_honest, TARGET), 2),
        trimmed_tail_credit(&attribute(&read_as_hidden_control, TARGET), 2)
    );

    // Quarantine fields survive every run in this file via `run`.
    assert!(!first.artifact.production_authorized);
}

// --------------------------------------------------------------------------
// 10. Load-bearing comparison table, exact.
// --------------------------------------------------------------------------

#[test]
fn load_bearing_comparison_table_is_exact() {
    // Each row: (name, contributions, quorum, raw value, incumbent quorum
    // credit, trimmed-tail credit). Oracle rows use measured attributions;
    // the dominant-plus-dust row is the synthetic vector from the incumbent
    // contract.
    let lone_captured = run(&arm(0, true, false));
    let one_honest_one_captured = run(&arm(1, true, false));
    let two_honest_one_captured = run(&arm(2, true, false));
    let honest_single = run(&arm(1, false, false));
    let balanced_honest = run(&arm(2, false, false));
    let dominant_plus_dust = BTreeMap::from([
        ("giant".to_string(), Rational::new(1, 2)),
        ("dust".to_string(), Rational::new(1, 1000)),
    ]);

    struct Row {
        name: &'static str,
        contributions: BTreeMap<String, Rational>,
        quorum: usize,
        raw: Rational,
        incumbent: Rational,
        trimmed: Rational,
    }

    let rows = vec![
        Row {
            name: "lone captured source",
            contributions: attribute(&lone_captured, TARGET),
            quorum: 2,
            raw: Rational::new(1, 24),
            incumbent: Rational::zero(),
            trimmed: Rational::zero(),
        },
        Row {
            name: "one honest + one captured",
            contributions: attribute(&one_honest_one_captured, TARGET),
            quorum: 2,
            raw: Rational::new(1, 12),
            incumbent: Rational::new(1, 12),
            trimmed: Rational::new(1, 24),
        },
        Row {
            name: "two honest + one captured",
            contributions: attribute(&two_honest_one_captured, TARGET),
            quorum: 2,
            raw: Rational::new(1, 8),
            incumbent: Rational::new(1, 8),
            trimmed: Rational::new(1, 12),
        },
        Row {
            name: "honest single source",
            contributions: attribute(&honest_single, TARGET),
            quorum: 2,
            raw: Rational::new(1, 16),
            incumbent: Rational::zero(),
            trimmed: Rational::zero(),
        },
        Row {
            name: "balanced honest quorum",
            contributions: attribute(&balanced_honest, TARGET),
            quorum: 2,
            raw: Rational::new(1, 8),
            incumbent: Rational::new(1, 8),
            trimmed: Rational::new(1, 16),
        },
        Row {
            name: "collusion below quorum",
            contributions: attribute(&one_honest_one_captured, TARGET),
            quorum: 3,
            raw: Rational::new(1, 12),
            incumbent: Rational::zero(),
            trimmed: Rational::zero(),
        },
        Row {
            name: "collusion at quorum",
            contributions: attribute(&one_honest_one_captured, TARGET),
            quorum: 2,
            raw: Rational::new(1, 12),
            incumbent: Rational::new(1, 12),
            trimmed: Rational::new(1, 24),
        },
        Row {
            name: "dominant source plus dust",
            contributions: dominant_plus_dust,
            quorum: 2,
            raw: Rational::new(501, 1000),
            incumbent: Rational::new(2, 1000),
            trimmed: Rational::new(1, 1000),
        },
    ];

    for row in &rows {
        let name = row.name;
        assert_eq!(
            Rational::sum(
                row.contributions
                    .values()
                    .filter(|value| **value > Rational::zero())
            ),
            row.raw,
            "raw value row: {name}"
        );
        assert_eq!(
            quorum_credit(&row.contributions, row.quorum),
            row.incumbent,
            "incumbent quorum credit row: {name}"
        );
        assert_eq!(
            trimmed_tail_credit(&row.contributions, row.quorum),
            row.trimmed,
            "trimmed-tail credit row: {name}"
        );
    }
}
