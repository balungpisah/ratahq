//! §6 last step: both polarities, publication, bands and typed abstentions.

use super::support::*;
use crate::{
    rational::Rational,
    trust::{
        graph::AreaGraph,
        number::{Interval64, Rounding},
        opinion::{Abstention, Band, Decimal, OpinionValues},
        request::{AreaRequest, Arithmetic, assess},
        signal::{AreaEvidence, ViewSeeds},
    },
};

/// Viewer V relies on R1 and R2; R1 speaks about T and X, R2 about Y.
fn last_step_world() -> AreaEvidence {
    evidence(
        members(&["V", "R1", "R2", "T", "X", "Y"]),
        vec![
            vouch("V", "R1", "v-r1"),
            vouch("V", "R2", "v-r2"),
            vouch("R1", "T", "r1-t"),
            vouch("R1", "X", "r1-x"),
            vouch("R2", "Y", "r2-y"),
            vouch("T", "X", "t-x"),
        ],
    )
}

fn every_opinion(evidence: &AreaEvidence) -> Vec<(String, OpinionValues<Rational>)> {
    let graph: AreaGraph<Rational> = build(evidence, &parameters());
    let view = graph.view(&personal("V")).unwrap();
    graph
        .members()
        .iter()
        .enumerate()
        .map(|(position, member)| {
            (
                member.id.to_string(),
                view.opinion_values(position).unwrap(),
            )
        })
        .collect()
}

/// §6 and attack bound 6: unfavourable evidence counts at the last step only. A report about T
/// lowers E_T and raises N_T by at most g_reporter·K, and no other member's opinion moves.
#[test]
fn unfavourable_evidence_moves_only_its_targets_opinion() {
    let before = every_opinion(&last_step_world());
    let mut world = last_step_world();
    world.atoms.push(report("R2", "T", "r2-t-bad"));
    world.atoms.push(report("R2", "T", "r2-t-worse"));
    let after = every_opinion(&world);
    let graph: AreaGraph<Rational> = build(&world, &parameters());
    let reporter = referee_weight(&graph, &personal("V"), "R2");
    for ((name, old), (_, new)) in before.iter().zip(&after) {
        if name == "T" {
            assert!(new.expected < old.expected);
            assert!(new.unfavourable > old.unfavourable);
            assert_eq!(new.favourable, old.favourable);
            let pair_cap = parameters().set().pair_cap.clone();
            assert!(&new.unfavourable - &old.unfavourable <= &reporter * &pair_cap);
            // Two unit reports under distinct dependencies: ΔN = 2·g_R2 exactly.
            assert_eq!(&new.unfavourable - &old.unfavourable, &reporter * &r(2, 1));
        } else {
            assert_eq!(new, old, "{name}'s opinion moved");
        }
    }
}

/// ★ Review reproduction (§4.7): with a binding row budget, R's report about T moves no
/// opinion but T's. In the first draft lowering `P_RT` raised R's other entries, so Z, whom
/// only Y (reached through R) speaks about, gained favourable evidence (0.0208 → 0.0265 in
/// the review's world).
#[test]
fn a_report_under_a_binding_budget_moves_no_other_members_opinion() {
    let mut set = parameter_set();
    set.depth = 3;
    set.pair_cap = r(1, 1);
    set.budgets.independent = r(1, 4);
    let parameters = set.validate().unwrap();
    let mut world = evidence(
        members(&["V", "R", "T", "Y", "W", "Z"]),
        vec![
            vouch("V", "R", "v-r"),
            vouch("R", "T", "r-t"),
            vouch("R", "Y", "r-y"),
            vouch("R", "W", "r-w"),
            vouch("Y", "Z", "y-z"),
        ],
    );
    world.endorsements = vec![endorsement("V", "Y", "v-y")];
    let opinions = |world: &AreaEvidence| {
        let graph: AreaGraph<Rational> = build(world, &parameters);
        let view = graph.view(&personal("V")).unwrap();
        graph
            .members()
            .iter()
            .enumerate()
            .map(|(position, member)| {
                (
                    member.id.to_string(),
                    view.opinion_values(position).unwrap(),
                )
            })
            .collect::<Vec<_>>()
    };
    let before = opinions(&world);
    world.atoms.push(report("R", "T", "r-t-bad"));
    let after = opinions(&world);
    for ((name, old), (_, new)) in before.iter().zip(&after) {
        if name == "T" {
            assert!(new.unfavourable > old.unfavourable);
        } else {
            assert_eq!(new, old, "{name}'s opinion moved");
        }
    }
    let z = &before.iter().find(|(name, _)| name == "Z").unwrap().1;
    assert!(z.favourable > Rational::zero(), "Z is spoken about");
}

#[test]
fn published_decimals_round_toward_less_trust_and_bands_follow_the_thresholds() {
    let thresholds = parameters().set().bands.clone();
    for (evidence, band) in [
        (r(0, 1), Band::None),
        (r(49, 100), Band::None),
        (r(1, 2), Band::Weak),
        (r(199, 100), Band::Weak),
        (r(2, 1), Band::Moderate),
        (r(8, 1), Band::Strong),
        (r(100, 1), Band::Strong),
    ] {
        assert_eq!(Band::of(&evidence, &thresholds), band, "{evidence}");
    }
    let third = r(1, 3);
    assert_eq!(Decimal::of(&third, 4, Rounding::Down).to_string(), "0.3333");
    assert_eq!(Decimal::of(&third, 4, Rounding::Up).to_string(), "0.3334");
    assert_eq!(
        Decimal::of(&r(1203, 100), 4, Rounding::Down).to_string(),
        "12.0300"
    );
    assert_eq!(
        Decimal::of(&r(-1, 3), 2, Rounding::Down).to_string(),
        "-0.34"
    );
    assert_eq!(
        Decimal::of(&r(0, 1), 9, Rounding::Up).to_string(),
        "0.000000000"
    );
    assert_eq!(
        serde_json::to_string(&Decimal::of(&r(1, 2), 3, Rounding::Down)).unwrap(),
        "\"0.500\""
    );
}

fn request(evidence: AreaEvidence, view: ViewSeeds, targets: &[&str]) -> AreaRequest {
    AreaRequest {
        area: area(AREA),
        now: 1_000,
        parameters: parameter_set(),
        evidence,
        view,
        targets: targets.iter().map(|name| id(name)).collect(),
    }
}

/// Every abstention is reachable, reported by name, and never printed as a value.
#[test]
fn every_abstention_is_reachable_and_withholds_values() {
    let mut world = last_step_world();
    world.members.extend(members(&["Isolated", "Z", "Silent"]));
    world.atoms.push(vouch("Isolated", "Z", "isolated-z"));
    let base = request(world, personal("V"), &["T", "Z", "Nobody", "Silent"]);
    let assessed = assess::<Interval64>(&base, Arithmetic::Interval64, None).unwrap();
    let reasons: Vec<Vec<Abstention>> = assessed
        .opinions
        .iter()
        .map(|opinion| opinion.abstentions.clone())
        .collect();
    assert_eq!(
        reasons,
        vec![
            vec![],
            vec![Abstention::NoReachableReferee],
            vec![Abstention::TargetUnknown],
            vec![Abstention::NoEvidence],
        ]
    );
    assert!(assessed.opinions[0].values.is_some());
    assert!(assessed.opinions[1].values.is_none());
    assert!(assessed.opinions[2].values.is_none());
    assert!(assessed.opinions[3].values.is_none());

    let mut floor = base.clone();
    floor.parameters.publication_floor = r(1, 1);
    let assessed = assess::<Interval64>(&floor, Arithmetic::Interval64, None).unwrap();
    assert_eq!(
        assessed.opinions[0].abstentions,
        vec![Abstention::InsufficientEvidence]
    );
    assert_eq!(
        assessed.opinions[1].abstentions,
        vec![
            Abstention::InsufficientEvidence,
            Abstention::NoReachableReferee
        ]
    );
    assert_eq!(
        assessed.opinions[3].abstentions,
        vec![Abstention::NoEvidence, Abstention::InsufficientEvidence]
    );
    assert!(assessed.opinions[0].values.is_none());

    let mut ceiling = base.clone();
    ceiling.parameters.ceilings.members = 3;
    let assessed = assess::<Interval64>(&ceiling, Arithmetic::Interval64, None).unwrap();
    assert!(assessed.exclusions.is_none());
    for opinion in &assessed.opinions {
        assert_eq!(
            opinion.abstentions,
            vec![Abstention::ResourceBudgetExceeded]
        );
        assert!(opinion.values.is_none());
    }

    // One series term per point cannot decide the quantile: L alone is withheld.
    let mut starved = base.clone();
    starved.parameters.quantile_series_terms = 1;
    let assessed = assess::<Interval64>(&starved, Arithmetic::Interval64, None).unwrap();
    let opinion = &assessed.opinions[0];
    assert_eq!(opinion.abstentions, vec![Abstention::ArithmeticUnavailable]);
    let values = opinion.values.as_ref().unwrap();
    assert!(values.lower_bound.is_none());
    let rendered = serde_json::to_value(opinion).unwrap();
    assert!(rendered["values"]["expected"].is_string());
    assert!(rendered["values"]["lower_bound"].is_null());

    // An abstaining opinion renders no number at all.
    let rendered = serde_json::to_value(&assessed.opinions[1]).unwrap();
    assert!(rendered["values"].is_null());
    assert_eq!(rendered["abstentions"][0], "no-reachable-referee");
    let rendered = serde_json::to_value(&assessed.opinions[3]).unwrap();
    assert_eq!(rendered["abstentions"][0], "no-evidence");
}

/// §6: an abstention that withholds the values also withholds the explanation's numbers. T
/// has two weighted referees, but under a publication floor its explanation names only the
/// abstention, so neither `g` nor any amount can be used to rebuild R or N.
#[test]
fn an_explanation_withholds_every_number_its_opinion_withholds() {
    let mut withheld = request(last_step_world(), personal("V"), &["T", "X"]);
    withheld.parameters.publication_floor = r(100, 1);
    for (arithmetic, assessed) in [
        (
            "interval64",
            assess::<Interval64>(&withheld, Arithmetic::Interval64, Some(10)).unwrap(),
        ),
        (
            "exact",
            assess::<Rational>(&withheld, Arithmetic::Exact, Some(10)).unwrap(),
        ),
    ] {
        let explanations = assessed.explanations.unwrap();
        for (opinion, explanation) in assessed.opinions.iter().zip(&explanations) {
            assert!(opinion.values.is_none());
            let explanation = explanation.as_ref().unwrap();
            assert_eq!(explanation.withheld_because, opinion.abstentions);
            assert!(explanation.referees.is_empty(), "{arithmetic}");
            assert_eq!(explanation.omitted, 0);
            let rendered = serde_json::to_string(explanation).unwrap();
            assert!(
                !rendered.chars().any(|c| c.is_ascii_digit() && c != '0'),
                "{arithmetic}: {rendered}"
            );
        }
    }
    // Published, the same targets are explained with their referees and no withholding field.
    let published = request(last_step_world(), personal("V"), &["T", "X"]);
    let assessed = assess::<Interval64>(&published, Arithmetic::Interval64, Some(10)).unwrap();
    let explanation = assessed.explanations.unwrap()[1].clone().unwrap();
    assert_eq!(explanation.referees.len(), 2, "R1 and T speak about X");
    let rendered = serde_json::to_value(&explanation).unwrap();
    assert!(rendered.get("withheld_because").is_none());
}

#[test]
fn the_lower_bound_never_exceeds_the_expectation_and_tightens_with_evidence() {
    let parameters = parameters();
    let mut previous: Option<Rational> = None;
    for facts in [1, 4, 16, 64] {
        let atoms = (0..facts)
            .map(|fact| vouch("V", "T", &format!("fact-{fact}")))
            .collect();
        let graph: AreaGraph<Rational> = build(&evidence(members(&["V", "T"]), atoms), &parameters);
        let opinion = graph
            .view(&personal("V"))
            .unwrap()
            .opinion(&id("T"))
            .unwrap();
        let values = opinion.values.unwrap();
        let lower = values.lower_bound.unwrap().value().clone();
        assert!(&lower <= values.expected.value());
        if let Some(previous) = &previous {
            assert!(&lower > previous, "{facts} facts");
        }
        previous = Some(lower);
    }
}
