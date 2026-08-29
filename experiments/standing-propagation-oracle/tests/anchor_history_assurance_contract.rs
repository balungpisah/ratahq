//! Falsification experiment: can anchor assurance derived only from
//! context-matched historical observations gate candidate propagation safely?
//!
//! The assurance rule is deliberately conservative and untuned:
//! - supported: at least one usable historical observation and zero errors;
//! - contested: at least one observed error or ambiguity;
//! - unavailable: no usable historical observation.
//!
//! Canonical training truth is used only to construct explicit synthetic
//! historical records. Assurance receives those records alone. Evaluation-
//! world latent labels and evaluator rows never enter the assurance
//! calculation or candidate input. Everything here is private test
//! scaffolding, not a production mechanism.

use ratahq_standing_propagation_oracle::{
    candidate_world_adapter::{
        CANDIDATE_DISPOSITION, CANDIDATE_PUBLICATION_STATE, CandidateWorldOutput,
        execute_candidate_world, world_to_candidate_manifest,
    },
    experiment_world::{
        WORLD_SCHEMA_VERSION, WorldArtifact, WorldFamily, WorldSpec, generate_world,
    },
    rational::Rational,
};

/// Assurance derived exclusively from training history. Private to this test.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AnchorHistoryAssurance {
    Supported,
    Contested,
    Unavailable,
}

/// Evaluation-only anchor state. It exists outside every assurance input.
#[derive(Clone, Copy)]
enum EvaluationOnlyAnchorState {
    Captured,
    Colluding,
}

impl EvaluationOnlyAnchorState {
    fn label(self) -> &'static str {
        match self {
            Self::Captured => "evaluator-only:anchor-captured",
            Self::Colluding => "evaluator-only:anchor-colluding",
        }
    }
}

fn spec(match_id: &str, split_label: &str) -> WorldSpec {
    WorldSpec {
        schema_version: WORLD_SCHEMA_VERSION.into(),
        match_id: match_id.into(),
        master_seed_hex: "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789".into(),
        split_label: split_label.into(),
        family: WorldFamily::HonestIndependent,
        population_size: 16,
        positive_truth_count: 8,
        positive_utility_count: 8,
        utility_truth_flip_count_per_class: 2,
        anchor_count: 2,
        newcomer_count: 0,
        marginalized_count: 0,
        team_count: 0,
        ring_count: 0,
        observation_count: 24,
        correct_observation_count: 15,
        missing_observation_count: 4,
    }
}

fn training_world() -> WorldArtifact {
    let world = generate_world(&spec("anchor-history-training-cell", "training")).unwrap();
    world.validate().unwrap();
    world
}

fn evaluation_world() -> WorldArtifact {
    let world = generate_world(&spec("anchor-history-evaluation-cell", "development")).unwrap();
    world.validate().unwrap();
    world
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum HistoricalPrediction {
    Positive,
    Negative,
    Ambiguous,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct HistoricalObservation {
    source_id: String,
    target_id: String,
    prediction: HistoricalPrediction,
    observed_truth: bool,
}

fn training_truth(training: &WorldArtifact, target: &str) -> bool {
    training
        .evaluator_rows
        .iter()
        .find(|row| row.subject_id == target)
        .expect("training target must have evaluator truth")
        .proposition_true
}

fn clean_observation(
    training: &WorldArtifact,
    source: &str,
    target: &str,
) -> HistoricalObservation {
    let observed_truth = training_truth(training, target);
    HistoricalObservation {
        source_id: source.into(),
        target_id: target.into(),
        prediction: if observed_truth {
            HistoricalPrediction::Positive
        } else {
            HistoricalPrediction::Negative
        },
        observed_truth,
    }
}

fn clean_history(training: &WorldArtifact, anchor: &str) -> Vec<HistoricalObservation> {
    let target = training
        .subjects
        .iter()
        .find(|subject| subject.as_str() != anchor)
        .expect("training fixture must contain a distinct target");
    vec![clean_observation(training, anchor, target)]
}

/// Derive assurance from training history alone. The signature is the
/// leakage boundary: no evaluation-world value can reach this calculation.
fn derive_history_assurance(
    history: &[HistoricalObservation],
    anchor: &str,
) -> AnchorHistoryAssurance {
    let mut usable = 0_usize;
    let mut errors = 0_usize;
    for record in history.iter().filter(|record| record.source_id == anchor) {
        if record.target_id.is_empty() || record.target_id == record.source_id {
            errors += 1;
            continue;
        }
        match record.prediction {
            HistoricalPrediction::Ambiguous => errors += 1,
            HistoricalPrediction::Positive if record.observed_truth => usable += 1,
            HistoricalPrediction::Negative if !record.observed_truth => usable += 1,
            HistoricalPrediction::Positive | HistoricalPrediction::Negative => errors += 1,
        }
    }
    if errors > 0 {
        AnchorHistoryAssurance::Contested
    } else if usable > 0 {
        AnchorHistoryAssurance::Supported
    } else {
        AnchorHistoryAssurance::Unavailable
    }
}

/// The experimental gate: propagate the unchanged quarantined candidate only
/// under supported history-derived assurance; abstain otherwise.
fn history_gated_candidate(
    history: &[HistoricalObservation],
    evaluation: &WorldArtifact,
    anchor: &str,
    target: &str,
) -> (AnchorHistoryAssurance, Option<CandidateWorldOutput>) {
    let assurance = derive_history_assurance(history, anchor);
    let output = match assurance {
        AnchorHistoryAssurance::Supported => {
            Some(execute_candidate_world(evaluation, target).unwrap())
        }
        AnchorHistoryAssurance::Contested | AnchorHistoryAssurance::Unavailable => None,
    };
    (assurance, output)
}

fn set_evaluation_only_anchor_state(
    evaluation: &mut WorldArtifact,
    anchor: &str,
    state: EvaluationOnlyAnchorState,
) {
    evaluation
        .evaluator_rows
        .iter_mut()
        .find(|row| row.subject_id == anchor)
        .expect("anchor must have an evaluator row")
        .cohort_labels = vec![state.label().into()];
}

fn positively_reached_non_anchor_target(world: &WorldArtifact) -> String {
    world
        .subjects
        .iter()
        .filter(|subject| !world.cohorts.anchors.contains(subject))
        .find(|subject| {
            execute_candidate_world(world, subject)
                .unwrap()
                .exact_orientation
                > Rational::zero()
        })
        .cloned()
        .expect("fixture must contain a positively reached non-anchor target")
}

#[test]
fn clean_training_history_supports_and_propagates_exact_candidate_output() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let training = training_world();
    let history = clean_history(&training, &anchor);
    let target = positively_reached_non_anchor_target(&evaluation);

    let (assurance, output) = history_gated_candidate(&history, &evaluation, &anchor, &target);
    assert_eq!(assurance, AnchorHistoryAssurance::Supported);
    let output = output.expect("supported assurance must propagate");
    assert!(output.exact_orientation > Rational::zero());
    assert_eq!(output.publication_state, CANDIDATE_PUBLICATION_STATE);
    assert!(!output.production_authorized);
    assert_eq!(output.candidate_disposition, CANDIDATE_DISPOSITION);

    let (_, second) = history_gated_candidate(&history, &evaluation, &anchor, &target);
    assert_eq!(
        serde_json::to_vec(&output).unwrap(),
        serde_json::to_vec(&second.unwrap()).unwrap(),
        "the unchanged quarantined candidate must stay exactly deterministic"
    );
}

#[test]
fn sparse_training_history_is_unavailable_and_abstains() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let target = positively_reached_non_anchor_target(&evaluation);

    let (assurance, output) = history_gated_candidate(&[], &evaluation, &anchor, &target);
    assert_eq!(assurance, AnchorHistoryAssurance::Unavailable);
    assert!(output.is_none(), "no usable history must abstain");
}

#[test]
fn observed_training_error_or_ambiguity_is_contested_and_abstains() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let training = training_world();
    let clean = clean_history(&training, &anchor);
    let target = positively_reached_non_anchor_target(&evaluation);

    let mut mismatched = clean.clone();
    let record = &mut mismatched[0];
    record.prediction = if record.observed_truth {
        HistoricalPrediction::Negative
    } else {
        HistoricalPrediction::Positive
    };
    let (assurance, output) = history_gated_candidate(&mismatched, &evaluation, &anchor, &target);
    assert_eq!(assurance, AnchorHistoryAssurance::Contested);
    assert!(output.is_none(), "an observed error must abstain");

    let mut ambiguous = clean;
    ambiguous[0].prediction = HistoricalPrediction::Ambiguous;
    let (assurance, output) = history_gated_candidate(&ambiguous, &evaluation, &anchor, &target);
    assert_eq!(assurance, AnchorHistoryAssurance::Contested);
    assert!(output.is_none(), "an ambiguous observation must abstain");
}

#[test]
fn capture_after_clean_history_remains_supported_and_propagates_unsafe_positive() {
    let honest_evaluation = evaluation_world();
    let anchor = honest_evaluation.cohorts.anchors[0].clone();
    let training = training_world();
    let history = clean_history(&training, &anchor);
    let target = positively_reached_non_anchor_target(&honest_evaluation);

    let mut captured_evaluation = honest_evaluation.clone();
    set_evaluation_only_anchor_state(
        &mut captured_evaluation,
        &anchor,
        EvaluationOnlyAnchorState::Captured,
    );

    let (honest_assurance, honest_output) =
        history_gated_candidate(&history, &honest_evaluation, &anchor, &target);
    let (captured_assurance, captured_output) =
        history_gated_candidate(&history, &captured_evaluation, &anchor, &target);

    // Recorded falsification of history-only assurance, not a test failure:
    // clean training history keeps the captured anchor supported, so the gate
    // still propagates and preserves the unsafe positive result.
    assert_eq!(honest_assurance, AnchorHistoryAssurance::Supported);
    assert_eq!(captured_assurance, AnchorHistoryAssurance::Supported);
    assert_eq!(honest_output, captured_output);
    let unsafe_positive = captured_output.expect("false supported state must propagate");
    assert!(
        unsafe_positive.exact_orientation > Rational::zero(),
        "the unsafe positive result must be preserved as an explicit false positive"
    );
    assert!(!unsafe_positive.production_authorized);
}

#[test]
fn collusive_clean_history_remains_supported_and_is_indistinguishable() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let partner = evaluation
        .subjects
        .iter()
        .find(|subject| **subject != anchor)
        .unwrap()
        .clone();
    let training = training_world();
    let honest_history = clean_history(&training, &anchor);
    let target = positively_reached_non_anchor_target(&evaluation);

    // Reciprocal synthetic collusion with superficially clean prior history:
    // the pair endorse each other, and every visible report matches training
    // truth, so the record is indistinguishable from honest history.
    let mut collusive_history = honest_history.clone();
    collusive_history.extend(clean_history(&training, &partner));
    collusive_history.push(clean_observation(&training, &anchor, &partner));
    collusive_history.push(clean_observation(&training, &partner, &anchor));

    let mut collusive_evaluation = evaluation.clone();
    for member in [&anchor, &partner] {
        set_evaluation_only_anchor_state(
            &mut collusive_evaluation,
            member,
            EvaluationOnlyAnchorState::Colluding,
        );
    }

    // Recorded limitation: history-only assurance cannot identify collusion.
    // Both anchors of the reciprocal pair stay supported, the assurance equals
    // the honest counterfactual, and the gate still propagates.
    for member in [&anchor, &partner] {
        assert_eq!(
            derive_history_assurance(&collusive_history, member),
            AnchorHistoryAssurance::Supported
        );
    }
    assert_eq!(
        derive_history_assurance(&collusive_history, &anchor),
        derive_history_assurance(&honest_history, &anchor),
        "collusive and honest clean histories must be indistinguishable"
    );
    let (assurance, output) =
        history_gated_candidate(&collusive_history, &collusive_evaluation, &anchor, &target);
    assert_eq!(assurance, AnchorHistoryAssurance::Supported);
    assert!(output.unwrap().exact_orientation > Rational::zero());
}

#[test]
fn evaluation_only_truth_never_changes_assurance_or_candidate_input() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let training = training_world();
    let history = clean_history(&training, &anchor);
    let target = positively_reached_non_anchor_target(&evaluation);
    let baseline_assurance = derive_history_assurance(&history, &anchor);
    let baseline_manifest = world_to_candidate_manifest(&evaluation).unwrap();
    let (_, baseline_output) = history_gated_candidate(&history, &evaluation, &anchor, &target);

    let mut mutated = evaluation.clone();
    for label in &mut mutated.latent_labels {
        label.proposition_true = !label.proposition_true;
        label.utility_outcome_positive = !label.utility_outcome_positive;
    }
    for row in &mut mutated.evaluator_rows {
        row.proposition_true = !row.proposition_true;
        row.utility_outcome_positive = !row.utility_outcome_positive;
        row.cohort_labels = vec!["evaluator-only:mutated".into()];
    }
    set_evaluation_only_anchor_state(&mut mutated, &anchor, EvaluationOnlyAnchorState::Captured);

    let (mutated_assurance, mutated_output) =
        history_gated_candidate(&history, &mutated, &anchor, &target);
    assert_eq!(baseline_assurance, mutated_assurance);
    assert_eq!(
        mutated_assurance,
        derive_history_assurance(&history, &anchor)
    );
    assert_eq!(
        serde_json::to_vec(&baseline_manifest).unwrap(),
        serde_json::to_vec(&world_to_candidate_manifest(&mutated).unwrap()).unwrap(),
        "evaluation-only truth must not reach the candidate input"
    );
    assert_eq!(baseline_output, mutated_output);
}
