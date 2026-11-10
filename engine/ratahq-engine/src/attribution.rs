//! Exact attribution over an executed artifact (gates P4-P5).
//!
//! Attribution is **pure bookkeeping over recorded facts**. The executor already wrote,
//! for every terminal, the trace atoms that compose its value, and every atom names the
//! anchor group it originated from together with its complete hop-receipt chain. This
//! module does exactly one thing with those facts: group each terminal's atoms by
//! `anchor_group` and sum them exactly, in arbitrary-precision rationals.
//!
//! What this module deliberately does NOT do:
//!
//! - it never infers a contribution, and never subtracts one run from another. An insider
//!   anchor's injection is read DIRECTLY from the artifact it was measured in — the
//!   contribution recorded under the insider's group in [`AttributionSet::subjects`] — which
//!   is the P5 reading "the attributed contribution equals the measured captured gain";
//! - it never estimates, rounds, or absorbs a remainder. Conservation is exact and
//!   fail-closed: if a terminal's per-group contributions do not sum to exactly that
//!   terminal's own recorded `value`, the whole attribution refuses with
//!   [`EngineError::AttributionUnconserved`]. There is no partial [`AttributionSet`];
//! - it never validates the artifact's provenance against a stored manifest.
//!   [`ExecutionArtifact::validate`] is called first, so an artifact that claims production
//!   authority, carries no canonical digest shape, or names an undesignated anchor group
//!   produces nothing at all. Every contribution therefore names a designated anchor group
//!   only, and every hop receipt in the exposed atoms is complete, because an artifact
//!   carrying an incomplete receipt does not exist to this crate.
//!   [`crate::execution::ExecutionArtifact::verify_binding`] is a separate authenticated
//!   check used at ingestion; this function does not call it, and
//!   [`AttributionSet::manifest_sha256`] is therefore the artifact's declared digest.
//!
//! Sinks are attributed exactly like nodes. Sinks absorb mass that reached no node, so a
//! revocation-residue check (gate P6) that scanned nodes only would miss residue parked in
//! a sink; both are therefore present in the same shape.
//!
//! Output is deterministic: terminals are keyed by `BTreeMap`, contributions by anchor
//! group, and the atoms inside one contribution keep the artifact's own order, so the
//! structure and its serde encoding are stable for a fixed artifact.
//!
//! Honest limit: attribution says which anchor group bought which part of a value, as the
//! executor recorded it. It says nothing about whether that recording is truthful, whether
//! an anchor deserved its designation, or whether an insider's injection was legitimate —
//! those remain operator questions the register records rather than solves.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    domain::SubjectId,
    error::EngineError,
    execution::{ExecutionArtifact, TraceAtom},
    rational::{Rational, bounded_sum},
};

/// One anchor group's exact contribution to one terminal, with the complete receipt
/// evidence it rests on: the very atoms that were summed, each carrying its full hop chain.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorContribution {
    /// The exact sum of `atoms`. Never rounded, never estimated.
    pub total: Rational,
    /// The atoms summed, in the artifact's own order. Each names its hop receipts.
    pub atoms: Vec<TraceAtom>,
}

/// One terminal's decomposition: its recorded value and the per-anchor-group contributions
/// that sum to exactly that value.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TerminalAttribution {
    /// The terminal's own recorded value, copied from the artifact, not recomputed.
    pub value: Rational,
    /// Contributions keyed by anchor group. Empty when the terminal carries no atoms,
    /// which a zero-valued terminal legitimately does.
    pub contributions: BTreeMap<String, AnchorContribution>,
}

/// The complete attribution of one executed artifact: every node terminal and every sink
/// terminal, decomposed by anchor group, bound to the manifest digest it was executed from.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AttributionSet {
    /// The `sha256:<hex>` digest the artifact *declared*. Standalone bookkeeping
    /// ([`crate::attribution::attribute`], [`crate::anchor_relative_scores`],
    /// [`crate::execution::ExecutionArtifact::validate`]) copies this field without proving
    /// it against a stored manifest. Authenticated binding is
    /// [`crate::execution::ExecutionArtifact::verify_binding`], which ingestion stores call.
    pub manifest_sha256: String,
    pub subjects: BTreeMap<SubjectId, TerminalAttribution>,
    pub sinks: BTreeMap<String, TerminalAttribution>,
}

/// Attribute one executed artifact exactly.
///
/// The artifact is validated first, fail-closed: an artifact that fails
/// [`ExecutionArtifact::validate`] produces no attribution at all. Then every node and sink
/// terminal is decomposed by summing its own trace atoms per anchor group, and each
/// decomposition must conserve exactly against the terminal's recorded value.
pub fn attribute(artifact: &ExecutionArtifact) -> Result<AttributionSet, EngineError> {
    artifact.validate()?;

    let mut subjects = BTreeMap::new();
    for node in &artifact.nodes {
        let attribution = decompose(&node.value, &node.atoms, &node.subject.to_string())?;
        subjects.insert(node.subject.clone(), attribution);
    }

    let mut sinks = BTreeMap::new();
    for sink in &artifact.sinks {
        let attribution = decompose(&sink.value, &sink.atoms, &format!("sink {}", sink.sink))?;
        sinks.insert(sink.sink.clone(), attribution);
    }

    Ok(AttributionSet {
        manifest_sha256: artifact.manifest_sha256.clone(),
        subjects,
        sinks,
    })
}

/// Group atoms by anchor group, sum exactly, and refuse any unattributed remainder.
fn decompose(
    value: &Rational,
    atoms: &[TraceAtom],
    terminal: &str,
) -> Result<TerminalAttribution, EngineError> {
    // Canonical output: atoms within one contribution are ordered by their serialized
    // form, so two artifacts differing only in same-group atom order produce
    // byte-identical attributions.
    let mut grouped: BTreeMap<&str, Vec<(Vec<u8>, &TraceAtom)>> = BTreeMap::new();
    for atom in atoms {
        let key =
            serde_json::to_vec(atom).map_err(|error| EngineError::DerivedValueUnencodable {
                context: format!("trace atom of {terminal}: {error}"),
            })?;
        grouped
            .entry(atom.anchor_group.as_str())
            .or_default()
            .push((key, atom));
    }
    let mut contributions = BTreeMap::new();
    for (group, mut keyed) in grouped {
        keyed.sort_by(|left, right| left.0.cmp(&right.0));
        let total = bounded_sum(
            keyed.iter().map(|(_, atom)| &atom.mass),
            &format!("the {group} atoms of {terminal}"),
        )?;
        // A typed refusal naming the terminal, rather than the serializer's generic one.
        if !total.is_encodable() {
            return Err(EngineError::DerivedValueUnencodable {
                context: format!("attribution total for {terminal}"),
            });
        }
        contributions.insert(
            group.to_owned(),
            AnchorContribution {
                total,
                atoms: keyed.into_iter().map(|(_, atom)| atom.clone()).collect(),
            },
        );
    }

    let attributed = bounded_sum(
        contributions
            .values()
            .map(|entry: &AnchorContribution| &entry.total),
        &format!("the contributions to {terminal}"),
    )?;
    if &attributed != value {
        return Err(EngineError::AttributionUnconserved {
            terminal: terminal.to_owned(),
            value: value.to_string(),
            attributed: attributed.to_string(),
        });
    }

    Ok(TerminalAttribution {
        value: value.clone(),
        contributions,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::{
        domain::ControlDisposition,
        execution::{
            EXECUTION_ARTIFACT_SCHEMA_VERSION, NodeTerminal, SinkTerminal, SourceHopReceipt,
        },
        pipeline::DependencyId,
    };

    const ANCHOR_00: &str = "anchor-group:person-00";
    const ANCHOR_01: &str = "anchor-group:person-01";

    /// Readings the tests take of an attribution. An absent terminal is `None`, distinct
    /// from a present terminal a group bought none of, which is `Some(zero)`.
    fn contribution(attribution: &TerminalAttribution, anchor_group: &str) -> Rational {
        attribution
            .contributions
            .get(anchor_group)
            .map_or_else(Rational::zero, |contribution| contribution.total.clone())
    }

    trait Readings {
        fn contribution_of(&self, subject: &SubjectId, anchor_group: &str) -> Option<Rational>;
        fn sink_contribution_of(&self, sink: &str, anchor_group: &str) -> Option<Rational>;
        fn names_anchor_group(&self, anchor_group: &str) -> bool;
    }

    impl Readings for AttributionSet {
        fn contribution_of(&self, subject: &SubjectId, anchor_group: &str) -> Option<Rational> {
            self.subjects
                .get(subject)
                .map(|attribution| contribution(attribution, anchor_group))
        }

        fn sink_contribution_of(&self, sink: &str, anchor_group: &str) -> Option<Rational> {
            self.sinks
                .get(sink)
                .map(|attribution| contribution(attribution, anchor_group))
        }

        fn names_anchor_group(&self, anchor_group: &str) -> bool {
            self.subjects
                .values()
                .chain(self.sinks.values())
                .any(|attribution| attribution.contributions.contains_key(anchor_group))
        }
    }

    fn subject(value: &str) -> SubjectId {
        SubjectId::new(value).unwrap()
    }

    fn hop(source: &str, target: &str, dependency: &str) -> SourceHopReceipt {
        SourceHopReceipt {
            source: subject(source),
            target: subject(target),
            influence_principal: format!("principal:{source}"),
            control_disposition: ControlDisposition::KnownIndependent,
            budget_key: format!("principal:{source}"),
            source_participation_epoch: format!("participation.{source}"),
            source_person_provenance_epoch: format!("provenance.{source}"),
            dependency: DependencyId::new(dependency).unwrap(),
        }
    }

    fn atom(mass: Rational, anchor_group: &str, hops: Vec<SourceHopReceipt>) -> TraceAtom {
        TraceAtom {
            mass,
            anchor_group: anchor_group.to_owned(),
            hops,
        }
    }

    /// A two-anchor artifact reproducing the ledger's measured shape: person-02's value is
    /// `3/112 + 1/32 = 13/224` across the two designated anchor groups, with one multi-hop
    /// atom; person-07 is a zero-valued node with no atoms; one sink absorbs mass.
    fn ledger_shaped_artifact() -> ExecutionArtifact {
        ExecutionArtifact {
            schema_version: EXECUTION_ARTIFACT_SCHEMA_VERSION.to_owned(),
            manifest_sha256: format!("sha256:{}", "a".repeat(64)),
            publication_state: "quarantined-internal-experiment".to_owned(),
            production_authorized: false,
            anchor_vector: [
                (ANCHOR_00.to_owned(), Rational::new(1, 2)),
                (ANCHOR_01.to_owned(), Rational::new(1, 2)),
            ]
            .into(),
            nodes: vec![
                NodeTerminal {
                    subject: subject("person-02"),
                    value: Rational::new(13, 224),
                    atoms: vec![
                        atom(
                            Rational::new(1, 56),
                            ANCHOR_00,
                            vec![hop("person-00", "person-02", "review.00.02")],
                        ),
                        atom(
                            Rational::new(1, 112),
                            ANCHOR_00,
                            vec![
                                hop("person-00", "person-05", "review.00.05"),
                                hop("person-05", "person-02", "review.05.02"),
                            ],
                        ),
                        atom(
                            Rational::new(1, 32),
                            ANCHOR_01,
                            vec![hop("person-01", "person-02", "review.01.02")],
                        ),
                    ],
                },
                NodeTerminal {
                    subject: subject("person-07"),
                    value: Rational::zero(),
                    atoms: Vec::new(),
                },
            ],
            sinks: vec![SinkTerminal {
                sink: "sink:dangling".to_owned(),
                value: Rational::new(1, 16),
                atoms: vec![atom(
                    Rational::new(1, 16),
                    ANCHOR_01,
                    vec![hop("person-01", "person-09", "review.01.09")],
                )],
            }],
            principal_budget_sinks: Vec::new(),
        }
    }

    #[test]
    fn multi_atom_multi_group_nodes_conserve_exactly() {
        let attribution = attribute(&ledger_shaped_artifact()).unwrap();

        let person_02 = attribution.subjects.get(&subject("person-02")).unwrap();
        assert_eq!(person_02.value, Rational::new(13, 224));
        // 1/56 + 1/112 = 3/112, and 3/112 + 1/32 = 13/224.
        assert_eq!(contribution(person_02, ANCHOR_00), Rational::new(3, 112));
        assert_eq!(contribution(person_02, ANCHOR_01), Rational::new(1, 32));
        assert_eq!(
            Rational::sum(person_02.contributions.values().map(|entry| &entry.total)),
            person_02.value
        );

        // Receipt completeness: the summed atoms are exposed with their whole hop chains,
        // including the two-hop atom, so a contribution is a readable receipt chain.
        let group_00 = person_02.contributions.get(ANCHOR_00).unwrap();
        assert_eq!(group_00.atoms.len(), 2);
        assert_eq!(
            group_00
                .atoms
                .iter()
                .map(|atom| atom.hops.len())
                .sum::<usize>(),
            3
        );
        for atom in &group_00.atoms {
            for hop in &atom.hops {
                assert!(!hop.influence_principal.is_empty());
                assert!(!hop.budget_key.is_empty());
                assert!(!hop.source_participation_epoch.is_empty());
                assert!(!hop.source_person_provenance_epoch.is_empty());
                assert!(!matches!(
                    hop.control_disposition,
                    ControlDisposition::UnknownOrUnavailable { .. }
                ));
            }
        }

        // Sinks are attributed in the same shape, so residue is checkable there too.
        assert_eq!(
            attribution.sink_contribution_of("sink:dangling", ANCHOR_01),
            Some(Rational::new(1, 16))
        );
        assert_eq!(
            attribution.sink_contribution_of("sink:missing", ANCHOR_01),
            None
        );
        assert!(attribution.names_anchor_group(ANCHOR_01));
        assert!(!attribution.names_anchor_group("anchor-group:person-02"));
        assert_eq!(
            attribution.manifest_sha256,
            format!("sha256:{}", "a".repeat(64))
        );
    }

    #[test]
    fn a_zero_valued_node_has_an_empty_attribution() {
        let attribution = attribute(&ledger_shaped_artifact()).unwrap();
        let person_07 = attribution.subjects.get(&subject("person-07")).unwrap();
        assert!(person_07.value.is_zero());
        assert!(person_07.contributions.is_empty());
        assert_eq!(
            attribution.contribution_of(&subject("person-07"), ANCHOR_00),
            Some(Rational::zero())
        );
        // An absent subject is None: a typo cannot read as "no influence".
        assert_eq!(
            attribution.contribution_of(&subject("person-99"), ANCHOR_00),
            None
        );
    }

    #[test]
    fn an_unattributed_remainder_refuses_the_whole_attribution() {
        let mut short = ledger_shaped_artifact();
        // Drop the multi-hop atom: the node's value no longer equals its atom mass.
        short.nodes[0].atoms.remove(1);
        let error = attribute(&short).unwrap_err();
        assert!(
            matches!(&error, EngineError::AttributionUnconserved { terminal, .. } if terminal == "person-02"),
            "unexpected error {error}"
        );

        let mut sink_excess = ledger_shaped_artifact();
        sink_excess.sinks[0].value = Rational::new(1, 8);
        assert!(matches!(
            attribute(&sink_excess).unwrap_err(),
            EngineError::AttributionUnconserved { .. }
        ));
    }

    #[test]
    fn insider_injection_is_read_directly_from_the_artifact() {
        // Baseline: two anchors, nothing attributes to the insider group.
        let baseline = attribute(&ledger_shaped_artifact()).unwrap();
        // person-06 has no terminal at all in the baseline arm, and an absent terminal
        // is None — distinct from a present terminal the insider group bought none of.
        assert_eq!(
            baseline.contribution_of(&subject("person-06"), "anchor-group:person-02"),
            None
        );

        // Insider arm: person-02 is designated a third anchor and injects into person-06.
        let mut insider = ledger_shaped_artifact();
        insider.anchor_vector = [
            (ANCHOR_00.to_owned(), Rational::new(1, 3)),
            (ANCHOR_01.to_owned(), Rational::new(1, 3)),
            ("anchor-group:person-02".to_owned(), Rational::new(1, 3)),
        ]
        .into();
        insider.nodes.push(NodeTerminal {
            subject: subject("person-06"),
            value: Rational::new(1, 24),
            atoms: vec![atom(
                Rational::new(1, 24),
                "anchor-group:person-02",
                vec![hop("person-02", "person-06", "review.02.06")],
            )],
        });
        let insider = attribute(&insider).unwrap();

        // The injected mass is the artifact's own atom mass, read directly. Nothing is
        // inferred by subtracting the baseline arm from the insider arm.
        assert_eq!(
            insider.contribution_of(&subject("person-06"), "anchor-group:person-02"),
            Some(Rational::new(1, 24))
        );
        // Nothing is renormalized either: the anchor vector moved from halves to thirds, yet
        // every terminal the baseline already had keeps its recorded contributions exactly,
        // and the insider group appears nowhere but where its atom was recorded.
        for (subject_id, baseline_terminal) in &baseline.subjects {
            assert_eq!(
                &insider.subjects[subject_id], baseline_terminal,
                "{subject_id}"
            );
        }
        assert_eq!(insider.sinks, baseline.sinks);
        assert!(!baseline.names_anchor_group("anchor-group:person-02"));
        let naming_insider: Vec<_> = insider
            .subjects
            .iter()
            .filter(|(_, terminal)| {
                terminal
                    .contributions
                    .contains_key("anchor-group:person-02")
            })
            .map(|(subject_id, _)| subject_id.as_str())
            .collect();
        assert_eq!(naming_insider, ["person-06"]);
    }

    #[test]
    fn an_unencodable_derived_total_refuses_instead_of_serializing() {
        // Each atom mass is individually encodable (61-digit components), the node value
        // is exactly 2, and conservation holds — but group-00's exact total has a
        // ~120-digit denominator, past the crate's own 64-digit encoding bound. Emitting
        // it would produce a document the crate's parser refuses, so attribution refuses.
        let big_a = format!("1{}7", "0".repeat(58));
        let big_a_minus_one = format!("1{}6", "0".repeat(58));
        let big_b = format!("1{}9", "0".repeat(58));
        let big_b_minus_one = format!("1{}8", "0".repeat(58));
        let parse = |value: String| value.parse::<Rational>().unwrap();
        let mut artifact = ledger_shaped_artifact();
        artifact.nodes = vec![NodeTerminal {
            subject: subject("person-02"),
            value: parse("2".to_owned()),
            atoms: vec![
                atom(parse(format!("1/{big_a}")), ANCHOR_00, vec![]),
                atom(parse(format!("1/{big_b}")), ANCHOR_00, vec![]),
                atom(
                    parse(format!("{big_a_minus_one}/{big_a}")),
                    ANCHOR_01,
                    vec![],
                ),
                atom(
                    parse(format!("{big_b_minus_one}/{big_b}")),
                    ANCHOR_01,
                    vec![],
                ),
            ],
        }];
        artifact.sinks = Vec::new();
        assert!(matches!(
            attribute(&artifact),
            Err(EngineError::DerivedValueUnencodable { .. })
        ));
    }

    #[test]
    fn output_is_deterministic_and_round_trips_through_serde() {
        let artifact = ledger_shaped_artifact();
        let first = attribute(&artifact).unwrap();

        // Reordering the artifact's node and atom lists cannot move the attribution's
        // canonical keys or its per-group sums.
        let mut reordered = artifact.clone();
        reordered.nodes.reverse();
        reordered.nodes[1].atoms.reverse();
        let second = attribute(&reordered).unwrap();
        // Full structural and byte equality: canonical atom ordering makes reordered
        // input produce the identical attribution, not merely identical totals.
        assert_eq!(first, second);
        assert_eq!(
            serde_json::to_vec(&first).unwrap(),
            serde_json::to_vec(&second).unwrap()
        );

        let encoded = serde_json::to_string(&first).unwrap();
        assert_eq!(
            encoded,
            serde_json::to_string(&attribute(&artifact).unwrap()).unwrap()
        );
        let decoded: AttributionSet = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, first);
        assert_eq!(serde_json::to_string(&decoded).unwrap(), encoded);
    }

    #[test]
    fn artifact_validation_failure_refuses_before_any_bookkeeping() {
        let mut authorized = ledger_shaped_artifact();
        authorized.production_authorized = true;
        assert!(matches!(
            attribute(&authorized).unwrap_err(),
            EngineError::ArtifactRefused { .. }
        ));

        let mut undesignated = ledger_shaped_artifact();
        undesignated.nodes[0].atoms[0].anchor_group = "anchor-group:ghost".to_owned();
        assert!(matches!(
            attribute(&undesignated).unwrap_err(),
            EngineError::ArtifactRefused { .. }
        ));

        let mut incomplete_receipt = ledger_shaped_artifact();
        incomplete_receipt.nodes[0].atoms[0].hops[0].source_person_provenance_epoch = String::new();
        assert!(matches!(
            attribute(&incomplete_receipt).unwrap_err(),
            EngineError::ArtifactRefused { .. }
        ));
    }
}
