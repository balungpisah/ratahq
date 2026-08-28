use ratahq_standing_propagation_oracle::preregistration::Preregistration;

fn frozen_preregistration() -> Preregistration {
    serde_json::from_str(include_str!(
        "../fixtures/falsification-pilot-v1.preregistration.json"
    ))
    .unwrap()
}

#[test]
fn frozen_preregistration_is_complete_and_deterministic() {
    let preregistration = frozen_preregistration();
    preregistration.validate().unwrap();
    assert_eq!(
        preregistration.canonical_sha256().unwrap(),
        preregistration.canonical_sha256().unwrap()
    );
    assert_eq!(preregistration.scenario_ids.len(), 22);
    assert_eq!(preregistration.comparators.len(), 9);
    assert_eq!(preregistration.measures.len(), 4);
    assert_eq!(preregistration.unavailable_required_comparators().len(), 7);
}

#[test]
fn preregistration_rejects_post_result_flexibility() {
    let original = frozen_preregistration();

    let mut budgets = original.clone();
    budgets.attack_identity_budgets = vec![1, 10, 100];
    assert!(budgets.validate().is_err());

    let mut comparator = original.clone();
    comparator.comparators[1].required_for_advancement = false;
    assert!(comparator.validate().is_err());

    let mut threshold = original.clone();
    threshold.measures[1].threshold = "1/2".into();
    assert!(threshold.validate().is_err());

    let mut tie = original.clone();
    tie.tie_breaker = "prefer-complexity".into();
    assert!(tie.validate().is_err());

    let mut review = original;
    review.independent_review_status = "complete".into();
    assert!(review.validate().is_err());
}
