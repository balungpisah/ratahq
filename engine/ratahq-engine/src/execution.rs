//! The executor boundary, as data.
//!
//! The engine does not execute propagation: the production doors of the quarantined
//! experiment oracle stay closed, and this crate ships no propagation rule. What the engine
//! CAN do is read an executed artifact — the terminal facts an executor produced from one
//! exact mechanism manifest — and do exact bookkeeping over it: attribution and the
//! revocation-stable anchor-relative score are pure sums over these recorded facts.
//!
//! [`ExecutionArtifact`] therefore models only what those decided algorithms consume:
//! per-node terminal values with their trace atoms (each atom names its originating anchor
//! group and its complete hop receipts), sink terminals, the normalized anchor vector, and
//! the principal budget sinks. Validation is fail-closed and enforces the quarantine facts
//! an artifact must carry: `production_authorized` must be false and the artifact must bind
//! the exact manifest digest it was executed from. An artifact that fails validation does
//! not exist to the rest of the crate.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    domain::{ControlDisposition, SubjectId},
    error::EngineError,
    pipeline::DependencyId,
    rational::Rational,
};

/// Schema version of the artifact this boundary accepts.
pub const EXECUTION_ARTIFACT_SCHEMA_VERSION: &str = "ratahq-execution-artifact/1";

/// The only publication state this boundary accepts. The register keeps every mode other
/// than the internal experiment closed, so an artifact claiming any other state is refused
/// even with `production_authorized: false`.
pub const EXECUTION_PUBLICATION_STATE: &str = "quarantined-internal-experiment";

/// One hop of one terminal trace atom: the complete receipt for how mass moved one step.
///
/// Attribution's receipt rule (gate P4) requires every hop to name a nonempty source,
/// budget key and dependency, both epochs, and a non-unknown control disposition.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceHopReceipt {
    pub source: SubjectId,
    pub target: SubjectId,
    pub influence_principal: String,
    pub control_disposition: ControlDisposition,
    pub budget_key: String,
    pub source_participation_epoch: String,
    pub source_person_provenance_epoch: String,
    pub dependency: DependencyId,
}

/// One terminal trace atom: exact mass, the anchor group it originated from, and the full
/// hop-receipt chain it travelled.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TraceAtom {
    pub mass: Rational,
    pub anchor_group: String,
    pub hops: Vec<SourceHopReceipt>,
}

/// One node's terminal ledger: its exact value and the atoms that compose it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NodeTerminal {
    pub subject: SubjectId,
    pub value: Rational,
    pub atoms: Vec<TraceAtom>,
}

/// One sink's terminal ledger. Sinks absorb mass that did not reach a node; they carry the
/// same atom structure so revocation residue is checkable everywhere, not only on nodes.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SinkTerminal {
    pub sink: String,
    pub value: Rational,
    pub atoms: Vec<TraceAtom>,
}

/// One principal budget sink: how much mass a governed budget received, allocated and
/// clipped. Gate P9 rests on the measured fact that clipping acts here, on the operator's
/// budgets, rather than on flowing per-anchor mass.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PrincipalBudgetSink {
    pub budget_key: String,
    pub budget_class: String,
    pub input_mass: Rational,
    pub allocated_mass: Rational,
    pub clipped_mass: Rational,
    pub unused_budget: Rational,
}

/// The executed artifact this engine reads. It is evidence about one exact manifest, not a
/// capability: nothing in this crate can produce one, and validation refuses any artifact
/// claiming production authority.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExecutionArtifact {
    pub schema_version: String,
    /// The `sha256:<hex>` digest of the exact mechanism manifest this was executed from.
    pub manifest_sha256: String,
    pub publication_state: String,
    /// Must be false. An artifact claiming production authority is refused, never read.
    pub production_authorized: bool,
    /// Normalized restart weights per anchor group. Validation requires strictly positive
    /// weights summing to exactly one.
    pub anchor_vector: BTreeMap<String, Rational>,
    pub nodes: Vec<NodeTerminal>,
    pub sinks: Vec<SinkTerminal>,
    pub principal_budget_sinks: Vec<PrincipalBudgetSink>,
}

impl ExecutionArtifact {
    /// Fail-closed structural validation. Everything downstream (attribution, scores,
    /// revocation checks) calls this first; an invalid artifact produces nothing.
    pub fn validate(&self) -> Result<(), EngineError> {
        if self.schema_version != EXECUTION_ARTIFACT_SCHEMA_VERSION {
            return Err(EngineError::ArtifactRefused {
                reason: format!("unsupported schema version {}", self.schema_version),
            });
        }
        if self.production_authorized {
            return Err(EngineError::ArtifactRefused {
                reason: "artifact claims production authority".to_owned(),
            });
        }
        let digest_hex = self.manifest_sha256.strip_prefix("sha256:");
        if !digest_hex.is_some_and(|hex| {
            hex.len() == 64
                && hex
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        }) {
            return Err(EngineError::ArtifactRefused {
                reason: "artifact does not bind a canonical manifest digest".to_owned(),
            });
        }
        if self.publication_state != EXECUTION_PUBLICATION_STATE {
            return Err(EngineError::ArtifactRefused {
                reason: format!(
                    "artifact publication state {} is not the quarantined internal experiment",
                    self.publication_state
                ),
            });
        }
        if self.anchor_vector.is_empty() {
            return Err(EngineError::ArtifactRefused {
                reason: "artifact anchor vector is empty".to_owned(),
            });
        }
        let mut weight_sum = Rational::zero();
        for (group, weight) in &self.anchor_vector {
            if group.trim().is_empty() {
                return Err(EngineError::ArtifactRefused {
                    reason: "artifact anchor vector names an empty group".to_owned(),
                });
            }
            if weight.is_zero() || weight.is_negative() {
                return Err(EngineError::ArtifactRefused {
                    reason: format!("anchor group {group} has a non-positive weight"),
                });
            }
            weight_sum = &weight_sum + weight;
        }
        if weight_sum != Rational::one() {
            return Err(EngineError::ArtifactRefused {
                reason: format!("anchor vector weights sum to {weight_sum}, not one"),
            });
        }
        let mut subjects = BTreeSet::new();
        for node in &self.nodes {
            if !subjects.insert(node.subject.clone()) {
                return Err(EngineError::ArtifactRefused {
                    reason: format!("duplicate node terminal for {}", node.subject),
                });
            }
            for atom in &node.atoms {
                self.validate_atom(atom)?;
            }
            // Conservation is a validity fact of the artifact itself, not a property one
            // downstream question checks and another skips: every terminal's atoms must
            // sum exactly to its value before any reader exists.
            let attributed = Rational::sum(node.atoms.iter().map(|atom| &atom.mass));
            if attributed != node.value {
                return Err(EngineError::AttributionUnconserved {
                    terminal: node.subject.to_string(),
                    value: node.value.to_string(),
                    attributed: attributed.to_string(),
                });
            }
        }
        let mut sinks = BTreeSet::new();
        for sink in &self.sinks {
            if sink.sink.trim().is_empty() || !sinks.insert(sink.sink.clone()) {
                return Err(EngineError::ArtifactRefused {
                    reason: format!("empty or duplicate sink terminal {}", sink.sink),
                });
            }
            for atom in &sink.atoms {
                self.validate_atom(atom)?;
            }
            let attributed = Rational::sum(sink.atoms.iter().map(|atom| &atom.mass));
            if attributed != sink.value {
                return Err(EngineError::AttributionUnconserved {
                    terminal: format!("sink {}", sink.sink),
                    value: sink.value.to_string(),
                    attributed: attributed.to_string(),
                });
            }
        }
        let mut budgets = BTreeSet::new();
        for sink in &self.principal_budget_sinks {
            if sink.budget_key.trim().is_empty()
                || sink.budget_class.trim().is_empty()
                || !budgets.insert(sink.budget_key.clone())
            {
                return Err(EngineError::ArtifactRefused {
                    reason: format!(
                        "empty or duplicate principal budget sink {}",
                        sink.budget_key
                    ),
                });
            }
        }
        Ok(())
    }

    /// Verify that this artifact is evidence about exactly the given manifest.
    ///
    /// This is the ingestion-time binding: the digests must match, the manifest must verify
    /// its own digest, every node terminal must name a manifest subject, the anchor vector
    /// must cover exactly the manifest's designated anchor groups, and every hop must
    /// travel a manifest edge with that edge's exact influence principal and budget key.
    /// It cannot prove the executor computed correctly — that is the offline-recomputation
    /// question — but it makes "attribution read against a different mechanism" a refusal
    /// instead of a caveat.
    pub fn verify_binding(
        &self,
        manifest: &crate::pipeline::MechanismManifest,
    ) -> Result<(), EngineError> {
        self.validate()?;
        manifest.verify_digest()?;
        let refuse = |reason: String| Err(EngineError::ArtifactRefused { reason });
        if self.manifest_sha256 != manifest.mechanism_sha256 {
            return refuse(format!(
                "artifact binds manifest {} but was checked against {}",
                self.manifest_sha256, manifest.mechanism_sha256
            ));
        }
        let subjects: BTreeSet<&SubjectId> = manifest
            .mechanism
            .subjects
            .iter()
            .map(|control| &control.subject)
            .collect();
        let anchor_groups: BTreeSet<&str> = manifest
            .mechanism
            .anchors
            .iter()
            .map(|anchor| anchor.anchor_group.as_str())
            .collect();
        let vector_groups: BTreeSet<&str> = self.anchor_vector.keys().map(String::as_str).collect();
        if vector_groups != anchor_groups {
            return refuse(
                "artifact anchor vector does not cover exactly the manifest's designated anchor groups"
                    .to_owned(),
            );
        }
        let edges: BTreeSet<(&SubjectId, &SubjectId, &str)> = manifest
            .mechanism
            .edges
            .iter()
            .map(|edge| (&edge.source, &edge.target, edge.dependency.as_str()))
            .collect();
        let edge_identity: std::collections::BTreeMap<_, (&str, &str)> = manifest
            .mechanism
            .edges
            .iter()
            .map(|edge| {
                (
                    (&edge.source, &edge.target, edge.dependency.as_str()),
                    (edge.influence_principal.as_str(), edge.budget_key.as_str()),
                )
            })
            .collect();
        for node in &self.nodes {
            if !subjects.contains(&node.subject) {
                return refuse(format!(
                    "artifact terminal {} is not a manifest subject",
                    node.subject
                ));
            }
            for atom in &node.atoms {
                for hop in &atom.hops {
                    let key = (&hop.source, &hop.target, hop.dependency.as_str());
                    if !edges.contains(&key) {
                        return refuse(format!(
                            "hop {}->{} ({}) travels no manifest edge",
                            hop.source, hop.target, hop.dependency
                        ));
                    }
                    if let Some((influence_principal, budget_key)) = edge_identity.get(&key)
                        && (hop.influence_principal != *influence_principal
                            || hop.budget_key != *budget_key)
                    {
                        return refuse(format!(
                            "hop {}->{} carries an identity the manifest edge does not",
                            hop.source, hop.target
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// Every atom must originate from a designated anchor group and carry complete hop
    /// receipts: nonempty source-side identities, both epochs, and a non-unknown control
    /// disposition. An atom with zero hops is the anchor's own origin mass and is legal.
    fn validate_atom(&self, atom: &TraceAtom) -> Result<(), EngineError> {
        if !self.anchor_vector.contains_key(&atom.anchor_group) {
            return Err(EngineError::ArtifactRefused {
                reason: format!(
                    "trace atom names undesignated anchor group {}",
                    atom.anchor_group
                ),
            });
        }
        if atom.mass.is_negative() {
            return Err(EngineError::ArtifactRefused {
                reason: "trace atom carries negative mass".to_owned(),
            });
        }
        for hop in &atom.hops {
            let complete = !hop.influence_principal.trim().is_empty()
                && !hop.budget_key.trim().is_empty()
                && !hop.source_participation_epoch.trim().is_empty()
                && !hop.source_person_provenance_epoch.trim().is_empty()
                && !matches!(
                    hop.control_disposition,
                    ControlDisposition::UnknownOrUnavailable { .. }
                );
            if !complete {
                return Err(EngineError::ArtifactRefused {
                    reason: format!(
                        "incomplete hop receipt from {} to {}",
                        hop.source, hop.target
                    ),
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn subject(value: &str) -> SubjectId {
        SubjectId::new(value).unwrap()
    }

    pub(crate) fn minimal_artifact() -> ExecutionArtifact {
        ExecutionArtifact {
            schema_version: EXECUTION_ARTIFACT_SCHEMA_VERSION.to_owned(),
            manifest_sha256: format!("sha256:{}", "a".repeat(64)),
            publication_state: "quarantined-internal-experiment".to_owned(),
            production_authorized: false,
            anchor_vector: [
                ("anchor-group:person-00".to_owned(), Rational::new(1, 2)),
                ("anchor-group:person-01".to_owned(), Rational::new(1, 2)),
            ]
            .into(),
            nodes: vec![NodeTerminal {
                subject: subject("person-02"),
                value: Rational::new(1, 8),
                atoms: vec![TraceAtom {
                    mass: Rational::new(1, 8),
                    anchor_group: "anchor-group:person-00".to_owned(),
                    hops: vec![SourceHopReceipt {
                        source: subject("person-00"),
                        target: subject("person-02"),
                        influence_principal: "principal:person-00".to_owned(),
                        control_disposition: ControlDisposition::KnownIndependent,
                        budget_key: "principal:person-00".to_owned(),
                        source_participation_epoch: "participation.person-00".to_owned(),
                        source_person_provenance_epoch: "provenance.person-00".to_owned(),
                        dependency: DependencyId::new("review.00.02").unwrap(),
                    }],
                }],
            }],
            sinks: Vec::new(),
            principal_budget_sinks: Vec::new(),
        }
    }

    #[test]
    fn a_minimal_quarantined_artifact_validates() {
        minimal_artifact().validate().unwrap();
    }

    #[test]
    fn production_claims_bad_weights_and_unknown_groups_refuse() {
        let mut authorized = minimal_artifact();
        authorized.production_authorized = true;
        assert!(authorized.validate().is_err());

        let mut unnormalized = minimal_artifact();
        unnormalized
            .anchor_vector
            .insert("anchor-group:x".to_owned(), Rational::new(1, 2));
        assert!(unnormalized.validate().is_err());

        let mut undesignated = minimal_artifact();
        undesignated.nodes[0].atoms[0].anchor_group = "anchor-group:ghost".to_owned();
        assert!(undesignated.validate().is_err());
    }

    #[test]
    fn incomplete_hop_receipts_refuse() {
        let mut unknown_control = minimal_artifact();
        unknown_control.nodes[0].atoms[0].hops[0].control_disposition =
            ControlDisposition::UnknownOrUnavailable {
                reason_class: "missing".to_owned(),
            };
        assert!(unknown_control.validate().is_err());

        let mut empty_epoch = minimal_artifact();
        empty_epoch.nodes[0].atoms[0].hops[0].source_participation_epoch = String::new();
        assert!(empty_epoch.validate().is_err());
    }
}
