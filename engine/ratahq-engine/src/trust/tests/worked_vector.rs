//! Spec §9 end to end: from atoms and judgement records to the published opinion.

use super::support::*;
use crate::{
    beta::{BetaLimits, regularized_incomplete_beta_bounds},
    rational::Rational,
    trust::{
        graph::AreaGraph,
        number::{Interval64, Scalar},
        opinion::lower_bound_bracket,
        signal::{AreaEvidence, EvidenceClass, JudgementOutcome, Polarity},
    },
};

/// Members A (viewer), R, T. A gives R two favourable first-hand facts (`r_AR = 2`); R gives T
/// three favourable and one unfavourable (`r_RT = 3`, `n_RT = 1`). R has 3 corroborated and 1
/// contradicted judgement records.
pub fn worked_vector() -> AreaEvidence {
    let mut evidence = evidence(
        members(&["A", "R", "T"]),
        vec![
            vouch("A", "R", "a-r-1"),
            atom(
                "A",
                "R",
                Polarity::Favourable,
                EvidenceClass::OutcomeVerified,
                "a-r-2",
            ),
            vouch("R", "T", "r-t-1"),
            vouch("R", "T", "r-t-2"),
            atom(
                "R",
                "T",
                Polarity::Favourable,
                EvidenceClass::ActivityAttested,
                "r-t-3",
            ),
            report("R", "T", "r-t-4"),
        ],
    );
    evidence.judgements = judgements("R", JudgementOutcome::Corroborated, 3);
    evidence
        .judgements
        .extend(judgements("R", JudgementOutcome::Contradicted, 1));
    evidence
}

#[test]
fn the_worked_vector_is_reproduced_exactly_from_atoms() {
    let parameters = parameters();
    let graph: AreaGraph<Rational> = build(&worked_vector(), &parameters);
    let (a, rr, t) = (index(&graph, "A"), index(&graph, "R"), index(&graph, "T"));
    assert_eq!(graph.pair_evidence(a, rr).unwrap(), (r(2, 1), r(0, 1)));
    assert_eq!(graph.pair_evidence(rr, t).unwrap(), (r(3, 1), r(1, 1)));
    assert_eq!(graph.judge_reliability(rr), Some(&r(2, 3)));
    assert_eq!(graph.judge_reliability(t), Some(&r(1, 2)));
    // b_AR = 2/(2+0+2) = 1/2, ω_AR = b_AR·q_R = 1/3 = P_AR (row budget 1 does not bind).
    assert_eq!(referral(&graph, "A", "R"), r(1, 3));
    // b_RT = 3/(3+1+2) = 1/2, ω_RT = b_RT·q_T = 1/4.
    assert_eq!(referral(&graph, "R", "T"), r(1, 4));

    let seeds = personal("A");
    let view = graph.view(&seeds).unwrap();
    assert_eq!(view.referee_weight(a), Some(&r(1, 1)));
    assert_eq!(view.referee_weight(rr), Some(&r(1, 6)));
    let values = view.opinion_values(t).unwrap();
    assert_eq!(values.favourable, r(1, 2));
    assert_eq!(values.unfavourable, r(1, 6));
    assert_eq!(values.alpha, r(3, 2));
    assert_eq!(values.beta, r(7, 6));
    assert_eq!(values.expected, r(9, 16));
    assert_eq!(values.evidence, r(2, 3));
    assert_eq!(values.uncertainty, r(3, 4));
    assert_eq!(values.contributing_referees, 1);
    assert_eq!(values.distinct_dependencies, 4);

    let opinion = view.opinion(&id("T")).unwrap();
    assert!(opinion.abstentions.is_empty(), "{:?}", opinion.abstentions);
    let published = opinion.values.unwrap();
    assert_eq!(published.expected.to_string(), "0.5625");
    assert_eq!(published.evidence.to_string(), "0.6666");
    assert_eq!(published.uncertainty.to_string(), "0.7500");
    assert_eq!(published.favourable.to_string(), "0.5000");
    assert_eq!(published.unfavourable.to_string(), "0.1667");

    // L is a certified lower bound of the 1/20-quantile of Beta(3/2, 7/6), within two grid
    // steps of the true quantile: I_L ≤ 1/20 ≤ I_{L + 2·10^-4}, checked independently.
    let lower = published.lower_bound.unwrap();
    let limits = BetaLimits::default();
    let at =
        |x: &Rational| regularized_incomplete_beta_bounds(&r(3, 2), &r(7, 6), x, &limits).unwrap();
    assert!(at(lower.value()).1 <= r(1, 20));
    assert!(at(&(lower.value() + &r(2, 10_000))).0 >= r(1, 20));
}

#[test]
fn the_production_system_encloses_the_worked_vector() {
    let parameters = parameters();
    let graph: AreaGraph<Interval64> = build(&worked_vector(), &parameters);
    let seeds = personal("A");
    assert!(referee_weight(&graph, &seeds, "R").contains(&r(1, 6)));
    let values = values(&graph, &seeds, "T");
    for (enclosure, exact) in [
        (&values.favourable, r(1, 2)),
        (&values.unfavourable, r(1, 6)),
        (&values.expected, r(9, 16)),
        (&values.evidence, r(2, 3)),
        (&values.uncertainty, r(3, 4)),
    ] {
        assert!(enclosure.contains(&exact), "{enclosure:?} misses {exact}");
    }
    // 9/16 and 3/4 are on the grid; the enclosures straddle them, so the production decimals
    // are one grid step off, each in the direction that claims less trust.
    let opinion = graph.view(&seeds).unwrap().opinion(&id("T")).unwrap();
    let published = opinion.values.unwrap();
    assert_eq!(published.expected.to_string(), "0.5624");
    assert_eq!(published.uncertainty.to_string(), "0.7501");

    let exact_graph: AreaGraph<Rational> = build(&worked_vector(), &parameters);
    let exact = super::support::values(&exact_graph, &seeds, "T");
    let exact_bracket = lower_bound_bracket(&exact, &parameters).unwrap().unwrap();
    let interval_bracket = lower_bound_bracket(&values, &parameters).unwrap().unwrap();
    assert!(interval_bracket.0 <= exact_bracket.1);
    assert!(exact.alpha.lower_bound() >= values.alpha.lower_bound());
}
