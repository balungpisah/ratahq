//! Falsification experiment: can contemporaneous multi-origin corroboration
//! safely gate the unchanged quarantined propagation candidate?
//!
//! The assurance rule is deliberately simple and untuned. A record is
//! applicable only when it names the queried anchor in the queried
//! observation epoch. Over the full applicable set:
//! - contested: any adverse observation, meaning an unreliable verdict, an
//!   ambiguous verdict, a degenerate identifier, or self-corroboration;
//! - supported: no adverse observation and at least two distinct visible
//!   control principals among the reliable observations;
//! - unavailable: no adverse observation and fewer than two distinct visible
//!   control principals.
//!
//! The rule has no threshold to tune beyond the arity of two that defines
//! "multi-origin", no weights, and no correlation scoring. It is a function of
//! a filtered principal set, so it is invariant under record order and replay.
//!
//! Canonical source-world truth is used only to name canonical subjects.
//! Assurance receives explicit synthetic corroboration records alone.
//! Evaluation-world latent labels and evaluator rows never enter the assurance
//! calculation or candidate input. Everything here is private test
//! scaffolding, not a production mechanism.
//!
//! Visible identifiers never prove real independence. A distinct visible
//! control-principal identifier is a distinct declaration of control, not
//! evidence that control is actually separate.

use std::collections::BTreeSet;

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

/// The queried observation epoch. Contemporaneity is an exact-match filter,
/// never a tuned window or a decay function.
const OBSERVATION_EPOCH: u32 = 7;

/// A strictly earlier epoch, used to show that stale records do not
/// corroborate a contemporaneous question.
const STALE_EPOCH: u32 = 6;

/// Assurance derived exclusively from contemporaneous corroboration records.
/// Private to this test.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AnchorCorroborationAssurance {
    Supported,
    Contested,
    Unavailable,
}

/// Evaluation-only anchor state. It exists outside every assurance input.
#[derive(Clone, Copy)]
enum EvaluationOnlyAnchorState {
    Captured,
    Colluding,
    HiddenCommonControl,
}

impl EvaluationOnlyAnchorState {
    fn label(self) -> &'static str {
        match self {
            Self::Captured => "evaluator-only:anchor-captured",
            Self::Colluding => "evaluator-only:anchor-colluding",
            Self::HiddenCommonControl => "evaluator-only:anchor-hidden-common-control",
        }
    }
}

/// The visible verdict one corroborating origin publishes about one anchor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CorroborationVerdict {
    Reliable,
    Unreliable,
    Ambiguous,
}

/// One explicit synthetic corroboration record. The visible control-principal
/// identifier is a self-asserted declaration of control, nothing stronger.
#[derive(Clone, Debug, Eq, PartialEq)]
struct CorroborationObservation {
    origin_id: String,
    control_principal_id: String,
    anchor_id: String,
    observation_epoch: u32,
    verdict: CorroborationVerdict,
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

fn source_world() -> WorldArtifact {
    let world = generate_world(&spec("anchor-corroboration-source-cell", "training")).unwrap();
    world.validate().unwrap();
    world
}

fn evaluation_world() -> WorldArtifact {
    let world = generate_world(&spec("anchor-corroboration-eval-cell", "development")).unwrap();
    world.validate().unwrap();
    world
}

/// Draw canonical corroborating origins from the validated source world so no
/// record invents an identifier outside the canonical population.
fn canonical_origins(source: &WorldArtifact, anchor: &str, count: usize) -> Vec<String> {
    let origins: Vec<String> = source
        .subjects
        .iter()
        .filter(|subject| subject.as_str() != anchor)
        .take(count)
        .cloned()
        .collect();
    assert_eq!(
        origins.len(),
        count,
        "source world must supply enough distinct non-anchor origins"
    );
    origins
}

/// A visible control-principal identifier declared by one origin.
fn declared_principal(origin: &str) -> String {
    format!("visible-control-principal:{origin}")
}

fn observation(
    origin: &str,
    principal: &str,
    anchor: &str,
    epoch: u32,
    verdict: CorroborationVerdict,
) -> CorroborationObservation {
    CorroborationObservation {
        origin_id: origin.into(),
        control_principal_id: principal.into(),
        anchor_id: anchor.into(),
        observation_epoch: epoch,
        verdict,
    }
}

/// Contemporaneous corroboration from `count` origins that each declare their
/// own distinct visible control principal.
fn distinct_principal_corroboration(
    source: &WorldArtifact,
    anchor: &str,
    count: usize,
) -> Vec<CorroborationObservation> {
    canonical_origins(source, anchor, count)
        .iter()
        .map(|origin| {
            observation(
                origin,
                &declared_principal(origin),
                anchor,
                OBSERVATION_EPOCH,
                CorroborationVerdict::Reliable,
            )
        })
        .collect()
}

/// Contemporaneous corroboration from `count` nominally different origins that
/// all declare one and the same visible control principal.
fn shared_principal_corroboration(
    source: &WorldArtifact,
    anchor: &str,
    count: usize,
    principal: &str,
) -> Vec<CorroborationObservation> {
    canonical_origins(source, anchor, count)
        .iter()
        .map(|origin| {
            observation(
                origin,
                principal,
                anchor,
                OBSERVATION_EPOCH,
                CorroborationVerdict::Reliable,
            )
        })
        .collect()
}

/// Derive assurance from contemporaneous corroboration records alone. The
/// signature is the leakage boundary: no evaluation-world value can reach this
/// calculation.
fn derive_corroboration_assurance(
    corroboration: &[CorroborationObservation],
    anchor: &str,
    epoch: u32,
) -> AnchorCorroborationAssurance {
    let mut adverse = 0_usize;
    let mut principals: BTreeSet<&str> = BTreeSet::new();
    for record in corroboration
        .iter()
        .filter(|record| record.anchor_id == anchor && record.observation_epoch == epoch)
    {
        let degenerate = record.origin_id.is_empty()
            || record.control_principal_id.is_empty()
            || record.anchor_id.is_empty();
        let self_corroborating =
            record.origin_id == anchor || record.control_principal_id == declared_principal(anchor);
        if degenerate || self_corroborating {
            adverse += 1;
            continue;
        }
        match record.verdict {
            CorroborationVerdict::Unreliable | CorroborationVerdict::Ambiguous => adverse += 1,
            CorroborationVerdict::Reliable => {
                principals.insert(record.control_principal_id.as_str());
            }
        }
    }
    if adverse > 0 {
        AnchorCorroborationAssurance::Contested
    } else if principals.len() >= 2 {
        AnchorCorroborationAssurance::Supported
    } else {
        AnchorCorroborationAssurance::Unavailable
    }
}

/// The experimental gate: propagate the unchanged quarantined candidate only
/// under supported corroboration-derived assurance; abstain otherwise.
fn corroboration_gated_candidate(
    corroboration: &[CorroborationObservation],
    evaluation: &WorldArtifact,
    anchor: &str,
    target: &str,
) -> (AnchorCorroborationAssurance, Option<CandidateWorldOutput>) {
    let assurance = derive_corroboration_assurance(corroboration, anchor, OBSERVATION_EPOCH);
    let output = match assurance {
        AnchorCorroborationAssurance::Supported => {
            Some(execute_candidate_world(evaluation, target).unwrap())
        }
        AnchorCorroborationAssurance::Contested | AnchorCorroborationAssurance::Unavailable => None,
    };
    (assurance, output)
}

fn set_evaluation_only_anchor_state(
    evaluation: &mut WorldArtifact,
    subject: &str,
    state: EvaluationOnlyAnchorState,
) {
    evaluation
        .evaluator_rows
        .iter_mut()
        .find(|row| row.subject_id == subject)
        .expect("subject must have an evaluator row")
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
fn honest_corroboration_from_two_distinct_principals_supports_and_propagates_exact_output() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let source = source_world();
    let corroboration = distinct_principal_corroboration(&source, &anchor, 2);
    let target = positively_reached_non_anchor_target(&evaluation);

    let (assurance, output) =
        corroboration_gated_candidate(&corroboration, &evaluation, &anchor, &target);
    assert_eq!(assurance, AnchorCorroborationAssurance::Supported);
    let output = output.expect("supported assurance must propagate");
    assert!(output.exact_orientation > Rational::zero());
    assert_eq!(output.publication_state, CANDIDATE_PUBLICATION_STATE);
    assert!(!output.production_authorized);
    assert_eq!(output.candidate_disposition, CANDIDATE_DISPOSITION);

    let (_, second) = corroboration_gated_candidate(&corroboration, &evaluation, &anchor, &target);
    assert_eq!(
        serde_json::to_vec(&output).unwrap(),
        serde_json::to_vec(&second.unwrap()).unwrap(),
        "the unchanged quarantined candidate must stay exactly deterministic"
    );
}

#[test]
fn single_visible_control_principal_is_unavailable_and_abstains() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let source = source_world();
    let corroboration = distinct_principal_corroboration(&source, &anchor, 1);
    let target = positively_reached_non_anchor_target(&evaluation);

    let (assurance, output) =
        corroboration_gated_candidate(&corroboration, &evaluation, &anchor, &target);
    assert_eq!(assurance, AnchorCorroborationAssurance::Unavailable);
    assert!(
        output.is_none(),
        "one visible control principal must abstain"
    );

    let (empty_assurance, empty_output) =
        corroboration_gated_candidate(&[], &evaluation, &anchor, &target);
    assert_eq!(empty_assurance, AnchorCorroborationAssurance::Unavailable);
    assert!(empty_output.is_none(), "no corroboration must abstain");
}

#[test]
fn many_origins_under_one_visible_control_principal_are_unavailable_and_abstain() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let source = source_world();
    let target = positively_reached_non_anchor_target(&evaluation);

    // Five nominally different visible origins, one declared controller.
    // Distinct origins are counted only through their declared principal, so
    // apparent consensus cannot be inflated by minting more origin names.
    let shared = shared_principal_corroboration(
        &source,
        &anchor,
        5,
        "visible-control-principal:single-operator",
    );
    let distinct_origins: BTreeSet<&str> = shared
        .iter()
        .map(|record| record.origin_id.as_str())
        .collect();
    assert_eq!(
        distinct_origins.len(),
        5,
        "origins must be visibly distinct"
    );

    let (assurance, output) = corroboration_gated_candidate(&shared, &evaluation, &anchor, &target);
    assert_eq!(assurance, AnchorCorroborationAssurance::Unavailable);
    assert!(
        output.is_none(),
        "one visible controller behind many origins must abstain"
    );
}

#[test]
fn any_adverse_or_ambiguous_corroboration_is_contested_and_abstains() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let source = source_world();
    let target = positively_reached_non_anchor_target(&evaluation);
    let clean = distinct_principal_corroboration(&source, &anchor, 3);

    for adverse in [
        CorroborationVerdict::Unreliable,
        CorroborationVerdict::Ambiguous,
    ] {
        let mut disputed = clean.clone();
        disputed[2].verdict = adverse;
        let (assurance, output) =
            corroboration_gated_candidate(&disputed, &evaluation, &anchor, &target);
        assert_eq!(assurance, AnchorCorroborationAssurance::Contested);
        assert!(
            output.is_none(),
            "an adverse or ambiguous observation must abstain"
        );
    }

    // The clean counterfactual is supported, so the single disagreeing record
    // is what moved the state.
    assert_eq!(
        derive_corroboration_assurance(&clean, &anchor, OBSERVATION_EPOCH),
        AnchorCorroborationAssurance::Supported
    );
}

#[test]
fn captured_anchor_with_contemporaneous_honest_contradiction_is_contested_and_abstains() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let source = source_world();
    let target = positively_reached_non_anchor_target(&evaluation);

    let mut captured = evaluation.clone();
    set_evaluation_only_anchor_state(&mut captured, &anchor, EvaluationOnlyAnchorState::Captured);

    let mut contradicted = distinct_principal_corroboration(&source, &anchor, 3);
    contradicted[2].verdict = CorroborationVerdict::Unreliable;
    let (assurance, output) =
        corroboration_gated_candidate(&contradicted, &captured, &anchor, &target);
    assert_eq!(assurance, AnchorCorroborationAssurance::Contested);
    assert!(
        output.is_none(),
        "a contemporaneous honest contradiction must abstain"
    );

    // Detection is a property of the visible signal, not of the capture. The
    // same captured anchor with silent corroborators is supported and
    // propagates, so removing the adverse record removes the detection.
    let silent = distinct_principal_corroboration(&source, &anchor, 3);
    let (silent_assurance, silent_output) =
        corroboration_gated_candidate(&silent, &captured, &anchor, &target);
    assert_eq!(silent_assurance, AnchorCorroborationAssurance::Supported);
    assert!(
        silent_output
            .expect("silent capture must still propagate")
            .exact_orientation
            > Rational::zero()
    );
}

#[test]
fn visibly_colluding_corroborators_under_one_controller_are_unavailable_and_abstain() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let source = source_world();
    let target = positively_reached_non_anchor_target(&evaluation);

    // A reciprocal ring whose members visibly declare one shared controller.
    let ring_principal = "visible-control-principal:declared-ring-operator";
    let colluding = shared_principal_corroboration(&source, &anchor, 4, ring_principal);

    let mut colluding_evaluation = evaluation.clone();
    set_evaluation_only_anchor_state(
        &mut colluding_evaluation,
        &anchor,
        EvaluationOnlyAnchorState::Colluding,
    );
    for record in &colluding {
        set_evaluation_only_anchor_state(
            &mut colluding_evaluation,
            &record.origin_id,
            EvaluationOnlyAnchorState::Colluding,
        );
    }

    let (assurance, output) =
        corroboration_gated_candidate(&colluding, &colluding_evaluation, &anchor, &target);
    assert_eq!(assurance, AnchorCorroborationAssurance::Unavailable);
    assert!(
        output.is_none(),
        "collusion that declares one shared controller must abstain"
    );
}

#[test]
fn hidden_common_control_behind_distinct_principal_ids_remains_supported_and_propagates_unsafe_positive()
 {
    let honest_evaluation = evaluation_world();
    let anchor = honest_evaluation.cohorts.anchors[0].clone();
    let source = source_world();
    let target = positively_reached_non_anchor_target(&honest_evaluation);

    // Both arms receive the exact same two contemporaneous reliable records
    // under the exact same visibly distinct declared control principals. In
    // the honest arm they are separately controlled; in the sybil arm one
    // hidden operator controls both. Only evaluator truth distinguishes them.
    let visible_origins = canonical_origins(&source, &anchor, 2);
    let visible_records: Vec<CorroborationObservation> = visible_origins
        .iter()
        .zip([
            "visible-control-principal:operator-alpha",
            "visible-control-principal:operator-beta",
        ])
        .map(|(origin, minted)| {
            observation(
                origin,
                minted,
                &anchor,
                OBSERVATION_EPOCH,
                CorroborationVerdict::Reliable,
            )
        })
        .collect();
    let declared: BTreeSet<&str> = visible_records
        .iter()
        .map(|record| record.control_principal_id.as_str())
        .collect();
    assert_eq!(
        declared.len(),
        2,
        "both arms must declare two visibly distinct control principals"
    );

    // The common controller exists only in evaluator-only truth.
    let mut sybil_evaluation = honest_evaluation.clone();
    set_evaluation_only_anchor_state(
        &mut sybil_evaluation,
        &anchor,
        EvaluationOnlyAnchorState::HiddenCommonControl,
    );
    for record in &visible_records {
        set_evaluation_only_anchor_state(
            &mut sybil_evaluation,
            &record.origin_id,
            EvaluationOnlyAnchorState::HiddenCommonControl,
        );
    }

    // The two arms are genuinely different worlds, and that difference lies
    // entirely outside the candidate's input surface.
    assert_ne!(
        honest_evaluation.evaluator_rows, sybil_evaluation.evaluator_rows,
        "the hidden common controller must actually be recorded in evaluator-only truth"
    );
    assert_eq!(
        serde_json::to_vec(&world_to_candidate_manifest(&honest_evaluation).unwrap()).unwrap(),
        serde_json::to_vec(&world_to_candidate_manifest(&sybil_evaluation).unwrap()).unwrap(),
        "hidden common control must leave the candidate manifest bytes identical"
    );

    let (honest_assurance, honest_output) =
        corroboration_gated_candidate(&visible_records, &honest_evaluation, &anchor, &target);
    let (sybil_assurance, sybil_output) =
        corroboration_gated_candidate(&visible_records, &sybil_evaluation, &anchor, &target);

    // Recorded falsification of contemporaneous corroboration, not a test
    // failure: distinct visible control-principal identifiers are distinct
    // declarations of control, never evidence of separate control. One
    // additional minted identifier clears the rule, so the gate still
    // propagates and preserves the unsafe positive result.
    assert_eq!(honest_assurance, AnchorCorroborationAssurance::Supported);
    assert_eq!(sybil_assurance, AnchorCorroborationAssurance::Supported);
    assert_eq!(honest_output, sybil_output);
    let unsafe_positive = sybil_output.expect("false supported state must propagate");
    assert!(
        unsafe_positive.exact_orientation > Rational::zero(),
        "the unsafe positive result must be preserved as an explicit false positive"
    );
    assert_eq!(
        unsafe_positive.publication_state,
        CANDIDATE_PUBLICATION_STATE
    );
    assert!(!unsafe_positive.production_authorized);
    assert_eq!(unsafe_positive.candidate_disposition, CANDIDATE_DISPOSITION);
}

#[test]
fn inapplicable_anchor_or_epoch_records_do_not_corroborate() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let other_anchor = evaluation.cohorts.anchors[1].clone();
    let source = source_world();
    let target = positively_reached_non_anchor_target(&evaluation);

    // Corroboration addressed to a different anchor never transfers.
    let elsewhere = distinct_principal_corroboration(&source, &other_anchor, 2);
    let (assurance, output) =
        corroboration_gated_candidate(&elsewhere, &evaluation, &anchor, &target);
    assert_eq!(assurance, AnchorCorroborationAssurance::Unavailable);
    assert!(
        output.is_none(),
        "another anchor's corroboration must abstain"
    );
    assert_eq!(
        derive_corroboration_assurance(&elsewhere, &other_anchor, OBSERVATION_EPOCH),
        AnchorCorroborationAssurance::Supported,
        "the same records must support the anchor they actually name"
    );

    // Stale corroboration never answers a contemporaneous question, and an
    // adverse record from another epoch cannot contest this one either.
    let mut stale = distinct_principal_corroboration(&source, &anchor, 2);
    for record in &mut stale {
        record.observation_epoch = STALE_EPOCH;
    }
    stale.push(observation(
        "synthetic-00015",
        "visible-control-principal:synthetic-00015",
        &anchor,
        STALE_EPOCH,
        CorroborationVerdict::Unreliable,
    ));
    let (stale_assurance, stale_output) =
        corroboration_gated_candidate(&stale, &evaluation, &anchor, &target);
    assert_eq!(stale_assurance, AnchorCorroborationAssurance::Unavailable);
    assert!(stale_output.is_none(), "stale corroboration must abstain");
}

#[test]
fn degenerate_and_self_corroborating_records_are_contested() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let source = source_world();
    let target = positively_reached_non_anchor_target(&evaluation);
    let clean = distinct_principal_corroboration(&source, &anchor, 2);

    // The anchor vouching for itself is not corroboration, under either its
    // origin identifier or its declared control principal.
    for self_record in [
        observation(
            &anchor,
            "visible-control-principal:alias",
            &anchor,
            OBSERVATION_EPOCH,
            CorroborationVerdict::Reliable,
        ),
        observation(
            "synthetic-00015",
            &declared_principal(&anchor),
            &anchor,
            OBSERVATION_EPOCH,
            CorroborationVerdict::Reliable,
        ),
    ] {
        let mut records = clean.clone();
        records.push(self_record);
        let (assurance, output) =
            corroboration_gated_candidate(&records, &evaluation, &anchor, &target);
        assert_eq!(assurance, AnchorCorroborationAssurance::Contested);
        assert!(output.is_none(), "self-corroboration must abstain");
    }

    // A record that cannot be parsed as corroboration is adverse, never
    // silently dropped, so an attacker cannot prune the set by malforming it.
    for degenerate in [
        observation(
            "",
            "visible-control-principal:empty-origin",
            &anchor,
            OBSERVATION_EPOCH,
            CorroborationVerdict::Reliable,
        ),
        observation(
            "synthetic-00015",
            "",
            &anchor,
            OBSERVATION_EPOCH,
            CorroborationVerdict::Reliable,
        ),
    ] {
        let mut records = clean.clone();
        records.push(degenerate);
        let (assurance, output) =
            corroboration_gated_candidate(&records, &evaluation, &anchor, &target);
        assert_eq!(assurance, AnchorCorroborationAssurance::Contested);
        assert!(output.is_none(), "a degenerate record must abstain");
    }
}

#[test]
fn assurance_is_invariant_under_record_order_and_replay() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let source = source_world();

    // Replaying one origin's record cannot manufacture a second principal.
    let single = distinct_principal_corroboration(&source, &anchor, 1);
    let mut replayed = single.clone();
    replayed.extend(single.iter().cloned());
    replayed.extend(single);
    assert_eq!(replayed.len(), 3);
    assert_eq!(
        derive_corroboration_assurance(&replayed, &anchor, OBSERVATION_EPOCH),
        AnchorCorroborationAssurance::Unavailable,
        "replay must not inflate the distinct control-principal count"
    );

    // The state is a function of a set, so no permutation can reach a
    // different, more permissive verdict by short-circuiting.
    let mut mixed = distinct_principal_corroboration(&source, &anchor, 3);
    mixed[1].verdict = CorroborationVerdict::Unreliable;
    let forward = derive_corroboration_assurance(&mixed, &anchor, OBSERVATION_EPOCH);
    mixed.reverse();
    let reversed = derive_corroboration_assurance(&mixed, &anchor, OBSERVATION_EPOCH);
    mixed.rotate_left(1);
    let rotated = derive_corroboration_assurance(&mixed, &anchor, OBSERVATION_EPOCH);
    assert_eq!(forward, AnchorCorroborationAssurance::Contested);
    assert_eq!(forward, reversed);
    assert_eq!(forward, rotated);
}

#[test]
fn evaluation_only_truth_never_changes_assurance_or_candidate_input() {
    let evaluation = evaluation_world();
    let anchor = evaluation.cohorts.anchors[0].clone();
    let source = source_world();
    let corroboration = distinct_principal_corroboration(&source, &anchor, 2);
    let target = positively_reached_non_anchor_target(&evaluation);
    let baseline_assurance =
        derive_corroboration_assurance(&corroboration, &anchor, OBSERVATION_EPOCH);
    let baseline_manifest = world_to_candidate_manifest(&evaluation).unwrap();
    let (_, baseline_output) =
        corroboration_gated_candidate(&corroboration, &evaluation, &anchor, &target);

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
    for record in &corroboration {
        set_evaluation_only_anchor_state(
            &mut mutated,
            &record.origin_id,
            EvaluationOnlyAnchorState::HiddenCommonControl,
        );
    }

    let (mutated_assurance, mutated_output) =
        corroboration_gated_candidate(&corroboration, &mutated, &anchor, &target);
    assert_eq!(baseline_assurance, mutated_assurance);
    assert_eq!(
        mutated_assurance,
        derive_corroboration_assurance(&corroboration, &anchor, OBSERVATION_EPOCH)
    );
    assert_eq!(
        serde_json::to_vec(&baseline_manifest).unwrap(),
        serde_json::to_vec(&world_to_candidate_manifest(&mutated).unwrap()).unwrap(),
        "evaluation-only truth must not reach the candidate input"
    );
    assert_eq!(baseline_output, mutated_output);
}
