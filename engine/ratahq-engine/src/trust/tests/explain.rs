//! §6 explanation: ordering, evidence by class and polarity, strongest path.

use super::{support::*, worked_vector::worked_vector};
use crate::{
    rational::Rational,
    trust::{
        graph::AreaGraph,
        number::Interval64,
        signal::{EvidenceClass, Polarity},
    },
};

#[test]
fn the_worked_vector_is_explained_by_its_one_referee() {
    let graph: AreaGraph<Rational> = build(&worked_vector(), &parameters());
    let view = graph.view(&personal("A")).unwrap();
    let explanation = view.explain(&id("T"), 10).unwrap().unwrap();
    assert_eq!(explanation.omitted, 0);
    assert_eq!(explanation.referees.len(), 1);
    let referee = &explanation.referees[0];
    assert_eq!(referee.member, id("R"));
    assert_eq!(referee.referee_weight.to_string(), "0.1666");
    // g_R·(r_RT + n_RT) = (1/6)·4.
    assert_eq!(referee.weight.to_string(), "0.6666");
    let breakdown: Vec<(EvidenceClass, Polarity, String)> = referee
        .evidence
        .iter()
        .map(|entry| (entry.class, entry.polarity, entry.amount.to_string()))
        .collect();
    assert_eq!(
        breakdown,
        vec![
            (
                EvidenceClass::ActivityAttested,
                Polarity::Favourable,
                "1.0000".to_owned()
            ),
            (
                EvidenceClass::Vouch,
                Polarity::Favourable,
                "2.0000".to_owned()
            ),
            (
                EvidenceClass::Vouch,
                Polarity::Unfavourable,
                "1.0000".to_owned()
            ),
        ]
    );
    // The walk A → R leaves A at step 1: ρ·(1−ρ)δ·P_AR = (1/2)(1/2)(1/3) = 1/12 = π_R.
    let path = referee.path.as_ref().unwrap();
    assert_eq!(path.members, vec![id("A"), id("R")]);
    assert_eq!(path.mass.to_string(), "0.0833");
    assert!(view.explain(&id("ghost"), 10).unwrap().is_none());

    let graph: AreaGraph<Interval64> = build(&worked_vector(), &parameters());
    let view = graph.view(&personal("A")).unwrap();
    let explanation = view.explain(&id("T"), 10).unwrap().unwrap();
    let path = explanation.referees[0].path.as_ref().unwrap();
    assert_eq!(path.members, vec![id("A"), id("R")]);
}

#[test]
fn referees_are_ordered_by_weight_then_id_and_cut_at_the_requested_count() {
    let world = evidence(
        members(&["V", "B", "C", "D", "T"]),
        vec![
            vouch("V", "B", "v-b"),
            vouch("V", "C", "v-c"),
            vouch("V", "D", "v-d"),
            vouch("V", "D", "v-d-2"),
            vouch("B", "T", "b-t"),
            vouch("C", "T", "c-t"),
            vouch("D", "T", "d-t"),
            vouch("V", "T", "v-t"),
        ],
    );
    let graph: AreaGraph<Rational> = build(&world, &parameters());
    let view = graph.view(&personal("V")).unwrap();
    let explanation = view.explain(&id("T"), 3).unwrap().unwrap();
    let order: Vec<String> = explanation
        .referees
        .iter()
        .map(|referee| referee.member.to_string())
        .collect();
    // V is the seed (g = 1); D is relied on more than B and C, which tie and go by id.
    assert_eq!(order, ["V", "D", "B"]);
    assert_eq!(explanation.omitted, 1);
    assert_eq!(
        explanation.referees[0].path.as_ref().unwrap().members,
        vec![id("V")]
    );
}

#[test]
fn the_strongest_path_is_the_heaviest_walk_not_the_shortest() {
    let mut set = parameter_set();
    set.depth = 3;
    let parameters = set.validate().unwrap();
    let world = |reports: usize| {
        let mut atoms = vec![vouch("V", "U", "v-u")];
        for fact in 0..reports {
            atoms.push(report("V", "U", &format!("v-u-bad-{fact}")));
        }
        for fact in 0..40 {
            atoms.push(vouch("V", "W", &format!("v-w-{fact}")));
            atoms.push(vouch("W", "U", &format!("w-u-{fact}")));
        }
        evidence(members(&["V", "W", "U"]), atoms)
    };
    let path = |reports: usize| {
        let graph: AreaGraph<Rational> = build(&world(reports), &parameters);
        let view = graph.view(&personal("V")).unwrap();
        view.strongest_path(index(&graph, "U")).unwrap().unwrap()
    };
    // V's row: b̂_VU = 1/3 and b̂_VW = 40/42, so Ĥ_V = 9/7 > B = 1 and V's row scales by 7/9
    // (reports do not change b̂). P_VU = (1/3)(1/2)(7/9) = 7/54, P_VW = (10/21)(7/9) = 10/27,
    // P_WU = (40/42)(1/2) = 10/21. Direct walk: ρ·(1−ρ)δ·P_VU = 7/216; via W:
    // ρ·((1−ρ)δ)²·(10/27)(10/21) = 25/1134 < 7/216.
    let direct = path(0);
    assert_eq!(direct.members, vec![id("V"), id("U")]);
    assert_eq!(direct.mass.to_string(), "0.0324");
    // Ten first-hand reports: P_VU = (1/13)(1/2)(7/9), direct 7/936 < 25/1134, so the two-hop
    // walk wins.
    let detour = path(10);
    assert_eq!(detour.members, vec![id("V"), id("W"), id("U")]);
    assert_eq!(detour.mass.to_string(), "0.0220");
}
