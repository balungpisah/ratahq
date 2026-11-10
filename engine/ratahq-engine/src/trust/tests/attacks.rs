//! §10 attack bounds, each with the inequality the spec states, in exact arithmetic.

use super::support::*;
use crate::{
    rational::Rational,
    trust::{
        chain::sparse_get,
        graph::AreaGraph,
        number::Interval64,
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
    inbound: Rational,
}

/// Total `π` over the fakes and `ε = P_A,F0 · ρ`.
fn region(world: &AreaEvidence, fakes: usize, parameters: &TrustParameters) -> Region {
    let graph: AreaGraph<Rational> = build(world, parameters);
    let view = graph.view(&community(&[("A", "g", 1)])).unwrap();
    let mut standing = Rational::zero();
    for position in 0..fakes {
        let member = index(&graph, &fake(position));
        if let Some(value) = sparse_get(&view.chain().standing, member) {
            standing = &standing + value;
        }
    }
    let inbound = &referral(&graph, "A", "F0") * &parameters.set().restart;
    Region { standing, inbound }
}

/// ★ Bound 1(a): fakes without an attack edge have `π = 0` and `g = 0`, however many there are
/// and however they praise each other: the target's opinion is identical to the honest one.
#[test]
fn bound_1a_fakes_without_an_attack_edge_change_no_opinion() {
    let parameters = attack_parameters();
    let seeds = community(&[("A", "g", 1)]);
    let honest: AreaGraph<Rational> = build(&sybil_world(0, false, 0), &parameters);
    let honest_view = honest.view(&seeds).unwrap();
    let honest_t = honest_view.opinion(&id("T")).unwrap();
    let honest_values = honest_view.opinion_values(index(&honest, "T")).unwrap();
    for fakes in [1_usize, 10, 100, 1_000] {
        let world = sybil_world(fakes, false, 4);
        assert_eq!(
            region(&world, fakes, &parameters).standing,
            Rational::zero()
        );
        let graph: AreaGraph<Rational> = build(&world, &parameters);
        let view = graph.view(&seeds).unwrap();
        for position in 0..fakes {
            assert!(
                view.referee_weight(index(&graph, &fake(position)))
                    .is_none()
            );
        }
        assert_eq!(
            view.opinion(&id("T")).unwrap(),
            honest_t,
            "{fakes} fakes moved T"
        );
        let t = view.opinion_values(index(&graph, "T")).unwrap();
        assert_eq!(
            (t.favourable, t.unfavourable),
            (
                honest_values.favourable.clone(),
                honest_values.unfavourable.clone()
            )
        );
        assert!(
            t.reporters > honest_values.reporters,
            "the fakes did report"
        );
    }
}

/// ★ Bound 1(b): fakes that copy an honest member's reports under their dependencies, an
/// unfavourable outcome-verified one included, leave both `R_T` and `N_T` unchanged: each fact
/// counts at its most trusted reporter (§6).
#[test]
fn bound_1b_copies_by_fakes_do_not_erase_an_honest_report() {
    let parameters = attack_parameters();
    let seeds = community(&[("A", "g", 1)]);
    let bad = |source: &str| {
        atom(
            source,
            "T",
            Polarity::Unfavourable,
            EvidenceClass::OutcomeVerified,
            "h1-t-bad",
        )
    };
    let with_report = |fakes: usize| {
        let mut world = sybil_world(fakes, false, 2);
        world.atoms.push(bad("H1"));
        for position in 0..fakes {
            let source = fake(position);
            world.atoms.push(bad(&source));
            world.atoms.push(vouch(&source, "T", "h1-t"));
        }
        world
    };
    let honest: AreaGraph<Rational> = build(&with_report(0), &parameters);
    let honest_t = values(&honest, &seeds, "T");
    assert!(honest_t.unfavourable > Rational::zero());
    for fakes in [1_usize, 10, 100, 1_000] {
        let graph: AreaGraph<Rational> = build(&with_report(fakes), &parameters);
        let t = values(&graph, &seeds, "T");
        assert_eq!(t.unfavourable, honest_t.unfavourable, "{fakes} copies");
        assert_eq!(t.favourable, honest_t.favourable, "{fakes} copies");
    }
}

/// ρ = 1/10, δ = 1, D = 6 (`c = 9/10`), `q0 = 99/100`, `W = 1/100`, `K = 1`, `B = 1`: rows inside
/// the attacker's region pass on nearly all of their mass, so both bounds of 1(c) are
/// approached as closely as depth 6 allows.
fn region_bound_parameters() -> TrustParameters {
    let mut set = parameter_set();
    set.restart = r(1, 10);
    set.depth = 6;
    set.judge_prior = r(99, 100);
    set.prior_weight = r(1, 100);
    set.pair_cap = r(1, 1);
    set.validate().unwrap()
}

/// Anchor A relies on H, who vouches for T, and on X (the attack edge). X vouches for every
/// fake; each fake vouches for the next one and for X. X and every fake relay a story of their
/// own about T (hearsay, so no edge leaves the region).
fn attacked_region_world(fakes: usize) -> AreaEvidence {
    let names: Vec<String> = (0..fakes).map(fake).collect();
    let mut population = members(&["A", "H", "T", "X"]);
    population.extend(names.iter().map(|name| independent(name)));
    let story = |source: &str| {
        atom(
            source,
            "T",
            Polarity::Favourable,
            EvidenceClass::Hearsay,
            &format!("{source}-story"),
        )
    };
    let mut atoms = vec![
        vouch("A", "H", "a-h"),
        vouch("H", "T", "h-t"),
        vouch("A", "X", "a-x"),
        story("X"),
    ];
    for (position, name) in names.iter().enumerate() {
        atoms.push(vouch("X", name, &format!("x-{name}")));
        atoms.push(vouch(name, "X", &format!("{name}-x")));
        let next = &names[(position + 1) % fakes];
        if next != name {
            atoms.push(vouch(name, next, &format!("{name}-{next}")));
        }
        atoms.push(story(name));
    }
    evidence(population, atoms)
}

/// ★ Bound 1(c): with one fixed attack edge of weight `ε = P_AX·x_A` into the region `{X, fakes}`,
/// for 1, 10, 100 and 1,000 fakes: the region's referee mass is at most `c·ε/(1 − c)`, and the
/// evidence it delivers about T is at most `K·h_X/(1 − c·B)`. The delivered evidence grows
/// while X spends unused row budget on more accounts (from 1 to 10 fakes here), but never
/// past the bound; each measured quantity is a fixed fraction of its bound (asserted below),
/// so neither bound is vacuous.
#[test]
fn bound_1c_an_attack_edge_bounds_the_region_and_what_it_delivers() {
    let parameters = region_bound_parameters();
    let set = parameters.set();
    let carried = &(&Rational::one() - &set.restart) * &set.decay;
    let budget = set.budgets.independent.clone();
    let seeds = community(&[("A", "g", 1)]);
    let mut delivered_by_count = Vec::new();
    for fakes in [1_usize, 10, 100, 1_000] {
        let graph: AreaGraph<Rational> = build(&attacked_region_world(fakes), &parameters);
        let view = graph.view(&seeds).unwrap();
        let (x, h) = (index(&graph, "X"), index(&graph, "H"));
        let mut region = vec![x];
        region.extend((0..fakes).map(|position| index(&graph, &fake(position))));
        let standing = Rational::sum(
            &region
                .iter()
                .filter_map(|member| sparse_get(&view.chain().standing, *member).cloned())
                .collect::<Vec<_>>(),
        );
        // A has no in-edge, so x_A = ρ·a_A = ρ at every step.
        let inbound = &referral(&graph, "A", "X") * &set.restart;
        let mass_bound = (&carried * &inbound)
            .checked_div(&(&Rational::one() - &carried))
            .unwrap();
        assert!(
            standing <= mass_bound,
            "{fakes} fakes: {standing} > {mass_bound}"
        );
        // Measured 0.45 of the bound.
        assert!(
            &standing * &r(5, 2) >= mass_bound,
            "{fakes} fakes: mass bound vacuous"
        );

        // Only H speaks about T outside the region, with weight 1 = K under its own fact.
        let t = values(&graph, &seeds, "T");
        let g_h = view.referee_weight(h).cloned().unwrap();
        let delivered = &t.favourable - &g_h;
        let h_x = sparse_get(&view.chain().anchor_relative[0], x)
            .cloned()
            .unwrap();
        let delivered_bound = (&set.pair_cap * &h_x)
            .checked_div(&(&Rational::one() - &(&carried * &budget)))
            .unwrap();
        assert!(
            delivered <= delivered_bound,
            "{fakes} fakes: delivered {delivered} > {delivered_bound}"
        );
        // Measured 0.18 (1 fake) and 0.23 (10 or more) of the bound: D = 6 truncates the
        // geometric series the bound sums to infinity.
        assert!(
            &delivered * &r(6, 1) >= delivered_bound,
            "{fakes} fakes: delivered bound vacuous"
        );
        delivered_by_count.push(delivered);
    }
    assert!(
        delivered_by_count[1] > delivered_by_count[0],
        "spending more row budget"
    );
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
        // What the last step publishes: only the accounts speak about T.
        let published = view.opinion_values(t).unwrap().favourable;
        assert!(
            published <= delivered,
            "{accounts} accounts: R_T {published}"
        );
        assert!(published > Rational::zero());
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

/// How the relays of bound 4 are placed relative to P, the principal reporter.
#[derive(Clone, Copy, Debug)]
enum Relay {
    /// V vouches for each relay three times (P: once).
    Higher,
    /// V vouches for each relay once, like P.
    Equal,
    /// Only P vouches for the relays.
    Lower,
    /// Nobody vouches for the relays.
    Zero,
}

/// Viewer V vouches for P, and `relays` further members are placed per `kind`; each of
/// `reporters` relays `story` about T (hearsay). Referral is the same whoever relays.
fn relay_world(kind: Relay, relays: usize, reporters: &[&str]) -> AreaEvidence {
    let names: Vec<String> = (0..relays)
        .map(|position| format!("S{position:04}"))
        .collect();
    let mut population = members(&["V", "P", "T"]);
    population.extend(names.iter().map(|name| independent(name)));
    let mut atoms = vec![vouch("V", "P", "v-p")];
    for name in &names {
        match kind {
            Relay::Higher => {
                atoms.extend((0..3).map(|fact| vouch("V", name, &format!("v-{name}-{fact}"))));
            }
            Relay::Equal => atoms.push(vouch("V", name, &format!("v-{name}"))),
            Relay::Lower => atoms.push(vouch("P", name, &format!("p-{name}"))),
            Relay::Zero => {}
        }
    }
    for reporter in reporters {
        atoms.push(atom(
            reporter,
            "T",
            Polarity::Favourable,
            EvidenceClass::Hearsay,
            "story",
        ));
    }
    evidence(population, atoms)
}

/// ★ Bound 4: `n` relays of one dependency deliver exactly what its most trusted reporter
/// delivers alone, whether the relays weigh more, the same, less or nothing.
#[test]
fn bound_4_copies_and_hearsay_do_not_multiply_or_divide() {
    let parameters = attack_parameters();
    let seeds = personal("V");
    for kind in [Relay::Higher, Relay::Equal, Relay::Lower, Relay::Zero] {
        for relays in [1_usize, 10, 100] {
            let names: Vec<String> = (0..relays)
                .map(|position| format!("S{position:04}"))
                .collect();
            let mut everyone: Vec<&str> = vec!["P"];
            everyone.extend(names.iter().map(String::as_str));
            let strongest = match kind {
                Relay::Higher => names[0].as_str(),
                Relay::Equal | Relay::Lower | Relay::Zero => "P",
            };
            let all: AreaGraph<Rational> =
                build(&relay_world(kind, relays, &everyone), &parameters);
            let alone: AreaGraph<Rational> =
                build(&relay_world(kind, relays, &[strongest]), &parameters);
            let delivered = values(&all, &seeds, "T").favourable;
            assert_eq!(
                delivered,
                values(&alone, &seeds, "T").favourable,
                "{kind:?} × {relays}"
            );
            assert_eq!(
                delivered,
                referee_weight(&alone, &seeds, strongest),
                "hearsay weight 1"
            );
            assert!(delivered > Rational::zero());
            for name in &everyone {
                assert!(
                    referee_weight(&all, &seeds, name) <= delivered,
                    "{name} outweighs"
                );
            }
        }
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

/// Viewer V relies on H; H files an unfavourable outcome-verified report about T under
/// `job-42`; `fakes` unconnected members file the same report under the same dependency.
fn copied_report_world(fakes: usize) -> AreaEvidence {
    let names: Vec<String> = (0..fakes).map(fake).collect();
    let mut population = members(&["V", "H", "T"]);
    population.extend(names.iter().map(|name| independent(name)));
    let bad = |source: &str| {
        atom(
            source,
            "T",
            Polarity::Unfavourable,
            EvidenceClass::OutcomeVerified,
            "job-42",
        )
    };
    let mut atoms = vec![vouch("V", "H", "v-h"), bad("H")];
    atoms.extend(names.iter().map(|name| bad(name)));
    evidence(population, atoms)
}

/// ★ Review reproduction (§4.4, §6): members with no weight who copy an honest report do not
/// shrink it. `g_H = 1/12`, so `N_T = 1/12` (published 0.0834) for 0, 1, 10 and 100 copies;
/// the first draft's cross-source split gave 0.0834, 0.0417, 0.0076 and 0.0009.
#[test]
fn zero_weight_copies_do_not_shrink_an_honest_report() {
    let parameters = parameters();
    let seeds = personal("V");
    for fakes in [0_usize, 1, 10, 100] {
        let world = copied_report_world(fakes);
        let graph: AreaGraph<Rational> = build(&world, &parameters);
        let t = values(&graph, &seeds, "T");
        assert_eq!(t.unfavourable, r(1, 12), "{fakes} copies");
        let opinion = graph.view(&seeds).unwrap().opinion(&id("T")).unwrap();
        let published = opinion.values.unwrap();
        assert_eq!(
            published.unfavourable.to_string(),
            "0.0834",
            "{fakes} copies"
        );

        let graph: AreaGraph<Interval64> = build(&world, &parameters);
        let opinion = graph.view(&seeds).unwrap().opinion(&id("T")).unwrap();
        assert_eq!(
            opinion.values.unwrap().unfavourable.to_string(),
            "0.0834",
            "{fakes} copies, Interval64"
        );
    }
}

/// Pair cap `K = 1` and row budget `B = 1/4`, which binds for V, R and Y; depth 3.
fn binding_budget_parameters() -> TrustParameters {
    let mut set = parameter_set();
    set.depth = 3;
    set.pair_cap = r(1, 1);
    set.budgets.independent = r(1, 4);
    set.validate().unwrap()
}

/// V relies on R; R relies on T (an endorsement, so R's evidence about T is only the report
/// added later and reaches `K` in full) and vouches for Y, W and Q; Y reports T and vouches
/// for Z.
fn binding_budget_world() -> AreaEvidence {
    let mut world = evidence(
        members(&["V", "R", "T", "Y", "W", "Q", "Z"]),
        vec![
            vouch("V", "R", "v-r"),
            vouch("R", "Y", "r-y"),
            vouch("R", "W", "r-w"),
            vouch("R", "Q", "r-q"),
            report("Y", "T", "y-t-bad"),
            vouch("Y", "Z", "y-z"),
        ],
    );
    world.endorsements = vec![endorsement("R", "T", "r-t")];
    world
}

/// ★ Bound 6 (§4.7, §10.6), review reproduction: with a binding row budget and a small `K`,
/// R's report about T adds at most `g_R·K` to `N_T`, leaves every other entry of R's row
/// unchanged, and raises no member's referee weight. The first draft scaled the row by its
/// actual sum, so lowering `P_RT` raised `P_RY`, `g_Y`, and through Y's report `N_T` past
/// `g_R·K`.
#[test]
fn bound_6_an_unfavourable_report_raises_nobody() {
    let parameters = binding_budget_parameters();
    let before_world = binding_budget_world();
    let mut after_world = before_world.clone();
    after_world.atoms.push(report("R", "T", "r-t-bad"));
    let before: AreaGraph<Rational> = build(&before_world, &parameters);
    let after: AreaGraph<Rational> = build(&after_world, &parameters);
    assert!(referral(&after, "R", "T") < referral(&before, "R", "T"));
    for other in ["Y", "W", "Q"] {
        assert_eq!(
            referral(&after, "R", other),
            referral(&before, "R", other),
            "P_R{other} moved"
        );
    }
    let seeds = personal("V");
    for member in before.members() {
        let name = member.id.as_str();
        let (old, new) = (
            referee_weight(&before, &seeds, name),
            referee_weight(&after, &seeds, name),
        );
        assert!(new <= old, "g_{name} rose from {old} to {new}");
    }
    // R was T's path from the viewer, so T's own weight as a referee falls.
    assert!(referee_weight(&after, &seeds, "T") < referee_weight(&before, &seeds, "T"));
    let g_r = referee_weight(&after, &seeds, "R");
    assert!(g_r > Rational::zero());
    let (old, new) = (values(&before, &seeds, "T"), values(&after, &seeds, "T"));
    let added = &new.unfavourable - &old.unfavourable;
    let bound = &g_r * &parameters.set().pair_cap;
    assert!(added <= bound, "ΔN_T = {added} > g_R·K = {bound}");
    // The report is R's only evidence about T, so it is not capped below K: equality.
    assert_eq!(added, bound);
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
