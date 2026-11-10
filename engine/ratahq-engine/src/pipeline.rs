//! Snapshot → mechanism manifest: the deterministic head of the decided pipeline.
//!
//! The register records the pipeline as one deterministic chain, snapshot → manifest →
//! oracle. This module implements exactly the first two links and stops at the third:
//!
//! - identical duplicate observations collapse to one;
//! - two observations sharing one slot identity (source, target, dependency) but carrying
//!   different content REFUSE as a conflict; they are never averaged, merged, or resolved
//!   last-write-wins;
//! - support requires a strict affirmative majority, so a tie is not support;
//! - exclusion happens here, in the adapter, and is COUNTED, because the downstream oracle
//!   refuses any edge that is not already eligible affirmative support: an exclusion this
//!   layer forgets to count is an exclusion nobody can see;
//! - display-only metadata is carried outside the digested mechanism content and provably
//!   cannot move the mechanism bytes or the digest.
//!
//! **The oracle is not in this module and is not in this crate.** The boundary is modelled
//! as data: [`MechanismManifest`] is what the consumer pipeline hands to an executor, and
//! [`ExecutionAuthorization`] says in the manifest itself that this layer authorizes no
//! execution. Per the register's open decisions the production doors — non-synthetic input,
//! any mode other than internal experiment, and `production_authorized` — stay deliberately
//! closed, and nothing reachable from a snapshot field opens them.
//!
//! Everything here is fail-closed: an empty subject set, an unknown observation endpoint, a
//! self-observation, an empty anchor set, a non-positive anchor weight, an observation with
//! no observed count, a conflicting duplicate, and an incomplete roster all refuse the whole
//! manifest with a typed [`EngineError`]. There is no partial manifest. A manifest read back
//! from outside the engine is checked twice: [`MechanismManifest::verify_digest`] proves its
//! bytes match its digest, and [`MechanismManifest::validate_content`] proves the content is
//! one this module could have built.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    domain::{
        BudgetClass, ControlDisposition, SubjectControl, SubjectId, canonical_identifier,
        influence_principal,
    },
    error::EngineError,
    rational::Rational,
    roster::FirstPartyControlRoster,
};

/// Schema version of the mechanism content. It is inside the digest, so a schema change is
/// a mechanism change.
pub const MECHANISM_SCHEMA_VERSION: &str = "ratahq-mechanism-manifest/1";

/// Prefix of every designated anchor's group name.
pub const ANCHOR_GROUP_PREFIX: &str = "anchor-group:";

/// The anchor group a designated subject originates mass under: `anchor-group:<subject>`.
/// This is the only place the name is formed.
pub fn anchor_group_of(subject: &SubjectId) -> String {
    format!("{ANCHOR_GROUP_PREFIX}{subject}")
}

/// The subject an anchor-group name designates, when the name has exactly the
/// [`anchor_group_of`] form.
pub(crate) fn anchor_subject_of(group: &str) -> Option<SubjectId> {
    let subject = SubjectId::new(group.strip_prefix(ANCHOR_GROUP_PREFIX)?).ok()?;
    (anchor_group_of(&subject) == group).then_some(subject)
}

fn anchor_dependency_of(subject: &SubjectId) -> String {
    format!("anchor-dependency:{subject}")
}

fn edge_id_of(source: &SubjectId, target: &SubjectId, dependency: &DependencyId) -> String {
    format!("edge:{source}:{target}:{dependency}")
}

canonical_identifier!(
    /// The consumer whose snapshot this is.
    ConsumerId,
    "consumer_id"
);
canonical_identifier!(
    /// The epoch the snapshot describes. Two snapshots of one consumer differ by epoch.
    SnapshotEpoch,
    "snapshot_epoch"
);
canonical_identifier!(
    /// The observation slot: the dependency under which one source observed one target.
    /// Together with source and target it is the observation's identity, so two records
    /// sharing it are either the same observation or a refused conflict.
    DependencyId,
    "dependency_id"
);

/// One directed observation: how many times a source affirmed a target under one slot, and
/// how many times it was adverse. Counts are exact integers; nothing here is a score.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub source: SubjectId,
    pub target: SubjectId,
    pub dependency: DependencyId,
    pub affirmative: u32,
    pub adverse: u32,
}

impl Observation {
    /// The slot identity two records must share to be duplicates of each other.
    fn slot(&self) -> (SubjectId, SubjectId, DependencyId) {
        (
            self.source.clone(),
            self.target.clone(),
            self.dependency.clone(),
        )
    }

    /// Support requires a strict affirmative majority. A tie is not support.
    pub fn is_supported(&self) -> bool {
        self.affirmative > self.adverse
    }

    /// Why this observation is not support. `None` when it is.
    fn exclusion_reason(&self) -> Option<ExclusionReason> {
        if self.is_supported() {
            None
        } else if self.affirmative == self.adverse {
            Some(ExclusionReason::TiedNotSupport)
        } else {
            Some(ExclusionReason::AdverseMajority)
        }
    }
}

/// An operator-designated anchor and its raw weight. Weights are exact rationals and must
/// be strictly positive; normalization is the executor's business, not this layer's.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AnchorDesignation {
    pub subject: SubjectId,
    pub raw_weight: Rational,
}

/// Display-only metadata. It is carried through the pipeline and never digested.
///
/// The annex has a fixed parse shape (unknown fields refuse at decode time, like every
/// other input), but its CONTENT is not validated: no label length, character or
/// vocabulary rule exists, so no display value can decide whether a manifest exists. The
/// annex is opaque payload kept beside the mechanism, never inside it.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayAnnex {
    /// Free-text labels keyed by whatever the consumer keys them by.
    pub subject_labels: BTreeMap<String, String>,
}

/// One consumer snapshot: the population, the designated anchors, the directed
/// observations, and display-only metadata that cannot reach the mechanism.
///
/// The control roster is deliberately NOT part of the snapshot: it is an operator fact
/// supplied separately to [`ObservationSnapshot::to_mechanism_manifest`], so a consumer
/// cannot describe its own control structure.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ObservationSnapshot {
    pub consumer_id: ConsumerId,
    pub snapshot_epoch: SnapshotEpoch,
    pub subjects: Vec<SubjectId>,
    pub anchors: Vec<AnchorDesignation>,
    pub observations: Vec<Observation>,
    #[serde(default)]
    pub display: DisplayAnnex,
}

/// What this layer authorizes. One variant, deliberately: the snapshot→manifest adapter
/// never authorizes execution, and no snapshot field can widen this.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExecutionAuthorization {
    /// Execution authorization is withheld; the production doors stay closed here.
    Withheld,
}

/// Why a canonical observation did not become an edge.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExclusionReason {
    /// Adverse count strictly exceeds the affirmative count.
    AdverseMajority,
    /// Equal counts. Support requires a strict affirmative majority; a tie is not support.
    TiedNotSupport,
}

/// One counted exclusion. The excluded observation is retained in full so the exclusion is
/// auditable rather than a bare number.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExcludedObservation {
    pub observation: Observation,
    pub reason: ExclusionReason,
}

/// Exact exclusion accounting over the observations left after identical duplicates
/// collapsed. `admitted + excluded_total == canonical_observations` holds by construction,
/// because every canonical observation lands in exactly one of the two lists;
/// [`MechanismManifest::validate_content`] refuses a manifest read from outside where it
/// does not.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExclusionAccounting {
    pub canonical_observations: u64,
    pub admitted: u64,
    pub excluded_adverse_majority: u64,
    pub excluded_tied: u64,
    pub excluded_total: u64,
    /// Every exclusion, in canonical order.
    pub excluded: Vec<ExcludedObservation>,
}

/// One admitted support edge. Strength is the exact affirmative fraction as a rational;
/// there is no floating point anywhere in this crate.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SupportEdge {
    pub edge_id: String,
    pub source: SubjectId,
    pub target: SubjectId,
    pub dependency: DependencyId,
    pub affirmative: u32,
    pub adverse: u32,
    /// `affirmative / (affirmative + adverse)`, exact.
    pub affirmative_strength: Rational,
    /// The source's own influence principal, always per-subject.
    pub influence_principal: String,
    /// The source's budget key, shared under common control.
    pub budget_key: String,
    /// Always true: only eligible affirmative support reaches a manifest, because the
    /// downstream oracle refuses anything else.
    pub eligible_affirmative: bool,
}

/// One designated anchor, canonicalized.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestAnchor {
    pub subject: SubjectId,
    pub anchor_group: String,
    pub dependency_id: String,
    pub raw_weight: Rational,
}

/// Exactly the mechanism-relevant bytes. The digest covers this and nothing else.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MechanismContent {
    pub schema_version: String,
    pub consumer_id: ConsumerId,
    pub snapshot_epoch: SnapshotEpoch,
    pub execution_authorization: ExecutionAuthorization,
    /// Every subject with its derived control disposition, in canonical subject order.
    pub subjects: Vec<SubjectControl>,
    /// Designated anchors, in canonical subject order.
    pub anchors: Vec<ManifestAnchor>,
    /// Admitted support edges, in canonical (source, target, dependency) order.
    pub edges: Vec<SupportEdge>,
    pub exclusions: ExclusionAccounting,
}

/// The pipeline's output: canonically ordered mechanism content, its digest, and the
/// display annex carried strictly outside the digested content.
///
/// Two snapshots that differ only in [`DisplayAnnex`] produce byte-identical
/// [`MechanismManifest::mechanism_bytes`] and an identical [`MechanismManifest::mechanism_sha256`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MechanismManifest {
    pub mechanism: MechanismContent,
    /// `sha256:<hex>` over exactly [`MechanismManifest::mechanism_bytes`].
    pub mechanism_sha256: String,
    /// Display-only, outside the digest. Present so the consumer can render results; no
    /// value here can move the mechanism bytes, the digest, or any downstream output.
    pub display: DisplayAnnex,
}

impl MechanismManifest {
    /// The exact bytes the digest is taken over.
    pub fn mechanism_bytes(&self) -> Result<Vec<u8>, EngineError> {
        mechanism_bytes(&self.mechanism)
    }

    /// Recompute the digest and compare. A manifest that fails this is refused, never used.
    pub fn verify_digest(&self) -> Result<(), EngineError> {
        let recomputed = ratahq_canonical::sha256_digest(&self.mechanism_bytes()?);
        if recomputed == self.mechanism_sha256 {
            Ok(())
        } else {
            Err(EngineError::ManifestDigestMismatch {
                declared: self.mechanism_sha256.clone(),
                recomputed,
            })
        }
    }

    /// Re-derive, for a manifest read from outside the engine, every invariant
    /// [`ObservationSnapshot::to_mechanism_manifest`] guarantees by construction. A matching
    /// digest only proves the bytes did not change after digesting, not that this engine's
    /// rules produced them.
    ///
    /// Checked: the schema version; subjects canonically ordered with coherent budget
    /// coordinates (own influence principal; an independent subject budgets under it, a
    /// common-control subject under its control group); anchors nonempty, canonically
    /// ordered, positive, designating manifest subjects under their canonical group and
    /// dependency names; edges canonically ordered between distinct manifest subjects, each
    /// a strict affirmative majority marked eligible, with `affirmative_strength` exactly
    /// `affirmative / (affirmative + adverse)` and the source's identity and budget key;
    /// exclusions canonically ordered, each genuinely unsupported under its stated reason and
    /// on a slot no edge holds; and exclusion counts that match the lists.
    pub fn validate_content(&self) -> Result<(), EngineError> {
        let content = &self.mechanism;
        let refuse = |reason: String| Err(EngineError::ManifestContentInvalid { reason });
        if content.schema_version != MECHANISM_SCHEMA_VERSION {
            return refuse(format!(
                "unsupported schema version {}",
                content.schema_version
            ));
        }
        if content.subjects.is_empty() {
            return refuse("manifest names no subjects".to_owned());
        }
        if !content
            .subjects
            .windows(2)
            .all(|pair| pair[0].subject < pair[1].subject)
        {
            return refuse("subjects are not in strict canonical order".to_owned());
        }
        let mut control_of = BTreeMap::new();
        for control in &content.subjects {
            let principal = influence_principal(&control.subject);
            let coherent = control.influence_principal == principal
                && match &control.disposition {
                    ControlDisposition::KnownIndependent => {
                        control.budget_key == principal
                            && control.budget_class == BudgetClass::Human
                    }
                    ControlDisposition::KnownCommonControl { control_group } => {
                        &control.budget_key == control_group
                            && control.budget_class == BudgetClass::CommonControl
                    }
                    ControlDisposition::UnknownOrUnavailable { .. } => false,
                };
            if !coherent {
                return refuse(format!(
                    "subject {} carries incoherent control coordinates",
                    control.subject
                ));
            }
            control_of.insert(&control.subject, control);
        }

        if content.anchors.is_empty() {
            return refuse("manifest designates no anchor".to_owned());
        }
        if !content
            .anchors
            .windows(2)
            .all(|pair| pair[0].subject < pair[1].subject)
        {
            return refuse("anchors are not in strict canonical order".to_owned());
        }
        for anchor in &content.anchors {
            if !control_of.contains_key(&anchor.subject)
                || anchor.anchor_group != anchor_group_of(&anchor.subject)
                || anchor.dependency_id != anchor_dependency_of(&anchor.subject)
                || anchor.raw_weight.is_zero()
                || anchor.raw_weight.is_negative()
            {
                return refuse(format!(
                    "anchor {} is not a canonical designation",
                    anchor.subject
                ));
            }
        }

        let slot = |observation: &'_ Observation| {
            (
                observation.source.clone(),
                observation.target.clone(),
                observation.dependency.clone(),
            )
        };
        if !content.edges.windows(2).all(|pair| {
            (&pair[0].source, &pair[0].target, &pair[0].dependency)
                < (&pair[1].source, &pair[1].target, &pair[1].dependency)
        }) {
            return refuse("edges are not in strict canonical order".to_owned());
        }
        let mut edge_slots = BTreeSet::new();
        for edge in &content.edges {
            let source = control_of.get(&edge.source);
            let coherent = source.is_some_and(|control| {
                edge.influence_principal == control.influence_principal
                    && edge.budget_key == control.budget_key
            }) && control_of.contains_key(&edge.target)
                && edge.source != edge.target
                && edge.eligible_affirmative
                && edge.affirmative > edge.adverse
                && edge.edge_id == edge_id_of(&edge.source, &edge.target, &edge.dependency)
                && Rational::checked_ratio(
                    edge.affirmative,
                    u64::from(edge.affirmative) + u64::from(edge.adverse),
                )
                .is_some_and(|strength| strength == edge.affirmative_strength);
            if !coherent {
                return refuse(format!(
                    "edge {} is not eligible affirmative support",
                    edge.edge_id
                ));
            }
            edge_slots.insert((
                edge.source.clone(),
                edge.target.clone(),
                edge.dependency.clone(),
            ));
        }

        let exclusions = &content.exclusions;
        if !exclusions
            .excluded
            .windows(2)
            .all(|pair| slot(&pair[0].observation) < slot(&pair[1].observation))
        {
            return refuse("exclusions are not in strict canonical order".to_owned());
        }
        for entry in &exclusions.excluded {
            let observation = &entry.observation;
            if !control_of.contains_key(&observation.source)
                || !control_of.contains_key(&observation.target)
                || observation.source == observation.target
                || (observation.affirmative == 0 && observation.adverse == 0)
                || observation.exclusion_reason() != Some(entry.reason)
                || edge_slots.contains(&slot(observation))
            {
                return refuse(format!(
                    "exclusion {}->{} ({}) is not a counted unsupported observation",
                    observation.source, observation.target, observation.dependency
                ));
            }
        }
        let tied = exclusions
            .excluded
            .iter()
            .filter(|entry| entry.reason == ExclusionReason::TiedNotSupport)
            .count() as u64;
        let excluded = exclusions.excluded.len() as u64;
        let admitted = content.edges.len() as u64;
        if exclusions.admitted != admitted
            || exclusions.excluded_total != excluded
            || exclusions.excluded_tied != tied
            || exclusions.excluded_adverse_majority != excluded - tied
            || exclusions.canonical_observations != admitted + excluded
        {
            return refuse(
                "exclusion accounting does not match the edges and exclusions".to_owned(),
            );
        }
        Ok(())
    }
}

fn mechanism_bytes(content: &MechanismContent) -> Result<Vec<u8>, EngineError> {
    serde_json::to_vec(content).map_err(|error| EngineError::ManifestSerialization {
        reason: error.to_string(),
    })
}

impl ObservationSnapshot {
    /// Validate, deduplicate and canonicalize the observations without building a manifest.
    ///
    /// Identical duplicates collapse; a same-slot record with different content refuses.
    pub fn canonical_observations(&self) -> Result<Vec<Observation>, EngineError> {
        let population = self.population()?;
        self.canonicalize(&population)
    }

    /// Structural validation without a roster: population, anchor designations and
    /// observation canonicalization, exactly the checks manifest construction performs
    /// before control derivation. A store uses this so an invalid snapshot is refused at
    /// ingestion rather than journalled as successful state and refused only later.
    pub fn validate_structure(&self) -> Result<(), EngineError> {
        let population = self.population()?;
        self.canonical_anchors(&population)?;
        self.canonicalize(&population)?;
        Ok(())
    }

    /// Snapshot → manifest. One snapshot and one operator roster in, one deterministic
    /// manifest out, or a typed refusal and nothing else.
    ///
    /// The roster derivation is the already-decided first-party algorithm: an absent roster
    /// entry refuses the whole manifest rather than defaulting the subject to independent.
    pub fn to_mechanism_manifest(
        &self,
        roster: &FirstPartyControlRoster,
    ) -> Result<MechanismManifest, EngineError> {
        let population = self.population()?;
        let anchors = self.canonical_anchors(&population)?;
        let observations = self.canonicalize(&population)?;

        // Control dispositions for exactly this population. Fail-closed: an incomplete
        // roster refuses here, before any edge exists.
        let requested: Vec<SubjectId> = population.iter().cloned().collect();
        let dispositions = roster.dispositions(&requested)?;
        let control_of: BTreeMap<&SubjectId, &SubjectControl> = dispositions
            .subjects
            .iter()
            .map(|control| (&control.subject, control))
            .collect();

        // The oracle refuses any edge that is not already eligible affirmative support, so
        // exclusion is this layer's duty — and a counted one.
        let mut edges = Vec::new();
        let mut excluded = Vec::new();
        for observation in observations {
            if let Some(reason) = observation.exclusion_reason() {
                excluded.push(ExcludedObservation {
                    observation,
                    reason,
                });
                continue;
            }
            // Canonical observations have both endpoints in the population and the roster
            // derivation covered the whole population, so this lookup fails only if those
            // two functions stop agreeing; it refuses rather than panics.
            let control = control_of.get(&observation.source).ok_or_else(|| {
                EngineError::RosterIncomplete {
                    subject: observation.source.to_string(),
                    reason_class: crate::error::REASON_ROSTER_ENTRY_ABSENT,
                }
            })?;
            // A strict affirmative majority has at least one affirmative count, so the
            // denominator is positive.
            let affirmative_strength = Rational::checked_ratio(
                observation.affirmative,
                u64::from(observation.affirmative) + u64::from(observation.adverse),
            )
            .ok_or_else(|| EngineError::UnobservedCount {
                source_subject: observation.source.to_string(),
                target_subject: observation.target.to_string(),
                dependency: observation.dependency.to_string(),
            })?;
            edges.push(SupportEdge {
                edge_id: edge_id_of(
                    &observation.source,
                    &observation.target,
                    &observation.dependency,
                ),
                influence_principal: control.influence_principal.clone(),
                budget_key: control.budget_key.clone(),
                source: observation.source,
                target: observation.target,
                dependency: observation.dependency,
                affirmative: observation.affirmative,
                adverse: observation.adverse,
                affirmative_strength,
                eligible_affirmative: true,
            });
        }

        let admitted = edges.len() as u64;
        let excluded_total = excluded.len() as u64;
        let excluded_tied = excluded
            .iter()
            .filter(|entry| entry.reason == ExclusionReason::TiedNotSupport)
            .count() as u64;
        let excluded_adverse_majority = excluded_total - excluded_tied;

        let content = MechanismContent {
            schema_version: MECHANISM_SCHEMA_VERSION.to_owned(),
            consumer_id: self.consumer_id.clone(),
            snapshot_epoch: self.snapshot_epoch.clone(),
            execution_authorization: ExecutionAuthorization::Withheld,
            subjects: dispositions.subjects,
            anchors,
            edges,
            exclusions: ExclusionAccounting {
                canonical_observations: admitted + excluded_total,
                admitted,
                excluded_adverse_majority,
                excluded_tied,
                excluded_total,
                excluded,
            },
        };
        let mechanism_sha256 = ratahq_canonical::sha256_digest(&mechanism_bytes(&content)?);
        Ok(MechanismManifest {
            mechanism: content,
            mechanism_sha256,
            display: self.display.clone(),
        })
    }

    /// The canonical population: nonempty and duplicate-free.
    fn population(&self) -> Result<BTreeSet<SubjectId>, EngineError> {
        if self.subjects.is_empty() {
            return Err(EngineError::EmptySubjectSet);
        }
        let mut population = BTreeSet::new();
        for subject in &self.subjects {
            if !population.insert(subject.clone()) {
                return Err(EngineError::DuplicateSubject {
                    subject: subject.to_string(),
                });
            }
        }
        Ok(population)
    }

    /// Canonical anchors: at least one, each a known subject, no duplicates, weight > 0.
    fn canonical_anchors(
        &self,
        population: &BTreeSet<SubjectId>,
    ) -> Result<Vec<ManifestAnchor>, EngineError> {
        if self.anchors.is_empty() {
            return Err(EngineError::EmptyAnchorSet);
        }
        let mut by_subject = BTreeMap::new();
        for designation in &self.anchors {
            if !population.contains(&designation.subject) {
                return Err(EngineError::UnknownAnchorSubject {
                    subject: designation.subject.to_string(),
                });
            }
            if designation.raw_weight.is_zero() || designation.raw_weight.is_negative() {
                return Err(EngineError::NonPositiveAnchorWeight {
                    subject: designation.subject.to_string(),
                    weight: designation.raw_weight.to_string(),
                });
            }
            if by_subject
                .insert(
                    designation.subject.clone(),
                    ManifestAnchor {
                        subject: designation.subject.clone(),
                        anchor_group: anchor_group_of(&designation.subject),
                        dependency_id: anchor_dependency_of(&designation.subject),
                        raw_weight: designation.raw_weight.clone(),
                    },
                )
                .is_some()
            {
                return Err(EngineError::DuplicateAnchorDesignation {
                    subject: designation.subject.to_string(),
                });
            }
        }
        Ok(by_subject.into_values().collect())
    }

    /// Validate every observation and collapse identical duplicates, refusing conflicts.
    ///
    /// Input order is not identity: the result is keyed and returned in canonical slot
    /// order, so any permutation of the same records yields the same vector.
    fn canonicalize(
        &self,
        population: &BTreeSet<SubjectId>,
    ) -> Result<Vec<Observation>, EngineError> {
        let mut by_slot: BTreeMap<(SubjectId, SubjectId, DependencyId), Observation> =
            BTreeMap::new();
        for observation in &self.observations {
            for endpoint in [&observation.source, &observation.target] {
                if !population.contains(endpoint) {
                    return Err(EngineError::UnknownObservationEndpoint {
                        source_subject: observation.source.to_string(),
                        target_subject: observation.target.to_string(),
                        dependency: observation.dependency.to_string(),
                        endpoint: endpoint.to_string(),
                    });
                }
            }
            if observation.source == observation.target {
                return Err(EngineError::SelfObservation {
                    subject: observation.source.to_string(),
                    dependency: observation.dependency.to_string(),
                });
            }
            if observation.affirmative == 0 && observation.adverse == 0 {
                return Err(EngineError::UnobservedCount {
                    source_subject: observation.source.to_string(),
                    target_subject: observation.target.to_string(),
                    dependency: observation.dependency.to_string(),
                });
            }
            match by_slot.get(&observation.slot()) {
                // A byte-identical duplicate collapses into the record already held.
                Some(existing) if existing == observation => {}
                // Same slot, different content: refuse. Never averaged, never
                // last-write-wins.
                Some(_) => {
                    return Err(EngineError::ConflictingDuplicateObservation {
                        source_subject: observation.source.to_string(),
                        target_subject: observation.target.to_string(),
                        dependency: observation.dependency.to_string(),
                    });
                }
                None => {
                    by_slot.insert(observation.slot(), observation.clone());
                }
            }
        }
        Ok(by_slot.into_values().collect())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::*;
    use crate::domain::{ControlDisposition, ControllerId, OperatorPrincipal};

    fn subject(value: &str) -> SubjectId {
        SubjectId::new(value).unwrap()
    }

    fn person(index: usize) -> SubjectId {
        subject(&format!("person-{index:02}"))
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

    fn anchor(index: usize) -> AnchorDesignation {
        AnchorDesignation {
            subject: person(index),
            raw_weight: Rational::one(),
        }
    }

    /// The register's makeup fixture: ten people, two designated anchors, one manager
    /// holding two accounts, ten observations of which two are adverse-majority and one is
    /// a tie.
    fn makeup_snapshot() -> ObservationSnapshot {
        ObservationSnapshot {
            consumer_id: ConsumerId::new("consumer.makeup-platform").unwrap(),
            snapshot_epoch: SnapshotEpoch::new("consumer-snapshot-epoch.1").unwrap(),
            subjects: (0..10).map(person).collect(),
            anchors: vec![anchor(0), anchor(1)],
            observations: vec![
                // Both anchors observed the same mid-layer people.
                observation(0, 2, 3, 1),
                observation(1, 2, 4, 0),
                observation(0, 3, 2, 0),
                observation(1, 4, 2, 0),
                // The manager's two accounts both support person 5.
                observation(3, 5, 3, 0),
                observation(4, 5, 3, 0),
                // Independent support into person 6; a tie into person 7.
                observation(2, 6, 2, 0),
                observation(2, 7, 1, 1),
                // Adverse-majority shapes that must be excluded from support.
                observation(0, 8, 1, 3),
                observation(1, 9, 0, 2),
            ],
            display: DisplayAnnex {
                subject_labels: (0..10)
                    .map(|index| {
                        (
                            person(index).to_string(),
                            format!("Employee Number {index}"),
                        )
                    })
                    .collect(),
            },
        }
    }

    fn makeup_roster() -> FirstPartyControlRoster {
        let mut entries = BTreeMap::new();
        for index in 0..10 {
            entries.insert(
                person(index),
                ControllerId::new(format!("employee.{index:02}")).unwrap(),
            );
        }
        // Persons 3 and 4 are two accounts of one manager.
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

    fn build(snapshot: &ObservationSnapshot) -> Result<MechanismManifest, EngineError> {
        snapshot.to_mechanism_manifest(&makeup_roster())
    }

    #[test]
    fn makeup_snapshot_builds_a_deterministic_digested_manifest() {
        let snapshot = makeup_snapshot();
        let manifest = build(&snapshot).unwrap();

        // Roster derivation held end to end: the manager's two accounts share one budget,
        // the other eight are independent, nobody is unknown.
        let shared = "control-group:operator-principal:employee.manager";
        assert_eq!(
            manifest
                .mechanism
                .subjects
                .iter()
                .filter(|control| control.budget_key == shared)
                .count(),
            2
        );
        assert_eq!(
            manifest
                .mechanism
                .subjects
                .iter()
                .filter(|control| control.disposition == ControlDisposition::KnownIndependent)
                .count(),
            8
        );
        assert!(manifest.mechanism.subjects.iter().all(|control| !matches!(
            control.disposition,
            ControlDisposition::UnknownOrUnavailable { .. }
        )));

        // Seven admitted edges, three counted exclusions, and the accounting balances.
        let exclusions = &manifest.mechanism.exclusions;
        assert_eq!(manifest.mechanism.edges.len(), 7);
        assert_eq!(exclusions.canonical_observations, 10);
        assert_eq!(exclusions.admitted, 7);
        assert_eq!(exclusions.excluded_total, 3);
        assert_eq!(exclusions.excluded_adverse_majority, 2);
        assert_eq!(exclusions.excluded_tied, 1);
        assert_eq!(exclusions.admitted + exclusions.excluded_total, 10);
        assert_eq!(exclusions.excluded.len(), 3);
        assert!(
            manifest
                .mechanism
                .edges
                .iter()
                .all(|edge| edge.eligible_affirmative)
        );
        assert_eq!(
            manifest.mechanism.execution_authorization,
            ExecutionAuthorization::Withheld
        );

        // The digest is pinned: any change to the mechanism bytes this fixture produces is a
        // mechanism change and must show up here, not slip through as a refactor.
        assert_eq!(
            manifest.mechanism_sha256,
            "sha256:716f3928cb6c2a43adc442fbab1f4a7a3019497ea669c84ff6286ac59057ca40"
        );
        assert_eq!(
            manifest.mechanism_sha256,
            ratahq_canonical::sha256_digest(&serde_json::to_vec(&manifest.mechanism).unwrap())
        );
        manifest.verify_digest().unwrap();
        manifest.validate_content().unwrap();
    }

    fn resealed(mut manifest: MechanismManifest) -> MechanismManifest {
        manifest.mechanism_sha256 =
            ratahq_canonical::sha256_digest(&manifest.mechanism_bytes().unwrap());
        manifest
    }

    #[test]
    fn hand_forged_manifest_content_is_refused_even_with_a_matching_digest() {
        type Forgery = fn(&mut MechanismContent);
        let forgeries: [(&str, Forgery); 18] = [
            ("schema", |content| {
                content.schema_version = "other/1".into()
            }),
            ("ineligible edge", |content| {
                content.edges[0].eligible_affirmative = false;
            }),
            ("edge strength", |content| {
                content.edges[0].affirmative_strength = Rational::new(1, 2);
            }),
            ("edge without majority", |content| {
                let edge = &mut content.edges[0];
                edge.adverse = edge.affirmative;
                edge.affirmative_strength = Rational::new(1, 2);
            }),
            ("edge to an unknown subject", |content| {
                content.edges[0].target = SubjectId::new("ghost").unwrap();
            }),
            ("edge budget key", |content| {
                content.edges[0].budget_key = "principal:someone-else".into();
            }),
            ("edge identifier", |content| {
                content.edges[0].edge_id = "edge:forged".into();
            }),
            ("duplicate edge", |content| {
                let first = content.edges[0].clone();
                content.edges.insert(0, first);
            }),
            ("anchor outside the subjects", |content| {
                content.anchors[0].subject = SubjectId::new("ghost").unwrap();
            }),
            ("anchor group name", |content| {
                content.anchors[0].anchor_group = "anchor-group:person-09".into();
            }),
            ("anchor weight", |content| {
                content.anchors[0].raw_weight = Rational::zero()
            }),
            ("no anchor", |content| content.anchors.clear()),
            ("admitted count", |content| content.exclusions.admitted += 1),
            ("canonical count", |content| {
                content.exclusions.canonical_observations += 1;
            }),
            ("tie counted as adverse", |content| {
                content.exclusions.excluded_tied -= 1;
                content.exclusions.excluded_adverse_majority += 1;
            }),
            ("supported observation excluded", |content| {
                content.exclusions.excluded[0].observation.affirmative = 9;
            }),
            ("exclusion on an edge slot", |content| {
                let edge = &content.edges[0];
                content.exclusions.excluded[0].observation = Observation {
                    source: edge.source.clone(),
                    target: edge.target.clone(),
                    dependency: edge.dependency.clone(),
                    affirmative: 1,
                    adverse: 1,
                };
                content.exclusions.excluded[0].reason = ExclusionReason::TiedNotSupport;
                content.exclusions.excluded.sort();
            }),
            ("independent subject on a shared budget", |content| {
                let index = content
                    .subjects
                    .iter()
                    .position(|control| control.disposition == ControlDisposition::KnownIndependent)
                    .unwrap();
                content.subjects[index].budget_key =
                    "control-group:operator-principal:employee.manager".into();
            }),
        ];
        let genuine = build(&makeup_snapshot()).unwrap();
        genuine.validate_content().unwrap();
        for (label, forge) in forgeries {
            let mut forged = genuine.clone();
            forge(&mut forged.mechanism);
            let forged = resealed(forged);
            forged.verify_digest().unwrap();
            assert!(
                matches!(
                    forged.validate_content(),
                    Err(EngineError::ManifestContentInvalid { .. })
                ),
                "{label}: {:?}",
                forged.validate_content()
            );
        }
    }

    #[test]
    fn anchor_group_names_have_one_owner_and_an_exact_inverse() {
        assert_eq!(anchor_group_of(&person(3)), "anchor-group:person-03");
        assert_eq!(anchor_subject_of("anchor-group:person-03"), Some(person(3)));
        for invalid in [
            "person-03",
            "anchor-group:",
            "anchor-group:-x",
            "Anchor-group:person-03",
        ] {
            assert_eq!(anchor_subject_of(invalid), None, "{invalid:?}");
        }
        let manifest = build(&makeup_snapshot()).unwrap();
        for anchor in &manifest.mechanism.anchors {
            assert_eq!(anchor.anchor_group, anchor_group_of(&anchor.subject));
        }
    }

    #[test]
    fn a_tie_is_not_support_and_is_counted_as_an_exclusion() {
        let manifest = build(&makeup_snapshot()).unwrap();
        let tie = manifest
            .mechanism
            .exclusions
            .excluded
            .iter()
            .find(|entry| entry.reason == ExclusionReason::TiedNotSupport)
            .unwrap();
        assert_eq!(tie.observation.affirmative, tie.observation.adverse);
        assert_eq!(tie.observation.target, person(7));
        // No edge exists for the tied slot.
        assert!(
            !manifest
                .mechanism
                .edges
                .iter()
                .any(|edge| edge.target == person(7))
        );
        assert!(!observation(2, 7, 1, 1).is_supported());
        assert!(observation(2, 7, 2, 1).is_supported());
        // Every exclusion lacks a strict affirmative majority.
        assert!(
            manifest
                .mechanism
                .exclusions
                .excluded
                .iter()
                .all(|entry| entry.observation.affirmative <= entry.observation.adverse)
        );
    }

    #[test]
    fn identical_duplicates_collapse_and_input_order_is_not_identity() {
        let baseline = makeup_snapshot();
        let expected = build(&baseline).unwrap();
        let bytes = expected.mechanism_bytes().unwrap();

        let mut reversed = baseline.clone();
        reversed.observations.reverse();
        let mut replayed = baseline.clone();
        replayed.observations.extend(baseline.observations.clone());
        let mut both = baseline.clone();
        both.observations.extend(baseline.observations.clone());
        both.observations.reverse();
        both.anchors.reverse();
        both.subjects.reverse();

        for variant in [&reversed, &replayed, &both] {
            let manifest = build(variant).unwrap();
            assert_eq!(manifest.mechanism_bytes().unwrap(), bytes);
            assert_eq!(manifest.mechanism_sha256, expected.mechanism_sha256);
            assert_eq!(manifest.mechanism, expected.mechanism);
        }
        assert_eq!(replayed.canonical_observations().unwrap().len(), 10);
    }

    #[test]
    fn conflicting_duplicates_refuse_rather_than_resolving_silently() {
        let mut conflicting = makeup_snapshot();
        let mut duplicate = conflicting.observations[0].clone();
        duplicate.affirmative += 1;
        conflicting.observations.push(duplicate);
        assert_eq!(
            build(&conflicting).unwrap_err(),
            EngineError::ConflictingDuplicateObservation {
                source_subject: person(0).to_string(),
                target_subject: person(2).to_string(),
                dependency: "review.00.02".into(),
            }
        );
        assert!(conflicting.canonical_observations().is_err());
    }

    #[test]
    fn an_observation_with_no_observed_count_refuses() {
        let mut empty = makeup_snapshot();
        empty.observations.push(Observation {
            source: person(0),
            target: person(6),
            dependency: DependencyId::new("review.empty").unwrap(),
            affirmative: 0,
            adverse: 0,
        });
        assert_eq!(
            build(&empty).unwrap_err(),
            EngineError::UnobservedCount {
                source_subject: person(0).to_string(),
                target_subject: person(6).to_string(),
                dependency: "review.empty".into(),
            }
        );
    }

    #[test]
    fn display_metadata_cannot_move_mechanism_bytes_or_digest() {
        let baseline = makeup_snapshot();
        let baseline_manifest = build(&baseline).unwrap();

        let mut renamed = baseline.clone();
        for label in renamed.display.subject_labels.values_mut() {
            *label = format!("Renamed {label}");
        }
        renamed
            .display
            .subject_labels
            .insert("wholly-unrelated-key".into(), "Nobody".into());
        assert_ne!(baseline.display, renamed.display);

        let renamed_manifest = build(&renamed).unwrap();
        assert_eq!(
            renamed_manifest.mechanism_bytes().unwrap(),
            baseline_manifest.mechanism_bytes().unwrap()
        );
        assert_eq!(
            renamed_manifest.mechanism_sha256,
            baseline_manifest.mechanism_sha256
        );
        assert_eq!(renamed_manifest.mechanism, baseline_manifest.mechanism);
        // The annex is carried, unvalidated, strictly outside the digested content.
        assert_eq!(renamed_manifest.display, renamed.display);

        // Positive control: a mechanism change must move the bytes and the digest.
        let mut changed = baseline.clone();
        changed.observations[0].affirmative += 1;
        let changed_manifest = build(&changed).unwrap();
        assert_ne!(
            changed_manifest.mechanism_sha256,
            baseline_manifest.mechanism_sha256
        );
        assert_ne!(
            changed_manifest.mechanism_bytes().unwrap(),
            baseline_manifest.mechanism_bytes().unwrap()
        );
    }

    #[test]
    fn unknown_endpoints_and_self_observations_refuse() {
        let mut unknown = makeup_snapshot();
        unknown.observations.push(Observation {
            source: person(0),
            target: subject("ghost"),
            dependency: DependencyId::new("review.ghost").unwrap(),
            affirmative: 3,
            adverse: 0,
        });
        assert_eq!(
            build(&unknown).unwrap_err(),
            EngineError::UnknownObservationEndpoint {
                source_subject: person(0).to_string(),
                target_subject: "ghost".into(),
                dependency: "review.ghost".into(),
                endpoint: "ghost".into(),
            }
        );

        let mut loop_back = makeup_snapshot();
        loop_back.observations.push(observation(6, 6, 5, 0));
        assert_eq!(
            build(&loop_back).unwrap_err(),
            EngineError::SelfObservation {
                subject: person(6).to_string(),
                dependency: "review.06.06".into(),
            }
        );
    }

    #[test]
    fn empty_and_duplicate_subject_sets_refuse() {
        let mut empty = makeup_snapshot();
        empty.subjects.clear();
        assert_eq!(build(&empty).unwrap_err(), EngineError::EmptySubjectSet);

        let mut duplicated = makeup_snapshot();
        duplicated.subjects.push(person(0));
        assert_eq!(
            build(&duplicated).unwrap_err(),
            EngineError::DuplicateSubject {
                subject: person(0).to_string()
            }
        );
    }

    #[test]
    fn anchor_designations_are_validated_fail_closed() {
        let mut empty = makeup_snapshot();
        empty.anchors.clear();
        assert_eq!(build(&empty).unwrap_err(), EngineError::EmptyAnchorSet);

        let mut unknown = makeup_snapshot();
        unknown.anchors.push(AnchorDesignation {
            subject: subject("ghost"),
            raw_weight: Rational::one(),
        });
        assert_eq!(
            build(&unknown).unwrap_err(),
            EngineError::UnknownAnchorSubject {
                subject: "ghost".into()
            }
        );

        let mut duplicated = makeup_snapshot();
        duplicated.anchors.push(anchor(0));
        assert_eq!(
            build(&duplicated).unwrap_err(),
            EngineError::DuplicateAnchorDesignation {
                subject: person(0).to_string()
            }
        );

        for weight in [Rational::zero(), Rational::new(-1, 2)] {
            let mut bad = makeup_snapshot();
            bad.anchors.push(AnchorDesignation {
                subject: person(5),
                raw_weight: weight.clone(),
            });
            assert_eq!(
                build(&bad).unwrap_err(),
                EngineError::NonPositiveAnchorWeight {
                    subject: person(5).to_string(),
                    weight: weight.to_string(),
                }
            );
        }
    }

    #[test]
    fn an_incomplete_roster_refuses_the_whole_manifest() {
        let mut roster = makeup_roster();
        roster.entries.remove(&person(7));
        let error = makeup_snapshot()
            .to_mechanism_manifest(&roster)
            .unwrap_err();
        assert_eq!(
            error,
            EngineError::RosterIncomplete {
                subject: person(7).to_string(),
                reason_class: "first-party-roster-entry-absent",
            }
        );
    }

    #[test]
    fn edge_strength_is_the_exact_affirmative_fraction() {
        let manifest = build(&makeup_snapshot()).unwrap();
        let edge = manifest
            .mechanism
            .edges
            .iter()
            .find(|edge| edge.source == person(0) && edge.target == person(2))
            .unwrap();
        // Three affirmative of four observed, exactly, never 0.75.
        assert_eq!(edge.affirmative_strength, Rational::new(3, 4));
        assert_eq!(edge.edge_id, "edge:person-00:person-02:review.00.02");
        assert_eq!(edge.influence_principal, "principal:person-00");
        assert_eq!(edge.budget_key, "principal:person-00");

        // A common-control source carries the shared budget key, its own principal.
        let managed = manifest
            .mechanism
            .edges
            .iter()
            .find(|edge| edge.source == person(3))
            .unwrap();
        assert_eq!(
            managed.budget_key,
            "control-group:operator-principal:employee.manager"
        );
        assert_eq!(managed.influence_principal, "principal:person-03");
    }

    #[test]
    fn the_manifest_round_trips_through_serde_with_a_stable_digest() {
        let manifest = build(&makeup_snapshot()).unwrap();
        let encoded = serde_json::to_vec(&manifest).unwrap();
        let decoded: MechanismManifest = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(decoded, manifest);
        decoded.verify_digest().unwrap();
        // Unknown fields are refused rather than ignored.
        assert!(serde_json::from_str::<MechanismManifest>(r#"{"unexpected": 1}"#).is_err());
    }

    #[test]
    fn a_tampered_digest_is_refused() {
        let mut manifest = build(&makeup_snapshot()).unwrap();
        manifest.mechanism.edges.clear();
        assert!(matches!(
            manifest.verify_digest().unwrap_err(),
            EngineError::ManifestDigestMismatch { .. }
        ));
    }

    #[test]
    fn pipeline_identifiers_use_the_canonical_grammar() {
        assert!(DependencyId::new("review.00.02").is_ok());
        for invalid in ["", "-bad", "bad-", "with space", "with:colon"] {
            let error = ConsumerId::new(invalid).unwrap_err();
            assert!(
                matches!(error, EngineError::InvalidIdentifier { field, .. } if field == "consumer_id"),
                "{invalid:?} reported {error:?}"
            );
        }
        assert!(serde_json::from_str::<SnapshotEpoch>("\"epoch.1\"").is_ok());
        assert!(serde_json::from_str::<SnapshotEpoch>("\":bad\"").is_err());
    }
}
