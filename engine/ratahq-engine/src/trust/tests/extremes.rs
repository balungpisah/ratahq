//! §3: a parameter set that passes admission never makes the production number system refuse.
//! Every admitted extreme, alone and all together, runs through `Interval64` on a small area
//! that exercises every step (decay at the exponent cap, a mapped area, endorsements, judgement
//! records, a shared budget key, copies, both polarities, explanations).

use super::support::*;
use crate::{
    rational::Rational,
    trust::{
        number::Interval64,
        parameters::{
            AreaMapping, MAX_PAIR_CAP, MAX_QUANTILE_SERIES_TERMS, PRIOR_WEIGHT_FLOOR_BITS,
            TimeDecay, TrustParameterSet,
        },
        request::{AreaRequest, Arithmetic, assess},
        signal::{
            AreaEvidence, EvidenceAtom, EvidenceClass, JudgementOutcome, MemberControl, Polarity,
        },
    },
};

/// `10^-36`: below the `Interval64` resolution `2^-64`, so it converts to `[0, 2^-64]`.
fn tiny() -> Rational {
    let small = r(1, 1_000_000_000_000_000_000);
    &small * &small
}

fn near_one() -> Rational {
    &Rational::one() - &tiny()
}

const NOW: u64 = 1_000_000_000_000;

fn extreme_area() -> AreaEvidence {
    let aged = |atom: EvidenceAtom, observed_at: u64| EvidenceAtom {
        observed_at,
        ..atom
    };
    let mut world = evidence(
        vec![
            independent("V"),
            independent("R"),
            independent("T"),
            independent("Y"),
            member("C1", "controller", MemberControl::CommonControl),
            member("C2", "controller", MemberControl::CommonControl),
            member("P", "P", MemberControl::Provisional),
            member("U", "U", MemberControl::Unknown),
        ],
        vec![
            vouch("V", "R", "v-r"),
            aged(vouch("V", "C1", "v-c1"), 0),
            aged(vouch("V", "P", "v-p"), NOW - 1),
            vouch("R", "T", "r-t"),
            report("R", "T", "r-t-bad"),
            atom(
                "C1",
                "T",
                Polarity::Favourable,
                EvidenceClass::OutcomeVerified,
                "job",
            ),
            atom(
                "C2",
                "T",
                Polarity::Favourable,
                EvidenceClass::Hearsay,
                "job",
            ),
            atom(
                "Y",
                "T",
                Polarity::Unfavourable,
                EvidenceClass::Hearsay,
                "r-t-bad",
            ),
            atom(
                "P",
                "T",
                Polarity::Favourable,
                EvidenceClass::Interaction,
                "met",
            ),
            EvidenceAtom {
                area: area("area-b"),
                ..vouch("R", "Y", "r-y")
            },
            vouch("V", "U", "v-u"),
        ],
    );
    world.endorsements = vec![endorsement("V", "Y", "v-y"), endorsement("C2", "R", "c2-r")];
    world.judgements = vec![
        judgement("R", JudgementOutcome::Corroborated, "case-1"),
        judgement("R", JudgementOutcome::Contradicted, "case-2"),
        judgement("Y", JudgementOutcome::Corroborated, "case-3"),
        judgement("Y", JudgementOutcome::Contradicted, "case-3"),
    ];
    world
}

type Extreme = fn(&mut TrustParameterSet);

/// Each admitted extreme of §3 on its own; the last entry applies all of them at once.
fn extremes() -> Vec<(&'static str, Extreme)> {
    fn smallest_priors(set: &mut TrustParameterSet) {
        let floor = Rational::new(1, 1_i64 << PRIOR_WEIGHT_FLOOR_BITS);
        set.prior_weight = floor.clone();
        set.judge_prior_weight = floor;
    }
    fn largest_pair_cap(set: &mut TrustParameterSet) {
        set.pair_cap = Rational::from_integer(MAX_PAIR_CAP);
    }
    fn largest_series(set: &mut TrustParameterSet) {
        set.quantile_series_terms = MAX_QUANTILE_SERIES_TERMS;
    }
    fn tiny_weights(set: &mut TrustParameterSet) {
        set.class_weights.outcome_verified = tiny();
        set.class_weights.activity_attested = tiny();
        set.class_weights.vouch = tiny();
        set.class_weights.hearsay = tiny();
        set.class_weights.interaction = r(0, 1);
        set.endorsement_weight = tiny();
    }
    fn tiny_budgets(set: &mut TrustParameterSet) {
        set.budgets.independent = tiny();
        set.budgets.common_control = tiny();
        set.budgets.provisional = tiny();
    }
    fn tiny_mapping(set: &mut TrustParameterSet) {
        set.area_mapping = vec![AreaMapping {
            from: area("area-b"),
            to: area(AREA),
            factor: tiny(),
        }];
    }
    fn extreme_decay(set: &mut TrustParameterSet) {
        set.time_decay.vouch = TimeDecay::Retention {
            retention: near_one(),
            bucket_seconds: 1,
        };
        set.time_decay.hearsay = TimeDecay::Retention {
            retention: tiny(),
            bucket_seconds: 1,
        };
        set.endorsement_decay = TimeDecay::Retention {
            retention: near_one(),
            bucket_seconds: 1,
        };
    }
    fn extreme_priors(set: &mut TrustParameterSet) {
        set.base_rate = tiny();
        set.judge_prior = near_one();
    }
    fn other_extreme_priors(set: &mut TrustParameterSet) {
        set.base_rate = near_one();
        set.judge_prior = tiny();
    }
    fn extreme_publication(set: &mut TrustParameterSet) {
        set.decimal_places = 9;
        set.lower_tail = r(1, 10);
        set.depth = 6;
        set.bands.weak = tiny();
        set.publication_floor = r(0, 1);
    }
    fn extreme_chain(set: &mut TrustParameterSet) {
        set.restart = r(999_999, 1_000_000);
        set.decay = tiny();
        set.clip_cap = r(999_999, 1_000_000);
    }
    fn all(set: &mut TrustParameterSet) {
        smallest_priors(set);
        largest_pair_cap(set);
        largest_series(set);
        tiny_weights(set);
        tiny_budgets(set);
        tiny_mapping(set);
        extreme_decay(set);
        extreme_priors(set);
        extreme_publication(set);
    }
    vec![
        ("smallest W and Wq", smallest_priors),
        ("largest K", largest_pair_cap),
        ("largest series ceiling", largest_series),
        ("tiny class and endorsement weights", tiny_weights),
        ("tiny budgets", tiny_budgets),
        ("tiny mapping factor", tiny_mapping),
        ("decay at the exponent cap", extreme_decay),
        ("extreme base rate and judge prior", extreme_priors),
        ("opposite base rate and judge prior", other_extreme_priors),
        ("finest grid and depth", extreme_publication),
        ("restart near 1, decay near 0", extreme_chain),
        ("all together", all),
    ]
}

#[test]
fn admitted_extremes_never_make_production_arithmetic_refuse() {
    let mut published = 0;
    for (name, extreme) in extremes() {
        let mut parameters = parameter_set();
        parameters.quantile_series_terms = 4_096;
        extreme(&mut parameters);
        assert!(parameters.clone().validate().is_ok(), "{name} is admitted");
        for view in [personal("V"), community(&[("V", "g1", 1), ("R", "g2", 3)])] {
            let request = AreaRequest {
                area: area(AREA),
                now: NOW,
                parameters: parameters.clone(),
                evidence: extreme_area(),
                view,
                targets: ["T", "R", "Y", "C1", "U", "V", "ghost"]
                    .iter()
                    .map(|target| id(target))
                    .collect(),
            };
            let assessed = assess::<Interval64>(&request, Arithmetic::Interval64, Some(3))
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            published += assessed
                .opinions
                .iter()
                .filter(|opinion| opinion.values.is_some())
                .count();
        }
    }
    assert!(published >= 40, "only {published} published opinions");
}
