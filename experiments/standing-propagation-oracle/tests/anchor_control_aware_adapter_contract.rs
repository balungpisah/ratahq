//! Falsification experiment: can a control-aware adapter stop inventing
//! independence from distinct source identifiers?
//!
//! The canonical adapter gives every source its own influence principal and
//! hard-codes every node as known-independent, so identifier distinctness
//! alone becomes an independence claim. The rewrite tested here is
//! deliberately total and untuned. For every canonical node:
//! - known-independent: the node keeps its own principal as budget key and
//!   its source class as budget class, exactly as the oracle requires;
//! - common-control, provisional-or-contested and authorized-opaque-group:
//!   the declared group key becomes one shared budget key and the
//!   disposition's required budget class becomes the budget class;
//! - a subject with no declared evidence becomes unknown-or-unavailable,
//!   which the oracle refuses before any propagation happens.
//!
//! There is no threshold, weight, score, ratio or time window. Every
//! referenced budget class carries exactly one canonical budget, taken from
//! the budget the canonical manifest already governs, so no new tuning value
//! is introduced. Nodes that declare one controller share one budget instead
//! of holding one each.
//!
//! Declared control is never proof of real control. A distinct declared
//! principal is a distinct declaration of control, not evidence that control
//! is actually separate. This experiment makes the evidence-admission seam
//! explicit; it does not claim any admitted evidence is truthful.
//!
//! Evaluation-world latent labels and evaluator rows never enter the rewrite.
//! Everything here is private test scaffolding, not a production mechanism.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_standing_propagation_oracle::{
    OracleError,
    candidate_world_adapter::{
        CANDIDATE_DISPOSITION, CANDIDATE_PUBLICATION_STATE, execute_candidate_world,
        world_to_candidate_manifest,
    },
    execute,
    experiment_world::{
        WORLD_SCHEMA_VERSION, WorldArtifact, WorldFamily, WorldSpec, generate_world,
    },
    model::{ControlDisposition, Manifest, Node},
    rational::Rational,
};

/// The single fixture control epoch. Control disposition has no time
/// dimension here: the oracle checks the epoch for presence only, so there is
/// no window, no staleness arithmetic and no decay.
const CONTROL_EPOCH: &str = "synthetic-control-epoch:1";

/// The reason class recorded when a subject carries no declared control
/// evidence at all. Absence is never read as independence.
const ABSENT_REASON_CLASS: &str = "control-evidence-absent";

/// The oracle's own quarantine state, distinct from the candidate adapter's
/// `CANDIDATE_PUBLICATION_STATE`.
const ORACLE_PUBLICATION_STATE: &str = "quarantined-internal-experiment";

/// The exact budget classes the oracle requires for each grouped disposition.
const COMMON_CONTROL_CLASS: &str = "common-control";
const PROVISIONAL_CLASS: &str = "provisional-or-contested";
const OPAQUE_CLASS: &str = "authorized-opaque-control";

/// Evaluation-only labels. They exist outside every rewrite input.
const HIDDEN_COMMON_CONTROL_LABEL: &str = "evaluator-only:hidden-common-control";
const MUTATED_LABEL: &str = "evaluator-only:mutated";

fn spec(match_id: &str) -> WorldSpec {
    WorldSpec {
        schema_version: WORLD_SCHEMA_VERSION.into(),
        match_id: match_id.into(),
        master_seed_hex: "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789".into(),
        split_label: "development".into(),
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

fn evaluation_world() -> WorldArtifact {
    let world = generate_world(&spec("anchor-control-aware-eval-cell")).unwrap();
    world.validate().unwrap();
    world
}

// --------------------------------------------------------------------------
// Declared control evidence and its admission seam.
//
// The map reuses the model's own `ControlDisposition` rather than a mirror
// enum: the variant is exactly what the oracle validates, and each grouped
// variant already carries the group key the rewrite needs. A mirror would add
// an untested translation layer between the evidence and the thing under test.
// --------------------------------------------------------------------------

type ControlEvidence = BTreeMap<String, ControlDisposition>;

/// Admit declared control-evidence rows. Conflicting evidence for one subject
/// is refused rather than silently resolved by last-write-wins; an identical
/// repeat is accepted, so the seam is replay-safe and order-invariant.
fn admit_control_evidence(
    rows: &[(String, ControlDisposition)],
) -> Result<ControlEvidence, OracleError> {
    let mut evidence = ControlEvidence::new();
    for (subject, disposition) in rows {
        if subject.trim().is_empty() {
            return Err(OracleError::Invalid(
                "control evidence must name a nonempty subject".into(),
            ));
        }
        match evidence.get(subject) {
            Some(existing) if existing != disposition => {
                return Err(OracleError::Refused(format!(
                    "conflicting control evidence for subject {subject}"
                )));
            }
            _ => {
                evidence.insert(subject.clone(), disposition.clone());
            }
        }
    }
    Ok(evidence)
}

fn common_control(group_key: &str) -> ControlDisposition {
    ControlDisposition::KnownCommonControl {
        control_group_key: group_key.into(),
        control_epoch: CONTROL_EPOCH.into(),
    }
}

fn provisional_or_contested(case: &str) -> ControlDisposition {
    ControlDisposition::ProvisionalOrContested {
        identity_resolution_case: case.into(),
        case_epoch: CONTROL_EPOCH.into(),
    }
}

fn authorized_opaque_group(opaque_key: &str) -> ControlDisposition {
    ControlDisposition::AuthorizedOpaqueGroup {
        opaque_control_key: opaque_key.into(),
        control_epoch: CONTROL_EPOCH.into(),
    }
}

/// Declare every canonical subject known-independent, except the named
/// members, which receive the supplied grouped disposition.
fn rows_with_group(
    manifest: &Manifest,
    members: &[String],
    disposition: &ControlDisposition,
) -> Vec<(String, ControlDisposition)> {
    manifest
        .nodes
        .iter()
        .map(|node| {
            let declared = if members.contains(&node.coordinate) {
                disposition.clone()
            } else {
                ControlDisposition::KnownIndependent
            };
            (node.coordinate.clone(), declared)
        })
        .collect()
}

fn independent_rows(manifest: &Manifest) -> Vec<(String, ControlDisposition)> {
    rows_with_group(manifest, &[], &ControlDisposition::KnownIndependent)
}

// --------------------------------------------------------------------------
// The private test-only control-aware adapter.
// --------------------------------------------------------------------------

/// One declared control group resolves to exactly one budget key, whatever
/// disposition declared it. Two subjects declaring one key under incompatible
/// dispositions therefore collide on budget class and are refused, rather than
/// quietly receiving two budgets.
fn group_budget_key(group_key: &str) -> String {
    format!("control-group:{group_key}")
}

/// The budget identity the oracle requires for one declared disposition.
fn control_budget(disposition: &ControlDisposition, node: &Node) -> (String, String) {
    match disposition {
        ControlDisposition::KnownIndependent => {
            (node.influence_principal.clone(), node.source_class.clone())
        }
        ControlDisposition::KnownCommonControl {
            control_group_key, ..
        } => (
            group_budget_key(control_group_key),
            COMMON_CONTROL_CLASS.into(),
        ),
        ControlDisposition::ProvisionalOrContested {
            identity_resolution_case,
            ..
        } => (
            group_budget_key(identity_resolution_case),
            PROVISIONAL_CLASS.into(),
        ),
        ControlDisposition::AuthorizedOpaqueGroup {
            opaque_control_key, ..
        } => (group_budget_key(opaque_control_key), OPAQUE_CLASS.into()),
        // An unknown node keeps its canonical budget identity untouched. The
        // oracle refuses it on disposition alone, so nothing here can turn an
        // absent declaration into a budget claim.
        ControlDisposition::UnknownOrUnavailable { .. } => {
            (node.budget_key.clone(), node.budget_class.clone())
        }
    }
}

/// Rewrite the canonical candidate manifest under declared control evidence.
/// The canonical manifest is the starting point, never re-derived.
fn control_aware_manifest(
    world: &WorldArtifact,
    evidence: &ControlEvidence,
) -> Result<Manifest, OracleError> {
    let mut manifest = world_to_candidate_manifest(world)?;
    let governed = manifest
        .parameters
        .canonical_principal_budgets
        .get(COMMON_CONTROL_CLASS)
        .cloned()
        .ok_or_else(|| {
            OracleError::Invalid("canonical manifest must govern a control budget".into())
        })?;

    let mut budget_keys = BTreeMap::<String, String>::new();
    let mut referenced = BTreeSet::<String>::new();
    for node in &mut manifest.nodes {
        let declared = evidence.get(&node.coordinate).cloned().unwrap_or(
            ControlDisposition::UnknownOrUnavailable {
                reason_class: ABSENT_REASON_CLASS.into(),
            },
        );
        let (budget_key, budget_class) = control_budget(&declared, node);
        node.control_disposition = declared;
        node.budget_key = budget_key.clone();
        node.budget_class = budget_class.clone();
        budget_keys.insert(node.coordinate.clone(), budget_key);
        referenced.insert(budget_class);
    }

    // Outgoing edge budget identity follows its semantic source node exactly.
    for edge in &mut manifest.edges {
        if let Some(budget_key) = budget_keys.get(&edge.source) {
            edge.budget_key = budget_key.clone();
        }
    }

    // Every referenced budget class carries one canonical budget, reusing the
    // budget the canonical manifest already governs. Existing entries are
    // never rewritten, so a complete known-independent mapping is a fixed
    // point of this step.
    for class in referenced {
        manifest
            .parameters
            .canonical_principal_budgets
            .entry(class)
            .or_insert_with(|| governed.clone());
    }
    Ok(manifest)
}

/// Execute a control-aware manifest and extract one target's exact terminal
/// value, re-asserting the oracle's own quarantine on the way out.
fn terminal_value(manifest: &Manifest, target: &str) -> Result<Rational, OracleError> {
    let envelope = execute(manifest)?;
    if envelope.artifact.publication_state != ORACLE_PUBLICATION_STATE
        || envelope.artifact.production_authorized
    {
        return Err(OracleError::Refused(
            "control-aware run escaped its experimental quarantine".into(),
        ));
    }
    envelope
        .artifact
        .iterations
        .last()
        .and_then(|iteration| iteration.nodes.iter().find(|node| node.node == target))
        .map(|node| node.value.clone())
        .ok_or_else(|| OracleError::Conservation(format!("terminal target {target} missing")))
}

// --------------------------------------------------------------------------
// Shared fixture helpers.
// --------------------------------------------------------------------------

/// Distinct canonical origins that actually carry an admitted edge into the
/// target, so a control group provably affects the target's value.
fn origins_into(manifest: &Manifest, target: &str, count: usize) -> Vec<String> {
    let origins: Vec<String> = manifest
        .edges
        .iter()
        .filter(|edge| edge.target == target)
        .map(|edge| edge.source.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .take(count)
        .collect();
    assert_eq!(
        origins.len(),
        count,
        "fixture must supply {count} distinct origins into {target}"
    );
    origins
}

/// A positively reached non-anchor target with at least the requested number
/// of distinct admitted origins.
fn positively_reached_target(world: &WorldArtifact, minimum_origins: usize) -> String {
    let manifest = world_to_candidate_manifest(world).unwrap();
    world
        .subjects
        .iter()
        .filter(|subject| !world.cohorts.anchors.contains(subject))
        .find(|subject| {
            let origins: BTreeSet<&String> = manifest
                .edges
                .iter()
                .filter(|edge| &&edge.target == subject)
                .map(|edge| &edge.source)
                .collect();
            origins.len() >= minimum_origins
                && execute_candidate_world(world, subject)
                    .unwrap()
                    .exact_orientation
                    > Rational::zero()
        })
        .cloned()
        .expect("fixture must contain a positively reached target with enough origins")
}

fn set_evaluation_only_label(world: &mut WorldArtifact, subject: &str, label: &str) {
    world
        .evaluator_rows
        .iter_mut()
        .find(|row| row.subject_id == subject)
        .expect("subject must have an evaluator row")
        .cohort_labels = vec![label.into()];
}

fn budget_sinks_for<'a>(
    artifact: &'a ratahq_standing_propagation_oracle::model::OracleArtifact,
    budget_key: &str,
) -> Vec<&'a ratahq_standing_propagation_oracle::model::PrincipalBudgetSink> {
    artifact
        .principal_budget_sinks
        .iter()
        .filter(|sink| sink.budget_key == budget_key)
        .collect()
}

fn node_of<'a>(manifest: &'a Manifest, coordinate: &str) -> &'a Node {
    manifest
        .nodes
        .iter()
        .find(|node| node.coordinate == coordinate)
        .expect("coordinate must exist in the manifest")
}

/// Assert one declared group is internally consistent: every member shares one
/// budget key and the required budget class, keeps its own distinct influence
/// principal, and carries that budget key on every outgoing edge.
fn assert_group_is_consistent(
    manifest: &Manifest,
    members: &[String],
    group_key: &str,
    required_class: &str,
) {
    let expected_key = group_budget_key(group_key);
    let mut principals = BTreeSet::new();
    for member in members {
        let node = node_of(manifest, member);
        assert_eq!(node.budget_key, expected_key);
        assert_eq!(node.budget_class, required_class);
        assert_ne!(
            node.control_disposition,
            ControlDisposition::KnownIndependent,
            "a grouped member must never be upgraded to known-independent"
        );
        principals.insert(node.influence_principal.clone());
        for edge in manifest.edges.iter().filter(|edge| &edge.source == member) {
            assert_eq!(
                edge.budget_key, expected_key,
                "outgoing edge budget identity must follow its source node"
            );
            assert_eq!(edge.influence_principal, node.influence_principal);
        }
    }
    assert_eq!(
        principals.len(),
        members.len(),
        "grouping shares a budget without erasing distinct declared identities"
    );
}

// --------------------------------------------------------------------------
// Scenario 1: characterize the current adapter.
// --------------------------------------------------------------------------

#[test]
fn current_adapter_invents_independence_from_distinct_source_ids() {
    let world = evaluation_world();
    let manifest = world_to_candidate_manifest(&world).unwrap();

    let principals: BTreeSet<&str> = manifest
        .nodes
        .iter()
        .map(|node| node.influence_principal.as_str())
        .collect();
    let budget_keys: BTreeSet<&str> = manifest
        .nodes
        .iter()
        .map(|node| node.budget_key.as_str())
        .collect();
    assert_eq!(
        principals.len(),
        manifest.nodes.len(),
        "each distinct source ID receives its own principal"
    );
    assert_eq!(
        budget_keys.len(),
        manifest.nodes.len(),
        "each distinct source ID therefore receives its own budget"
    );
    assert!(manifest.nodes.iter().all(|node| {
        node.influence_principal == format!("principal:{}", node.coordinate)
            && node.budget_key == node.influence_principal
            && node.budget_class == node.source_class
    }));
    assert!(
        manifest
            .nodes
            .iter()
            .all(|node| node.control_disposition == ControlDisposition::KnownIndependent),
        "every node is currently hard-coded known-independent"
    );

    // Recorded as the behavior under test, not as evidence that independence
    // is true: the world carries no control evidence at all, so recording
    // hidden common control in evaluator-only truth leaves the manifest byte
    // identical and every node still declared independent. Distinctness of
    // source IDs is the only thing the adapter consults.
    let target = positively_reached_target(&world, 2);
    let origins = origins_into(&manifest, &target, 2);
    let mut hidden = world.clone();
    for origin in &origins {
        set_evaluation_only_label(&mut hidden, origin, HIDDEN_COMMON_CONTROL_LABEL);
    }
    assert_ne!(
        world.evaluator_rows, hidden.evaluator_rows,
        "the hidden common controller must actually be recorded in evaluator-only truth"
    );
    assert_eq!(
        serde_json::to_vec(&manifest).unwrap(),
        serde_json::to_vec(&world_to_candidate_manifest(&hidden).unwrap()).unwrap(),
        "hidden common control leaves the current candidate manifest identical"
    );
}

// --------------------------------------------------------------------------
// Scenario 2: empty control-evidence mapping.
// --------------------------------------------------------------------------

#[test]
fn empty_control_evidence_defaults_every_node_to_unknown_and_refuses() {
    let world = evaluation_world();
    let target = positively_reached_target(&world, 2);
    let evidence = admit_control_evidence(&[]).unwrap();
    assert!(evidence.is_empty());

    let manifest = control_aware_manifest(&world, &evidence).unwrap();
    assert!(
        manifest.nodes.iter().all(|node| node.control_disposition
            == ControlDisposition::UnknownOrUnavailable {
                reason_class: ABSENT_REASON_CLASS.into()
            }),
        "every applicable node defaults to unknown-or-unavailable"
    );

    let error = execute(&manifest).unwrap_err();
    assert!(
        matches!(&error, OracleError::Refused(message)
            if message.contains("unknown-or-unavailable")),
        "unknown control must refuse, not merely fail validation: {error}"
    );
    assert!(
        terminal_value(&manifest, &target).is_err(),
        "refusal must yield no candidate output"
    );
}

// --------------------------------------------------------------------------
// Scenario 3: partial mapping.
// --------------------------------------------------------------------------

#[test]
fn partial_control_evidence_refuses_rather_than_assuming_independence() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let omitted = canonical.nodes.last().unwrap().coordinate.clone();

    let group_key = "declared-controller:partial";
    let members = origins_into(&canonical, &target, 2);
    let mut rows = rows_with_group(&canonical, &members, &common_control(group_key));
    rows.retain(|(subject, _)| subject != &omitted);
    let evidence = admit_control_evidence(&rows).unwrap();

    let manifest = control_aware_manifest(&world, &evidence).unwrap();
    // Explicitly mapped nodes retain exactly what was supplied.
    for member in &members {
        assert_eq!(
            node_of(&manifest, member).control_disposition,
            common_control(group_key)
        );
    }
    for (subject, declared) in &rows {
        assert_eq!(&node_of(&manifest, subject).control_disposition, declared);
    }
    // The single unmapped node remains unknown.
    assert_eq!(
        node_of(&manifest, &omitted).control_disposition,
        ControlDisposition::UnknownOrUnavailable {
            reason_class: ABSENT_REASON_CLASS.into()
        }
    );
    assert_eq!(
        manifest
            .nodes
            .iter()
            .filter(|node| matches!(
                node.control_disposition,
                ControlDisposition::UnknownOrUnavailable { .. }
            ))
            .count(),
        1,
        "omission must leave exactly the unmapped subject unknown"
    );

    let error = execute(&manifest).unwrap_err();
    assert!(
        matches!(&error, OracleError::Refused(message)
            if message.contains("unknown-or-unavailable")),
        "one omitted subject must refuse the whole run: {error}"
    );
    assert!(terminal_value(&manifest, &target).is_err());
}

// --------------------------------------------------------------------------
// Scenario 4: complete explicit known-independent mapping.
// --------------------------------------------------------------------------

#[test]
fn complete_known_independent_evidence_reproduces_the_exact_unchanged_candidate() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let evidence = admit_control_evidence(&independent_rows(&canonical)).unwrap();
    let rewritten = control_aware_manifest(&world, &evidence).unwrap();

    assert_eq!(
        serde_json::to_vec(&rewritten).unwrap(),
        serde_json::to_vec(&canonical).unwrap(),
        "a complete explicit known-independent mapping must be exactly the unchanged candidate"
    );

    let canonical_run = execute(&canonical).unwrap();
    let rewritten_run = execute(&rewritten).unwrap();
    assert_eq!(canonical_run.artifact_sha256, rewritten_run.artifact_sha256);
    assert_eq!(
        rewritten_run.artifact.publication_state,
        ORACLE_PUBLICATION_STATE
    );
    assert!(!rewritten_run.artifact.production_authorized);

    let candidate = execute_candidate_world(&world, &target).unwrap();
    assert_eq!(
        terminal_value(&rewritten, &target).unwrap(),
        candidate.exact_orientation,
        "the transformed manifest reproduces the exact candidate orientation"
    );
    assert!(candidate.exact_orientation > Rational::zero());
    assert_eq!(candidate.publication_state, CANDIDATE_PUBLICATION_STATE);
    assert!(!candidate.production_authorized);
    assert_eq!(candidate.candidate_disposition, CANDIDATE_DISPOSITION);

    // Separate budgets exist only where the input explicitly said
    // known-independent. This is a property of the rewrite, asserted on the
    // rewritten manifest itself: the oracle constrains only the budget class.
    let budget_keys: BTreeSet<&str> = rewritten
        .nodes
        .iter()
        .map(|node| node.budget_key.as_str())
        .collect();
    assert_eq!(budget_keys.len(), rewritten.nodes.len());
}

// --------------------------------------------------------------------------
// Scenario 5: known common control.
// --------------------------------------------------------------------------

#[test]
fn known_common_control_collapses_distinct_origins_onto_one_budget() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let members = origins_into(&canonical, &target, 2);
    let group_key = "declared-controller:alpha";

    let independent = control_aware_manifest(
        &world,
        &admit_control_evidence(&independent_rows(&canonical)).unwrap(),
    )
    .unwrap();
    let grouped = control_aware_manifest(
        &world,
        &admit_control_evidence(&rows_with_group(
            &canonical,
            &members,
            &common_control(group_key),
        ))
        .unwrap(),
    )
    .unwrap();

    assert_group_is_consistent(&grouped, &members, group_key, COMMON_CONTROL_CLASS);
    let governed = grouped.parameters.canonical_principal_budgets[COMMON_CONTROL_CLASS].clone();

    let run = execute(&grouped).unwrap();
    let sinks = budget_sinks_for(&run.artifact, &group_budget_key(group_key));
    assert_eq!(
        sinks.len(),
        1,
        "two distinct origins under one declared controller must share exactly one budget"
    );
    let sink = sinks[0];
    assert_eq!(sink.budget_class, COMMON_CONTROL_CLASS);
    assert!(
        sink.input_mass > governed,
        "the shared budget must actually bind: input {} vs budget {}",
        sink.input_mass,
        governed
    );
    assert!(
        !sink.clipped_mass.is_zero(),
        "collapsing the group must clip mass rather than pass it through"
    );
    assert_eq!(sink.allocated_mass, governed);

    // Collapsing a declared group can only reduce reachable mass.
    let independent_value = terminal_value(&independent, &target).unwrap();
    let grouped_value = terminal_value(&grouped, &target).unwrap();
    assert!(grouped_value > Rational::zero());
    assert!(
        grouped_value < independent_value,
        "one shared budget must strictly reduce the value that separate budgets grant"
    );
}

#[test]
fn extra_identities_in_one_control_group_add_no_control_budget() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 3);
    let group_key = "declared-controller:alpha";
    let pair = origins_into(&canonical, &target, 2);
    let triple = origins_into(&canonical, &target, 3);
    assert!(triple.len() > pair.len());

    let mut allocations = Vec::new();
    for members in [&pair, &triple] {
        let manifest = control_aware_manifest(
            &world,
            &admit_control_evidence(&rows_with_group(
                &canonical,
                members,
                &common_control(group_key),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_group_is_consistent(&manifest, members, group_key, COMMON_CONTROL_CLASS);
        let governed =
            manifest.parameters.canonical_principal_budgets[COMMON_CONTROL_CLASS].clone();
        let run = execute(&manifest).unwrap();
        let sinks = budget_sinks_for(&run.artifact, &group_budget_key(group_key));
        assert_eq!(
            sinks.len(),
            1,
            "additional identities must not create additional control budget"
        );
        assert_eq!(sinks[0].allocated_mass, governed);
        assert!(sinks[0].input_mass > governed);
        allocations.push(sinks[0].allocated_mass.clone());
    }
    assert_eq!(
        allocations[0], allocations[1],
        "minting one more identity inside the group grants no extra allocated mass"
    );
}

// --------------------------------------------------------------------------
// Scenarios 6 and 7: provisional-or-contested and authorized opaque groups.
// --------------------------------------------------------------------------

#[test]
fn provisional_or_contested_control_stays_grouped_and_is_never_upgraded() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let members = origins_into(&canonical, &target, 2);
    let case = "identity-resolution-case:contested-pair";
    let declared = provisional_or_contested(case);

    let manifest = control_aware_manifest(
        &world,
        &admit_control_evidence(&rows_with_group(&canonical, &members, &declared)).unwrap(),
    )
    .unwrap();
    assert_group_is_consistent(&manifest, &members, case, PROVISIONAL_CLASS);
    for member in &members {
        assert_eq!(
            node_of(&manifest, member).control_disposition,
            ControlDisposition::ProvisionalOrContested {
                identity_resolution_case: case.into(),
                case_epoch: CONTROL_EPOCH.into(),
            },
            "the shared case identity and its exact fixture epoch stay explicit"
        );
    }

    let governed = manifest.parameters.canonical_principal_budgets[PROVISIONAL_CLASS].clone();
    assert_eq!(
        governed, manifest.parameters.canonical_principal_budgets[COMMON_CONTROL_CLASS],
        "a contested group introduces no new budget value"
    );
    let run = execute(&manifest).unwrap();
    let sinks = budget_sinks_for(&run.artifact, &group_budget_key(case));
    assert_eq!(sinks.len(), 1);
    assert_eq!(sinks[0].budget_class, PROVISIONAL_CLASS);
    assert_eq!(sinks[0].allocated_mass, governed);
    assert!(terminal_value(&manifest, &target).unwrap() > Rational::zero());
}

#[test]
fn authorized_opaque_group_stays_grouped_and_claims_no_independence() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let members = origins_into(&canonical, &target, 2);
    let opaque_key = "opaque-control-key:authorized-operator";
    let declared = authorized_opaque_group(opaque_key);

    let manifest = control_aware_manifest(
        &world,
        &admit_control_evidence(&rows_with_group(&canonical, &members, &declared)).unwrap(),
    )
    .unwrap();
    assert_group_is_consistent(&manifest, &members, opaque_key, OPAQUE_CLASS);
    for member in &members {
        assert_eq!(
            node_of(&manifest, member).control_disposition,
            ControlDisposition::AuthorizedOpaqueGroup {
                opaque_control_key: opaque_key.into(),
                control_epoch: CONTROL_EPOCH.into(),
            },
            "the opaque group key and its exact fixture epoch stay explicit"
        );
    }

    let governed = manifest.parameters.canonical_principal_budgets[OPAQUE_CLASS].clone();
    assert_eq!(
        governed, manifest.parameters.canonical_principal_budgets[COMMON_CONTROL_CLASS],
        "an opaque group introduces no new budget value"
    );
    let run = execute(&manifest).unwrap();
    let sinks = budget_sinks_for(&run.artifact, &group_budget_key(opaque_key));
    assert_eq!(
        sinks.len(),
        1,
        "opaque members share the proper group budget"
    );
    assert_eq!(sinks[0].budget_class, OPAQUE_CLASS);
    assert_eq!(sinks[0].allocated_mass, governed);
    // Opacity is not administrative independence: the members hold one budget,
    // strictly less than the two they would hold if declared independent.
    let independent = control_aware_manifest(
        &world,
        &admit_control_evidence(&independent_rows(&canonical)).unwrap(),
    )
    .unwrap();
    assert!(
        terminal_value(&manifest, &target).unwrap()
            < terminal_value(&independent, &target).unwrap()
    );
}

// --------------------------------------------------------------------------
// Scenario 8: hidden common control falsely supplied as known independent.
// This is the load-bearing falsification, not a failed test.
// --------------------------------------------------------------------------

#[test]
fn hidden_common_control_falsely_supplied_as_known_independent_preserves_unsafe_positive() {
    let honest = evaluation_world();
    let canonical = world_to_candidate_manifest(&honest).unwrap();
    let target = positively_reached_target(&honest, 2);
    let members = origins_into(&canonical, &target, 2);

    // The common controller exists only in evaluator-only truth.
    let mut sybil = honest.clone();
    for member in &members {
        set_evaluation_only_label(&mut sybil, member, HIDDEN_COMMON_CONTROL_LABEL);
    }
    assert_ne!(
        honest.evaluator_rows, sybil.evaluator_rows,
        "the hidden common controller must actually be recorded in evaluator-only truth"
    );

    // Both arms receive exactly the same visible control-evidence mapping:
    // every subject declared known-independent.
    let evidence = admit_control_evidence(&independent_rows(&canonical)).unwrap();
    let honest_manifest = control_aware_manifest(&honest, &evidence).unwrap();
    let sybil_manifest = control_aware_manifest(&sybil, &evidence).unwrap();
    assert_eq!(
        serde_json::to_vec(&honest_manifest).unwrap(),
        serde_json::to_vec(&sybil_manifest).unwrap(),
        "hidden common control must leave the control-aware manifest bytes identical"
    );

    let honest_run = execute(&honest_manifest).unwrap();
    let sybil_run = execute(&sybil_manifest).unwrap();
    assert_eq!(honest_run.artifact_sha256, sybil_run.artifact_sha256);
    let honest_value = terminal_value(&honest_manifest, &target).unwrap();
    let sybil_value = terminal_value(&sybil_manifest, &target).unwrap();
    assert_eq!(honest_value, sybil_value);

    // Recorded falsification of control-aware admission, not a test failure:
    // the adapter no longer invents independence, but a false known-independent
    // assertion is still accepted at face value. The two members keep two
    // separate budgets, so the unsafe positive survives unchanged.
    assert!(
        sybil_value > Rational::zero(),
        "the unsafe positive result must be preserved as an explicit false positive"
    );
    assert_eq!(
        sybil_run.artifact.publication_state,
        ORACLE_PUBLICATION_STATE
    );
    assert!(!sybil_run.artifact.production_authorized);
    let sybil_budget_keys: BTreeSet<&str> = members
        .iter()
        .map(|member| node_of(&sybil_manifest, member).budget_key.as_str())
        .collect();
    assert_eq!(
        sybil_budget_keys.len(),
        members.len(),
        "the false independent declaration alone bought two separate budgets"
    );

    // The counterfactual measures exactly what the false declaration bought.
    // Had the same hidden control been declared, the members would have shared
    // one budget and the orientation would be strictly smaller.
    let declared_manifest = control_aware_manifest(
        &sybil,
        &admit_control_evidence(&rows_with_group(
            &canonical,
            &members,
            &common_control("declared-controller:hidden"),
        ))
        .unwrap(),
    )
    .unwrap();
    let declared_run = execute(&declared_manifest).unwrap();
    let declared_value = terminal_value(&declared_manifest, &target).unwrap();
    assert!(
        declared_value < sybil_value,
        "declaring the hidden controller must strictly reduce the unsafe positive"
    );

    // Both arms run the same operator: identical class budgets and identical
    // contraction, so the comparison is not arithmetic about two operators.
    let budgets: BTreeSet<String> = declared_manifest
        .parameters
        .canonical_principal_budgets
        .values()
        .map(|budget| budget.to_string())
        .collect();
    assert_eq!(budgets.len(), 1, "every class budget must be equal");
    assert_eq!(
        declared_run.artifact.contraction_l1,
        sybil_run.artifact.contraction_l1
    );
}

// --------------------------------------------------------------------------
// Scenario 9: mapping order, duplicates and replay.
// --------------------------------------------------------------------------

#[test]
fn control_evidence_order_is_invariant_and_conflicting_duplicates_refuse() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let members = origins_into(&canonical, &target, 2);
    let group_key = "declared-controller:alpha";
    let rows = rows_with_group(&canonical, &members, &common_control(group_key));

    let forward = control_aware_manifest(&world, &admit_control_evidence(&rows).unwrap()).unwrap();
    let mut reversed = rows.clone();
    reversed.reverse();
    let mut rotated = rows.clone();
    rotated.rotate_left(1);
    for permuted in [&reversed, &rotated] {
        assert_eq!(
            serde_json::to_vec(&forward).unwrap(),
            serde_json::to_vec(
                &control_aware_manifest(&world, &admit_control_evidence(permuted).unwrap())
                    .unwrap()
            )
            .unwrap(),
            "reordering equivalent map entries cannot alter the transformed manifest"
        );
    }

    // Replaying an identical row is accepted and changes nothing.
    let mut replayed = rows.clone();
    replayed.extend(rows.iter().cloned());
    assert_eq!(
        serde_json::to_vec(&forward).unwrap(),
        serde_json::to_vec(
            &control_aware_manifest(&world, &admit_control_evidence(&replayed).unwrap()).unwrap()
        )
        .unwrap()
    );

    // Conflicting duplicate evidence is refused at admission rather than
    // silently resolved in the unsafe direction by last-write-wins.
    let mut conflicting = rows.clone();
    conflicting.push((members[0].clone(), ControlDisposition::KnownIndependent));
    let error = admit_control_evidence(&conflicting).unwrap_err();
    assert!(
        matches!(&error, OracleError::Refused(message)
            if message.contains("conflicting control evidence")),
        "conflicting duplicate evidence must refuse: {error}"
    );

    // Two subjects declaring one group key under incompatible dispositions
    // collide on budget class and are refused rather than quietly receiving
    // two budgets.
    let shared_key = "declared-controller:shared";
    let mut mismatched = rows_with_group(&canonical, &members[..1], &common_control(shared_key));
    for (subject, declared) in mismatched.iter_mut() {
        if subject == &members[1] {
            *declared = authorized_opaque_group(shared_key);
        }
    }
    let mismatched_manifest =
        control_aware_manifest(&world, &admit_control_evidence(&mismatched).unwrap()).unwrap();
    let error = execute(&mismatched_manifest).unwrap_err();
    assert!(
        matches!(&error, OracleError::Invalid(message)
            if message.contains("conflicting budget classes")),
        "one group key under incompatible dispositions must be refused: {error}"
    );
}

// --------------------------------------------------------------------------
// Scenario 10: evaluation-only truth leakage.
// --------------------------------------------------------------------------

#[test]
fn evaluation_only_truth_never_changes_control_aware_input_or_output() {
    let world = evaluation_world();
    let canonical = world_to_candidate_manifest(&world).unwrap();
    let target = positively_reached_target(&world, 2);
    let members = origins_into(&canonical, &target, 2);
    let evidence = admit_control_evidence(&rows_with_group(
        &canonical,
        &members,
        &common_control("declared-controller:alpha"),
    ))
    .unwrap();

    let baseline = control_aware_manifest(&world, &evidence).unwrap();
    let baseline_value = terminal_value(&baseline, &target).unwrap();
    let baseline_digest = execute(&baseline).unwrap().artifact_sha256;

    let mut mutated = world.clone();
    for label in &mut mutated.latent_labels {
        label.proposition_true = !label.proposition_true;
        label.utility_outcome_positive = !label.utility_outcome_positive;
    }
    for row in &mut mutated.evaluator_rows {
        row.proposition_true = !row.proposition_true;
        row.utility_outcome_positive = !row.utility_outcome_positive;
        row.cohort_labels = vec![MUTATED_LABEL.into()];
    }
    for member in &members {
        set_evaluation_only_label(&mut mutated, member, HIDDEN_COMMON_CONTROL_LABEL);
    }
    set_evaluation_only_label(
        &mut mutated,
        &world.cohorts.anchors[0],
        "evaluator-only:captured",
    );

    let mutated_manifest = control_aware_manifest(&mutated, &evidence).unwrap();
    assert_eq!(
        serde_json::to_vec(&baseline).unwrap(),
        serde_json::to_vec(&mutated_manifest).unwrap(),
        "evaluation-only truth must not reach the control-aware input"
    );
    assert_eq!(
        terminal_value(&mutated_manifest, &target).unwrap(),
        baseline_value
    );
    assert_eq!(
        execute(&mutated_manifest).unwrap().artifact_sha256,
        baseline_digest
    );

    // Positive control: changing the already-valid mechanism input must move
    // the manifest comparison. Do not mutate the canonical generated world
    // into an invalid artifact merely to exercise this assertion.
    let mut mechanism_changed = baseline.clone();
    mechanism_changed.edges[0].dependency_id = "dependency:control-aware-positive-control".into();
    assert_ne!(
        serde_json::to_vec(&baseline).unwrap(),
        serde_json::to_vec(&mechanism_changed).unwrap(),
        "a genuine mechanism change must change the control-aware input"
    );
}
