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
//! an artifact must carry: `production_authorized` must be false and the digest field must
//! have canonical `sha256:<hex>` shape. An artifact that fails validation does not exist to
//! the rest of the crate. Canonical shape is not authenticated binding.
//!
//! [`ExecutionArtifact::validate`] is standalone structural bookkeeping. It does not prove
//! the declared digest was authenticated against a stored manifest.
//! [`ExecutionArtifact::verify_binding`] is the ingestion-time authenticated check: the
//! manifest's digest and content, exact normalized restart weights, hop-edge membership for
//! node **and** sink atoms, chain continuity, origin/terminal under the sink convention below,
//! source control disposition, and principal budget sinks naming manifest budget keys under
//! their manifest budget class. Callers that print a digest from `validate` /
//! [`crate::attribution::attribute`] / [`crate::anchor_relative_scores`] must not describe
//! that digest as a verified binding.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    domain::{BudgetClass, ControlDisposition, SubjectControl, SubjectId},
    error::EngineError,
    pipeline::DependencyId,
    rational::{Rational, bounded_sum},
};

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
        if !ratahq_canonical::is_sha256_digest(&self.manifest_sha256) {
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
        }
        let weight_sum = bounded_sum(self.anchor_vector.values(), "the anchor vector weights")?;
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
            let attributed = bounded_sum(
                node.atoms.iter().map(|atom| &atom.mass),
                &format!("the trace atoms of node {}", node.subject),
            )?;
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
            let attributed = bounded_sum(
                sink.atoms.iter().map(|atom| &atom.mass),
                &format!("the trace atoms of sink {}", sink.sink),
            )?;
            if attributed != sink.value {
                return Err(EngineError::AttributionUnconserved {
                    terminal: format!("sink {}", sink.sink),
                    value: sink.value.to_string(),
                    attributed: attributed.to_string(),
                });
            }
        }
        self.validate_principal_budget_sinks()?;
        Ok(())
    }

    /// Verify that this artifact is evidence about exactly the given manifest.
    ///
    /// This is the ingestion-time authenticated binding, distinct from
    /// [`ExecutionArtifact::validate`]:
    /// - the digests must match, the manifest must verify its own digest, and its content
    ///   must pass [`crate::pipeline::MechanismManifest::validate_content`];
    /// - every node terminal must name a manifest subject;
    /// - the anchor vector must cover exactly the manifest's designated groups **and**
    ///   carry the exact normalized restart weights derived from the manifest raw weights
    ///   (the derived weights must be canonically encodable; they are never rounded);
    /// - every hop on every node **and** sink atom is checked by one hop-binding validator:
    ///   manifest-edge membership, edge identity, source control disposition, chain
    ///   continuity, origin, and terminal under the sink convention below;
    /// - every principal budget sink must name a budget key some manifest subject budgets
    ///   under, with that subject's budget class.
    ///
    /// Sink convention: hop receipts travel only over manifest subjects and edges. A sink
    /// is extra-graph absorption of mass that did not remain at a node. Origin is still the
    /// designated anchor subject of `atom.anchor_group`. Empty hops on a sink mean origin
    /// mass was absorbed before any edge was travelled. A nonempty sink chain must be
    /// continuous and must end at a manifest subject (the last occupied node), never at the
    /// sink identifier.
    ///
    /// It cannot prove the executor computed correctly — that is the offline-recomputation
    /// question — but it makes "attribution read against a different mechanism" a refusal
    /// instead of a caveat. Partial artifacts remain allowed: missing terminals are not
    /// treated as a global mass=1 obligation.
    pub fn verify_binding(
        &self,
        manifest: &crate::pipeline::MechanismManifest,
    ) -> Result<(), EngineError> {
        self.validate()?;
        manifest.verify_digest()?;
        manifest.validate_content()?;
        let refuse = |reason: String| Err(EngineError::ArtifactRefused { reason });
        if self.manifest_sha256 != manifest.mechanism_sha256 {
            return refuse(format!(
                "artifact binds manifest {} but was checked against {}",
                self.manifest_sha256, manifest.mechanism_sha256
            ));
        }
        let binding = ManifestBinding::index(manifest);
        let vector_groups: BTreeSet<&str> = self.anchor_vector.keys().map(String::as_str).collect();
        if vector_groups != binding.anchor_groups {
            return refuse(
                "artifact anchor vector does not cover exactly the manifest's designated anchor groups"
                    .to_owned(),
            );
        }
        let expected = expected_normalized_anchor_weights(manifest)?;
        for (group, weight) in &self.anchor_vector {
            match expected.get(group) {
                Some(expected_weight) if expected_weight == weight => {}
                Some(_) | None => {
                    return refuse(
                        "artifact anchor vector weights do not match the manifest's normalized restart weights"
                            .to_owned(),
                    );
                }
            }
        }
        for node in &self.nodes {
            if !binding.subjects.contains(&node.subject) {
                return refuse(format!(
                    "artifact terminal {} is not a manifest subject",
                    node.subject
                ));
            }
            for atom in &node.atoms {
                verify_atom_binding(atom, BoundTerminal::Node(&node.subject), &binding)?;
            }
        }
        for sink in &self.sinks {
            for atom in &sink.atoms {
                verify_atom_binding(atom, BoundTerminal::Sink(&sink.sink), &binding)?;
            }
        }
        for sink in &self.principal_budget_sinks {
            match binding.budget_classes.get(sink.budget_key.as_str()) {
                Some(class) if sink.budget_class == class.as_str() => {}
                Some(class) => {
                    return refuse(format!(
                        "principal budget sink {} carries class {} but the manifest budgets it as {}",
                        sink.budget_key,
                        sink.budget_class,
                        class.as_str()
                    ));
                }
                None => {
                    return refuse(format!(
                        "principal budget sink {} names no manifest budget key",
                        sink.budget_key
                    ));
                }
            }
        }
        Ok(())
    }

    /// Principal-budget accounting the executor actually records, with no global mass=1.
    ///
    /// Declared equations, per budget key:
    /// - **N** nonnegativity: `input_mass`, `allocated_mass`, `clipped_mass`, and
    ///   `unused_budget` are each ≥ 0;
    /// - **C** clip conservation: `allocated_mass + clipped_mass = input_mass`;
    /// - **X** clip/unused exclusivity: a key cannot both clip (`clipped_mass > 0`) and
    ///   retain unused budget (`unused_budget > 0`), which is what min(input, budget)
    ///   allocation guarantees. The governed budget itself is not a field on the artifact,
    ///   so `allocated + unused = budget` is not independently checkable.
    fn validate_principal_budget_sinks(&self) -> Result<(), EngineError> {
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
            for (label, amount) in [
                ("input_mass", &sink.input_mass),
                ("allocated_mass", &sink.allocated_mass),
                ("clipped_mass", &sink.clipped_mass),
                ("unused_budget", &sink.unused_budget),
            ] {
                if amount.is_negative() {
                    return Err(EngineError::ArtifactRefused {
                        reason: format!(
                            "principal budget sink {} carries a negative {label}",
                            sink.budget_key
                        ),
                    });
                }
            }
            let accounted = &sink.allocated_mass + &sink.clipped_mass;
            if accounted != sink.input_mass {
                return Err(EngineError::ArtifactRefused {
                    reason: format!(
                        "principal budget sink {} does not conserve allocated plus clipped as input",
                        sink.budget_key
                    ),
                });
            }
            if !sink.clipped_mass.is_zero() && !sink.unused_budget.is_zero() {
                return Err(EngineError::ArtifactRefused {
                    reason: format!(
                        "principal budget sink {} claims both clipping and unused budget",
                        sink.budget_key
                    ),
                });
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

/// Indexes of one manifest used by the single hop-binding validator.
struct ManifestBinding<'a> {
    subjects: BTreeSet<&'a SubjectId>,
    anchor_groups: BTreeSet<&'a str>,
    origin_of: BTreeMap<&'a str, &'a SubjectId>,
    control_of: BTreeMap<&'a SubjectId, &'a SubjectControl>,
    edges: BTreeSet<(&'a SubjectId, &'a SubjectId, &'a str)>,
    edge_identity: BTreeMap<(&'a SubjectId, &'a SubjectId, &'a str), (&'a str, &'a str)>,
    budget_classes: BTreeMap<&'a str, BudgetClass>,
}

impl<'a> ManifestBinding<'a> {
    fn index(manifest: &'a crate::pipeline::MechanismManifest) -> Self {
        Self {
            subjects: manifest
                .mechanism
                .subjects
                .iter()
                .map(|control| &control.subject)
                .collect(),
            anchor_groups: manifest
                .mechanism
                .anchors
                .iter()
                .map(|anchor| anchor.anchor_group.as_str())
                .collect(),
            origin_of: manifest
                .mechanism
                .anchors
                .iter()
                .map(|anchor| (anchor.anchor_group.as_str(), &anchor.subject))
                .collect(),
            control_of: manifest
                .mechanism
                .subjects
                .iter()
                .map(|control| (&control.subject, control))
                .collect(),
            edges: manifest
                .mechanism
                .edges
                .iter()
                .map(|edge| (&edge.source, &edge.target, edge.dependency.as_str()))
                .collect(),
            edge_identity: manifest
                .mechanism
                .edges
                .iter()
                .map(|edge| {
                    (
                        (&edge.source, &edge.target, edge.dependency.as_str()),
                        (edge.influence_principal.as_str(), edge.budget_key.as_str()),
                    )
                })
                .collect(),
            budget_classes: manifest
                .mechanism
                .subjects
                .iter()
                .map(|control| (control.budget_key.as_str(), control.budget_class))
                .collect(),
        }
    }
}

#[derive(Clone, Copy)]
enum BoundTerminal<'a> {
    Node(&'a SubjectId),
    Sink(&'a str),
}

fn expected_normalized_anchor_weights(
    manifest: &crate::pipeline::MechanismManifest,
) -> Result<BTreeMap<String, Rational>, EngineError> {
    let total = bounded_sum(
        manifest
            .mechanism
            .anchors
            .iter()
            .map(|anchor| &anchor.raw_weight),
        "the manifest anchor raw weights",
    )?;
    let mut expected = BTreeMap::new();
    for anchor in &manifest.mechanism.anchors {
        let weight =
            anchor
                .raw_weight
                .checked_div(&total)
                .ok_or_else(|| EngineError::ArtifactRefused {
                    reason: format!(
                        "manifest anchor {} has a zero total raw weight",
                        anchor.anchor_group
                    ),
                })?;
        if !weight.is_encodable() {
            return Err(EngineError::DerivedValueUnencodable {
                context: format!("normalized restart weight for {}", anchor.anchor_group),
            });
        }
        expected.insert(anchor.anchor_group.clone(), weight);
    }
    Ok(expected)
}

/// One hop-binding validator for node atoms and sink atoms.
fn verify_atom_binding(
    atom: &TraceAtom,
    terminal: BoundTerminal<'_>,
    binding: &ManifestBinding<'_>,
) -> Result<(), EngineError> {
    let refuse = |reason: String| Err(EngineError::ArtifactRefused { reason });
    let origin = binding
        .origin_of
        .get(atom.anchor_group.as_str())
        .ok_or_else(|| EngineError::ArtifactRefused {
            reason: format!(
                "trace atom names undesignated anchor group {}",
                atom.anchor_group
            ),
        })?;
    match atom.hops.first() {
        None => {
            if let BoundTerminal::Node(subject) = terminal
                && subject != *origin
            {
                return refuse(format!(
                    "trace atom origin mass does not sit at designated anchor {origin}"
                ));
            }
        }
        Some(first) if &first.source != *origin => {
            return refuse(format!(
                "trace atom origin {} does not match designated anchor {origin}",
                first.source
            ));
        }
        Some(_) => {}
    }
    for window in atom.hops.windows(2) {
        if window[0].target != window[1].source {
            return refuse(format!(
                "hop chain is disconnected at {}->{} then {}->{}",
                window[0].source, window[0].target, window[1].source, window[1].target
            ));
        }
    }
    for hop in &atom.hops {
        let key = (&hop.source, &hop.target, hop.dependency.as_str());
        if !binding.edges.contains(&key) {
            return refuse(format!(
                "hop {}->{} ({}) travels no manifest edge",
                hop.source, hop.target, hop.dependency
            ));
        }
        match binding.edge_identity.get(&key) {
            Some((influence_principal, budget_key))
                if hop.influence_principal == *influence_principal
                    && hop.budget_key == *budget_key => {}
            Some(_) | None => {
                return refuse(format!(
                    "hop {}->{} carries an identity the manifest edge does not",
                    hop.source, hop.target
                ));
            }
        }
        match binding.control_of.get(&hop.source) {
            Some(control) if hop.control_disposition == control.disposition => {}
            Some(_) | None => {
                return refuse(format!(
                    "hop {}->{} control disposition does not match the manifest source",
                    hop.source, hop.target
                ));
            }
        }
    }
    if let (BoundTerminal::Node(subject), Some(last)) = (terminal, atom.hops.last())
        && &last.target != subject
    {
        return refuse(format!(
            "trace atom does not terminate at the node terminal {subject}"
        ));
    }
    if let BoundTerminal::Sink(name) = terminal
        && let Some(last) = atom.hops.last()
        && !binding.subjects.contains(&last.target)
    {
        return refuse(format!(
            "sink {name} hop chain does not terminate at a manifest subject"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use std::collections::BTreeMap;

    use crate::{
        attribution::attribute,
        domain::{ControllerId, OperatorPrincipal},
        error::EngineError,
        pipeline::{
            AnchorDesignation, ConsumerId, Observation, ObservationSnapshot, SnapshotEpoch,
        },
        roster::FirstPartyControlRoster,
    };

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

    fn person(index: usize) -> SubjectId {
        subject(&format!("person-{index:02}"))
    }

    fn group(index: usize) -> String {
        format!("anchor-group:{}", person(index))
    }

    fn observation(source: usize, target: usize, affirmative: u32, adverse: u32) -> Observation {
        Observation {
            source: person(source),
            target: person(target),
            dependency: DependencyId::new(format!("review.{source:02}.{target:02}")).unwrap(),
            affirmative,
            adverse,
        }
    }

    fn binding_roster() -> FirstPartyControlRoster {
        let mut entries = BTreeMap::new();
        for index in 0..5 {
            entries.insert(
                person(index),
                ControllerId::new(format!("employee.{index:02}")).unwrap(),
            );
        }
        for index in [3, 4] {
            entries.insert(
                person(index),
                ControllerId::new("employee.manager").unwrap(),
            );
        }
        FirstPartyControlRoster {
            operator_principal: OperatorPrincipal::new("operator-principal").unwrap(),
            entries,
        }
    }

    fn binding_snapshot(zero_weight: Rational, one_weight: Rational) -> ObservationSnapshot {
        ObservationSnapshot {
            consumer_id: ConsumerId::new("consumer.binding").unwrap(),
            snapshot_epoch: SnapshotEpoch::new("epoch.1").unwrap(),
            subjects: (0..5).map(person).collect(),
            anchors: vec![
                AnchorDesignation {
                    subject: person(0),
                    raw_weight: zero_weight,
                },
                AnchorDesignation {
                    subject: person(1),
                    raw_weight: one_weight,
                },
            ],
            observations: vec![
                observation(0, 2, 3, 1),
                observation(1, 2, 4, 0),
                observation(2, 3, 2, 0),
                observation(3, 2, 3, 0),
            ],
            display: Default::default(),
        }
    }

    fn binding_manifest() -> crate::pipeline::MechanismManifest {
        binding_snapshot(Rational::one(), Rational::one())
            .to_mechanism_manifest(&binding_roster())
            .unwrap()
    }

    fn hop_on(
        manifest: &crate::pipeline::MechanismManifest,
        source: usize,
        target: usize,
    ) -> SourceHopReceipt {
        let dependency = format!("review.{source:02}.{target:02}");
        let edge = manifest
            .mechanism
            .edges
            .iter()
            .find(|edge| {
                edge.source == person(source)
                    && edge.target == person(target)
                    && edge.dependency.as_str() == dependency
            })
            .unwrap_or_else(|| panic!("missing edge {source}->{target} ({dependency})"));
        let control = manifest
            .mechanism
            .subjects
            .iter()
            .find(|control| control.subject == person(source))
            .unwrap();
        SourceHopReceipt {
            source: edge.source.clone(),
            target: edge.target.clone(),
            influence_principal: edge.influence_principal.clone(),
            control_disposition: control.disposition.clone(),
            budget_key: edge.budget_key.clone(),
            source_participation_epoch: format!("participation.{}", person(source)),
            source_person_provenance_epoch: format!("provenance.{}", person(source)),
            dependency: edge.dependency.clone(),
        }
    }

    fn atom(anchor: usize, mass: Rational, hops: Vec<SourceHopReceipt>) -> TraceAtom {
        TraceAtom {
            mass,
            anchor_group: group(anchor),
            hops,
        }
    }

    fn node(subject: usize, atoms: Vec<TraceAtom>) -> NodeTerminal {
        NodeTerminal {
            subject: person(subject),
            value: Rational::sum(atoms.iter().map(|atom| &atom.mass)),
            atoms,
        }
    }

    /// The normalized restart weights of the two equal-weight anchors, by hand.
    fn halves() -> BTreeMap<String, Rational> {
        [
            (group(0), Rational::new(1, 2)),
            (group(1), Rational::new(1, 2)),
        ]
        .into()
    }

    fn bound_artifact(
        manifest: &crate::pipeline::MechanismManifest,
        anchor_vector: BTreeMap<String, Rational>,
        nodes: Vec<NodeTerminal>,
        sinks: Vec<SinkTerminal>,
        principal_budget_sinks: Vec<PrincipalBudgetSink>,
    ) -> ExecutionArtifact {
        ExecutionArtifact {
            schema_version: EXECUTION_ARTIFACT_SCHEMA_VERSION.to_owned(),
            manifest_sha256: manifest.mechanism_sha256.clone(),
            publication_state: EXECUTION_PUBLICATION_STATE.to_owned(),
            production_authorized: false,
            anchor_vector,
            nodes,
            sinks,
            principal_budget_sinks,
        }
    }

    /// Valid multi-hop node, sink atom on a real edge, origin mass, clipping budget, and
    /// missing terminals (person-04 is absent — partial artifacts remain allowed).
    fn valid_bound_fixture() -> (crate::pipeline::MechanismManifest, ExecutionArtifact) {
        let manifest = binding_manifest();
        let artifact = bound_artifact(
            &manifest,
            halves(),
            vec![
                node(0, vec![atom(0, Rational::new(1, 4), Vec::new())]),
                node(
                    3,
                    vec![atom(
                        0,
                        Rational::new(1, 8),
                        vec![hop_on(&manifest, 0, 2), hop_on(&manifest, 2, 3)],
                    )],
                ),
            ],
            vec![SinkTerminal {
                sink: "sink:clip".to_owned(),
                value: Rational::new(3, 32),
                atoms: vec![
                    atom(1, Rational::new(1, 16), vec![hop_on(&manifest, 1, 2)]),
                    // Sink convention: empty hops are origin mass absorbed before travel.
                    atom(1, Rational::new(1, 32), Vec::new()),
                ],
            }],
            vec![PrincipalBudgetSink {
                budget_key: "principal:person-00".to_owned(),
                budget_class: "human".to_owned(),
                input_mass: Rational::new(3, 1),
                allocated_mass: Rational::new(1, 2),
                clipped_mass: Rational::new(5, 2),
                unused_budget: Rational::zero(),
            }],
        );
        (manifest, artifact)
    }

    fn assert_refused(result: Result<(), EngineError>, needle: &str) {
        match result {
            Err(EngineError::ArtifactRefused { reason }) => {
                assert!(
                    reason.contains(needle),
                    "refusal {reason:?} did not contain {needle:?}"
                );
            }
            other => panic!("expected ArtifactRefused containing {needle:?}, got {other:?}"),
        }
    }

    #[test]
    fn remediation_math_01a_mismatched_normalized_weights_refuse() {
        let (manifest, mut artifact) = valid_bound_fixture();
        artifact
            .anchor_vector
            .insert(group(0), Rational::new(9, 10));
        artifact
            .anchor_vector
            .insert(group(1), Rational::new(1, 10));
        artifact.validate().unwrap();
        assert_refused(
            artifact.verify_binding(&manifest),
            "normalized restart weights",
        );
    }

    #[test]
    fn remediation_math_01a_nonexistent_sink_edge_refuses() {
        let (manifest, mut artifact) = valid_bound_fixture();
        let mut ghost = hop_on(&manifest, 1, 2);
        ghost.dependency = DependencyId::new("review.ghost.edge").unwrap();
        artifact.sinks[0].atoms[0].hops = vec![ghost];
        artifact.validate().unwrap();
        assert_refused(
            artifact.verify_binding(&manifest),
            "travels no manifest edge",
        );

        let (manifest, mut artifact) = valid_bound_fixture();
        artifact.sinks[0].atoms[0].hops[0].influence_principal = "principal:forged".to_owned();
        artifact.validate().unwrap();
        assert_refused(
            artifact.verify_binding(&manifest),
            "identity the manifest edge does not",
        );
    }

    #[test]
    fn remediation_math_01a_disconnected_hop_chain_refuses() {
        let (manifest, mut artifact) = valid_bound_fixture();
        artifact.nodes[1].atoms[0].hops = vec![hop_on(&manifest, 0, 2), hop_on(&manifest, 3, 2)];
        artifact.validate().unwrap();
        assert_refused(artifact.verify_binding(&manifest), "disconnected");
    }

    #[test]
    fn remediation_math_01a_wrong_origin_and_final_refuse() {
        let (manifest, mut artifact) = valid_bound_fixture();
        artifact.nodes[1].atoms[0].hops = vec![hop_on(&manifest, 1, 2), hop_on(&manifest, 2, 3)];
        artifact.validate().unwrap();
        assert_refused(
            artifact.verify_binding(&manifest),
            "does not match designated anchor",
        );

        let (manifest, mut artifact) = valid_bound_fixture();
        artifact.nodes[1].subject = person(2);
        artifact.validate().unwrap();
        assert_refused(
            artifact.verify_binding(&manifest),
            "does not terminate at the node terminal",
        );

        let (manifest, mut artifact) = valid_bound_fixture();
        artifact.nodes[0].atoms[0].anchor_group = group(1);
        artifact.validate().unwrap();
        assert_refused(
            artifact.verify_binding(&manifest),
            "origin mass does not sit at designated anchor",
        );
    }

    #[test]
    fn remediation_math_01a_false_control_disposition_refuses() {
        let (manifest, mut artifact) = valid_bound_fixture();
        let hops = vec![hop_on(&manifest, 0, 2), hop_on(&manifest, 2, 3), {
            let mut hop = hop_on(&manifest, 3, 2);
            assert!(matches!(
                hop.control_disposition,
                ControlDisposition::KnownCommonControl { .. }
            ));
            hop.control_disposition = ControlDisposition::KnownIndependent;
            hop
        }];
        artifact.nodes[1] = node(2, vec![atom(0, Rational::new(1, 8), hops)]);
        artifact.validate().unwrap();
        assert_refused(
            artifact.verify_binding(&manifest),
            "control disposition does not match the manifest source",
        );
    }

    #[test]
    fn remediation_math_01a_valid_multi_hop_node_and_sink_and_partial_bind() {
        let (manifest, artifact) = valid_bound_fixture();
        artifact.verify_binding(&manifest).unwrap();
        // Partial: person-04 has no terminal; node values plus sink do not sum to 1.
        assert!(artifact.nodes.iter().all(|node| node.subject != person(4)));
        let total = Rational::sum(
            artifact
                .nodes
                .iter()
                .map(|node| &node.value)
                .chain(artifact.sinks.iter().map(|sink| &sink.value)),
        );
        assert_ne!(total, Rational::one());

        let partial = bound_artifact(&manifest, halves(), Vec::new(), Vec::new(), Vec::new());
        partial.verify_binding(&manifest).unwrap();

        // Raw weights 1 and 3 normalize to exactly 1/4 and 3/4; equal halves do not bind.
        let unequal = binding_snapshot(Rational::one(), Rational::new(3, 1))
            .to_mechanism_manifest(&binding_roster())
            .unwrap();
        let quarters: BTreeMap<String, Rational> = [
            (group(0), Rational::new(1, 4)),
            (group(1), Rational::new(3, 4)),
        ]
        .into();
        bound_artifact(&unequal, quarters, Vec::new(), Vec::new(), Vec::new())
            .verify_binding(&unequal)
            .unwrap();
        assert_refused(
            bound_artifact(&unequal, halves(), Vec::new(), Vec::new(), Vec::new())
                .verify_binding(&unequal),
            "normalized restart weights",
        );
    }

    #[test]
    fn principal_budget_sinks_bind_to_manifest_budget_keys_and_classes() {
        let (manifest, mut artifact) = valid_bound_fixture();
        artifact.principal_budget_sinks.push(PrincipalBudgetSink {
            budget_key: "control-group:operator-principal:employee.manager".to_owned(),
            budget_class: "common-control".to_owned(),
            input_mass: Rational::new(1, 4),
            allocated_mass: Rational::new(1, 4),
            clipped_mass: Rational::zero(),
            unused_budget: Rational::zero(),
        });
        artifact.verify_binding(&manifest).unwrap();

        let (manifest, mut forged_key) = valid_bound_fixture();
        forged_key.principal_budget_sinks[0].budget_key = "principal:person-99".to_owned();
        forged_key.validate().unwrap();
        assert_refused(
            forged_key.verify_binding(&manifest),
            "names no manifest budget key",
        );

        let (manifest, mut forged_class) = valid_bound_fixture();
        forged_class.principal_budget_sinks[0].budget_class = "common-control".to_owned();
        forged_class.validate().unwrap();
        assert_refused(
            forged_class.verify_binding(&manifest),
            "but the manifest budgets it as human",
        );
    }

    #[test]
    fn binding_refuses_a_manifest_whose_content_was_forged_and_resealed() {
        let (mut manifest, mut artifact) = valid_bound_fixture();
        manifest.mechanism.edges[0].affirmative_strength = Rational::one();
        manifest.mechanism_sha256 =
            ratahq_canonical::sha256_digest(&manifest.mechanism_bytes().unwrap());
        manifest.verify_digest().unwrap();
        artifact.manifest_sha256 = manifest.mechanism_sha256.clone();
        assert!(matches!(
            artifact.verify_binding(&manifest),
            Err(EngineError::ManifestContentInvalid { .. })
        ));
    }

    #[test]
    fn running_sums_over_artifact_mass_are_bounded() {
        // Forty individually encodable masses over pairwise almost-coprime 64-digit
        // denominators: their running total outgrows the bit bound long before the
        // conservation check could compare it, and validation refuses instead of growing.
        let largest: Rational = "9".repeat(64).parse().unwrap();
        let mut artifact = minimal_artifact();
        let template = artifact.nodes[0].atoms[0].clone();
        artifact.nodes[0].atoms = (0..40)
            .map(|index| TraceAtom {
                mass: Rational::one()
                    .checked_div(&(&largest - &Rational::from_integer(2 * index)))
                    .unwrap(),
                ..template.clone()
            })
            .collect();
        assert!(matches!(
            artifact.validate(),
            Err(EngineError::DerivedValueUnencodable { context }) if context.contains("bits")
        ));
    }

    #[test]
    fn remediation_math_01b_budget_sink_equations_refuse_and_clipping_binds() {
        let (manifest, mut artifact) = valid_bound_fixture();
        artifact.verify_binding(&manifest).unwrap();

        // Equation N: negative input.
        artifact.principal_budget_sinks[0].input_mass = Rational::new(-1, 2);
        artifact.principal_budget_sinks[0].allocated_mass = Rational::zero();
        artifact.principal_budget_sinks[0].clipped_mass = Rational::zero();
        artifact.principal_budget_sinks[0].unused_budget = Rational::zero();
        assert_refused(artifact.verify_binding(&manifest), "negative input_mass");

        // Equation N: negative allocated.
        let (manifest, mut artifact) = valid_bound_fixture();
        artifact.principal_budget_sinks[0].allocated_mass = Rational::new(-1, 2);
        artifact.principal_budget_sinks[0].clipped_mass = Rational::new(7, 2);
        artifact.principal_budget_sinks[0].input_mass = Rational::new(3, 1);
        artifact.principal_budget_sinks[0].unused_budget = Rational::zero();
        assert_refused(
            artifact.verify_binding(&manifest),
            "negative allocated_mass",
        );

        // Equation N: negative clipped.
        let (manifest, mut artifact) = valid_bound_fixture();
        artifact.principal_budget_sinks[0].clipped_mass = Rational::new(-1, 2);
        artifact.principal_budget_sinks[0].allocated_mass = Rational::new(7, 2);
        artifact.principal_budget_sinks[0].input_mass = Rational::new(3, 1);
        assert_refused(artifact.verify_binding(&manifest), "negative clipped_mass");

        // Equation N: negative unused.
        let (manifest, mut artifact) = valid_bound_fixture();
        artifact.principal_budget_sinks[0].unused_budget = Rational::new(-1, 4);
        assert_refused(artifact.verify_binding(&manifest), "negative unused_budget");

        // Equation C: allocated + clipped != input, all nonnegative.
        let (manifest, mut artifact) = valid_bound_fixture();
        artifact.principal_budget_sinks[0].input_mass = Rational::one();
        artifact.principal_budget_sinks[0].allocated_mass = Rational::new(1, 2);
        artifact.principal_budget_sinks[0].clipped_mass = Rational::new(1, 2);
        // 1/2+1/2=1, that conserves. Break it:
        artifact.principal_budget_sinks[0].clipped_mass = Rational::new(1, 4);
        artifact.principal_budget_sinks[0].unused_budget = Rational::zero();
        assert_refused(
            artifact.verify_binding(&manifest),
            "does not conserve allocated plus clipped as input",
        );

        // Equation X: clipping and unused both positive while C holds.
        let (manifest, mut artifact) = valid_bound_fixture();
        artifact.principal_budget_sinks[0].input_mass = Rational::one();
        artifact.principal_budget_sinks[0].allocated_mass = Rational::new(1, 2);
        artifact.principal_budget_sinks[0].clipped_mass = Rational::new(1, 2);
        artifact.principal_budget_sinks[0].unused_budget = Rational::new(1, 2);
        assert_refused(
            artifact.verify_binding(&manifest),
            "claims both clipping and unused budget",
        );

        // Valid unused-remainder (no clip) and valid exact fill.
        let (manifest, mut artifact) = valid_bound_fixture();
        artifact.principal_budget_sinks[0].input_mass = Rational::new(1, 4);
        artifact.principal_budget_sinks[0].allocated_mass = Rational::new(1, 4);
        artifact.principal_budget_sinks[0].clipped_mass = Rational::zero();
        artifact.principal_budget_sinks[0].unused_budget = Rational::new(1, 4);
        artifact.verify_binding(&manifest).unwrap();
        artifact.principal_budget_sinks[0].unused_budget = Rational::zero();
        artifact.verify_binding(&manifest).unwrap();
    }

    #[test]
    fn remediation_math_01c_structural_bookkeeping_does_not_authenticate_manifest_binding() {
        let (manifest, mut artifact) = valid_bound_fixture();
        artifact
            .anchor_vector
            .insert(group(0), Rational::new(9, 10));
        artifact
            .anchor_vector
            .insert(group(1), Rational::new(1, 10));
        artifact.validate().unwrap();
        let attribution = attribute(&artifact).unwrap();
        assert_eq!(attribution.manifest_sha256, artifact.manifest_sha256);
        assert_refused(
            artifact.verify_binding(&manifest),
            "normalized restart weights",
        );
    }
}
