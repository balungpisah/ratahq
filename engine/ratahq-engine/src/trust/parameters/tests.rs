#![allow(clippy::unwrap_used)]

use super::*;
use crate::trust::tests::support::{parameter_set, r};

fn refused(change: impl Fn(&mut TrustParameterSet), needle: &str) {
    let mut set = parameter_set();
    change(&mut set);
    match set.validate() {
        Err(TrustError::ParameterSet { reason }) => {
            assert!(reason.contains(needle), "{reason:?} lacks {needle:?}")
        }
        other => panic!("expected a refusal containing {needle:?}, got {other:?}"),
    }
}

#[test]
fn every_bound_of_the_parameter_set_is_enforced() {
    refused(|set| set.restart = r(0, 1), "restart");
    refused(|set| set.restart = r(1, 1), "restart");
    refused(|set| set.decay = r(0, 1), "decay");
    refused(|set| set.decay = r(11, 10), "decay");
    refused(|set| set.depth = 0, "depth");
    refused(|set| set.depth = 7, "depth");
    refused(|set| set.clip_cap = r(0, 1), "clip cap");
    refused(|set| set.clip_cap = r(3, 2), "clip cap");
    refused(|set| set.anchor_quorum = 0, "quorum");
    refused(|set| set.prior_weight = r(0, 1), "prior_weight");
    refused(|set| set.base_rate = r(0, 1), "base_rate");
    refused(|set| set.base_rate = r(1, 1), "base_rate");
    refused(|set| set.judge_prior = r(1, 1), "judge_prior");
    refused(
        |set| set.judge_prior_weight = r(-1, 1),
        "judge_prior_weight",
    );
    refused(
        |set| set.class_weights.vouch = r(3, 2),
        "class weight Vouch",
    );
    refused(
        |set| set.class_weights.hearsay = r(-1, 2),
        "class weight Hearsay",
    );
    // The chain outcome-verified ≥ activity-attested ≥ vouch ≥ hearsay ≥ interaction.
    refused(
        |set| {
            set.class_weights.vouch = r(1, 2);
            set.class_weights.hearsay = r(3, 4);
        },
        "exceeds the stronger class Vouch",
    );
    refused(
        |set| set.class_weights.outcome_verified = r(1, 2),
        "exceeds the stronger class OutcomeVerified",
    );
    refused(|set| set.endorsement_weight = r(2, 1), "endorsement_weight");
    refused(
        |set| {
            set.time_decay.hearsay = TimeDecay::Retention {
                retention: r(0, 1),
                bucket_seconds: 10,
            }
        },
        "retention",
    );
    refused(
        |set| {
            set.endorsement_decay = TimeDecay::Retention {
                retention: r(1, 2),
                bucket_seconds: 0,
            }
        },
        "bucket_seconds",
    );
    let mapping = |from: &str, to: &str, factor: Rational| AreaMapping {
        from: AreaId::new(from).unwrap(),
        to: AreaId::new(to).unwrap(),
        factor,
    };
    refused(
        |set| set.area_mapping = vec![mapping("a", "a", r(1, 1))],
        "identity",
    );
    refused(
        |set| set.area_mapping = vec![mapping("a", "b", r(3, 2))],
        "area mapping a→b",
    );
    refused(
        |set| set.area_mapping = vec![mapping("a", "b", r(1, 2)), mapping("a", "b", r(1, 3))],
        "given twice",
    );
    refused(|set| set.pair_cap = r(0, 1), "pair_cap");
    refused(
        |set| set.budgets.provisional = r(0, 1),
        "budget provisional",
    );
    refused(
        |set| set.budgets.independent = r(3, 2),
        "budget independent",
    );
    refused(|set| set.publication_floor = r(-1, 10), "publication_floor");
    refused(|set| set.bands.weak = r(0, 1), "band weak");
    refused(|set| set.bands.moderate = r(1, 4), "out of order");
    refused(|set| set.bands.strong = r(1, 1), "out of order");
    refused(|set| set.lower_tail = r(1, 4), "lower_tail");
    refused(|set| set.decimal_places = 1, "decimal_places");
    refused(|set| set.decimal_places = 10, "decimal_places");
    refused(|set| set.quantile_series_terms = 0, "quantile_series_terms");
    // The production-range bounds of §3.
    refused(|set| set.restart = r(1, 65_537), "restart");
    refused(|set| set.prior_weight = r(1, 65_537), "prior_weight");
    refused(
        |set| set.judge_prior_weight = r(1, 65_537),
        "judge_prior_weight",
    );
    refused(|set| set.pair_cap = r(1_048_577, 1), "pair_cap");
    refused(
        |set| set.quantile_series_terms = MAX_QUANTILE_SERIES_TERMS + 1,
        "quantile_series_terms",
    );
    refused(|set| set.ceilings.members = 0, "ceiling members");
    refused(|set| set.ceilings.atoms = 0, "ceiling atoms");
    refused(|set| set.ceilings.edges = 0, "ceiling edges");
    refused(|set| set.ceilings.seed_groups = 0, "ceiling seed_groups");

    // The boundary values themselves are admitted.
    let mut set = parameter_set();
    set.decay = r(1, 1);
    set.depth = 6;
    set.clip_cap = r(1, 1);
    set.lower_tail = r(1, 10);
    set.decimal_places = 9;
    set.publication_floor = r(0, 1);
    set.bands.moderate = set.bands.weak.clone();
    set.bands.strong = set.bands.weak.clone();
    set.class_weights.interaction = r(0, 1);
    set.endorsement_weight = r(0, 1);
    set.area_mapping = vec![mapping("a", "b", r(0, 1)), mapping("b", "a", r(1, 1))];
    set.prior_weight = r(1, 65_536);
    set.judge_prior_weight = r(1, 65_536);
    set.pair_cap = r(1_048_576, 1);
    set.quantile_series_terms = MAX_QUANTILE_SERIES_TERMS;
    assert!(set.validate().is_ok());
}

#[test]
fn the_parameter_set_round_trips_and_refuses_unknown_fields() {
    let mut set = parameter_set();
    set.time_decay.vouch = TimeDecay::Retention {
        retention: r(9, 10),
        bucket_seconds: 86_400,
    };
    let json = serde_json::to_value(&set).unwrap();
    assert_eq!(json["class_weights"]["outcome-verified"], "1");
    assert_eq!(json["time_decay"]["vouch"]["kind"], "retention");
    assert_eq!(json["time_decay"]["vouch"]["retention"], "9/10");
    assert_eq!(json["time_decay"]["hearsay"]["kind"], "disabled");
    let back: TrustParameterSet = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(back, set);
    let validated = TrustParameters::try_from(back).unwrap();
    assert_eq!(serde_json::to_value(&validated).unwrap(), json);

    let mut extra = json.clone();
    extra["shadow"] = serde_json::json!(1);
    assert!(serde_json::from_value::<TrustParameterSet>(extra).is_err());
    let mut misspelt = json;
    misspelt["class_weights"]["outcome_verified"] = serde_json::json!("1");
    assert!(serde_json::from_value::<TrustParameterSet>(misspelt).is_err());
}

#[test]
fn derived_parameters_follow_the_set() {
    let mut set = parameter_set();
    let a = AreaId::new("a").unwrap();
    let b = AreaId::new("b").unwrap();
    set.area_mapping = vec![AreaMapping {
        from: a.clone(),
        to: b.clone(),
        factor: r(1, 3),
    }];
    let mut steps = Vec::new();
    for places in [2, 4, 9] {
        set.decimal_places = places;
        let parameters = set.clone().validate().unwrap();
        steps.push(parameters.quantile_bisection_steps());
        assert_eq!(parameters.mapping_factor(&a, &b), r(1, 3));
        assert_eq!(parameters.mapping_factor(&b, &a), r(0, 1));
        assert_eq!(parameters.mapping_factor(&b, &b), r(1, 1));
    }
    // ceil(d·log₂10) + 4: 2^7 ≥ 100, 2^14 ≥ 10^4, 2^30 ≥ 10^9.
    assert_eq!(steps, vec![11, 18, 34]);
    let parameters = set.validate().unwrap();
    assert_eq!(parameters.budget(MemberControl::Unknown), None);
    assert_eq!(
        parameters.budget(MemberControl::Provisional),
        Some(&r(1, 1))
    );
}

#[test]
fn closed_vocabularies_use_their_exact_wire_names() {
    use crate::trust::{
        graph::EvidenceExclusion,
        opinion::{Abstention, Band},
        signal::{JudgementOutcome, Polarity},
    };
    let names = |values: Vec<serde_json::Value>| -> Vec<String> {
        values
            .into_iter()
            .map(|value| value.as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        names(
            EvidenceClass::ALL
                .iter()
                .map(|class| serde_json::to_value(class).unwrap())
                .collect()
        ),
        [
            "outcome-verified",
            "activity-attested",
            "vouch",
            "hearsay",
            "interaction"
        ]
    );
    let mut ordered = EvidenceClass::ALL;
    ordered.sort();
    assert_eq!(ordered, EvidenceClass::ALL, "strongest first");
    assert_eq!(
        names(vec![
            serde_json::to_value(Abstention::NoEvidence).unwrap(),
            serde_json::to_value(Abstention::InsufficientEvidence).unwrap(),
            serde_json::to_value(Abstention::NoReachableReferee).unwrap(),
            serde_json::to_value(Abstention::TargetUnknown).unwrap(),
            serde_json::to_value(Abstention::ResourceBudgetExceeded).unwrap(),
            serde_json::to_value(Abstention::ArithmeticUnavailable).unwrap(),
        ]),
        [
            "no-evidence",
            "insufficient-evidence",
            "no-reachable-referee",
            "target-unknown",
            "resource-budget-exceeded",
            "arithmetic-unavailable"
        ]
    );
    assert_eq!(
        names(vec![
            serde_json::to_value(MemberControl::Independent).unwrap(),
            serde_json::to_value(MemberControl::CommonControl).unwrap(),
            serde_json::to_value(MemberControl::Provisional).unwrap(),
            serde_json::to_value(MemberControl::Unknown).unwrap(),
            serde_json::to_value(Polarity::Favourable).unwrap(),
            serde_json::to_value(Polarity::Unfavourable).unwrap(),
            serde_json::to_value(JudgementOutcome::Corroborated).unwrap(),
            serde_json::to_value(JudgementOutcome::Contradicted).unwrap(),
            serde_json::to_value(Band::None).unwrap(),
            serde_json::to_value(Band::Strong).unwrap(),
            serde_json::to_value(EvidenceExclusion::SelfEvidence).unwrap(),
            serde_json::to_value(EvidenceExclusion::UnknownControlSource).unwrap(),
            serde_json::to_value(EvidenceExclusion::OtherArea).unwrap(),
            serde_json::to_value(EvidenceExclusion::ContradictoryJudgement).unwrap(),
        ]),
        [
            "independent",
            "common-control",
            "provisional",
            "unknown",
            "favourable",
            "unfavourable",
            "corroborated",
            "contradicted",
            "none",
            "strong",
            "self-evidence",
            "unknown-control-source",
            "other-area",
            "contradictory-judgement"
        ]
    );
    assert!(serde_json::from_str::<EvidenceClass>("\"reinstate\"").is_err());
}
