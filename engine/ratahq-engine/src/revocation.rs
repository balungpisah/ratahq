//! Revocation semantics and the revocation-stable anchor-relative score.
//!
//! This module implements gates P6, P7 and P9 of
//! `gates/standing-anchor-assurance/leaf-consumer-pipeline-attribution.md` as decided,
//! over the two boundaries this crate already owns: the [`ObservationSnapshot`] head of
//! the pipeline and the [`ExecutionArtifact`] executor boundary. It executes nothing and
//! opens no production door; everything here is exact bookkeeping and fail-closed audit.
//!
//! **What revocation is (P6).** Revoking an anchor removes that subject's anchor
//! DESIGNATION and nothing else. The population and the observations are untouched: the
//! ex-anchor stays an ordinary subject that may still observe, still be observed, and
//! still hold its own principal budget. The decided "no ghost" property is that the
//! manifest built from the revoked snapshot is byte-identical — same mechanism bytes,
//! same digest — to the manifest of a snapshot that never designated that anchor at all.
//! [`revoke_anchor`] produces exactly that snapshot, and refuses fail-closed when the
//! subject is not a designated anchor or when removing it would leave the snapshot
//! anchorless.
//!
//! **What must not survive it (P6).** [`verify_residue_free`] audits an executed artifact
//! for any surviving mention of the revoked anchor group: in a node atom, in a sink atom,
//! in the anchor vector, or in a principal budget sink that names the group. Residue is a
//! typed refusal naming where it was found, never a warning, and a group the artifact has
//! never heard of is refused rather than certified clean.
//!
//! **The normalization consequence (P7).** Anchor weights are normalized to sum one, so
//! revoking one anchor rescales every surviving group's restart share by exactly the
//! normalization ratio: revoking one of three equal anchors scales survivors by exactly
//! `(1/2) / (1/3) = 3/2`. Both artifacts carry their anchor vectors, so the ratio is
//! checkable from them rather than asserted.
//!
//! **The stable score (P9), and how far it is proven.** The ledger records, and this
//! module repeats without softening it: *absolute scores are not comparable across
//! revocation events* — an untouched subject's value moves when an unrelated anchor is
//! revoked. The remedy is the anchor-relative vector computed by
//! [`anchor_relative_scores`]: each anchor group's contribution to a node divided by that
//! group's normalized restart weight. Its invariance across revocation is MEASURED on the
//! experiment's fixture families (the plain fixture and a clip-heavy one where at least
//! four budgets bind) and mechanism-explained — clipping acts on the operator's budgets,
//! not on the flowing per-anchor mass — and is **not** proven as a general theorem. The
//! anchor-relative vector is the consumer-facing stable score; the absolute value is not.
//!
//! Every artifact-consuming entry point here calls [`ExecutionArtifact::validate`] first.
//! An artifact that does not validate does not exist to this module, so in particular the
//! strictly-positive anchor weights that make the anchor-relative division total are a
//! checked precondition rather than an assumption.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    domain::SubjectId,
    error::EngineError,
    execution::{ExecutionArtifact, TraceAtom},
    pipeline::{ObservationSnapshot, anchor_subject_of},
    rational::{Rational, bounded_sum},
};

/// Revoke one subject's anchor designation, returning the revoked snapshot.
///
/// Only the designation is removed. `subjects`, `observations` and the display annex are
/// carried through verbatim, because the ex-anchor remains an ordinary member of the
/// population — revocation withdraws an operator designation, it does not delete a person.
///
/// Fail-closed refusals:
/// - [`EngineError::SubjectNotDesignatedAnchor`] when the subject holds no designation, so
///   a caller can never believe it revoked something it did not;
/// - [`EngineError::LastAnchorRevocation`] when the removal would empty the anchor set.
///   Propagation without an anchor has no origin, and an anchorless snapshot would refuse
///   later, further from the decision that caused it.
///
/// The decided identity (P6, "revocation leaves no ghost"): the manifest built from the
/// returned snapshot is byte-identical, digest included, to the manifest of a snapshot
/// that never designated that anchor at all.
pub fn revoke_anchor(
    snapshot: &ObservationSnapshot,
    subject: &SubjectId,
) -> Result<ObservationSnapshot, EngineError> {
    let mut seen = std::collections::BTreeSet::new();
    for designation in &snapshot.anchors {
        if !seen.insert(&designation.subject) {
            // A duplicated designation is a malformed snapshot; revocation refuses it
            // rather than silently deduplicating, exactly as manifest construction does.
            return Err(EngineError::DuplicateAnchorDesignation {
                subject: designation.subject.to_string(),
            });
        }
    }
    let designated = snapshot
        .anchors
        .iter()
        .filter(|designation| &designation.subject == subject)
        .count();
    if designated == 0 {
        return Err(EngineError::SubjectNotDesignatedAnchor {
            subject: subject.to_string(),
        });
    }
    if snapshot.anchors.len() == designated {
        return Err(EngineError::LastAnchorRevocation {
            subject: subject.to_string(),
        });
    }
    let mut revoked = snapshot.clone();
    revoked
        .anchors
        .retain(|designation| &designation.subject != subject);
    Ok(revoked)
}

/// Audit an executed artifact for any surviving trace of a revoked anchor group.
///
/// The artifact is validated first; an invalid artifact refuses before any audit claim is
/// made, so a "residue-free" answer is never produced about a structure that was never
/// checked.
///
/// Residue is refused wherever the revoked group can still be named:
/// - any node terminal's trace atoms;
/// - any sink terminal's trace atoms — sinks absorb mass that never reached a node, and an
///   audit that only looked at nodes would miss exactly that mass;
/// - any principal budget sink whose budget key or budget class names the revoked group;
/// - the anchor vector, whose keys are the designated groups.
///
/// The carriers are audited in that order, most specific first. [`ExecutionArtifact`]
/// validation already ties every atom's group to the anchor vector, so an artifact with
/// surviving atoms necessarily also has the surviving vector entry; reporting the atom
/// first names the place a reader must actually go to fix it, and the bare vector entry —
/// a designation retained after every trace of its mass is gone — is still reported on its
/// own when it is the only thing left.
///
/// Deliberately NOT residue: a hop receipt whose `source` is the ex-anchor subject, and a
/// plain per-subject principal budget sink keyed `principal:<ex-anchor>`. Revocation
/// removes a designation, not a person: the ex-anchor may still be an ordinary source of
/// support and still spends its own budget. Flagging those would refuse correct artifacts.
///
/// A clean verdict needs a group that existed: `revoked_group` must be
/// [`crate::pipeline::anchor_group_of`] of a subject the artifact still names, as a node
/// terminal or as a hop endpoint. Otherwise the audit refuses with
/// [`EngineError::UnknownAnchorGroup`], because "no trace survives" is vacuously true of a
/// group nobody ever held — a typo would certify clean.
pub fn verify_residue_free(
    artifact: &ExecutionArtifact,
    revoked_group: &str,
) -> Result<(), EngineError> {
    artifact.validate()?;
    if revoked_group.trim().is_empty() {
        return Err(EngineError::InvalidIdentifier {
            field: "revoked_group",
            reason: "must be nonempty".to_owned(),
        });
    }

    let residue = |location: String| EngineError::RevocationResidue {
        group: revoked_group.to_owned(),
        location,
    };

    for node in &artifact.nodes {
        if let Some(index) = atom_index_naming(&node.atoms, revoked_group) {
            return Err(residue(format!("node {} atom {index}", node.subject)));
        }
    }
    for sink in &artifact.sinks {
        if let Some(index) = atom_index_naming(&sink.atoms, revoked_group) {
            return Err(residue(format!("sink {} atom {index}", sink.sink)));
        }
    }
    for sink in &artifact.principal_budget_sinks {
        if sink.budget_key == revoked_group || sink.budget_class == revoked_group {
            return Err(residue(format!(
                "principal budget sink {}",
                sink.budget_key
            )));
        }
    }
    if artifact.anchor_vector.contains_key(revoked_group) {
        return Err(residue("the anchor vector".to_owned()));
    }
    let known = anchor_subject_of(revoked_group).is_some_and(|subject| {
        let hops = || {
            artifact
                .nodes
                .iter()
                .flat_map(|node| &node.atoms)
                .chain(artifact.sinks.iter().flat_map(|sink| &sink.atoms))
                .flat_map(|atom| &atom.hops)
        };
        artifact.nodes.iter().any(|node| node.subject == subject)
            || hops().any(|hop| hop.source == subject || hop.target == subject)
    });
    if !known {
        return Err(EngineError::UnknownAnchorGroup {
            group: revoked_group.to_owned(),
        });
    }
    Ok(())
}

/// The position of the first atom originating from `group`, if any.
fn atom_index_naming(atoms: &[TraceAtom], group: &str) -> Option<usize> {
    atoms.iter().position(|atom| atom.anchor_group == group)
}

/// The anchor-relative score report: for every node and every designated anchor group,
/// that node's mass from that group divided by the group's normalized restart weight.
///
/// The report is dense — every node carries an entry for every designated group, zero
/// included — so two reports taken across a revocation are compared directly, without a
/// caller having to decide what an absent key meant.
///
/// It binds the manifest digest and the anchor vector it was computed from, because the
/// score is only meaningful relative to a stated anchor set.
///
/// Honest scope, per the register's accepted limitations: the invariance of these values
/// across revocation is measured on the experiment's fixture families and explained by the
/// mechanism (clipping acts on operator budgets, not on per-anchor mass); it is not proven
/// as a general theorem. Absolute node values remain non-comparable across revocation
/// events. This vector, not the absolute value, is the consumer-facing stable score.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorRelativeScores {
    /// The digest the scored artifact *declared*. This report is standalone bookkeeping over
    /// a validated artifact; it does not authenticate the digest against a stored manifest.
    /// Call [`crate::execution::ExecutionArtifact::verify_binding`] for that.
    pub manifest_sha256: String,
    /// The normalized restart weights the scores were divided by.
    pub anchor_vector: BTreeMap<String, Rational>,
    /// Subject → anchor group → anchor-relative score, canonically ordered.
    pub scores: BTreeMap<SubjectId, BTreeMap<String, Rational>>,
    /// Subject → anchor group → the raw per-group mass, before the division. Retained so
    /// the division is auditable and the P7 normalization statement is checkable against
    /// the same report.
    pub group_mass: BTreeMap<SubjectId, BTreeMap<String, Rational>>,
}

/// Compute the revocation-stable anchor-relative scores of an executed artifact.
///
/// For every node and every designated anchor group: the sum of that node's atom mass
/// carrying that group, divided by the group's normalized restart weight. The artifact is
/// validated first, which guarantees strictly positive weights, so the division is total
/// and no zero-denominator case can arise. This is standalone bookkeeping: the returned
/// [`AnchorRelativeScores::manifest_sha256`] is the artifact's declared digest and is not
/// authenticated against a stored manifest.
///
/// Per-group sums are computed locally from the artifact's own atoms; this module depends
/// on no attribution module.
pub fn anchor_relative_scores(
    artifact: &ExecutionArtifact,
) -> Result<AnchorRelativeScores, EngineError> {
    artifact.validate()?;

    let mut scores = BTreeMap::new();
    let mut group_mass = BTreeMap::new();
    for node in &artifact.nodes {
        let mut atoms_by_group: BTreeMap<&str, Vec<&Rational>> = BTreeMap::new();
        for atom in &node.atoms {
            atoms_by_group
                .entry(atom.anchor_group.as_str())
                .or_default()
                .push(&atom.mass);
        }
        // Dense in the designated groups: an unmentioned group scores exactly zero.
        // Validation already refused atoms of undesignated groups.
        let mut mass = BTreeMap::new();
        let mut relative = BTreeMap::new();
        for (group, weight) in &artifact.anchor_vector {
            let group_total = bounded_sum(
                atoms_by_group.remove(group.as_str()).unwrap_or_default(),
                &format!("the {group} atoms of node {}", node.subject),
            )?;
            // Validation refuses non-positive weights, so this division cannot fail; it
            // refuses rather than panics if that ever changes.
            let score =
                group_total
                    .checked_div(weight)
                    .ok_or_else(|| EngineError::ArtifactRefused {
                        reason: format!("anchor group {group} has a zero weight"),
                    })?;
            if !group_total.is_encodable() {
                return Err(EngineError::DerivedValueUnencodable {
                    context: format!("group mass of node {} for group {group}", node.subject),
                });
            }
            if !score.is_encodable() {
                return Err(EngineError::DerivedValueUnencodable {
                    context: format!("anchor-relative score for group {group}"),
                });
            }
            mass.insert(group.clone(), group_total);
            relative.insert(group.clone(), score);
        }
        scores.insert(node.subject.clone(), relative);
        group_mass.insert(node.subject.clone(), mass);
    }

    Ok(AnchorRelativeScores {
        manifest_sha256: artifact.manifest_sha256.clone(),
        anchor_vector: artifact.anchor_vector.clone(),
        scores,
        group_mass,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::*;
    use crate::{
        domain::{ControlDisposition, ControllerId, OperatorPrincipal},
        execution::{
            EXECUTION_ARTIFACT_SCHEMA_VERSION, NodeTerminal, PrincipalBudgetSink, SinkTerminal,
            SourceHopReceipt,
        },
        pipeline::{
            AnchorDesignation, ConsumerId, DependencyId, DisplayAnnex, MechanismManifest,
            Observation, SnapshotEpoch, anchor_group_of,
        },
        roster::FirstPartyControlRoster,
    };

    fn person(index: usize) -> SubjectId {
        SubjectId::new(format!("person-{index:02}")).unwrap()
    }

    trait ScoreReadings {
        /// One subject's anchor-relative vector, or `None` when the artifact had no
        /// terminal for that subject at all; a present subject with no mass is all-zero.
        fn for_subject(&self, subject: &SubjectId) -> Option<&BTreeMap<String, Rational>>;
    }

    impl ScoreReadings for AnchorRelativeScores {
        fn for_subject(&self, subject: &SubjectId) -> Option<&BTreeMap<String, Rational>> {
            self.scores.get(subject)
        }
    }

    /// The exact factor by which a surviving anchor group's normalized restart weight changed
    /// across a revocation: `after_weight / before_weight`.
    ///
    /// This is the consumer-facing consequence of P7 made checkable. Because anchor weights
    /// are normalized to sum one, every surviving group's share scales by exactly this ratio;
    /// revoking one of three equal anchors gives `(1/2) / (1/3) = 3/2`.
    ///
    /// Both artifacts are validated first. The group must survive: it must appear in BOTH
    /// anchor vectors, or the request refuses with [`EngineError::AnchorGroupAbsent`] naming
    /// which side lacked it. There is no ratio for a group that was itself revoked, and
    /// returning one would invite the reader to treat a revoked group as merely rescaled.
    fn normalization_ratio(
        before: &ExecutionArtifact,
        after: &ExecutionArtifact,
        group: &str,
    ) -> Result<Rational, EngineError> {
        before.validate()?;
        after.validate()?;
        let before_weight =
            before
                .anchor_vector
                .get(group)
                .ok_or_else(|| EngineError::AnchorGroupAbsent {
                    group: group.to_owned(),
                    side: "before",
                })?;
        let after_weight =
            after
                .anchor_vector
                .get(group)
                .ok_or_else(|| EngineError::AnchorGroupAbsent {
                    group: group.to_owned(),
                    side: "after",
                })?;
        // Validation guarantees strictly positive weights; checked division keeps the
        // fail-closed contract total rather than resting on a panic path.
        let ratio = after_weight.checked_div(before_weight).ok_or_else(|| {
            EngineError::AnchorGroupAbsent {
                group: group.to_owned(),
                side: "before",
            }
        })?;
        if !ratio.is_encodable() {
            return Err(EngineError::DerivedValueUnencodable {
                context: format!("normalization ratio for group {group}"),
            });
        }
        Ok(ratio)
    }

    fn group(index: usize) -> String {
        anchor_group_of(&person(index))
    }

    // Snapshot fixtures (A).

    fn observation(source: usize, target: usize, affirmative: u32, adverse: u32) -> Observation {
        Observation {
            source: person(source),
            target: person(target),
            dependency: DependencyId::new(format!("review.{source:02}.{target:02}")).unwrap(),
            affirmative,
            adverse,
        }
    }

    fn designation(index: usize) -> AnchorDesignation {
        AnchorDesignation {
            subject: person(index),
            raw_weight: Rational::one(),
        }
    }

    /// Two designated anchors: the world that never designated person 02.
    fn never_designated() -> ObservationSnapshot {
        ObservationSnapshot {
            consumer_id: ConsumerId::new("consumer.makeup-platform").unwrap(),
            snapshot_epoch: SnapshotEpoch::new("consumer-snapshot-epoch.1").unwrap(),
            subjects: (0..8).map(person).collect(),
            anchors: vec![designation(0), designation(1)],
            observations: vec![
                observation(0, 2, 3, 1),
                observation(1, 2, 4, 0),
                observation(0, 3, 2, 0),
                observation(1, 4, 2, 0),
                observation(2, 6, 2, 0),
                observation(2, 7, 1, 1),
            ],
            display: DisplayAnnex {
                subject_labels: (0..8)
                    .map(|index| (person(index).to_string(), format!("Employee {index}")))
                    .collect(),
            },
        }
    }

    /// The same world with person 02 additionally designated.
    fn three_anchors() -> ObservationSnapshot {
        let mut snapshot = never_designated();
        snapshot.anchors.push(designation(2));
        snapshot
    }

    fn roster() -> FirstPartyControlRoster {
        let mut entries = BTreeMap::new();
        for index in 0..8 {
            entries.insert(
                person(index),
                ControllerId::new(format!("employee.{index:02}")).unwrap(),
            );
        }
        FirstPartyControlRoster {
            operator_principal: OperatorPrincipal::new("operator-principal").unwrap(),
            entries,
        }
    }

    fn manifest(snapshot: &ObservationSnapshot) -> MechanismManifest {
        snapshot.to_mechanism_manifest(&roster()).unwrap()
    }

    // Artifact fixtures (B, C, D).

    fn hop(source: usize, target: usize) -> SourceHopReceipt {
        SourceHopReceipt {
            source: person(source),
            target: person(target),
            influence_principal: format!("principal:{}", person(source)),
            control_disposition: ControlDisposition::KnownIndependent,
            budget_key: format!("principal:{}", person(source)),
            source_participation_epoch: format!("participation.{}", person(source)),
            source_person_provenance_epoch: format!("provenance.{}", person(source)),
            dependency: DependencyId::new(format!("review.{source:02}.{target:02}")).unwrap(),
        }
    }

    fn atom(anchor: usize, target: usize, mass: Rational) -> TraceAtom {
        TraceAtom {
            mass,
            anchor_group: group(anchor),
            hops: vec![hop(anchor, target)],
        }
    }

    fn node(subject: usize, atoms: Vec<TraceAtom>) -> NodeTerminal {
        NodeTerminal {
            subject: person(subject),
            value: Rational::sum(atoms.iter().map(|atom| &atom.mass)),
            atoms,
        }
    }

    fn artifact(
        anchor_vector: BTreeMap<String, Rational>,
        nodes: Vec<NodeTerminal>,
    ) -> ExecutionArtifact {
        ExecutionArtifact {
            schema_version: EXECUTION_ARTIFACT_SCHEMA_VERSION.to_owned(),
            manifest_sha256: format!("sha256:{}", "b".repeat(64)),
            publication_state: "quarantined-internal-experiment".to_owned(),
            production_authorized: false,
            anchor_vector,
            nodes,
            sinks: vec![SinkTerminal {
                sink: "sink:unreached".to_owned(),
                value: Rational::zero(),
                atoms: Vec::new(),
            }],
            principal_budget_sinks: vec![PrincipalBudgetSink {
                budget_key: format!("principal:{}", person(0)),
                budget_class: "human".to_owned(),
                input_mass: Rational::new(1, 2),
                allocated_mass: Rational::new(1, 2),
                clipped_mass: Rational::zero(),
                unused_budget: Rational::zero(),
            }],
        }
    }

    /// Three equal anchors at 1/3 each. Person 05 draws 1/12 from group 00, 1/24 from
    /// group 01 and 1/8 from the group that is about to be revoked; person 07 draws
    /// nothing at all.
    fn before_artifact() -> ExecutionArtifact {
        artifact(
            (0..3)
                .map(|index| (group(index), Rational::new(1, 3)))
                .collect(),
            vec![
                node(
                    5,
                    vec![
                        atom(0, 5, Rational::new(1, 12)),
                        atom(1, 5, Rational::new(1, 24)),
                        atom(2, 5, Rational::new(1, 8)),
                    ],
                ),
                node(7, Vec::new()),
            ],
        )
    }

    /// The same world after revoking anchor 02: two anchors at 1/2 each, and every
    /// surviving contribution scaled by exactly the normalization ratio 3/2.
    fn after_artifact() -> ExecutionArtifact {
        artifact(
            (0..2)
                .map(|index| (group(index), Rational::new(1, 2)))
                .collect(),
            vec![
                node(
                    5,
                    vec![
                        atom(0, 5, Rational::new(1, 8)),
                        atom(1, 5, Rational::new(1, 16)),
                    ],
                ),
                node(7, Vec::new()),
            ],
        )
    }

    // A: snapshot-level revocation.

    #[test]
    fn revocation_leaves_no_ghost_in_the_manifest() {
        let three = three_anchors();
        let revoked = revoke_anchor(&three, &person(2)).unwrap();
        let never = never_designated();

        // Designation only: population, observations and display annex are untouched.
        assert_eq!(revoked.subjects, three.subjects);
        assert_eq!(revoked.observations, three.observations);
        assert_eq!(revoked.display, three.display);
        assert_eq!(revoked.anchors.len(), 2);
        assert!(revoked.anchors.iter().all(|a| a.subject != person(2)));

        // The decided identity: revoking equals never having designated, to the byte.
        let revoked_manifest = manifest(&revoked);
        let never_manifest = manifest(&never);
        assert_eq!(
            revoked_manifest.mechanism_bytes().unwrap(),
            never_manifest.mechanism_bytes().unwrap()
        );
        assert_eq!(
            revoked_manifest.mechanism_sha256,
            never_manifest.mechanism_sha256
        );
        assert_eq!(revoked_manifest.mechanism, never_manifest.mechanism);
        revoked_manifest.verify_digest().unwrap();

        // Positive control: the un-revoked world is a genuinely different mechanism, so
        // the identity above is not the trivial one.
        assert_ne!(
            manifest(&three).mechanism_sha256,
            revoked_manifest.mechanism_sha256
        );

        // Revocation is order-insensitive and idempotent in effect: revoking from a
        // reordered anchor list gives the same manifest.
        let mut reordered = three.clone();
        reordered.anchors.reverse();
        assert_eq!(
            manifest(&revoke_anchor(&reordered, &person(2)).unwrap()).mechanism_sha256,
            revoked_manifest.mechanism_sha256
        );
    }

    #[test]
    fn revoking_a_non_anchor_or_the_last_anchor_refuses() {
        let three = three_anchors();
        assert_eq!(
            revoke_anchor(&three, &person(5)).unwrap_err(),
            EngineError::SubjectNotDesignatedAnchor {
                subject: person(5).to_string()
            }
        );
        // A subject outside the population is likewise not a designated anchor.
        assert_eq!(
            revoke_anchor(&three, &SubjectId::new("ghost").unwrap()).unwrap_err(),
            EngineError::SubjectNotDesignatedAnchor {
                subject: "ghost".to_owned()
            }
        );

        let mut single = never_designated();
        single.anchors = vec![designation(0)];
        assert_eq!(
            revoke_anchor(&single, &person(0)).unwrap_err(),
            EngineError::LastAnchorRevocation {
                subject: person(0).to_string()
            }
        );
        // A duplicated designation is a malformed snapshot: revocation refuses it
        // outright rather than silently deduplicating, exactly as manifest construction
        // does.
        let mut duplicated = single.clone();
        duplicated.anchors.push(designation(0));
        assert_eq!(
            revoke_anchor(&duplicated, &person(0)).unwrap_err(),
            EngineError::DuplicateAnchorDesignation {
                subject: person(0).to_string()
            }
        );
    }

    // B: the residue audit.

    #[test]
    fn a_clean_revoked_artifact_is_residue_free() {
        // The ex-anchor remains an ordinary subject: a hop sourced from it and its own
        // principal budget sink are not residue, and its presence is what lets the audit
        // certify that the group it once held left no trace.
        let mut ordinary = after_artifact();
        ordinary
            .nodes
            .push(node(6, vec![atom(0, 6, Rational::new(1, 32))]));
        ordinary.nodes[2].atoms[0].hops = vec![hop(2, 6)];
        ordinary.principal_budget_sinks.push(PrincipalBudgetSink {
            budget_key: format!("principal:{}", person(2)),
            budget_class: "human".to_owned(),
            input_mass: Rational::new(1, 4),
            allocated_mass: Rational::new(1, 4),
            clipped_mass: Rational::zero(),
            unused_budget: Rational::zero(),
        });
        verify_residue_free(&ordinary, &group(2)).unwrap();

        // An ex-anchor that is only a terminal, never a hop endpoint, is known as well.
        let mut terminal_only = after_artifact();
        terminal_only.nodes.push(node(2, Vec::new()));
        verify_residue_free(&terminal_only, &group(2)).unwrap();
    }

    #[test]
    fn a_group_the_artifact_never_heard_of_is_refused_not_certified() {
        // The revoked artifact names person-02 nowhere, so it cannot certify anything about
        // person-02's group; neither can it about a typo or a malformed name.
        for group_name in [
            group(2),
            "anchor-group:person-99".to_owned(),
            "anchor-group:person-5".to_owned(),
            format!("{}x", group(0)),
            "person-05".to_owned(),
        ] {
            assert_eq!(
                verify_residue_free(&after_artifact(), &group_name).unwrap_err(),
                EngineError::UnknownAnchorGroup {
                    group: group_name.clone()
                },
                "{group_name}"
            );
        }
    }

    #[test]
    fn residue_is_detected_separately_in_every_carrier() {
        // Node atom carrier: the revoked group still originates a node's mass.
        assert_eq!(
            verify_residue_free(&before_artifact(), &group(2)).unwrap_err(),
            EngineError::RevocationResidue {
                group: group(2),
                location: format!("node {} atom 2", person(5)),
            }
        );

        // Sink atom carrier: no node mentions the group, but a sink still absorbs its
        // mass. An audit that stopped at nodes would call this clean.
        let mut sink_residue = before_artifact();
        sink_residue.nodes[0]
            .atoms
            .retain(|atom| atom.anchor_group != group(2));
        sink_residue.nodes[0].value =
            Rational::sum(sink_residue.nodes[0].atoms.iter().map(|atom| &atom.mass));
        sink_residue.sinks[0].atoms = vec![atom(2, 5, Rational::new(1, 8))];
        sink_residue.sinks[0].value = Rational::new(1, 8);
        sink_residue.validate().unwrap();
        assert_eq!(
            verify_residue_free(&sink_residue, &group(2)).unwrap_err(),
            EngineError::RevocationResidue {
                group: group(2),
                location: "sink sink:unreached atom 0".to_owned(),
            }
        );

        // Anchor vector carrier alone: every trace of the group's mass is gone, but the
        // designation itself was never withdrawn.
        let mut vector_residue = sink_residue.clone();
        vector_residue.sinks[0].atoms.clear();
        vector_residue.sinks[0].value = Rational::zero();
        vector_residue.validate().unwrap();
        assert_eq!(
            verify_residue_free(&vector_residue, &group(2)).unwrap_err(),
            EngineError::RevocationResidue {
                group: group(2),
                location: "the anchor vector".to_owned(),
            }
        );

        // Principal budget sink carrier: the designation and every atom are gone, but a
        // governed budget still names the revoked group.
        let mut budget_residue = after_artifact();
        budget_residue
            .principal_budget_sinks
            .push(PrincipalBudgetSink {
                budget_key: group(2),
                budget_class: "human".to_owned(),
                input_mass: Rational::new(1, 4),
                allocated_mass: Rational::new(1, 4),
                clipped_mass: Rational::zero(),
                unused_budget: Rational::zero(),
            });
        budget_residue.validate().unwrap();
        assert_eq!(
            verify_residue_free(&budget_residue, &group(2)).unwrap_err(),
            EngineError::RevocationResidue {
                group: group(2),
                location: format!("principal budget sink {}", group(2)),
            }
        );
        // Also caught when only the budget class names it.
        let mut class_residue = after_artifact();
        class_residue
            .principal_budget_sinks
            .push(PrincipalBudgetSink {
                budget_key: "principal:person-09".to_owned(),
                budget_class: group(2),
                input_mass: Rational::zero(),
                allocated_mass: Rational::zero(),
                clipped_mass: Rational::zero(),
                unused_budget: Rational::zero(),
            });
        assert!(matches!(
            verify_residue_free(&class_residue, &group(2)).unwrap_err(),
            EngineError::RevocationResidue { .. }
        ));
    }

    #[test]
    fn the_residue_audit_refuses_before_it_can_report_clean() {
        // An artifact claiming production authority never receives a residue verdict.
        let mut authorized = after_artifact();
        authorized.production_authorized = true;
        assert!(matches!(
            verify_residue_free(&authorized, &group(2)).unwrap_err(),
            EngineError::ArtifactRefused { .. }
        ));

        // Neither does one whose anchor vector no longer sums to one.
        let mut unnormalized = after_artifact();
        unnormalized
            .anchor_vector
            .insert(group(3), Rational::new(1, 2));
        assert!(matches!(
            verify_residue_free(&unnormalized, &group(2)).unwrap_err(),
            EngineError::ArtifactRefused { .. }
        ));

        // An empty group name is refused rather than vacuously satisfied.
        for empty in ["", "  "] {
            assert!(matches!(
                verify_residue_free(&after_artifact(), empty).unwrap_err(),
                EngineError::InvalidIdentifier { field, .. } if field == "revoked_group"
            ));
        }
    }

    // C: the anchor-relative stable score.

    #[test]
    fn anchor_relative_scores_are_revocation_invariant_while_absolute_values_move() {
        let before = before_artifact();
        let after = after_artifact();
        let before_scores = anchor_relative_scores(&before).unwrap();
        let after_scores = anchor_relative_scores(&after).unwrap();

        // The absolute value of an untouched subject moves: 1/4 before, 3/16 after. This
        // is the accepted limitation, pinned rather than papered over.
        assert_eq!(before.nodes[0].value, Rational::new(1, 4));
        assert_eq!(after.nodes[0].value, Rational::new(3, 16));
        assert_ne!(before.nodes[0].value, after.nodes[0].value);

        // The anchor-relative vector of that same subject is identical across the
        // revocation, exactly: 1/4 under group 00 and 1/8 under group 01, in both worlds.
        for group_index in 0..2 {
            let key = group(group_index);
            assert_eq!(
                before_scores.for_subject(&person(5)).unwrap().get(&key),
                after_scores.for_subject(&person(5)).unwrap().get(&key),
                "anchor-relative score must be revocation-invariant under {key}"
            );
        }
        assert_eq!(
            after_scores.for_subject(&person(5)).unwrap().get(&group(0)),
            Some(&Rational::new(1, 4))
        );
        assert_eq!(
            after_scores.for_subject(&person(5)).unwrap().get(&group(1)),
            Some(&Rational::new(1, 8))
        );

        // The report is dense: a subject with no mass scores exactly zero under every
        // designated group, which is a stated fact, not an absent key.
        let empty = after_scores.for_subject(&person(7)).unwrap();
        assert_eq!(empty.len(), 2);
        assert!(empty.values().all(Rational::is_zero));
        assert_eq!(before_scores.for_subject(&person(7)).unwrap().len(), 3);

        // The revoked group is gone from the after-report entirely.
        assert!(!after_scores.anchor_vector.contains_key(&group(2)));
        assert!(
            !after_scores
                .for_subject(&person(5))
                .unwrap()
                .contains_key(&group(2))
        );

        // The retained raw mass reproduces the node's value exactly, so the division is
        // auditable rather than asserted.
        assert_eq!(
            Rational::sum(before_scores.group_mass[&person(5)].values()),
            before.nodes[0].value
        );

        // Mutation guard: dropping the weight normalization destroys the invariance.
        assert_ne!(
            before_scores.group_mass[&person(5)][&group(0)],
            after_scores.group_mass[&person(5)][&group(0)]
        );

        // An unknown subject has no vector, distinct from an all-zero one.
        assert!(after_scores.for_subject(&person(3)).is_none());
    }

    #[test]
    fn an_unencodable_group_mass_refuses_with_a_typed_error() {
        // Two encodable masses of one group whose exact sum has a ~128-digit denominator;
        // the other group's masses bring the node value back to an encodable 2.
        let big_a = format!("1{}7", "0".repeat(58));
        let big_a_minus_one = format!("1{}6", "0".repeat(58));
        let big_b = format!("1{}9", "0".repeat(58));
        let big_b_minus_one = format!("1{}8", "0".repeat(58));
        let parse = |value: String| value.parse::<Rational>().unwrap();
        let mut artifact = after_artifact();
        let atoms = vec![
            atom(0, 5, parse(format!("1/{big_a}"))),
            atom(0, 5, parse(format!("1/{big_b}"))),
            atom(1, 5, parse(format!("{big_a_minus_one}/{big_a}"))),
            atom(1, 5, parse(format!("{big_b_minus_one}/{big_b}"))),
        ];
        artifact.nodes[0] = node(5, atoms);
        assert_eq!(artifact.nodes[0].value, Rational::new(2, 1));
        assert!(matches!(
            anchor_relative_scores(&artifact),
            Err(EngineError::DerivedValueUnencodable { context }) if context.starts_with("group mass")
        ));
    }

    #[test]
    fn anchor_relative_scoring_validates_the_artifact_first() {
        let mut authorized = after_artifact();
        authorized.production_authorized = true;
        assert!(matches!(
            anchor_relative_scores(&authorized).unwrap_err(),
            EngineError::ArtifactRefused { .. }
        ));

        let mut unnormalized = after_artifact();
        unnormalized
            .anchor_vector
            .insert(group(3), Rational::new(1, 2));
        assert!(matches!(
            anchor_relative_scores(&unnormalized).unwrap_err(),
            EngineError::ArtifactRefused { .. }
        ));
    }

    // D: the normalization statement.

    #[test]
    fn revoking_one_of_three_equal_anchors_scales_survivors_by_exactly_three_halves() {
        let before = before_artifact();
        let after = after_artifact();

        for index in 0..2 {
            assert_eq!(
                normalization_ratio(&before, &after, &group(index)).unwrap(),
                Rational::new(3, 2),
                "survivors scale by exactly (1/2)/(1/3)"
            );
        }

        // The consumer-facing consequence: every surviving group's contribution to an
        // untouched subject scaled by exactly that ratio.
        let before_scores = anchor_relative_scores(&before).unwrap();
        let after_scores = anchor_relative_scores(&after).unwrap();
        for index in 0..2 {
            let key = group(index);
            let ratio = normalization_ratio(&before, &after, &key).unwrap();
            assert_eq!(
                after_scores.group_mass[&person(5)][&key],
                &before_scores.group_mass[&person(5)][&key] * &ratio
            );
        }

        // A revoked group has no ratio, and the side that lacked it is named.
        assert_eq!(
            normalization_ratio(&before, &after, &group(2)).unwrap_err(),
            EngineError::AnchorGroupAbsent {
                group: group(2),
                side: "after",
            }
        );
        assert_eq!(
            normalization_ratio(&after, &before, &group(2)).unwrap_err(),
            EngineError::AnchorGroupAbsent {
                group: group(2),
                side: "before",
            }
        );
        assert_eq!(
            normalization_ratio(&before, &after, "anchor-group:nobody").unwrap_err(),
            EngineError::AnchorGroupAbsent {
                group: "anchor-group:nobody".to_owned(),
                side: "before",
            }
        );

        // Both artifacts are validated first.
        let mut authorized = after_artifact();
        authorized.production_authorized = true;
        assert!(matches!(
            normalization_ratio(&before, &authorized, &group(0)).unwrap_err(),
            EngineError::ArtifactRefused { .. }
        ));
        assert!(matches!(
            normalization_ratio(&authorized, &after, &group(0)).unwrap_err(),
            EngineError::ArtifactRefused { .. }
        ));

        // The identity case: no revocation, no rescaling.
        assert_eq!(
            normalization_ratio(&before, &before, &group(0)).unwrap(),
            Rational::one()
        );
    }

    // Determinism and serde.

    #[test]
    fn scores_are_deterministic_and_round_trip_through_serde() {
        let artifact = before_artifact();
        let expected = anchor_relative_scores(&artifact).unwrap();
        // The wire spelling of one subject's vector: masses 1/12, 1/24 and 1/8 over
        // weights of 1/3 each, as exact canonical rationals.
        assert_eq!(
            serde_json::to_value(&expected.scores[&person(5)]).unwrap(),
            serde_json::json!({
                group(0): "1/4",
                group(1): "1/8",
                group(2): "3/8",
            })
        );
        // Node order in the artifact is not identity of the report.
        let mut reordered = artifact.clone();
        reordered.nodes.reverse();
        reordered.nodes[1].atoms.reverse();
        assert_eq!(anchor_relative_scores(&reordered).unwrap(), expected);

        let encoded = serde_json::to_vec(&expected).unwrap();
        let decoded: AnchorRelativeScores = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(decoded, expected);
        assert_eq!(serde_json::to_vec(&decoded).unwrap(), encoded);
        // Unknown fields are refused rather than ignored.
        assert!(serde_json::from_str::<AnchorRelativeScores>(r#"{"unexpected": 1}"#).is_err());

        // The report binds the manifest it scored.
        assert_eq!(expected.manifest_sha256, artifact.manifest_sha256);
        assert_eq!(expected.anchor_vector, artifact.anchor_vector);
    }

    #[test]
    fn revoked_snapshots_round_trip_and_stay_deterministic() {
        let revoked = revoke_anchor(&three_anchors(), &person(2)).unwrap();
        let encoded = serde_json::to_vec(&revoked).unwrap();
        let decoded: ObservationSnapshot = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(decoded, revoked);
        assert_eq!(
            manifest(&decoded).mechanism_sha256,
            manifest(&revoked).mechanism_sha256
        );
        for _ in 0..3 {
            assert_eq!(
                revoke_anchor(&three_anchors(), &person(2)).unwrap(),
                revoked
            );
        }
    }
}
