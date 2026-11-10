//! §4 construction rules, each tested against the inequality or identity the spec states.

use super::support::*;
use crate::{
    error::TrustError,
    rational::Rational,
    trust::{
        graph::{AreaGraph, EvidenceExclusion},
        number::Interval64,
        parameters::{AreaMapping, ClassTable, DECAY_EXPONENT_CAP, TimeDecay, TrustParameters},
        signal::{
            AreaEvidence, EvidenceAtom, EvidenceClass, JudgementEndorsement, JudgementOutcome,
            JudgementRecord, MemberControl, Polarity,
        },
    },
};

/// Class weights 1, 3/4, 1/2, 1/4, 1/8, so copies of different classes differ.
fn graded() -> TrustParameters {
    let mut set = parameter_set();
    set.class_weights = ClassTable {
        outcome_verified: r(1, 1),
        activity_attested: r(3, 4),
        vouch: r(1, 2),
        hearsay: r(1, 4),
        interaction: r(1, 8),
    };
    set.validate().unwrap()
}

fn exact(evidence: &AreaEvidence, parameters: &TrustParameters) -> AreaGraph<Rational> {
    build(evidence, parameters)
}

fn pair(graph: &AreaGraph<Rational>, source: &str, target: &str) -> (Rational, Rational) {
    graph
        .pair_evidence(index(graph, source), index(graph, target))
        .unwrap()
}

#[test]
fn copies_of_one_fact_by_one_source_collapse_to_the_strongest_copy() {
    let parameters = graded();
    let hearsay = |fact| atom("A", "T", Polarity::Favourable, EvidenceClass::Hearsay, fact);
    let world = evidence(
        members(&["A", "T"]),
        vec![
            hearsay("story"),
            vouch("A", "T", "story"),
            vouch("A", "T", "story"),
            hearsay("story"),
        ],
    );
    let graph = exact(&world, &parameters);
    assert_eq!(pair(&graph, "A", "T"), (r(1, 2), r(0, 1)));
    let items = graph.evidence_about(index(&graph, "T"));
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].class, EvidenceClass::Vouch);
    // A second fact is a second item; the two polarities of one fact are separate facts.
    let mut wider = world.clone();
    wider.atoms.push(vouch("A", "T", "other"));
    wider.atoms.push(report("A", "T", "story"));
    let graph = exact(&wider, &parameters);
    assert_eq!(pair(&graph, "A", "T"), (r(1, 1), r(1, 2)));
}

/// ★ §4.4, §6: ten members relaying one story deliver, together, the weight of one story. No
/// report is shared out at construction (each source keeps its own weight); the last step
/// counts the story once, at its most trusted reporter.
#[test]
fn one_fact_counts_once_across_ten_relaying_sources() {
    let parameters = graded();
    let relays: Vec<String> = (0..10).map(|position| format!("S{position}")).collect();
    let mut names: Vec<&str> = relays.iter().map(String::as_str).collect();
    names.push("T");
    // Every relay is an anchor of one group, so every relay has g = 1.
    let anchors: Vec<(&str, &str, i64)> = relays
        .iter()
        .map(|name| (name.as_str(), "relays", 1))
        .collect();
    let seeds = community(&anchors);
    let hearsay = |source: &str| {
        atom(
            source,
            "T",
            Polarity::Favourable,
            EvidenceClass::Hearsay,
            "story",
        )
    };
    let atoms = relays.iter().map(|source| hearsay(source)).collect();
    let graph = exact(&evidence(members(&names), atoms), &parameters);
    for source in &relays {
        assert_eq!(
            pair(&graph, source, "T").0,
            r(1, 4),
            "{source} keeps its weight"
        );
    }
    let t = values(&graph, &seeds, "T");
    assert_eq!(t.favourable, r(1, 4), "ten relays of one hearsay story");
    assert_eq!(t.contributing_referees, 10);
    assert_eq!(t.distinct_dependencies, 1);

    // Unequal copies: the story counts at its strongest report, a first-hand vouch of 1/2.
    let mut atoms: Vec<EvidenceAtom> = relays[1..].iter().map(|source| hearsay(source)).collect();
    atoms.push(vouch("S0", "T", "story"));
    let graph = exact(&evidence(members(&names), atoms), &parameters);
    assert_eq!(pair(&graph, "S0", "T").0, r(1, 2));
    assert_eq!(pair(&graph, "S1", "T").0, r(1, 4));
    assert_eq!(values(&graph, &seeds, "T").favourable, r(1, 2));
}

#[test]
fn members_of_one_budget_key_share_the_pair_cap() {
    let mut set = parameter_set();
    set.pair_cap = r(2, 1);
    let parameters = set.validate().unwrap();
    let controlled: Vec<String> = (0..5).map(|position| format!("C{position}")).collect();
    let mut population: Vec<_> = controlled
        .iter()
        .map(|name| member(name, "controller", MemberControl::CommonControl))
        .collect();
    population.extend(members(&["X", "T"]));
    let mut atoms = Vec::new();
    for name in controlled.iter().map(String::as_str).chain(["X"]) {
        for fact in 0..3 {
            atoms.push(vouch(name, "T", &format!("{name}-fact-{fact}")));
        }
    }
    let graph = exact(&evidence(population, atoms), &parameters);
    // S = 5·3 = 15 > K = 2: every member of the key is scaled by 2/15.
    for name in &controlled {
        assert_eq!(pair(&graph, name, "T").0, r(2, 5));
    }
    let key_total = Rational::sum(
        &controlled
            .iter()
            .map(|name| pair(&graph, name, "T").0)
            .collect::<Vec<_>>(),
    );
    assert_eq!(key_total, r(2, 1));
    // An independent source is its own key: 3 > K, scaled alone.
    assert_eq!(pair(&graph, "X", "T").0, r(2, 1));
}

#[test]
fn judge_reliability_follows_the_formula_and_moves_only_with_outcomes() {
    let parameters = parameters();
    let reliability = |corroborated: usize, contradicted: usize| {
        let mut world = evidence(members(&["J", "U"]), Vec::new());
        world.judgements = judgements("J", JudgementOutcome::Corroborated, corroborated);
        world.judgements.extend(judgements(
            "J",
            JudgementOutcome::Contradicted,
            contradicted,
        ));
        let graph = exact(&world, &parameters);
        graph.judge_reliability(index(&graph, "J")).unwrap().clone()
    };
    // q = (Wq·q0 + c)/(Wq + c + x) with Wq = 2, q0 = 1/2.
    assert_eq!(reliability(0, 0), r(1, 2));
    assert_eq!(reliability(3, 1), r(2, 3));
    assert_eq!(reliability(0, 2), r(1, 4));
    assert_eq!(reliability(10, 0), r(11, 12));
    for corroborated in 0..6 {
        for contradicted in 0..6 {
            let here = reliability(corroborated, contradicted);
            assert!(reliability(corroborated + 1, contradicted) > here);
            assert!(reliability(corroborated, contradicted + 1) < here);
        }
    }

    // A repeated record is one dependency; an unknown assessor is excluded and counted.
    let mut world = evidence(members(&["J"]), Vec::new());
    world.judgements = vec![
        judgement("J", JudgementOutcome::Corroborated, "case"),
        judgement("J", JudgementOutcome::Corroborated, "case"),
        judgement("ghost", JudgementOutcome::Corroborated, "case"),
    ];
    let graph = exact(&world, &parameters);
    assert_eq!(graph.judge_reliability(0), Some(&r(2, 3)));
    assert_eq!(
        graph
            .exclusions()
            .judgements
            .get(&EvidenceExclusion::UnknownMember),
        Some(&1)
    );
    // One dependency both corroborated and contradicted counts for neither outcome and is
    // counted as excluded; it does not fail the area (a single pair must not be a lever to
    // deny every opinion in it).
    world
        .judgements
        .push(judgement("J", JudgementOutcome::Contradicted, "case"));
    world
        .judgements
        .push(judgement("J", JudgementOutcome::Corroborated, "other-case"));
    let graph = exact(&world, &parameters);
    // Only `other-case` counts: q = (1 + 1)/(2 + 1).
    assert_eq!(graph.judge_reliability(0), Some(&r(2, 3)));
    assert_eq!(
        graph
            .exclusions()
            .judgements
            .get(&EvidenceExclusion::ContradictoryJudgement),
        Some(&3)
    );

    // A record counts only for its own area: no mapping factor carries judgement across.
    let mut set = parameter_set();
    set.area_mapping = vec![AreaMapping {
        from: area("area-b"),
        to: area(AREA),
        factor: r(1, 1),
    }];
    let mapped = set.validate().unwrap();
    let mut world = evidence(members(&["J"]), Vec::new());
    world.judgements = vec![
        JudgementRecord {
            area: area("area-b"),
            ..judgement("J", JudgementOutcome::Corroborated, "elsewhere")
        },
        judgement("J", JudgementOutcome::Contradicted, "here"),
    ];
    let graph = exact(&world, &mapped);
    assert_eq!(graph.judge_reliability(0), Some(&r(1, 3)));
    assert_eq!(
        graph
            .exclusions()
            .judgements
            .get(&EvidenceExclusion::OtherArea),
        Some(&1)
    );
    let graph = AreaGraph::<Rational>::build(&world, &area("area-b"), 1_000, &mapped).unwrap();
    assert_eq!(graph.judge_reliability(0), Some(&r(2, 3)));
}

fn referral_world() -> AreaEvidence {
    let mut world = evidence(
        members(&["S", "U", "V", "W", "O"]),
        vec![
            vouch("S", "U", "s-u"),
            vouch("S", "V", "s-v"),
            vouch("V", "W", "v-w"),
            vouch("O", "U", "o-u"),
        ],
    );
    world.endorsements = vec![endorsement("W", "U", "w-u")];
    world
}

fn all_rows(graph: &AreaGraph<Rational>) -> Vec<(usize, usize, Rational)> {
    (0..graph.members().len())
        .flat_map(|source| {
            let (targets, weights) = graph.chain().row(source);
            targets
                .iter()
                .zip(weights)
                .map(move |(target, weight)| (source, *target, weight.clone()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// ★ §4.6: relayed and passive evidence never creates or strengthens a referral edge, however
/// much of it there is and whoever gives it.
#[test]
fn referral_is_built_only_from_first_hand_evidence_and_endorsements() {
    let parameters = parameters();
    let base = exact(&referral_world(), &parameters);
    let before = referral(&base, "S", "U");
    assert_eq!(before, r(1, 6), "b = 1/(1+2) = 1/3, q0 = 1/2");
    for amount in [1, 10, 100] {
        let mut world = referral_world();
        for fact in 0..amount {
            for class in [EvidenceClass::Hearsay, EvidenceClass::Interaction] {
                for polarity in [Polarity::Favourable, Polarity::Unfavourable] {
                    world
                        .atoms
                        .push(atom("S", "U", polarity, class, &format!("relay-{fact}")));
                    world.atoms.push(atom("S", "U", polarity, class, "s-u"));
                    world.atoms.push(atom("O", "U", polarity, class, "s-u"));
                }
            }
        }
        let graph = exact(&world, &parameters);
        assert_eq!(all_rows(&graph), all_rows(&base), "{amount} relayed facts");
        // The relayed evidence still counts as functional evidence about U.
        assert!(pair(&graph, "S", "U").0 > pair(&base, "S", "U").0);
    }
    // An endorsement alone creates a referral edge: b = 1/(1+2), q0 = 1/2.
    assert_eq!(referral(&base, "W", "U"), r(1, 6));
}

#[test]
fn unfavourable_first_hand_evidence_lowers_only_the_reporters_own_edge() {
    let parameters = parameters();
    let base = exact(&referral_world(), &parameters);
    let mut world = referral_world();
    world.atoms.push(report("S", "U", "s-u-bad"));
    let graph = exact(&world, &parameters);
    // b = 1/(1+1+2) = 1/4: lowered from 1/3.
    assert_eq!(referral(&graph, "S", "U"), r(1, 8));
    assert!(referral(&graph, "S", "U") < referral(&base, "S", "U"));
    let (s, u) = (index(&graph, "S"), index(&graph, "U"));
    let unchanged = |rows: Vec<(usize, usize, Rational)>| {
        rows.into_iter()
            .filter(|(source, target, _)| (*source, *target) != (s, u))
            .collect::<Vec<_>>()
    };
    assert_eq!(unchanged(all_rows(&graph)), unchanged(all_rows(&base)));
    // Unfavourable evidence alone builds no edge.
    let mut world = referral_world();
    world.atoms.push(report("V", "U", "v-u-bad"));
    assert_eq!(referral(&exact(&world, &parameters), "V", "U"), r(0, 1));
}

/// ★ Review reproduction (§4.6): a referral row is built from the source's own first-hand
/// evidence only. H vouches for X and reports X under `h-x-bad`: `b_HX = 1/(1+1+2)`,
/// `P_HX = 1/8`, whatever number of other members repeat the report under the same
/// dependency (the first draft's split gave 11/68 for 10 copies and 101/608 for 100).
#[test]
fn copies_by_other_members_do_not_change_a_referral_row() {
    let parameters = parameters();
    for copies in [0_usize, 1, 10, 100] {
        let names: Vec<String> = (0..copies).map(|position| format!("F{position}")).collect();
        let mut population = members(&["H", "X"]);
        population.extend(names.iter().map(|name| independent(name)));
        let mut atoms = vec![vouch("H", "X", "h-x"), report("H", "X", "h-x-bad")];
        atoms.extend(names.iter().map(|name| report(name, "X", "h-x-bad")));
        let graph = exact(&evidence(population, atoms), &parameters);
        assert_eq!(referral(&graph, "H", "X"), r(1, 8), "{copies} copies");
        assert_eq!(
            pair(&graph, "H", "X"),
            (r(1, 1), r(1, 1)),
            "{copies} copies"
        );
    }
}

#[test]
fn rows_of_one_budget_key_together_stay_within_its_budget() {
    let mut set = parameter_set();
    set.budgets.common_control = r(1, 3);
    let parameters = set.validate().unwrap();
    let referees: Vec<String> = (0..6).map(|position| format!("R{position}")).collect();
    for accounts in [1_usize, 3, 8] {
        let controlled: Vec<String> = (0..accounts)
            .map(|position| format!("C{position}"))
            .collect();
        let mut population: Vec<_> = controlled
            .iter()
            .map(|name| member(name, "controller", MemberControl::CommonControl))
            .collect();
        population.extend(referees.iter().map(|name| independent(name)));
        let mut atoms = Vec::new();
        for source in &controlled {
            for referee in &referees {
                for fact in 0..4 {
                    atoms.push(vouch(
                        source,
                        referee,
                        &format!("{source}-{referee}-{fact}"),
                    ));
                }
            }
        }
        let graph = exact(&evidence(population, atoms), &parameters);
        let total = Rational::sum(
            &controlled
                .iter()
                .map(|name| graph.row_sum(index(&graph, name)).unwrap())
                .collect::<Vec<_>>(),
        );
        // b̂ = b = 4/(4+2) = 2/3 per entry, so Ĥ ≥ 4 > B and the key's rows sum to
        // B·Σω/Σb̂ = B·q0 = 1/6: scaled down, never up, and at most B.
        assert_eq!(total, r(1, 6), "{accounts} accounts");
        assert!(total <= r(1, 3));
        for source in &controlled {
            for referee in &referees {
                let weight = referral(&graph, source, referee);
                // ω = (4/(4+2))·(1/2) = 1/3 before scaling.
                assert!(weight <= r(1, 3));
            }
        }
    }
}

#[test]
fn self_evidence_and_unknown_control_are_excluded_and_counted() {
    let parameters = parameters();
    let mut world = evidence(
        vec![
            member("P1", "person", MemberControl::CommonControl),
            member("P2", "person", MemberControl::CommonControl),
            member("Q", "unknown-q", MemberControl::Unknown),
            independent("A"),
            independent("T"),
        ],
        vec![
            vouch("P1", "P2", "self-1"),
            vouch("P2", "P1", "self-2"),
            vouch("Q", "T", "q-t"),
            vouch("A", "Q", "a-q"),
            vouch("ghost", "T", "ghost-t"),
            vouch("A", "ghost", "a-ghost"),
            EvidenceAtom {
                observed_at: 5_000,
                ..vouch("A", "T", "future")
            },
            vouch("A", "T", "a-t"),
        ],
    );
    world.endorsements = vec![
        endorsement("A", "Q", "trust-q"),
        endorsement("Q", "A", "q-trusts"),
        endorsement("P1", "P2", "self"),
    ];
    let graph = exact(&world, &parameters);
    let atoms = &graph.exclusions().atoms;
    assert_eq!(atoms.get(&EvidenceExclusion::SelfEvidence), Some(&2));
    assert_eq!(
        atoms.get(&EvidenceExclusion::UnknownControlSource),
        Some(&1)
    );
    assert_eq!(atoms.get(&EvidenceExclusion::UnknownMember), Some(&2));
    assert_eq!(atoms.get(&EvidenceExclusion::FutureObservation), Some(&1));
    let endorsements = &graph.exclusions().endorsements;
    assert_eq!(
        endorsements.get(&EvidenceExclusion::UnknownControlReferee),
        Some(&1)
    );
    assert_eq!(
        endorsements.get(&EvidenceExclusion::UnknownControlSource),
        Some(&1)
    );
    assert_eq!(endorsements.get(&EvidenceExclusion::SelfEvidence), Some(&1));
    // A member of unknown control is a target (A's evidence about Q counts) but never a
    // referee: no referral edge reaches it.
    assert_eq!(pair(&graph, "A", "Q"), (r(1, 1), r(0, 1)));
    assert_eq!(referral(&graph, "A", "Q"), r(0, 1));
    assert_eq!(pair(&graph, "A", "T"), (r(1, 1), r(0, 1)));
    assert_eq!(graph.evidence_about(index(&graph, "P1")).len(), 0);
}

#[test]
fn time_decay_counts_whole_buckets_per_class() {
    let mut set = parameter_set();
    set.time_decay.vouch = TimeDecay::Retention {
        retention: r(1, 2),
        bucket_seconds: 100,
    };
    let parameters = set.validate().unwrap();
    let aged = |age: u64, class: EvidenceClass| {
        let atom = EvidenceAtom {
            observed_at: 1_000 - age,
            ..atom("A", "T", Polarity::Favourable, class, "fact")
        };
        let graph = exact(&evidence(members(&["A", "T"]), vec![atom]), &parameters);
        pair(&graph, "A", "T").0
    };
    // now = 1000; retention^floor(age/100).
    assert_eq!(aged(0, EvidenceClass::Vouch), r(1, 1));
    assert_eq!(aged(99, EvidenceClass::Vouch), r(1, 1));
    assert_eq!(aged(100, EvidenceClass::Vouch), r(1, 2));
    assert_eq!(aged(199, EvidenceClass::Vouch), r(1, 2));
    assert_eq!(aged(250, EvidenceClass::Vouch), r(1, 4));
    assert_eq!(aged(1_000, EvidenceClass::Vouch), r(1, 1024));
    // Decay is per class: outcome-verified has none here.
    assert_eq!(aged(1_000, EvidenceClass::OutcomeVerified), r(1, 1));

    let mut set = parameter_set();
    set.endorsement_decay = TimeDecay::Retention {
        retention: r(1, 3),
        bucket_seconds: 10,
    };
    let parameters = set.validate().unwrap();
    let mut world = evidence(members(&["A", "U"]), Vec::new());
    world.endorsements = vec![JudgementEndorsement {
        observed_at: 980,
        ..endorsement("A", "U", "endorse")
    }];
    let graph = exact(&world, &parameters);
    // e = (1/3)^2 = 1/9; b = (1/9)/(1/9 + 2) = 1/19; ω = b·q0 = 1/38.
    assert_eq!(referral(&graph, "A", "U"), r(1, 38));
}

/// §3: an age beyond the decay exponent cap counts as the cap, in both number systems.
#[test]
fn decay_exponents_beyond_the_cap_count_as_the_cap() {
    let mut set = parameter_set();
    set.time_decay.vouch = TimeDecay::Retention {
        retention: r(1, 2),
        bucket_seconds: 1,
    };
    let parameters = set.validate().unwrap();
    let now = 10_u64.pow(12);
    let world = |age: u64| {
        evidence(
            members(&["A", "T"]),
            vec![EvidenceAtom {
                observed_at: now - age,
                ..vouch("A", "T", "fact")
            }],
        )
    };
    let exact = |age: u64| {
        let graph = AreaGraph::<Rational>::build(&world(age), &area(AREA), now, &parameters);
        let graph = graph.unwrap();
        pair(&graph, "A", "T").0
    };
    let interval = |age: u64| {
        let graph = AreaGraph::<Interval64>::build(&world(age), &area(AREA), now, &parameters);
        let graph = graph.unwrap();
        graph.pair_evidence(0, 1).unwrap().0
    };
    let at_cap = exact(DECAY_EXPONENT_CAP);
    assert_eq!(
        at_cap,
        Rational::dyadic(num_bigint::BigUint::from(1_u8), DECAY_EXPONENT_CAP)
    );
    assert_eq!(exact(DECAY_EXPONENT_CAP + 1), at_cap);
    assert_eq!(exact(now), at_cap);
    assert!(exact(DECAY_EXPONENT_CAP - 1) > at_cap);
    assert!(interval(DECAY_EXPONENT_CAP).contains(&at_cap));
    assert_eq!(interval(now), interval(DECAY_EXPONENT_CAP));
}

#[test]
fn area_mapping_weighs_other_areas_and_an_unmapped_area_contributes_nothing() {
    let mut set = parameter_set();
    set.area_mapping = vec![AreaMapping {
        from: area("area-b"),
        to: area(AREA),
        factor: r(1, 2),
    }];
    let parameters = set.validate().unwrap();
    let in_area = |name: &str| EvidenceAtom {
        area: area(name),
        ..vouch("A", "T", name)
    };
    let world = evidence(
        members(&["A", "T"]),
        vec![in_area(AREA), in_area("area-b"), in_area("area-x")],
    );
    let graph = exact(&world, &parameters);
    assert_eq!(pair(&graph, "A", "T").0, r(3, 2));
    assert_eq!(
        graph
            .exclusions()
            .atoms
            .get(&EvidenceExclusion::UnmappedArea),
        Some(&1)
    );
    // The mapping is directional: evaluating area-b, evidence given in area-c is unmapped.
    let graph = AreaGraph::<Rational>::build(&world, &area("area-b"), 1_000, &parameters).unwrap();
    assert_eq!(pair(&graph, "A", "T").0, r(1, 1));
    assert_eq!(
        graph
            .exclusions()
            .atoms
            .get(&EvidenceExclusion::UnmappedArea),
        Some(&2)
    );
}

#[test]
fn inconsistent_populations_are_refused() {
    let parameters = parameters();
    for population in [
        vec![independent("A"), independent("A")],
        vec![
            member("A", "key", MemberControl::CommonControl),
            member("B", "key", MemberControl::Provisional),
        ],
    ] {
        assert!(matches!(
            AreaGraph::<Rational>::build(
                &evidence(population, Vec::new()),
                &area(AREA),
                0,
                &parameters
            ),
            Err(TrustError::TrustInput { .. })
        ));
    }
}
