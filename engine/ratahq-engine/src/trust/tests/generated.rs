//! Generated small areas: the production system encloses the exact one (§7), and the result
//! does not depend on input order.

use super::support::*;
use crate::{
    domain::SubjectId,
    rational::Rational,
    trust::{
        graph::AreaGraph,
        number::Interval64,
        opinion::{Decimal, OpinionValues, lower_bound_bracket},
        parameters::{AreaMapping, ClassTable, TimeDecay, TrustParameterSet},
        request::{AreaRequest, Arithmetic, assess},
        signal::{
            AreaEvidence, EvidenceAtom, EvidenceClass, JudgementEndorsement, JudgementOutcome,
            JudgementRecord, Member, MemberControl, Polarity, ViewSeeds,
        },
    },
};

const NAMES: [&str; 9] = ["m0", "m1", "m2", "m3", "m4", "m5", "m6", "m7", "m8"];

fn generated_parameters(generator: &mut Generator) -> TrustParameterSet {
    let mut set = parameter_set();
    set.restart = generator.pick(&[r(1, 5), r(1, 4), r(1, 2)]);
    set.decay = generator.pick(&[r(1, 1), r(9, 10)]);
    set.depth = 1 + generator.below(3) as u32;
    set.prior_weight = generator.pick(&[r(1, 1), r(2, 1), r(5, 2)]);
    set.base_rate = generator.pick(&[r(1, 2), r(1, 3)]);
    set.judge_prior = generator.pick(&[r(1, 2), r(2, 5)]);
    set.judge_prior_weight = generator.pick(&[r(1, 1), r(2, 1)]);
    if generator.below(2) == 0 {
        set.class_weights = ClassTable {
            outcome_verified: r(1, 1),
            activity_attested: r(3, 4),
            vouch: r(1, 2),
            hearsay: r(1, 4),
            interaction: r(1, 8),
        };
    }
    if generator.below(2) == 0 {
        set.time_decay.vouch = TimeDecay::Retention {
            retention: r(9, 10),
            bucket_seconds: 100,
        };
        set.endorsement_decay = TimeDecay::Retention {
            retention: r(4, 5),
            bucket_seconds: 250,
        };
    }
    set.endorsement_weight = generator.pick(&[r(1, 1), r(1, 2)]);
    set.area_mapping = vec![AreaMapping {
        from: area("area-b"),
        to: area(AREA),
        factor: r(1, 2),
    }];
    set.pair_cap = generator.pick(&[r(3, 2), r(2, 1), r(1_000, 1)]);
    set.budgets.independent = generator.pick(&[r(1, 1), r(1, 2)]);
    set.budgets.common_control = generator.pick(&[r(1, 1), r(1, 3)]);
    set.anchor_quorum = 1 + generator.below(2);
    set.decimal_places = generator.pick(&[2, 4, 6, 9]);
    set.lower_tail = generator.pick(&[r(1, 20), r(1, 10)]);
    set
}

fn generated_member(generator: &mut Generator, name: &str) -> Member {
    match generator.below(20) {
        0..=13 => independent(name),
        14..=16 => member(name, "shared", MemberControl::CommonControl),
        17..=18 => member(name, name, MemberControl::Provisional),
        _ => member(name, name, MemberControl::Unknown),
    }
}

/// Members that only ever copy other members' reports: nobody vouches for or endorses them, so
/// in most views they have `g = 0`.
const COPIERS: [&str; 3] = ["z0", "z1", "z2"];

fn generated_area(generator: &mut Generator) -> AreaEvidence {
    let names = &NAMES[..3 + generator.below(NAMES.len() - 2)];
    let copiers = &COPIERS[..generator.below(COPIERS.len() + 1)];
    let mut members: Vec<Member> = names
        .iter()
        .map(|name| generated_member(generator, name))
        .collect();
    members.extend(copiers.iter().map(|name| independent(name)));
    let pick_pair = |generator: &mut Generator| {
        let source = generator.pick(names);
        let target = generator.pick(names);
        (source, target)
    };
    let mut atoms = Vec::new();
    for _ in 0..generator.below(30) {
        let (source, target) = pick_pair(generator);
        let polarity = if generator.below(4) == 0 {
            Polarity::Unfavourable
        } else {
            Polarity::Favourable
        };
        let observed_at = if generator.below(20) == 0 {
            1_200
        } else {
            generator.below(1_001) as u64
        };
        atoms.push(EvidenceAtom {
            area: area(generator.pick(&[AREA, AREA, AREA, "area-b", "area-x"])),
            observed_at,
            ..atom(
                source,
                target,
                polarity,
                generator.pick(&EvidenceClass::ALL),
                generator.pick(&["d0", "d1", "d2", "d3", "d4"]),
            )
        });
    }
    // Copy bursts: several sources, members and copiers alike, report one fact about one
    // target under one dependency, at different classes and ages.
    let reporters: Vec<&str> = names.iter().chain(copiers).copied().collect();
    for _ in 0..generator.below(4) {
        let target = generator.pick(names);
        let fact = generator.pick(&["d0", "d1", "d2", "d3", "d4"]);
        let polarity = if generator.below(2) == 0 {
            Polarity::Unfavourable
        } else {
            Polarity::Favourable
        };
        for _ in 0..2 + generator.below(4) {
            atoms.push(EvidenceAtom {
                observed_at: generator.below(1_001) as u64,
                ..atom(
                    generator.pick(&reporters),
                    target,
                    polarity,
                    generator.pick(&EvidenceClass::ALL),
                    fact,
                )
            });
        }
    }
    let mut endorsements = Vec::new();
    for _ in 0..generator.below(5) {
        let (source, referee) = pick_pair(generator);
        endorsements.push(JudgementEndorsement {
            observed_at: generator.below(1_001) as u64,
            ..endorsement(source, referee, generator.pick(&["e0", "e1"]))
        });
    }
    // Contradictory pairs and other-area records are excluded, not refused.
    let mut judgements: Vec<JudgementRecord> = Vec::new();
    for _ in 0..generator.below(8) {
        let assessor = generator.pick(names);
        let fact = generator.pick(&["j0", "j1", "j2", "j3"]);
        let outcome = if generator.below(3) == 0 {
            JudgementOutcome::Contradicted
        } else {
            JudgementOutcome::Corroborated
        };
        judgements.push(JudgementRecord {
            area: area(generator.pick(&[AREA, AREA, AREA, "area-b"])),
            ..judgement(assessor, outcome, fact)
        });
    }
    AreaEvidence {
        members,
        atoms,
        endorsements,
        judgements,
    }
}

fn generated_view(generator: &mut Generator, evidence: &AreaEvidence) -> ViewSeeds {
    let names: Vec<String> = evidence.members.iter().map(|m| m.id.to_string()).collect();
    if generator.below(2) == 0 {
        return personal(&generator.pick(&names));
    }
    let mut anchors: Vec<(String, &str, i64)> = Vec::new();
    for _ in 0..1 + generator.below(3) {
        let member = generator.pick(&names);
        if anchors.iter().any(|(existing, _, _)| *existing == member) {
            continue;
        }
        let group = generator.pick(&["g1", "g2"]);
        anchors.push((member, group, 1 + generator.below(3) as i64));
    }
    let anchors: Vec<(&str, &str, i64)> = anchors
        .iter()
        .map(|(member, group, weight)| (member.as_str(), *group, *weight))
        .collect();
    community(&anchors)
}

fn generated_request(seed: u64) -> AreaRequest {
    let mut generator = Generator(seed);
    let mut parameters = generated_parameters(&mut generator);
    let evidence = generated_area(&mut generator);
    let view = generated_view(&mut generator, &evidence);
    // The largest seed share must fit under C (§3).
    parameters.clip_cap = generator.pick(&[r(1, 1), parameters.restart.clone()]);
    let mut targets: Vec<SubjectId> = evidence.members.iter().map(|m| m.id.clone()).collect();
    targets.push(id("ghost"));
    AreaRequest {
        area: area(AREA),
        now: 1_000,
        parameters,
        evidence,
        view,
        targets,
    }
}

fn contains(enclosure: &Interval64, exact: &Rational, what: &str, seed: u64) {
    assert!(
        enclosure.contains(exact),
        "seed {seed}: {what} {enclosure:?} misses {exact}"
    );
}

fn assert_values_enclosed(
    exact: &OpinionValues<Rational>,
    interval: &OpinionValues<Interval64>,
    seed: u64,
) {
    for (enclosure, value, what) in [
        (&interval.favourable, &exact.favourable, "R"),
        (&interval.unfavourable, &exact.unfavourable, "N"),
        (&interval.evidence, &exact.evidence, "M"),
        (&interval.alpha, &exact.alpha, "α"),
        (&interval.beta, &exact.beta, "β"),
        (&interval.expected, &exact.expected, "E"),
        (&interval.uncertainty, &exact.uncertainty, "U"),
    ] {
        contains(enclosure, value, what, seed);
    }
    assert_eq!(exact.contributing_referees, interval.contributing_referees);
    assert_eq!(exact.distinct_dependencies, interval.distinct_dependencies);
}

/// `interval` is on the conservative side of `exact` and at most one grid step away.
fn assert_conservative(exact: &Decimal, interval: &Decimal, down: bool, what: &str, seed: u64) {
    let grid = Rational::one()
        .checked_div(&Rational::from_integer(
            10_u64.pow(u32::from(exact.places())),
        ))
        .unwrap();
    let (low, high) = if down {
        (interval.value(), exact.value())
    } else {
        (exact.value(), interval.value())
    };
    assert!(
        low <= high,
        "seed {seed}: {what} {interval} not conservative to {exact}"
    );
    assert!(
        (high - low) <= grid,
        "seed {seed}: {what} {interval} vs {exact}"
    );
}

/// §7 required test: on generated small inputs the `Interval64` result encloses the
/// `Rational` result for every computed and published quantity, and the published decimals
/// agree except within one grid step, in the direction that claims less trust.
#[test]
fn interval_results_enclose_exact_results_on_generated_areas() {
    let mut published = 0;
    let mut weighted = 0;
    let mut shared = 0;
    let mut shared_with_zero_weight = 0;
    for seed in 0..120 {
        let request = generated_request(seed);
        let parameters = request.parameters.clone().validate().unwrap();
        let build_both = || {
            let exact =
                AreaGraph::<Rational>::build(&request.evidence, &request.area, 1_000, &parameters);
            let interval = AreaGraph::<Interval64>::build(
                &request.evidence,
                &request.area,
                1_000,
                &parameters,
            );
            (exact.unwrap(), interval.unwrap())
        };
        let (exact, interval) = build_both();
        assert_eq!(exact.exclusions(), interval.exclusions());
        for member in 0..exact.members().len() {
            let (exact_targets, exact_weights) = exact.chain().row(member);
            let (targets, weights) = interval.chain().row(member);
            assert_eq!(exact_targets, targets, "seed {seed}: row {member}");
            for (value, enclosure) in exact_weights.iter().zip(weights) {
                contains(enclosure, value, "P", seed);
            }
            contains(
                interval.judge_reliability(member).unwrap(),
                exact.judge_reliability(member).unwrap(),
                "q",
                seed,
            );
            let (exact_items, items) = (
                exact.evidence_about(member),
                interval.evidence_about(member),
            );
            assert_eq!(exact_items.len(), items.len());
            for (value, enclosure) in exact_items.iter().zip(items) {
                assert_eq!(
                    (value.source, value.polarity, value.class, value.dependency),
                    (
                        enclosure.source,
                        enclosure.polarity,
                        enclosure.class,
                        enclosure.dependency
                    )
                );
                contains(&enclosure.amount, &value.amount, "item", seed);
            }
        }
        let (Ok(exact_view), Ok(view)) = (exact.view(&request.view), interval.view(&request.view))
        else {
            panic!("seed {seed}: generated views are valid");
        };
        for member in 0..exact.members().len() {
            match (
                exact_view.referee_weight(member),
                view.referee_weight(member),
            ) {
                (None, None) => {}
                (Some(value), Some(enclosure)) => {
                    weighted += 1;
                    contains(enclosure, value, "g", seed);
                }
                other => panic!("seed {seed}: g zero-ness differs at {member}: {other:?}"),
            }
            for fact in exact.evidence_about(member).chunk_by(|left, right| {
                (left.dependency, left.polarity) == (right.dependency, right.polarity)
            }) {
                let weighted = fact
                    .iter()
                    .filter(|report| exact_view.referee_weight(report.source).is_some())
                    .count();
                if fact.len() >= 2 && weighted >= 1 {
                    shared += 1;
                    if weighted < fact.len() {
                        shared_with_zero_weight += 1;
                    }
                }
            }
            let exact_values = exact_view.opinion_values(member).unwrap();
            let values = view.opinion_values(member).unwrap();
            assert_values_enclosed(&exact_values, &values, seed);
            // The raw brackets are compared on every fourth area: exact-shape quantiles are the
            // slow part of this test, and every area's published L is compared below.
            if values.contributing_referees > 0 && seed % 4 == 0 {
                let exact_bracket = lower_bound_bracket(&exact_values, &parameters)
                    .unwrap()
                    .unwrap();
                let bracket = lower_bound_bracket(&values, &parameters).unwrap().unwrap();
                assert!(
                    bracket.0 <= exact_bracket.1,
                    "seed {seed}: L above the exact bracket"
                );
            }
        }
        for target in &request.targets {
            let exact_opinion = exact_view.opinion(target).unwrap();
            let opinion = view.opinion(target).unwrap();
            let (Some(exact_values), Some(values)) = (&exact_opinion.values, &opinion.values)
            else {
                if exact_opinion.values.is_some() || opinion.values.is_some() {
                    // Publication is decided from published M; it may differ only when M differs
                    // by one grid step across the floor, which a floor of 0 never does.
                    panic!("seed {seed}: publication differs for {target}");
                }
                assert_eq!(exact_opinion.abstentions, opinion.abstentions);
                continue;
            };
            published += 1;
            assert_conservative(
                &exact_values.favourable,
                &values.favourable,
                true,
                "R",
                seed,
            );
            assert_conservative(
                &exact_values.unfavourable,
                &values.unfavourable,
                false,
                "N",
                seed,
            );
            assert_conservative(&exact_values.evidence, &values.evidence, true, "M", seed);
            assert_conservative(&exact_values.expected, &values.expected, true, "E", seed);
            assert_conservative(
                &exact_values.uncertainty,
                &values.uncertainty,
                false,
                "U",
                seed,
            );
            match (&exact_values.lower_bound, &values.lower_bound) {
                (Some(exact_lower), Some(lower)) => {
                    let grid = Rational::one()
                        .checked_div(&Rational::from_integer(
                            10_u64.pow(u32::from(exact_lower.places())),
                        ))
                        .unwrap();
                    let difference = (exact_lower.value() - lower.value()).abs();
                    assert!(
                        difference <= grid,
                        "seed {seed}: L {lower} vs {exact_lower}"
                    );
                }
                (None, None) => {}
                other => panic!("seed {seed}: L availability differs: {other:?}"),
            }
            if exact_values.evidence == values.evidence {
                assert_eq!(exact_opinion.abstentions, opinion.abstentions);
                assert_eq!(exact_values.band, values.band);
            }
        }
    }
    // The generator must exercise the last step, not only abstentions.
    assert!(published >= 100, "only {published} published opinions");
    assert!(weighted >= 200, "only {weighted} weighted referees");
    // ... and facts reported by several sources, some of them with weight zero.
    assert!(shared >= 100, "only {shared} shared facts");
    assert!(
        shared_with_zero_weight >= 50,
        "only {shared_with_zero_weight} shared facts with a zero-weight reporter"
    );
}

fn shuffled(request: &AreaRequest, seed: u64) -> AreaRequest {
    let mut generator = Generator(seed ^ 0x5eed);
    let mut shuffled = request.clone();
    generator.shuffle(&mut shuffled.evidence.members);
    generator.shuffle(&mut shuffled.evidence.atoms);
    generator.shuffle(&mut shuffled.evidence.endorsements);
    generator.shuffle(&mut shuffled.evidence.judgements);
    generator.shuffle(&mut shuffled.parameters.area_mapping);
    if let ViewSeeds::Community { anchors } = &mut shuffled.view {
        generator.shuffle(anchors);
    }
    shuffled
}

/// The serialised assessment is byte-identical whatever the order of members, atoms,
/// endorsements, judgement records and anchors, in both number systems.
#[test]
fn input_order_does_not_change_a_single_output_byte() {
    let mut moved = 0;
    for seed in 0..40 {
        let request = generated_request(seed);
        let reordered = shuffled(&request, seed);
        if request != reordered {
            moved += 1;
        }
        for arithmetic in [Arithmetic::Interval64, Arithmetic::Exact] {
            let run = |request: &AreaRequest| {
                let assessment = match arithmetic {
                    Arithmetic::Interval64 => assess::<Interval64>(request, arithmetic, Some(3)),
                    Arithmetic::Exact => assess::<Rational>(request, arithmetic, Some(3)),
                };
                serde_json::to_vec(&assessment.unwrap()).unwrap()
            };
            assert_eq!(run(&request), run(&reordered), "seed {seed} {arithmetic:?}");
        }
    }
    assert!(moved >= 30, "the shuffle moved only {moved} requests");
}

/// A kept [`ViewState`](crate::trust::view::ViewState) answers exactly what a fresh view
/// answers, for every target, opinion and explanation alike, in both number systems; a state is
/// refused by any graph but the one that ran it.
#[test]
fn a_kept_view_state_answers_exactly_what_a_fresh_view_answers() {
    fn same_answers<S: crate::trust::number::Scalar>(
        graph: &AreaGraph<S>,
        seeds: &ViewSeeds,
        targets: &[SubjectId],
        seed: u64,
    ) -> usize {
        let (Ok(fresh), Ok(kept)) = (graph.view(seeds), graph.view_state(seeds)) else {
            assert!(graph.view(seeds).is_err() && graph.view_state(seeds).is_err());
            return 0;
        };
        assert_eq!(fresh.chain(), kept.chain(), "seed {seed}");
        assert_eq!(fresh.kind(), kept.kind(), "seed {seed}");
        let borrowed = graph.view_with(&kept).unwrap();
        for member in 0..graph.members().len() {
            assert_eq!(
                fresh.referee_weight(member),
                borrowed.referee_weight(member),
                "seed {seed}: g of {member}"
            );
        }
        for target in targets {
            assert_eq!(
                fresh.opinion(target).unwrap(),
                graph.opinion_with(&kept, target).unwrap(),
                "seed {seed}: opinion about {target}"
            );
            assert_eq!(
                fresh.explain(target, 3).unwrap(),
                graph.explain_with(&kept, target, 3).unwrap(),
                "seed {seed}: explanation about {target}"
            );
        }
        targets.len()
    }
    let mut compared = 0;
    for seed in 0..120 {
        let request = generated_request(seed);
        let parameters = request.parameters.clone().validate().unwrap();
        let exact =
            AreaGraph::<Rational>::build(&request.evidence, &request.area, 1_000, &parameters)
                .unwrap();
        let interval =
            AreaGraph::<Interval64>::build(&request.evidence, &request.area, 1_000, &parameters)
                .unwrap();
        let personal = ViewSeeds::Personal {
            viewer: request.evidence.members[0].id.clone(),
        };
        for seeds in [&request.view, &personal] {
            compared += same_answers(&exact, seeds, &request.targets, seed);
            compared += same_answers(&interval, seeds, &request.targets, seed);
        }
        if let Ok(state) = interval.view_state(&personal) {
            let other = AreaGraph::<Interval64>::build(
                &request.evidence,
                &request.area,
                1_000,
                &parameters,
            )
            .unwrap();
            assert!(other.view_with(&state).is_err(), "seed {seed}");
            assert!(
                other.opinion_with(&state, &request.targets[0]).is_err(),
                "seed {seed}"
            );
        }
    }
    assert!(compared > 1_000, "{compared}");
}
