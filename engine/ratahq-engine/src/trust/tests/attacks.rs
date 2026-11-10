//! §10 attack bounds, each with the inequality the spec states, in exact arithmetic.

use super::support::*;
use crate::{
    rational::Rational,
    trust::{
        chain::sparse_get,
        graph::AreaGraph,
        parameters::TrustParameters,
        signal::{AreaEvidence, EvidenceClass, JudgementOutcome, MemberControl, Polarity},
    },
};

/// ρ = 1/2, δ = 1, D = 6: the region bound factor `(1−ρ)δ / (1 − (1−ρ)δ)` is 1. With a small
/// factor and the largest depth the bound is close to what a ring retains, so it would fail if
/// mass were carried undamped (a factor of 3 at D = 3 would not tell the difference).
fn attack_parameters() -> TrustParameters {
    let mut set = parameter_set();
    set.restart = r(1, 2);
    set.depth = 6;
    set.validate().unwrap()
}

fn region_factor(parameters: &TrustParameters) -> Rational {
    let set = parameters.set();
    let carried = &(&Rational::one() - &set.restart) * &set.decay;
    carried.checked_div(&(&Rational::one() - &carried)).unwrap()
}

fn fake(position: usize) -> String {
    format!("F{position}")
}

/// Honest anchor A relies on H1 and H2, who vouch for T; nobody refers to A, so `x_A = ρ` at
/// every step. `fakes` Sybils (each its own budget key) praise each other in a ring and each
/// vouch for T under its own fact. With `attack_edge`, A also vouches for F0.
fn sybil_world(fakes: usize, attack_edge: bool, internal_facts: usize) -> AreaEvidence {
    let mut names = vec![
        "A".to_owned(),
        "H1".to_owned(),
        "H2".to_owned(),
        "T".to_owned(),
    ];
    names.extend((0..fakes).map(fake));
    let mut atoms = vec![
        vouch("A", "H1", "a-h1"),
        vouch("A", "H2", "a-h2"),
        vouch("H1", "T", "h1-t"),
        vouch("H2", "T", "h2-t"),
    ];
    if attack_edge {
        atoms.push(vouch("A", "F0", "a-f0"));
    }
    for position in 0..fakes {
        let source = fake(position);
        atoms.push(vouch(&source, "T", &format!("{source}-t")));
        for step in 1..=3 {
            let target = fake((position + step) % fakes);
            if target == source {
                continue;
            }
            for fact in 0..internal_facts {
                atoms.push(vouch(
                    &source,
                    &target,
                    &format!("{source}-{target}-{fact}"),
                ));
            }
        }
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    evidence(members(&names), atoms)
}

struct Region {
    standing: Rational,
    delivered_to_t: Rational,
    inbound: Rational,
}

/// Total `π` over the fakes, `Σ_fakes g_u·r_uT`, and `ε = P_A,F0 · ρ`.
fn region(world: &AreaEvidence, fakes: usize, parameters: &TrustParameters) -> Region {
    let graph: AreaGraph<Rational> = build(world, parameters);
    let view = graph.view(&community(&[("A", "g", 1)])).unwrap();
    let t = index(&graph, "T");
    let mut standing = Rational::zero();
    let mut delivered_to_t = Rational::zero();
    for position in 0..fakes {
        let member = index(&graph, &fake(position));
        if let Some(value) = sparse_get(&view.chain().standing, member) {
            standing = &standing + value;
        }
        if let Some(weight) = view.referee_weight(member) {
            delivered_to_t =
                &delivered_to_t + &(weight * &graph.pair_evidence(member, t).unwrap().0);
        }
    }
    let inbound = &referral(&graph, "A", "F0") * &parameters.set().restart;
    Region {
        standing,
        delivered_to_t,
        inbound,
    }
}

/// ★ Bound 1: the number of Sybils does not matter. Without an attack edge every fake has
/// `π = 0` and `g = 0`; with attack edges of weight `ε` the region's total standing is at most
/// `(1−ρ)δ·ε / (1 − (1−ρ)δ)`, for 1, 10, 100 and 1,000 fakes alike, and the evidence they
/// deliver to T is bounded by the same quantity over `ρ·a_g`, independent of their number.
#[test]
fn bound_1_sybil_count_does_not_matter() {
    let parameters = attack_parameters();
    let factor = region_factor(&parameters);
    let restart = parameters.set().restart.clone();
    let honest = sybil_world(0, false, 0);
    let honest_graph: AreaGraph<Rational> = build(&honest, &parameters);
    let seeds = community(&[("A", "g", 1)]);
    let honest_t = values(&honest_graph, &seeds, "T");
    for fakes in [1_usize, 10, 100, 1_000] {
        let isolated = sybil_world(fakes, false, 4);
        let measured = region(&isolated, fakes, &parameters);
        assert_eq!(
            measured.standing,
            Rational::zero(),
            "{fakes} isolated fakes"
        );
        assert_eq!(measured.delivered_to_t, Rational::zero());
        let graph: AreaGraph<Rational> = build(&isolated, &parameters);
        let t = values(&graph, &seeds, "T");
        assert_eq!(t.favourable, honest_t.favourable, "{fakes} fakes moved T");
        assert_eq!(t.contributing_referees, honest_t.contributing_referees);

        let attacked = sybil_world(fakes, true, 4);
        let measured = region(&attacked, fakes, &parameters);
        let bound = &factor * &measured.inbound;
        assert!(measured.inbound > Rational::zero());
        assert!(
            measured.standing <= bound,
            "{fakes} fakes: region standing {} > {bound}",
            measured.standing
        );
        // Every fake's fact about T has weight 1 and g ≤ π/(ρ·a_g) with a_g = 1.
        let delivered_bound = bound.checked_div(&restart).unwrap();
        assert!(measured.delivered_to_t <= delivered_bound, "{fakes} fakes");
        let graph: AreaGraph<Rational> = build(&attacked, &parameters);
        let t = values(&graph, &seeds, "T");
        assert_eq!(
            &t.favourable - &honest_t.favourable,
            measured.delivered_to_t
        );
    }
}

/// Bound 2: one controller with `k` accounts under one budget key delivers at most `K` to a
/// target and at most `B` outgoing referral in total.
#[test]
fn bound_2_one_person_has_one_budget() {
    let mut set = attack_parameters().set().clone();
    set.pair_cap = r(2, 1);
    set.budgets.common_control = r(1, 2);
    let parameters = set.validate().unwrap();
    let referees: Vec<String> = (0..5).map(|position| format!("R{position}")).collect();
    for accounts in [1_usize, 10, 100] {
        let controlled: Vec<String> = (0..accounts)
            .map(|position| format!("C{position}"))
            .collect();
        let mut population: Vec<_> = controlled
            .iter()
            .map(|name| member(name, "controller", MemberControl::CommonControl))
            .collect();
        population.extend(members(&["A", "T"]));
        population.extend(referees.iter().map(|name| independent(name)));
        let mut atoms = Vec::new();
        for account in &controlled {
            atoms.push(vouch("A", account, &format!("a-{account}")));
            for fact in 0..3 {
                atoms.push(vouch(account, "T", &format!("{account}-t-{fact}")));
                for referee in &referees {
                    atoms.push(vouch(
                        account,
                        referee,
                        &format!("{account}-{referee}-{fact}"),
                    ));
                }
            }
        }
        let graph: AreaGraph<Rational> = build(&evidence(population, atoms), &parameters);
        let view = graph.view(&community(&[("A", "g", 1)])).unwrap();
        let t = index(&graph, "T");
        let mut pair_total = Rational::zero();
        let mut row_total = Rational::zero();
        let mut delivered = Rational::zero();
        for account in &controlled {
            let member = index(&graph, account);
            let (favourable, unfavourable) = graph.pair_evidence(member, t).unwrap();
            pair_total = &pair_total + &(&favourable + &unfavourable);
            row_total = &row_total + &graph.row_sum(member).unwrap();
            if let Some(weight) = view.referee_weight(member) {
                delivered = &delivered + &(weight * &favourable);
            }
        }
        assert!(
            pair_total <= r(2, 1),
            "{accounts} accounts: pair {pair_total}"
        );
        assert!(
            row_total <= r(1, 2),
            "{accounts} accounts: rows {row_total}"
        );
        assert!(
            delivered <= r(2, 1),
            "{accounts} accounts: delivered {delivered}"
        );
    }
}

/// Bound 3: a praise ring's total standing is at most `(1−ρ)δ·ε / (1 − (1−ρ)δ)` however much it
/// praises itself, and 0 when nothing enters it.
#[test]
fn bound_3_praise_rings_are_bounded_by_what_enters_them() {
    let parameters = attack_parameters();
    let factor = region_factor(&parameters);
    let mut previous: Option<Rational> = None;
    for praise in [1_usize, 10, 100] {
        let closed = region(&sybil_world(5, false, praise), 5, &parameters);
        assert_eq!(closed.standing, Rational::zero(), "praise {praise}, ε = 0");
        let open = region(&sybil_world(5, true, praise), 5, &parameters);
        let bound = &factor * &open.inbound;
        assert!(
            open.standing <= bound,
            "praise {praise}: {} > {bound}",
            open.standing
        );
        // More praise recirculates more, but never past the bound.
        if let Some(previous) = &previous {
            assert!(&open.standing >= previous);
        }
        previous = Some(open.standing);
    }
}

/// Bound 4: `n` relays of one dependency deliver at most the weight of one, even when every
/// relay is fully trusted.
#[test]
fn bound_4_copies_and_hearsay_do_not_multiply() {
    let parameters = attack_parameters();
    for relays in [1_usize, 10, 100, 1_000] {
        let names: Vec<String> = (0..relays).map(|position| format!("S{position}")).collect();
        let mut population: Vec<&str> = names.iter().map(String::as_str).collect();
        population.push("T");
        let mut atoms = Vec::new();
        for name in &names {
            for _ in 0..3 {
                atoms.push(atom(
                    name,
                    "T",
                    Polarity::Favourable,
                    EvidenceClass::Hearsay,
                    "story",
                ));
            }
        }
        let graph: AreaGraph<Rational> = build(&evidence(members(&population), atoms), &parameters);
        let anchors: Vec<(&str, &str, i64)> = names
            .iter()
            .map(|name| (name.as_str(), "relays", 1))
            .collect();
        let seeds = community(&anchors);
        let t = values(&graph, &seeds, "T");
        assert_eq!(t.favourable, r(1, 1), "{relays} relays");
        assert_eq!(t.distinct_dependencies, 1);
    }
}

/// Bound 5: with quorum `q`, members reached only by `q − 1` anchor groups have `g = 0`, and
/// their evidence counts zero.
#[test]
fn bound_5_a_captured_anchor_below_quorum_gives_nothing() {
    let mut set = attack_parameters().set().clone();
    set.anchor_quorum = 2;
    let parameters = set.validate().unwrap();
    let world = evidence(
        members(&["A1", "A2", "A3", "X", "Y", "T"]),
        vec![
            vouch("A1", "X", "a1-x"),
            vouch("A1", "Y", "a1-y"),
            vouch("A2", "Y", "a2-y"),
            vouch("X", "T", "x-t"),
            vouch("Y", "T", "y-t"),
        ],
    );
    let graph: AreaGraph<Rational> = build(&world, &parameters);
    let seeds = community(&[("A1", "g1", 1), ("A2", "g2", 1), ("A3", "g3", 1)]);
    assert_eq!(referee_weight(&graph, &seeds, "X"), Rational::zero());
    assert!(referee_weight(&graph, &seeds, "Y") > Rational::zero());
    let t = values(&graph, &seeds, "T");
    assert_eq!(t.contributing_referees, 1, "only Y counts");

    let mut set = parameters.set().clone();
    set.anchor_quorum = 3;
    let graph: AreaGraph<Rational> = build(&world, &set.validate().unwrap());
    assert_eq!(referee_weight(&graph, &seeds, "Y"), Rational::zero());
}

/// Bound 6 when the reporter also relies on the target: the report lowers the reporter's own
/// row and nobody else's, and moves `N_T` by at most `g_reporter·K`. The lowered reliance does
/// reach the target's own testimony (X's opinion moves), which §10.6's "changes only T's
/// opinion" does not state; only a reporter without a referral edge to T leaves every other
/// opinion exactly unchanged (`opinion::unfavourable_evidence_moves_only_its_targets_opinion`).
#[test]
fn bound_6_a_report_changes_only_the_reporters_row_and_is_bounded() {
    let parameters = attack_parameters();
    let base = evidence(
        members(&["V", "R1", "T", "X", "Y"]),
        vec![
            vouch("V", "R1", "v-r1"),
            vouch("R1", "T", "r1-t"),
            vouch("R1", "Y", "r1-y"),
            vouch("T", "X", "t-x"),
        ],
    );
    let mut reported = base.clone();
    reported.atoms.push(report("R1", "T", "r1-t-bad"));
    let before: AreaGraph<Rational> = build(&base, &parameters);
    let after: AreaGraph<Rational> = build(&reported, &parameters);
    let r1 = index(&before, "R1");
    for source in 0..before.members().len() {
        if source != r1 {
            assert_eq!(before.chain().row(source), after.chain().row(source));
        }
    }
    assert!(referral(&after, "R1", "T") < referral(&before, "R1", "T"));
    let seeds = personal("V");
    let reporter = referee_weight(&after, &seeds, "R1");
    let (old, new) = (values(&before, &seeds, "T"), values(&after, &seeds, "T"));
    assert!(&new.unfavourable - &old.unfavourable <= &reporter * &parameters.set().pair_cap);
    assert!(new.expected < old.expected);
    assert_eq!(values(&before, &seeds, "Y"), values(&after, &seeds, "Y"));
    assert_ne!(values(&before, &seeds, "X"), values(&after, &seeds, "X"));
}

/// Bound 7: a member with no judgement record relays at most `q0` of the reliance placed in
/// them, and `g` downstream rises with `q_u`.
#[test]
fn bound_7_new_judges_start_small() {
    let parameters = attack_parameters();
    let set = parameters.set();
    let world = |corroborated: usize, contradicted: usize| {
        let mut world = evidence(
            members(&["S", "J", "D"]),
            vec![vouch("S", "J", "s-j"), vouch("J", "D", "j-d")],
        );
        world.judgements = judgements("J", JudgementOutcome::Corroborated, corroborated);
        world.judgements.extend(judgements(
            "J",
            JudgementOutcome::Contradicted,
            contradicted,
        ));
        world
    };
    let graph: AreaGraph<Rational> = build(&world(0, 0), &parameters);
    // b_SJ = 1/(1+2) = 1/3; P_SJ = b_SJ·q0 ≤ q0·b_SJ.
    let reliance = r(1, 3);
    assert_eq!(referral(&graph, "S", "J"), &reliance * &set.judge_prior);

    let seeds = personal("S");
    let mut previous: Option<(Rational, Rational, Rational)> = None;
    for (corroborated, contradicted) in [(0, 3), (0, 1), (0, 0), (1, 0), (5, 0)] {
        let graph: AreaGraph<Rational> = build(&world(corroborated, contradicted), &parameters);
        let q = graph.judge_reliability(index(&graph, "J")).unwrap().clone();
        let (g_j, g_d) = (
            referee_weight(&graph, &seeds, "J"),
            referee_weight(&graph, &seeds, "D"),
        );
        if let Some((previous_q, previous_j, previous_d)) = &previous {
            assert!(&q > previous_q);
            assert!(&g_j > previous_j, "g_J must rise with q_J");
            assert!(&g_d > previous_d, "g downstream must rise with q_J");
        }
        previous = Some((q, g_j, g_d));
    }
}
