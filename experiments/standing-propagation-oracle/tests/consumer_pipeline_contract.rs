//! Research experiment: the three remaining first-party engine algorithms.
//!
//! Everything proven so far was a piece: admission, roster derivation, shared
//! budgets, refusal. This experiment proves the remaining three on makeup
//! consumer-shaped data, end to end, with no production source change:
//!
//! 1. **Pipeline**: consumer snapshot -> roster dispositions -> manifest ->
//!    oracle -> output, as one deterministic chain.
//! 2. **Attribution**: which anchor group bought which part of which score,
//!    read from the oracle's own trace atoms, conserving exactly.
//! 3. **Revocation**: what removing an anchor actually does. The oracle
//!    normalizes anchor weights to sum one, so revocation redistributes the
//!    revoked share to survivors; that effect is measured and pinned rather
//!    than assumed away.
//!
//! The snapshot type, pipeline and attribution resolver are private to this
//! test. Nothing here authorizes non-synthetic input or production output.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_standing_propagation_oracle::{
    OracleError, execute,
    model::{
        Anchor, ArtifactEnvelope, ControlDisposition, Edge, InputKind, METHOD_FAMILY, Manifest,
        ModeScope, Node, Parameters, ResourceBudget, SCHEMA_VERSION,
    },
    rational::Rational,
};
use sha2::{Digest, Sha256};

// --------------------------------------------------------------------------
// Fixture vocabulary.
// --------------------------------------------------------------------------

const CONTROL_EPOCH: &str = "consumer-control-epoch:1";
const ORACLE_PUBLICATION_STATE: &str = "quarantined-internal-experiment";
const HUMAN_CLASS: &str = "human";
const COMMON_CONTROL_CLASS: &str = "common-control";
const ROSTER_ABSENT_REASON: &str = "first-party-roster-entry-absent";

// --------------------------------------------------------------------------
// The makeup consumer snapshot. Shaped like what a first platform consumer
// would send: people, an operator roster, designated anchors, and observed
// support records. Display fields are carried to prove they cannot leak.
// --------------------------------------------------------------------------

#[derive(Clone, Debug, Eq, PartialEq)]
struct ConsumerObservation {
    source: String,
    target: String,
    dependency: String,
    /// Affirmative observation count.
    positive: u32,
    /// Adverse observation count.
    negative: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct AnchorDesignation {
    subject: String,
    raw_weight: Rational,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ConsumerSnapshot {
    consumer_id: String,
    snapshot_epoch: String,
    subjects: Vec<String>,
    /// Operator's control roster: subject -> operator principal of the
    /// controller. First-party administrative fact, not an attestation.
    roster: BTreeMap<String, String>,
    /// Operator-designated anchors.
    anchors: Vec<AnchorDesignation>,
    observations: Vec<ConsumerObservation>,
    /// Display-only metadata. Never mechanism input; the leak test proves it.
    display_names: BTreeMap<String, String>,
}

// --------------------------------------------------------------------------
// Roster derivation, copied from the proven first-party roster contract.
// --------------------------------------------------------------------------

fn roster_disposition(roster: &BTreeMap<String, String>, coordinate: &str) -> ControlDisposition {
    let Some(controller) = roster.get(coordinate) else {
        return ControlDisposition::UnknownOrUnavailable {
            reason_class: ROSTER_ABSENT_REASON.into(),
        };
    };
    let held = roster.values().filter(|held| held == &controller).count();
    if held == 1 {
        ControlDisposition::KnownIndependent
    } else {
        ControlDisposition::KnownCommonControl {
            control_group_key: controller.clone(),
            control_epoch: CONTROL_EPOCH.into(),
        }
    }
}

fn roster_budget(disposition: &ControlDisposition, coordinate: &str) -> (String, String) {
    match disposition {
        ControlDisposition::KnownCommonControl {
            control_group_key, ..
        } => (
            format!("control-group:{control_group_key}"),
            COMMON_CONTROL_CLASS.into(),
        ),
        _ => (format!("principal:{coordinate}"), HUMAN_CLASS.into()),
    }
}

// --------------------------------------------------------------------------
// The pipeline under test: snapshot -> manifest.
// --------------------------------------------------------------------------

/// Deterministic mechanism digest over exactly the mechanism fields. Display
/// names are deliberately outside it.
fn snapshot_digest(snapshot: &ConsumerSnapshot) -> String {
    let mut hasher = Sha256::new();
    let mut update = |field: &str| {
        hasher.update((field.len() as u64).to_be_bytes());
        hasher.update(field.as_bytes());
    };
    update(&snapshot.consumer_id);
    update(&snapshot.snapshot_epoch);
    for subject in &snapshot.subjects {
        update(subject);
    }
    for (subject, controller) in &snapshot.roster {
        update(subject);
        update(controller);
    }
    for anchor in &snapshot.anchors {
        update(&anchor.subject);
        update(&anchor.raw_weight.to_string());
    }
    // Observations are digested in canonical (sorted, deduplicated) order so
    // record order is not identity.
    let canonical: BTreeSet<&ConsumerObservation> = snapshot.observations.iter().collect();
    for observation in canonical {
        update(&observation.source);
        update(&observation.target);
        update(&observation.dependency);
        update(&observation.positive.to_string());
        update(&observation.negative.to_string());
    }
    format!("sha256:{:x}", hasher.finalize())
}

impl PartialOrd for ConsumerObservation {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for ConsumerObservation {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (
            &self.source,
            &self.target,
            &self.dependency,
            self.positive,
            self.negative,
        )
            .cmp(&(
                &other.source,
                &other.target,
                &other.dependency,
                other.positive,
                other.negative,
            ))
    }
}

/// Validate and canonicalize observations. Identical duplicates collapse;
/// two observations with one identity (source, target, dependency) but
/// different counts conflict and refuse rather than resolving silently.
fn canonical_observations(
    observations: &[ConsumerObservation],
) -> Result<Vec<ConsumerObservation>, OracleError> {
    let mut by_identity = BTreeMap::<(String, String, String), ConsumerObservation>::new();
    for observation in observations {
        if observation.positive == 0 && observation.negative == 0 {
            return Err(OracleError::Invalid(format!(
                "observation {}->{} carries no observed count",
                observation.source, observation.target
            )));
        }
        let key = (
            observation.source.clone(),
            observation.target.clone(),
            observation.dependency.clone(),
        );
        match by_identity.get(&key) {
            Some(existing) if existing != observation => {
                return Err(OracleError::Refused(format!(
                    "conflicting duplicate observation {}->{}",
                    observation.source, observation.target
                )));
            }
            _ => {
                by_identity.insert(key, observation.clone());
            }
        }
    }
    Ok(by_identity.into_values().collect())
}

/// The pipeline: one snapshot in, one executable manifest out. Every check
/// fails closed. Non-synthetic input and production authorization are not
/// reachable from any snapshot field.
fn snapshot_to_manifest(snapshot: &ConsumerSnapshot) -> Result<Manifest, OracleError> {
    if snapshot.subjects.is_empty() {
        return Err(OracleError::Invalid("snapshot names no subjects".into()));
    }
    let subjects: BTreeSet<&String> = snapshot.subjects.iter().collect();
    if subjects.len() != snapshot.subjects.len() {
        return Err(OracleError::Invalid("snapshot repeats a subject".into()));
    }
    for subject in snapshot.roster.keys() {
        if !subjects.contains(subject) {
            return Err(OracleError::Invalid(format!(
                "roster names unknown subject {subject}"
            )));
        }
    }
    for anchor in &snapshot.anchors {
        if !subjects.contains(&anchor.subject) {
            return Err(OracleError::Invalid(format!(
                "anchor designation names unknown subject {}",
                anchor.subject
            )));
        }
    }
    let observations = canonical_observations(&snapshot.observations)?;
    for observation in &observations {
        if !subjects.contains(&observation.source) || !subjects.contains(&observation.target) {
            return Err(OracleError::Invalid(format!(
                "observation {}->{} names an unknown subject",
                observation.source, observation.target
            )));
        }
    }
    // The oracle refuses any edge that is not already eligible affirmative
    // support, so exclusion is the adapter's duty: adverse-majority
    // observations never become edges. They stay countable via
    // `excluded_adverse`, so the exclusion is visible rather than silent.
    let admitted: Vec<&ConsumerObservation> = observations
        .iter()
        .filter(|observation| observation.positive > observation.negative)
        .collect();

    let nodes: Vec<Node> = snapshot
        .subjects
        .iter()
        .map(|coordinate| {
            let disposition = roster_disposition(&snapshot.roster, coordinate);
            let (budget_key, budget_class) = roster_budget(&disposition, coordinate);
            Node {
                coordinate: coordinate.clone(),
                semantic_class: "consumer-claim".into(),
                influence_principal: format!("principal:{coordinate}"),
                source_class: HUMAN_CLASS.into(),
                budget_key,
                budget_class,
                control_disposition: disposition,
                participation_epoch: snapshot.snapshot_epoch.clone(),
                source_person_provenance_epoch: snapshot.snapshot_epoch.clone(),
                clip_cap: Rational::one(),
            }
        })
        .collect();
    let budget_key_of: BTreeMap<&str, &str> = nodes
        .iter()
        .map(|node| (node.coordinate.as_str(), node.budget_key.as_str()))
        .collect();

    let anchors: Vec<Anchor> = snapshot
        .anchors
        .iter()
        .map(|designation| Anchor {
            node: designation.subject.clone(),
            anchor_group: format!("anchor-group:{}", designation.subject),
            dependency_id: format!("anchor-dependency:{}", designation.subject),
            raw_weight: designation.raw_weight.clone(),
        })
        .collect();

    // Only affirmative-majority observations become edges; the rest are
    // excluded here and the exclusion is visible in the counts the tests
    // assert. Edge strength is the exact affirmative fraction.
    let incoming_paths = admitted.iter().fold(
        BTreeMap::<&str, BTreeSet<String>>::new(),
        |mut index, observation| {
            index
                .entry(observation.target.as_str())
                .or_default()
                .insert(format!(
                    "path:{}:{}:{}",
                    observation.source, observation.target, observation.dependency
                ));
            index
        },
    );
    let edges: Vec<Edge> = admitted
        .iter()
        .map(|observation| {
            let identity = format!(
                "{}:{}:{}",
                observation.source, observation.target, observation.dependency
            );
            let mut predecessors = BTreeSet::from(["__anchor__".to_string()]);
            if let Some(incoming) = incoming_paths.get(observation.source.as_str()) {
                predecessors.extend(incoming.iter().cloned());
            }
            let denominator = i64::from(observation.positive) + i64::from(observation.negative);
            Edge {
                edge_id: format!("edge:{identity}"),
                source: observation.source.clone(),
                target: observation.target.clone(),
                edge_type: "consumer-support".into(),
                semantic_path_id: format!("path:{identity}"),
                path_authority_digest: format!("path-authority:{identity}"),
                allowed_predecessor_path_ids: predecessors,
                dependency_id: observation.dependency.clone(),
                dependency_class: "independent".into(),
                affirmative_strength: Rational::new(i64::from(observation.positive), denominator),
                attenuation: Rational::one(),
                time_factor: Rational::one(),
                influence_principal: format!("principal:{}", observation.source),
                budget_key: (*budget_key_of
                    .get(observation.source.as_str())
                    .expect("validated source"))
                .to_string(),
                eligible_affirmative: true,
            }
        })
        .collect();

    let digest = snapshot_digest(snapshot);
    Ok(Manifest {
        schema_version: SCHEMA_VERSION.into(),
        mode: ModeScope::InternalExperiment,
        input_kind: InputKind::Synthetic,
        scenario_id: format!("consumer-pipeline:{}:{digest}", snapshot.consumer_id),
        snapshot_digest: digest,
        method_release: "method-release:falsification-pilot-v1".into(),
        method_family: METHOD_FAMILY.into(),
        parameter_set: "parameter-set:falsification-pilot-v1".into(),
        nodes,
        anchors,
        edges,
        parameters: Parameters {
            restart_probability: Rational::new(1, 2),
            distance_decay: Rational::one(),
            max_contributing_depth: 2,
            convergence_epsilon: None,
            canonical_principal_budgets: BTreeMap::from([
                (HUMAN_CLASS.to_string(), Rational::new(1, 2)),
                (COMMON_CONTROL_CLASS.to_string(), Rational::new(1, 2)),
            ]),
            dependency_discounts: BTreeMap::from([("independent".to_string(), Rational::one())]),
        },
        resource_budget: ResourceBudget {
            max_nodes: 10_000,
            max_edges: 20_000,
            max_trace_atoms: 1_000_000,
            max_iterations: 8,
        },
    })
}

/// The observations the pipeline excludes from support: canonical rows whose
/// adverse count is not strictly exceeded by the affirmative count.
fn excluded_adverse(snapshot: &ConsumerSnapshot) -> Result<Vec<ConsumerObservation>, OracleError> {
    Ok(canonical_observations(&snapshot.observations)?
        .into_iter()
        .filter(|observation| observation.positive <= observation.negative)
        .collect())
}

fn run_pipeline(snapshot: &ConsumerSnapshot) -> Result<ArtifactEnvelope, OracleError> {
    let manifest = snapshot_to_manifest(snapshot)?;
    let envelope = execute(&manifest)?;
    if envelope.artifact.publication_state != ORACLE_PUBLICATION_STATE
        || envelope.artifact.production_authorized
    {
        return Err(OracleError::Refused(
            "consumer pipeline run escaped its experimental quarantine".into(),
        ));
    }
    Ok(envelope)
}

// --------------------------------------------------------------------------
// The attribution algorithm under test.
//
// The oracle already records, for every node, terminal trace atoms whose keys
// name the originating anchor group and every hop. Attribution is therefore
// pure bookkeeping over recorded facts: group the node's terminal atoms by
// anchor group and sum. Nothing is estimated.
// --------------------------------------------------------------------------

/// Per-anchor-group contribution to one node's terminal value.
fn attribute(
    envelope: &ArtifactEnvelope,
    node: &str,
) -> Result<BTreeMap<String, Rational>, OracleError> {
    let ledger = envelope
        .artifact
        .iterations
        .last()
        .and_then(|iteration| iteration.nodes.iter().find(|ledger| ledger.node == node))
        .ok_or_else(|| OracleError::Conservation(format!("terminal node {node} missing")))?;
    let mut contributions = BTreeMap::<String, Rational>::new();
    for atom in &ledger.atoms {
        let current = contributions
            .get(&atom.trace.anchor_group)
            .cloned()
            .unwrap_or_else(Rational::zero);
        contributions.insert(atom.trace.anchor_group.clone(), &current + &atom.mass);
    }
    Ok(contributions)
}

fn terminal_value(envelope: &ArtifactEnvelope, node: &str) -> Rational {
    envelope
        .artifact
        .iterations
        .last()
        .and_then(|iteration| iteration.nodes.iter().find(|ledger| ledger.node == node))
        .map(|ledger| ledger.value.clone())
        .expect("terminal node must exist")
}

// --------------------------------------------------------------------------
// The makeup consumer fixture: a ten-person team, two designated anchors, a
// small management pair under one controller, and a web of observations.
// --------------------------------------------------------------------------

fn person(index: usize) -> String {
    format!("person-{index:02}")
}

fn makeup_snapshot() -> ConsumerSnapshot {
    let subjects: Vec<String> = (0..10).map(person).collect();
    let mut roster = BTreeMap::new();
    for index in 0..10 {
        roster.insert(person(index), format!("employee:{index:02}"));
    }
    // Persons 3 and 4 are two accounts of one manager.
    roster.insert(person(3), "employee:manager".into());
    roster.insert(person(4), "employee:manager".into());

    let anchors = vec![
        AnchorDesignation {
            subject: person(0),
            raw_weight: Rational::one(),
        },
        AnchorDesignation {
            subject: person(1),
            raw_weight: Rational::one(),
        },
    ];

    let mut observations = Vec::new();
    let mut observe = |source: usize, target: usize, positive: u32, negative: u32| {
        observations.push(ConsumerObservation {
            source: person(source),
            target: person(target),
            dependency: format!("review:{source:02}:{target:02}"),
            positive,
            negative,
        });
    };
    // Both anchors observed the same mid-layer people.
    observe(0, 2, 3, 1);
    observe(1, 2, 4, 0);
    observe(0, 3, 2, 0);
    observe(1, 4, 2, 0);
    // The manager's two accounts both support person 5.
    observe(3, 5, 3, 0);
    observe(4, 5, 3, 0);
    // Independent support into persons 6 and 7.
    observe(2, 6, 2, 0);
    observe(2, 7, 1, 1);
    // Adverse-majority and refused shapes that must be excluded from support.
    observe(0, 8, 1, 3);
    observe(1, 9, 0, 2);

    let display_names = (0..10)
        .map(|index| (person(index), format!("Employee Number {index}")))
        .collect();

    ConsumerSnapshot {
        consumer_id: "consumer:makeup-platform".into(),
        snapshot_epoch: "consumer-snapshot-epoch:1".into(),
        subjects,
        roster,
        anchors,
        observations,
        display_names,
    }
}

// --------------------------------------------------------------------------
// P1: the whole chain, end to end.
// --------------------------------------------------------------------------

#[test]
fn makeup_snapshot_flows_through_the_whole_chain() {
    let snapshot = makeup_snapshot();
    let manifest = snapshot_to_manifest(&snapshot).unwrap();

    // Roster derivation held: the manager's two accounts share one budget,
    // everyone else is independent, nobody is unknown.
    assert_eq!(
        manifest
            .nodes
            .iter()
            .filter(|node| node.budget_key == "control-group:employee:manager")
            .count(),
        2
    );
    assert_eq!(
        manifest
            .nodes
            .iter()
            .filter(|node| node.control_disposition == ControlDisposition::KnownIndependent)
            .count(),
        8
    );
    assert!(manifest.nodes.iter().all(|node| !matches!(
        node.control_disposition,
        ControlDisposition::UnknownOrUnavailable { .. }
    )));

    // Adverse-majority observations never become edges; the oracle refuses
    // ineligible edges, so exclusion is the adapter's duty and it is counted
    // rather than silent.
    assert_eq!(manifest.edges.len(), 7);
    assert!(manifest.edges.iter().all(|edge| edge.eligible_affirmative));
    let excluded = excluded_adverse(&snapshot).unwrap();
    // Three exclusions, not two: the tied observation (one affirmative, one
    // adverse) is excluded as well, because support requires a strict
    // affirmative majority. A tie is not support.
    assert_eq!(
        excluded.len(),
        3,
        "both adverse-majority observations and the tie are visibly excluded"
    );
    assert!(
        excluded
            .iter()
            .any(|observation| observation.positive == observation.negative),
        "the tie is among the exclusions"
    );
    assert!(
        excluded
            .iter()
            .all(|observation| observation.positive <= observation.negative)
    );
    assert_eq!(
        manifest.edges.len() + excluded.len(),
        10,
        "admitted plus excluded covers every canonical observation"
    );

    let envelope = run_pipeline(&snapshot).unwrap();
    assert_eq!(
        envelope.artifact.publication_state,
        ORACLE_PUBLICATION_STATE
    );
    assert!(!envelope.artifact.production_authorized);
    assert!(terminal_value(&envelope, &person(2)) > Rational::zero());
    assert!(terminal_value(&envelope, &person(5)) > Rational::zero());

    // Determinism across five rebuilds.
    let bytes = serde_json::to_vec(&manifest).unwrap();
    for _ in 0..5 {
        let again = snapshot_to_manifest(&snapshot).unwrap();
        assert_eq!(serde_json::to_vec(&again).unwrap(), bytes);
        assert_eq!(
            run_pipeline(&snapshot).unwrap().artifact_sha256,
            envelope.artifact_sha256
        );
    }
}

// --------------------------------------------------------------------------
// P2: incomplete roster; display metadata cannot leak.
// --------------------------------------------------------------------------

#[test]
fn incomplete_roster_refuses_and_display_metadata_cannot_leak() {
    let mut incomplete = makeup_snapshot();
    incomplete.roster.remove(&person(7));
    let manifest = snapshot_to_manifest(&incomplete).unwrap();
    assert_eq!(
        manifest
            .nodes
            .iter()
            .find(|node| node.coordinate == person(7))
            .unwrap()
            .control_disposition,
        ControlDisposition::UnknownOrUnavailable {
            reason_class: ROSTER_ABSENT_REASON.into()
        }
    );
    let error = run_pipeline(&incomplete).unwrap_err();
    assert!(matches!(&error, OracleError::Refused(message)
        if message.contains("unknown-or-unavailable") && message.contains(ROSTER_ABSENT_REASON)));

    // Display names are not mechanism input: renaming everyone changes
    // neither the manifest bytes, nor the snapshot digest, nor the output.
    let baseline = makeup_snapshot();
    let baseline_manifest = snapshot_to_manifest(&baseline).unwrap();
    let baseline_run = run_pipeline(&baseline).unwrap();
    let mut renamed = baseline.clone();
    for name in renamed.display_names.values_mut() {
        *name = format!("Renamed {name}");
    }
    assert_ne!(baseline.display_names, renamed.display_names);
    let renamed_manifest = snapshot_to_manifest(&renamed).unwrap();
    assert_eq!(
        serde_json::to_vec(&baseline_manifest).unwrap(),
        serde_json::to_vec(&renamed_manifest).unwrap()
    );
    assert_eq!(
        baseline_manifest.snapshot_digest,
        renamed_manifest.snapshot_digest
    );
    assert_eq!(
        run_pipeline(&renamed).unwrap().artifact_sha256,
        baseline_run.artifact_sha256
    );

    // Positive control: a mechanism change must move the digest.
    let mut changed = baseline.clone();
    changed.observations[0].positive += 1;
    assert_ne!(
        snapshot_to_manifest(&changed).unwrap().snapshot_digest,
        baseline_manifest.snapshot_digest
    );
}

// --------------------------------------------------------------------------
// P3: duplicates and order.
// --------------------------------------------------------------------------

#[test]
fn observations_are_order_invariant_and_conflicting_duplicates_refuse() {
    let baseline = makeup_snapshot();
    let bytes = serde_json::to_vec(&snapshot_to_manifest(&baseline).unwrap()).unwrap();

    // Reordered and identically-duplicated observations change nothing.
    let mut reversed = baseline.clone();
    reversed.observations.reverse();
    let mut replayed = baseline.clone();
    replayed.observations.extend(baseline.observations.clone());
    for variant in [&reversed, &replayed] {
        assert_eq!(
            serde_json::to_vec(&snapshot_to_manifest(variant).unwrap()).unwrap(),
            bytes
        );
    }

    // A duplicate with one identity but different counts refuses.
    let mut conflicting = baseline.clone();
    let mut duplicate = conflicting.observations[0].clone();
    duplicate.positive += 1;
    conflicting.observations.push(duplicate);
    let error = snapshot_to_manifest(&conflicting).unwrap_err();
    assert!(matches!(&error, OracleError::Refused(message)
        if message.contains("conflicting duplicate observation")));

    // An observation with no observed count at all is invalid.
    let mut empty = baseline.clone();
    empty.observations.push(ConsumerObservation {
        source: person(0),
        target: person(6),
        dependency: "review:empty".into(),
        positive: 0,
        negative: 0,
    });
    assert!(matches!(
        snapshot_to_manifest(&empty).unwrap_err(),
        OracleError::Invalid(_)
    ));
}

// --------------------------------------------------------------------------
// P4: attribution conserves and names its receipts.
// --------------------------------------------------------------------------

#[test]
fn attribution_conserves_exactly_and_names_full_receipts() {
    let snapshot = makeup_snapshot();
    let envelope = run_pipeline(&snapshot).unwrap();

    let anchor_groups: BTreeSet<String> = (0..2)
        .map(|index| format!("anchor-group:{}", person(index)))
        .collect();

    for subject in &snapshot.subjects {
        let contributions = attribute(&envelope, subject).unwrap();
        // Conservation: contributions sum exactly to the node's value. No
        // estimate, no rounding, no unattributed remainder.
        assert_eq!(
            Rational::sum(contributions.values()),
            terminal_value(&envelope, subject),
            "attribution must conserve exactly for {subject}"
        );
        // Every contribution names a designated anchor group.
        for group in contributions.keys() {
            assert!(
                anchor_groups.contains(group),
                "contribution names an undesignated group {group}"
            );
        }
    }

    // Both anchors reached person 2, so both appear in its attribution.
    let shared = attribute(&envelope, &person(2)).unwrap();
    assert_eq!(shared.len(), 2, "both designated anchors reached person 2");
    assert!(shared.values().all(|mass| *mass > Rational::zero()));

    // Receipt completeness: every hop of every terminal atom names a source,
    // a control disposition, a budget key, both epochs and a dependency.
    let ledgers = &envelope.artifact.iterations.last().unwrap().nodes;
    let mut hop_count = 0usize;
    for ledger in ledgers {
        for atom in &ledger.atoms {
            for hop in &atom.trace.hops {
                hop_count += 1;
                assert!(!hop.source.is_empty());
                assert!(!hop.budget_key.is_empty());
                assert!(!hop.dependency_id.is_empty());
                assert!(!hop.source_participation_epoch.is_empty());
                assert!(!hop.source_person_provenance_epoch.is_empty());
                assert!(!matches!(
                    hop.control_disposition,
                    ControlDisposition::UnknownOrUnavailable { .. }
                ));
            }
        }
    }
    assert!(
        hop_count > 0,
        "the fixture must exercise real multi-hop atoms"
    );
}

// --------------------------------------------------------------------------
// P5: insider injection is exactly attributable.
// --------------------------------------------------------------------------

#[test]
fn insider_anchor_injection_is_exactly_attributable() {
    // The insider arm designates person 2 as a third anchor. The captured
    // gain of that designation is the difference in person 6's value.
    let baseline = makeup_snapshot();
    let mut insider = baseline.clone();
    insider.anchors.push(AnchorDesignation {
        subject: person(2),
        raw_weight: Rational::one(),
    });

    let baseline_run = run_pipeline(&baseline).unwrap();
    let insider_run = run_pipeline(&insider).unwrap();
    let insider_group = format!("anchor-group:{}", person(2));

    // Nothing in the baseline attributes to the insider group.
    for subject in &baseline.subjects {
        assert!(
            !attribute(&baseline_run, subject)
                .unwrap()
                .contains_key(&insider_group)
        );
    }

    // In the insider arm, the injection is exactly the insider group's
    // attributed contribution: what the insider bought is readable from the
    // artifact, not inferred.
    for subject in &insider.subjects {
        let contributions = attribute(&insider_run, subject).unwrap();
        let injected = contributions
            .get(&insider_group)
            .cloned()
            .unwrap_or_else(Rational::zero);
        assert_eq!(
            Rational::sum(contributions.values()),
            terminal_value(&insider_run, subject),
            "conservation must hold in the insider arm too"
        );
        if subject == &person(6) {
            assert!(
                injected > Rational::zero(),
                "the insider anchor reaches person 6 through its observation"
            );
        }
    }
}

// --------------------------------------------------------------------------
// P6 and P7: revocation.
// --------------------------------------------------------------------------

#[test]
fn revocation_removes_attributed_influence_completely() {
    // Three anchors, then revoke the third.
    let mut three = makeup_snapshot();
    three.anchors.push(AnchorDesignation {
        subject: person(2),
        raw_weight: Rational::one(),
    });
    let mut revoked = three.clone();
    revoked.anchors.retain(|anchor| anchor.subject != person(2));
    assert_eq!(revoked.anchors.len(), 2);

    let revoked_run = run_pipeline(&revoked).unwrap();
    let revoked_group = format!("anchor-group:{}", person(2));

    // No residue anywhere: not in any node's attribution, not in any sink
    // atom, not in any route driven by the revoked anchor's restart.
    for subject in &revoked.subjects {
        assert!(
            !attribute(&revoked_run, subject)
                .unwrap()
                .contains_key(&revoked_group),
            "revoked influence must vanish from {subject}"
        );
    }
    let terminal = revoked_run.artifact.iterations.last().unwrap();
    for ledger in &terminal.nodes {
        for atom in &ledger.atoms {
            assert_ne!(atom.trace.anchor_group, revoked_group);
        }
    }
    for ledger in &terminal.sinks {
        for atom in &ledger.atoms {
            assert_ne!(atom.trace.anchor_group, revoked_group);
        }
    }
    assert!(
        revoked_run
            .artifact
            .anchor_vector
            .get(&person(2))
            .cloned()
            .unwrap_or_else(Rational::zero)
            .is_zero(),
        "the revoked subject holds no anchor mass"
    );

    // The revoked snapshot is byte-identical in behavior to one that never
    // designated the third anchor at all: revocation leaves no ghost.
    let never = makeup_snapshot();
    assert_eq!(
        run_pipeline(&never).unwrap().artifact_sha256,
        revoked_run.artifact_sha256,
        "revoking must equal never having designated"
    );
}

#[test]
fn revocation_redistributes_share_to_survivors_and_is_pinned() {
    let mut three = makeup_snapshot();
    three.anchors.push(AnchorDesignation {
        subject: person(2),
        raw_weight: Rational::one(),
    });
    let three_run = run_pipeline(&three).unwrap();
    let two_run = run_pipeline(&makeup_snapshot()).unwrap();

    // The oracle normalizes anchor weights to sum one, so revoking one of
    // three equal anchors scales every surviving anchor's restart share from
    // 1/3 to 1/2. Survivors gain influence when a peer is revoked.
    let survivor_groups: Vec<String> = (0..2)
        .map(|index| format!("anchor-group:{}", person(index)))
        .collect();
    let mut grew = 0usize;
    for subject in &three.subjects {
        let before = attribute(&three_run, subject).unwrap();
        let after = attribute(&two_run, subject).unwrap();
        for group in &survivor_groups {
            let contribution_before = before.get(group).cloned().unwrap_or_else(Rational::zero);
            let contribution_after = after.get(group).cloned().unwrap_or_else(Rational::zero);
            assert!(
                contribution_after >= contribution_before,
                "a survivor's contribution must not shrink on revocation"
            );
            if contribution_after > contribution_before {
                grew += 1;
                // Pinned: absent binding clips, the growth is exactly the
                // normalization ratio (1/2)/(1/3) = 3/2.
                assert_eq!(
                    contribution_after,
                    &contribution_before * &Rational::new(3, 2),
                    "survivor growth is exactly the normalization ratio for {subject}"
                );
            }
        }
    }
    assert!(grew > 0, "revocation must visibly grow surviving shares");

    // The pinned consequence, stated as a fact the consumer must be told:
    // absolute scores are not comparable across revocation events. Person 5's
    // value changes even though nothing about person 5 changed.
    assert_ne!(
        terminal_value(&three_run, &person(5)),
        terminal_value(&two_run, &person(5)),
        "an untouched person's absolute score moves when an unrelated anchor is revoked"
    );

    // What does survive revocation: relative comparison under the same anchor
    // set. Person 2 outranks person 7 in both worlds.
    for run in [&three_run, &two_run] {
        assert!(terminal_value(run, &person(2)) > terminal_value(run, &person(7)));
    }
}

// --------------------------------------------------------------------------
// P9: the revocation-stable score.
//
// The pinned normalization effect looked like a limitation to accept:
// absolute scores move when an unrelated anchor is revoked. Probing the
// hypothesis that contributions are linear in normalized anchor weight found
// a remedy instead. Budget clipping acts on the operator, not on the flowing
// per-anchor mass, so each anchor group's contribution divided by its
// normalized weight is exactly invariant across revocation, including under
// binding clips. Reporting that anchor-relative vector gives the consumer a
// score that revocation cannot move.
// --------------------------------------------------------------------------

/// Per-anchor-group contribution divided by the group's normalized restart
/// weight: the revocation-stable score.
fn anchor_relative_scores(
    envelope: &ArtifactEnvelope,
    subject: &str,
    anchor_count: i64,
) -> BTreeMap<String, Rational> {
    attribute(envelope, subject)
        .unwrap()
        .into_iter()
        .map(|(group, contribution)| (group, &contribution * &Rational::new(anchor_count, 1)))
        .collect()
}

#[test]
fn anchor_relative_scores_are_exactly_revocation_invariant() {
    // Arm pairs: the plain fixture, and a clip-heavy fixture where the
    // manager's shared budget and three personal budgets all bind.
    let plain = makeup_snapshot();
    let mut clipped = makeup_snapshot();
    let mut observe = |source: usize, target: usize, positive: u32, negative: u32| {
        clipped.observations.push(ConsumerObservation {
            source: person(source),
            target: person(target),
            dependency: format!("extra:{source:02}:{target:02}"),
            positive,
            negative,
        });
    };
    observe(0, 3, 5, 0);
    observe(0, 4, 5, 0);
    observe(3, 6, 5, 0);
    observe(4, 6, 5, 0);

    for (label, two) in [("plain", plain), ("clipped", clipped)] {
        let mut three = two.clone();
        three.anchors.push(AnchorDesignation {
            subject: person(2),
            raw_weight: Rational::one(),
        });
        let two_run = run_pipeline(&two).unwrap();
        let three_run = run_pipeline(&three).unwrap();

        // The clip-heavy arm must actually clip, or it proves nothing.
        if label == "clipped" {
            let bound = two_run
                .artifact
                .principal_budget_sinks
                .iter()
                .filter(|sink| !sink.clipped_mass.is_zero())
                .count();
            assert!(
                bound >= 4,
                "the clip fixture must bind budgets, got {bound}"
            );
        }

        // Clipping acts on the operator, not on the flowing per-anchor mass:
        // the budget sinks are identical across the two anchor sets.
        assert_eq!(
            two_run.artifact.principal_budget_sinks, three_run.artifact.principal_budget_sinks,
            "{label}: budget sinks must not depend on the anchor set"
        );

        for subject in &two.subjects {
            let stable_two = anchor_relative_scores(&two_run, subject, 2);
            let stable_three = anchor_relative_scores(&three_run, subject, 3);
            for index in 0..2usize {
                let group = format!("anchor-group:{}", person(index));
                assert_eq!(
                    stable_two
                        .get(&group)
                        .cloned()
                        .unwrap_or_else(Rational::zero),
                    stable_three
                        .get(&group)
                        .cloned()
                        .unwrap_or_else(Rational::zero),
                    "{label}: anchor-relative score must be revocation-invariant \
                     for {subject} under {group}"
                );
            }
        }

        // The absolute value still moves, so the invariance is a property of
        // the anchor-relative report, not an accident of an inert fixture.
        assert_ne!(
            terminal_value(&three_run, &person(5)),
            terminal_value(&two_run, &person(5))
        );
    }
}
