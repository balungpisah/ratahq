//! Contextual Passport v2 context and vocabulary contracts.
//!
//! This module owns Phase 1 admission only. It does not persist contracts, admit evidence, derive a
//! Passport value, or widen the production consumer API. Checked values prove that their vocabulary,
//! mapping, room declaration, and lifecycle coordinates were internally coherent at one evaluated
//! instant. Later phases must revalidate them against authoritative lifecycle state before use.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use ratahq_tenancy::domain::ApplicationId;

pub const CONTEXT_DESCRIPTOR_SCHEMA: &str = "ratahq-context-descriptor/1";
pub const VOCABULARY_PACK_SCHEMA: &str = "ratahq-vocabulary-pack/1";
pub const MAPPING_SET_SCHEMA: &str = "ratahq-mapping-set/1";
pub const ROOM_CONTEXT_DECLARATION_SCHEMA: &str = "ratahq-room-context-declaration/1";
pub const MAX_CONTEXT_PURPOSES: usize = 8;
pub const MAX_ROOM_SECONDARY_CONTEXTS: usize = 3;
pub const MAX_ROOM_EVENT_TYPES: usize = 32;
pub const MAX_CROSS_VOCABULARY_HOPS: usize = 1;
/// A governed parameter: one vocabulary pack version may declare at most this many concepts.
pub const MAX_PACK_CONCEPTS: usize = 64;
/// A governed parameter: one vocabulary pack version may declare at most this many relations.
pub const MAX_PACK_RELATIONS: usize = 64;
/// A governed parameter: one mapping set version may carry at most this many mappings.
pub const MAX_MAPPINGS_PER_SET: usize = 32;

const MAX_IDENTIFIER_BYTES: usize = 128;
const MAX_JUSTIFICATION_BYTES: usize = 1_024;
const MAX_LABEL_BYTES: usize = 512;
const MAX_SOURCE_URI_BYTES: usize = 2_048;

macro_rules! canonical_identifier {
    ($(#[$doc:meta])* $name:ident, $field:literal) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, ContextContractError> {
                let value = value.into();
                validate_identifier($field, &value)?;
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(
                deserializer: D,
            ) -> Result<Self, D::Error> {
                let value = String::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

canonical_identifier!(ContextId, "context_id");
canonical_identifier!(VocabularyPackId, "vocabulary_pack_id");
canonical_identifier!(VocabularyConceptId, "vocabulary_concept_id");
canonical_identifier!(MappingSetId, "mapping_set_id");
canonical_identifier!(MappingId, "mapping_id");
canonical_identifier!(RoomDeclarationId, "room_declaration_id");
canonical_identifier!(RoomId, "room_id");
canonical_identifier!(RegisteredPurposeId, "purpose_id");
canonical_identifier!(RegisteredEventType, "event_type");
canonical_identifier!(StewardId, "steward_id");
canonical_identifier!(NoticeVersion, "notice_version");

#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum ContextContractError {
    #[error("{field} is not a canonical identifier: {reason}")]
    InvalidIdentifier {
        field: &'static str,
        reason: &'static str,
    },
    #[error("unknown schema version for {artifact}")]
    UnknownSchema { artifact: &'static str },
    #[error("{artifact} version must be nonzero")]
    InvalidVersion { artifact: &'static str },
    #[error("{artifact} has an invalid lifecycle window")]
    InvalidLifecycle { artifact: &'static str },
    #[error("{artifact} is not active at the evaluated instant")]
    OutsideLifecycle { artifact: &'static str },
    #[error("{artifact} outlives one of its dependencies")]
    DependencyWindowMismatch { artifact: &'static str },
    #[error("{artifact} collection {field} must not be empty")]
    EmptyCollection {
        artifact: &'static str,
        field: &'static str,
    },
    #[error("{artifact} collection {field} exceeds its bound")]
    ExcessiveCollection {
        artifact: &'static str,
        field: &'static str,
    },
    #[error("digest is not canonical sha256")]
    MalformedDigest,
    #[error("vocabulary concept reference is unknown")]
    UnknownConcept,
    #[error("vocabulary concept text is empty or exceeds its bound")]
    InvalidConceptText,
    #[error("vocabulary relation is self-referential")]
    SelfRelation,
    #[error("vocabulary relation pair is incompatible with another relation")]
    IncompatibleRelationPair,
    #[error("mapping references the wrong vocabulary pack or version")]
    MappingPackMismatch,
    #[error("mapping proposer and approver must be distinct")]
    MappingReviewNotPlural,
    #[error("mapping relation is incompatible with its declared use")]
    MappingUseIncompatible,
    #[error("reliability transfer is disabled")]
    ReliabilityTransferDisabled,
    #[error("mapping path exceeds the cross-vocabulary hop bound")]
    MappingPathExcessive,
    #[error("mapping path does not connect the declared concepts")]
    MappingPathDisconnected,
    #[error("context references the wrong vocabulary pack or version")]
    ContextPackMismatch,
    #[error("context purpose is not authorized by its mapping path")]
    PurposeNotMapped,
    #[error("secondary room context requires a bounded justification")]
    InvalidSecondaryJustification,
    #[error("room declaration contains a duplicate context")]
    DuplicateRoomContext,
    #[error("serialization failed: {0}")]
    Serialization(String),
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum VocabularyPackKind {
    Esco,
    ConsumerLocal,
    GovernedExtension,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum VocabularyRelationKind {
    ExactEquivalent,
    Broader,
    Narrower,
    Related,
    Prerequisite,
    PartialOverlap,
    Incompatible,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MappingUse {
    Discovery,
    ContextDeclaration,
    ReliabilityTransfer,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RoomDiscoverability {
    Listed,
    Unlisted,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum VisibilityDefault {
    ApplicationLocal,
    Personal,
    PurposeBoundRecipient,
    RestrictedSafety,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PortabilityDefault {
    ApplicationLocal,
    PortablePassportEvidence,
    Personal,
    RestrictedSafety,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VocabularyConcept {
    pub concept_id: VocabularyConceptId,
    pub preferred_label: String,
    #[serde(default)]
    pub source_uri: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VocabularyConceptRef {
    pub vocabulary_pack_id: VocabularyPackId,
    pub vocabulary_pack_version: u64,
    pub concept_id: VocabularyConceptId,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VocabularyRelation {
    pub source_concept_id: VocabularyConceptId,
    pub target_concept_id: VocabularyConceptId,
    pub kind: VocabularyRelationKind,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VocabularyPackWire {
    pub schema_version: String,
    pub pack_id: VocabularyPackId,
    pub version: u64,
    pub kind: VocabularyPackKind,
    pub upstream_version: Option<String>,
    pub source_sha256: String,
    pub steward_id: StewardId,
    pub concepts: BTreeMap<VocabularyConceptId, VocabularyConcept>,
    pub relations: BTreeSet<VocabularyRelation>,
    pub effective_at: u64,
    pub expires_at: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VocabularyPack(VocabularyPackWire);

impl VocabularyPack {
    pub fn admit(wire: VocabularyPackWire, now: u64) -> Result<Self, ContextContractError> {
        require_schema(
            &wire.schema_version,
            VOCABULARY_PACK_SCHEMA,
            "vocabulary-pack",
        )?;
        require_lifecycle(wire.effective_at, wire.expires_at, now, "vocabulary-pack")?;
        require_digest(&wire.source_sha256)?;
        if wire.version == 0 {
            return Err(ContextContractError::InvalidVersion {
                artifact: "vocabulary-pack",
            });
        }
        if wire.concepts.is_empty() {
            return Err(ContextContractError::EmptyCollection {
                artifact: "vocabulary-pack",
                field: "concepts",
            });
        }
        if wire.concepts.len() > MAX_PACK_CONCEPTS {
            return Err(ContextContractError::ExcessiveCollection {
                artifact: "vocabulary-pack",
                field: "concepts",
            });
        }
        if wire.relations.len() > MAX_PACK_RELATIONS {
            return Err(ContextContractError::ExcessiveCollection {
                artifact: "vocabulary-pack",
                field: "relations",
            });
        }
        for (key, concept) in &wire.concepts {
            if key != &concept.concept_id {
                return Err(ContextContractError::UnknownConcept);
            }
            if concept.preferred_label.trim().is_empty()
                || concept.preferred_label.len() > MAX_LABEL_BYTES
                || concept.source_uri.as_ref().is_some_and(|source_uri| {
                    source_uri.trim().is_empty() || source_uri.len() > MAX_SOURCE_URI_BYTES
                })
            {
                return Err(ContextContractError::InvalidConceptText);
            }
        }
        let mut pair_kinds: BTreeMap<
            (&VocabularyConceptId, &VocabularyConceptId),
            BTreeSet<VocabularyRelationKind>,
        > = BTreeMap::new();
        for relation in &wire.relations {
            if relation.source_concept_id == relation.target_concept_id {
                return Err(ContextContractError::SelfRelation);
            }
            if !wire.concepts.contains_key(&relation.source_concept_id)
                || !wire.concepts.contains_key(&relation.target_concept_id)
            {
                return Err(ContextContractError::UnknownConcept);
            }
            pair_kinds
                .entry(unordered_concept_pair(
                    &relation.source_concept_id,
                    &relation.target_concept_id,
                ))
                .or_default()
                .insert(relation.kind);
        }
        if pair_kinds
            .values()
            .any(|kinds| kinds.contains(&VocabularyRelationKind::Incompatible) && kinds.len() > 1)
        {
            return Err(ContextContractError::IncompatibleRelationPair);
        }
        Ok(Self(wire))
    }

    pub fn wire(&self) -> &VocabularyPackWire {
        &self.0
    }

    pub fn fingerprint(&self) -> Result<String, ContextContractError> {
        digest_of_value(&self.0)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GovernedMapping {
    pub mapping_id: MappingId,
    pub source_concept_id: VocabularyConceptId,
    pub target_concept_id: VocabularyConceptId,
    pub relation: VocabularyRelationKind,
    pub allowed_uses: BTreeSet<MappingUse>,
    pub allowed_purposes: BTreeSet<RegisteredPurposeId>,
    pub evidence_sha256: String,
    pub proposer_id: StewardId,
    pub approver_id: StewardId,
    pub effective_at: u64,
    pub expires_at: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MappingSetWire {
    pub schema_version: String,
    pub mapping_set_id: MappingSetId,
    pub version: u64,
    pub source_pack_id: VocabularyPackId,
    pub source_pack_version: u64,
    pub target_pack_id: VocabularyPackId,
    pub target_pack_version: u64,
    pub mappings: BTreeMap<MappingId, GovernedMapping>,
    pub effective_at: u64,
    pub expires_at: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MappingSet(MappingSetWire);

impl MappingSet {
    pub fn admit(
        wire: MappingSetWire,
        source_pack: &VocabularyPack,
        target_pack: &VocabularyPack,
        now: u64,
    ) -> Result<Self, ContextContractError> {
        require_schema(&wire.schema_version, MAPPING_SET_SCHEMA, "mapping-set")?;
        require_lifecycle(wire.effective_at, wire.expires_at, now, "mapping-set")?;
        require_dependency_window(
            wire.effective_at,
            wire.expires_at,
            source_pack.wire().effective_at,
            source_pack.wire().expires_at,
            "mapping-set",
        )?;
        require_dependency_window(
            wire.effective_at,
            wire.expires_at,
            target_pack.wire().effective_at,
            target_pack.wire().expires_at,
            "mapping-set",
        )?;
        if wire.version == 0 {
            return Err(ContextContractError::InvalidVersion {
                artifact: "mapping-set",
            });
        }
        if wire.source_pack_id != source_pack.wire().pack_id
            || wire.source_pack_version != source_pack.wire().version
            || wire.target_pack_id != target_pack.wire().pack_id
            || wire.target_pack_version != target_pack.wire().version
        {
            return Err(ContextContractError::MappingPackMismatch);
        }
        if wire.mappings.is_empty() {
            return Err(ContextContractError::EmptyCollection {
                artifact: "mapping-set",
                field: "mappings",
            });
        }
        if wire.mappings.len() > MAX_MAPPINGS_PER_SET {
            return Err(ContextContractError::ExcessiveCollection {
                artifact: "mapping-set",
                field: "mappings",
            });
        }
        let mut pair_relations: BTreeMap<
            (MappingRelationEndpoint<'_>, MappingRelationEndpoint<'_>),
            BTreeSet<VocabularyRelationKind>,
        > = BTreeMap::new();
        for (key, mapping) in &wire.mappings {
            if key != &mapping.mapping_id
                || !source_pack
                    .wire()
                    .concepts
                    .contains_key(&mapping.source_concept_id)
                || !target_pack
                    .wire()
                    .concepts
                    .contains_key(&mapping.target_concept_id)
            {
                return Err(ContextContractError::UnknownConcept);
            }
            require_lifecycle(mapping.effective_at, mapping.expires_at, now, "mapping")?;
            require_dependency_window(
                mapping.effective_at,
                mapping.expires_at,
                wire.effective_at,
                wire.expires_at,
                "mapping",
            )?;
            require_digest(&mapping.evidence_sha256)?;
            if mapping.proposer_id == mapping.approver_id {
                return Err(ContextContractError::MappingReviewNotPlural);
            }
            if mapping.allowed_purposes.is_empty() {
                return Err(ContextContractError::EmptyCollection {
                    artifact: "mapping",
                    field: "allowed-purposes",
                });
            }
            if mapping.relation == VocabularyRelationKind::Incompatible {
                if !mapping.allowed_uses.is_empty() {
                    return Err(ContextContractError::MappingUseIncompatible);
                }
            } else if mapping.allowed_uses.is_empty() {
                return Err(ContextContractError::EmptyCollection {
                    artifact: "mapping",
                    field: "allowed-uses",
                });
            }
            if mapping
                .allowed_uses
                .contains(&MappingUse::ReliabilityTransfer)
            {
                return Err(ContextContractError::ReliabilityTransferDisabled);
            }
            if mapping
                .allowed_uses
                .contains(&MappingUse::ContextDeclaration)
                && mapping.relation != VocabularyRelationKind::ExactEquivalent
            {
                return Err(ContextContractError::MappingUseIncompatible);
            }
            pair_relations
                .entry(unordered_mapping_endpoints(
                    MappingRelationEndpoint {
                        pack_id: &wire.source_pack_id,
                        pack_version: wire.source_pack_version,
                        concept_id: &mapping.source_concept_id,
                    },
                    MappingRelationEndpoint {
                        pack_id: &wire.target_pack_id,
                        pack_version: wire.target_pack_version,
                        concept_id: &mapping.target_concept_id,
                    },
                ))
                .or_default()
                .insert(mapping.relation);
        }
        if pair_relations.values().any(|relations| {
            relations.contains(&VocabularyRelationKind::Incompatible) && relations.len() > 1
        }) {
            return Err(ContextContractError::IncompatibleRelationPair);
        }
        Ok(Self(wire))
    }

    pub fn wire(&self) -> &MappingSetWire {
        &self.0
    }

    pub fn mapping(&self, id: &MappingId) -> Option<&GovernedMapping> {
        self.0.mappings.get(id)
    }

    pub fn fingerprint(&self) -> Result<String, ContextContractError> {
        digest_of_value(&self.0)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MappingHop {
    pub mapping_set_id: MappingSetId,
    pub mapping_set_version: u64,
    pub mapping_id: MappingId,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContextDescriptorWire {
    pub schema_version: String,
    pub context_id: ContextId,
    pub vocabulary_pack_id: VocabularyPackId,
    pub vocabulary_pack_version: u64,
    pub concept_id: VocabularyConceptId,
    pub purposes: BTreeSet<RegisteredPurposeId>,
    pub mapping_path: Vec<MappingHop>,
    #[serde(default)]
    pub mapped_target: Option<VocabularyConceptRef>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContextDescriptor(ContextDescriptorWire);

impl ContextDescriptor {
    pub fn admit(
        wire: ContextDescriptorWire,
        packs: &BTreeMap<(VocabularyPackId, u64), VocabularyPack>,
        mapping_sets: &BTreeMap<(MappingSetId, u64), MappingSet>,
        now: u64,
    ) -> Result<Self, ContextContractError> {
        require_schema(
            &wire.schema_version,
            CONTEXT_DESCRIPTOR_SCHEMA,
            "context-descriptor",
        )?;
        let pack = packs
            .get(&(
                wire.vocabulary_pack_id.clone(),
                wire.vocabulary_pack_version,
            ))
            .ok_or(ContextContractError::ContextPackMismatch)?;
        require_active(
            pack.wire().effective_at,
            pack.wire().expires_at,
            now,
            "vocabulary-pack",
        )?;
        if !pack.wire().concepts.contains_key(&wire.concept_id) {
            return Err(ContextContractError::UnknownConcept);
        }
        if wire.purposes.is_empty() {
            return Err(ContextContractError::EmptyCollection {
                artifact: "context-descriptor",
                field: "purposes",
            });
        }
        if wire.purposes.len() > MAX_CONTEXT_PURPOSES {
            return Err(ContextContractError::ExcessiveCollection {
                artifact: "context-descriptor",
                field: "purposes",
            });
        }
        if wire.mapping_path.len() > MAX_CROSS_VOCABULARY_HOPS {
            return Err(ContextContractError::MappingPathExcessive);
        }
        if wire.mapping_path.is_empty() != wire.mapped_target.is_none() {
            return Err(ContextContractError::MappingPathDisconnected);
        }
        let mut current = wire.concept_id.clone();
        let mut current_pack_id = wire.vocabulary_pack_id.clone();
        let mut current_pack_version = wire.vocabulary_pack_version;
        for hop in &wire.mapping_path {
            let mapping_set = mapping_sets
                .get(&(hop.mapping_set_id.clone(), hop.mapping_set_version))
                .ok_or(ContextContractError::MappingPathDisconnected)?;
            require_active(
                mapping_set.wire().effective_at,
                mapping_set.wire().expires_at,
                now,
                "mapping-set",
            )?;
            let mapping = mapping_set
                .mapping(&hop.mapping_id)
                .ok_or(ContextContractError::MappingPathDisconnected)?;
            require_active(mapping.effective_at, mapping.expires_at, now, "mapping")?;
            if mapping_set.wire().source_pack_id != current_pack_id
                || mapping_set.wire().source_pack_version != current_pack_version
                || mapping.source_concept_id != current
                || !mapping
                    .allowed_uses
                    .contains(&MappingUse::ContextDeclaration)
            {
                return Err(ContextContractError::MappingPathDisconnected);
            }
            if !wire.purposes.is_subset(&mapping.allowed_purposes) {
                return Err(ContextContractError::PurposeNotMapped);
            }
            current = mapping.target_concept_id.clone();
            current_pack_id = mapping_set.wire().target_pack_id.clone();
            current_pack_version = mapping_set.wire().target_pack_version;
        }
        if let Some(target) = &wire.mapped_target {
            if target.vocabulary_pack_id != current_pack_id
                || target.vocabulary_pack_version != current_pack_version
                || target.concept_id != current
            {
                return Err(ContextContractError::MappingPathDisconnected);
            }
            let target_pack = packs
                .get(&(
                    target.vocabulary_pack_id.clone(),
                    target.vocabulary_pack_version,
                ))
                .ok_or(ContextContractError::MappingPathDisconnected)?;
            require_active(
                target_pack.wire().effective_at,
                target_pack.wire().expires_at,
                now,
                "vocabulary-pack",
            )?;
        }
        Ok(Self(wire))
    }

    pub fn wire(&self) -> &ContextDescriptorWire {
        &self.0
    }

    pub fn fingerprint(&self) -> Result<String, ContextContractError> {
        digest_of_value(&self.0)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SecondaryRoomContextWire {
    pub context: ContextDescriptorWire,
    pub justification: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomContextDeclarationWire {
    pub schema_version: String,
    pub declaration_id: RoomDeclarationId,
    pub application_id: ApplicationId,
    pub room_id: RoomId,
    pub notice_version: NoticeVersion,
    pub discoverability: RoomDiscoverability,
    pub primary_context: ContextDescriptorWire,
    pub secondary_contexts: Vec<SecondaryRoomContextWire>,
    pub supported_event_types: BTreeSet<RegisteredEventType>,
    pub visibility_default: VisibilityDefault,
    pub portability_default: PortabilityDefault,
    pub effective_at: u64,
    pub expires_at: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoomContextDeclaration {
    wire: RoomContextDeclarationWire,
    primary_context: ContextDescriptor,
    secondary_contexts: Vec<ContextDescriptor>,
}

impl RoomContextDeclaration {
    pub fn admit(
        wire: RoomContextDeclarationWire,
        packs: &BTreeMap<(VocabularyPackId, u64), VocabularyPack>,
        mapping_sets: &BTreeMap<(MappingSetId, u64), MappingSet>,
        now: u64,
    ) -> Result<Self, ContextContractError> {
        require_schema(
            &wire.schema_version,
            ROOM_CONTEXT_DECLARATION_SCHEMA,
            "room-context-declaration",
        )?;
        require_lifecycle(
            wire.effective_at,
            wire.expires_at,
            now,
            "room-context-declaration",
        )?;
        if wire.secondary_contexts.len() > MAX_ROOM_SECONDARY_CONTEXTS {
            return Err(ContextContractError::ExcessiveCollection {
                artifact: "room-context-declaration",
                field: "secondary-contexts",
            });
        }
        if wire.supported_event_types.is_empty() {
            return Err(ContextContractError::EmptyCollection {
                artifact: "room-context-declaration",
                field: "supported-event-types",
            });
        }
        if wire.supported_event_types.len() > MAX_ROOM_EVENT_TYPES {
            return Err(ContextContractError::ExcessiveCollection {
                artifact: "room-context-declaration",
                field: "supported-event-types",
            });
        }

        require_descriptor_dependencies_cover(
            &wire.primary_context,
            packs,
            mapping_sets,
            wire.effective_at,
            wire.expires_at,
        )?;
        let primary_context = admit_descriptor(&wire.primary_context, packs, mapping_sets, now)?;
        let mut context_ids = BTreeSet::from([wire.primary_context.context_id.clone()]);
        let mut secondary_contexts = Vec::with_capacity(wire.secondary_contexts.len());
        for secondary in &wire.secondary_contexts {
            let justification = secondary.justification.trim();
            if justification.is_empty() || justification.len() > MAX_JUSTIFICATION_BYTES {
                return Err(ContextContractError::InvalidSecondaryJustification);
            }
            if !context_ids.insert(secondary.context.context_id.clone()) {
                return Err(ContextContractError::DuplicateRoomContext);
            }
            require_descriptor_dependencies_cover(
                &secondary.context,
                packs,
                mapping_sets,
                wire.effective_at,
                wire.expires_at,
            )?;
            secondary_contexts.push(admit_descriptor(
                &secondary.context,
                packs,
                mapping_sets,
                now,
            )?);
        }

        Ok(Self {
            wire,
            primary_context,
            secondary_contexts,
        })
    }

    pub fn wire(&self) -> &RoomContextDeclarationWire {
        &self.wire
    }

    pub fn primary_context(&self) -> &ContextDescriptor {
        &self.primary_context
    }

    pub fn secondary_contexts(&self) -> &[ContextDescriptor] {
        &self.secondary_contexts
    }

    pub fn fingerprint(&self) -> Result<String, ContextContractError> {
        digest_of_value(&self.wire)
    }
}

fn admit_descriptor(
    wire: &ContextDescriptorWire,
    packs: &BTreeMap<(VocabularyPackId, u64), VocabularyPack>,
    mapping_sets: &BTreeMap<(MappingSetId, u64), MappingSet>,
    now: u64,
) -> Result<ContextDescriptor, ContextContractError> {
    ContextDescriptor::admit(wire.clone(), packs, mapping_sets, now)
}

fn require_descriptor_dependencies_cover(
    wire: &ContextDescriptorWire,
    packs: &BTreeMap<(VocabularyPackId, u64), VocabularyPack>,
    mapping_sets: &BTreeMap<(MappingSetId, u64), MappingSet>,
    effective_at: u64,
    expires_at: u64,
) -> Result<(), ContextContractError> {
    let pack = packs
        .get(&(
            wire.vocabulary_pack_id.clone(),
            wire.vocabulary_pack_version,
        ))
        .ok_or(ContextContractError::ContextPackMismatch)?;
    require_dependency_window(
        effective_at,
        expires_at,
        pack.wire().effective_at,
        pack.wire().expires_at,
        "room-context-declaration",
    )?;
    for hop in &wire.mapping_path {
        let mapping_set = mapping_sets
            .get(&(hop.mapping_set_id.clone(), hop.mapping_set_version))
            .ok_or(ContextContractError::MappingPathDisconnected)?;
        require_dependency_window(
            effective_at,
            expires_at,
            mapping_set.wire().effective_at,
            mapping_set.wire().expires_at,
            "room-context-declaration",
        )?;
        let mapping = mapping_set
            .mapping(&hop.mapping_id)
            .ok_or(ContextContractError::MappingPathDisconnected)?;
        require_dependency_window(
            effective_at,
            expires_at,
            mapping.effective_at,
            mapping.expires_at,
            "room-context-declaration",
        )?;
        let target_pack = packs
            .get(&(
                mapping_set.wire().target_pack_id.clone(),
                mapping_set.wire().target_pack_version,
            ))
            .ok_or(ContextContractError::ContextPackMismatch)?;
        require_dependency_window(
            effective_at,
            expires_at,
            target_pack.wire().effective_at,
            target_pack.wire().expires_at,
            "room-context-declaration",
        )?;
        let source_pack = packs
            .get(&(
                mapping_set.wire().source_pack_id.clone(),
                mapping_set.wire().source_pack_version,
            ))
            .ok_or(ContextContractError::ContextPackMismatch)?;
        require_dependency_window(
            effective_at,
            expires_at,
            source_pack.wire().effective_at,
            source_pack.wire().expires_at,
            "room-context-declaration",
        )?;
    }
    Ok(())
}

fn require_schema(
    actual: &str,
    expected: &str,
    artifact: &'static str,
) -> Result<(), ContextContractError> {
    if actual == expected {
        Ok(())
    } else {
        Err(ContextContractError::UnknownSchema { artifact })
    }
}

fn require_lifecycle(
    effective_at: u64,
    expires_at: u64,
    now: u64,
    artifact: &'static str,
) -> Result<(), ContextContractError> {
    if effective_at >= expires_at {
        return Err(ContextContractError::InvalidLifecycle { artifact });
    }
    if now < effective_at || now >= expires_at {
        return Err(ContextContractError::OutsideLifecycle { artifact });
    }
    Ok(())
}

fn require_active(
    effective_at: u64,
    expires_at: u64,
    now: u64,
    artifact: &'static str,
) -> Result<(), ContextContractError> {
    if now < effective_at || now >= expires_at {
        Err(ContextContractError::OutsideLifecycle { artifact })
    } else {
        Ok(())
    }
}

fn require_dependency_window(
    effective_at: u64,
    expires_at: u64,
    dependency_effective_at: u64,
    dependency_expires_at: u64,
    artifact: &'static str,
) -> Result<(), ContextContractError> {
    if effective_at < dependency_effective_at || expires_at > dependency_expires_at {
        Err(ContextContractError::DependencyWindowMismatch { artifact })
    } else {
        Ok(())
    }
}

fn require_digest(value: &str) -> Result<(), ContextContractError> {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return Err(ContextContractError::MalformedDigest);
    };
    if hex.len() == 64
        && hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        Ok(())
    } else {
        Err(ContextContractError::MalformedDigest)
    }
}

/// Normalize a directed concept pair to an unordered key. Pack-internal relations stay
/// directed on the wire; only the incompatibility-exclusivity key is order-blind, so
/// `(A, B, Incompatible)` with `(B, A, any)` is refused in either direction.
fn unordered_concept_pair<'a>(
    source: &'a VocabularyConceptId,
    target: &'a VocabularyConceptId,
) -> (&'a VocabularyConceptId, &'a VocabularyConceptId) {
    if source <= target {
        (source, target)
    } else {
        (target, source)
    }
}

/// Pack-qualified mapping endpoint. Local concept IDs are not a namespace across packs
/// or pack versions; incompatibility grouping must keep that identity.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct MappingRelationEndpoint<'a> {
    pack_id: &'a VocabularyPackId,
    pack_version: u64,
    concept_id: &'a VocabularyConceptId,
}

/// Unordered pair of fully qualified endpoints. Symmetric incompatibility is exclusive
/// within that pair; `A:x → B:y` and `A:y → B:x` remain distinct when A ≠ B or versions differ.
fn unordered_mapping_endpoints<'a>(
    source: MappingRelationEndpoint<'a>,
    target: MappingRelationEndpoint<'a>,
) -> (MappingRelationEndpoint<'a>, MappingRelationEndpoint<'a>) {
    if source <= target {
        (source, target)
    } else {
        (target, source)
    }
}

fn validate_identifier(field: &'static str, value: &str) -> Result<(), ContextContractError> {
    if value.is_empty() {
        return Err(ContextContractError::InvalidIdentifier {
            field,
            reason: "must not be empty",
        });
    }
    if value.len() > MAX_IDENTIFIER_BYTES {
        return Err(ContextContractError::InvalidIdentifier {
            field,
            reason: "exceeds 128 bytes",
        });
    }
    let valid = value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'));
    if !valid {
        return Err(ContextContractError::InvalidIdentifier {
            field,
            reason: "contains a non-canonical character",
        });
    }
    Ok(())
}

fn digest_of_value<T: Serialize>(value: &T) -> Result<String, ContextContractError> {
    let bytes = serde_json::to_vec(value)
        .map_err(|error| ContextContractError::Serialization(error.to_string()))?;
    Ok(format!("sha256:{:x}", Sha256::digest(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_000;

    fn must<T, E: fmt::Debug>(result: Result<T, E>) -> T {
        match result {
            Ok(value) => value,
            Err(error) => panic!("unexpected error: {error:?}"),
        }
    }

    fn id<T>(
        value: &str,
        constructor: impl FnOnce(String) -> Result<T, ContextContractError>,
    ) -> T {
        must(constructor(value.to_owned()))
    }

    fn concept(value: &str) -> VocabularyConceptId {
        id(value, VocabularyConceptId::new)
    }

    fn pack(pack_id: &str, concept_id: &str, kind: VocabularyPackKind) -> VocabularyPack {
        let concept_id = concept(concept_id);
        must(VocabularyPack::admit(
            VocabularyPackWire {
                schema_version: VOCABULARY_PACK_SCHEMA.to_owned(),
                pack_id: id(pack_id, VocabularyPackId::new),
                version: 1,
                kind,
                upstream_version: Some("1.2.1".to_owned()),
                source_sha256: format!("sha256:{}", "a".repeat(64)),
                steward_id: id("vocabulary-steward", StewardId::new),
                concepts: BTreeMap::from([(
                    concept_id.clone(),
                    VocabularyConcept {
                        concept_id,
                        preferred_label: "Software testing".to_owned(),
                        source_uri: Some(
                            "https://data.europa.eu/esco/skill/software-testing".to_owned(),
                        ),
                    },
                )]),
                relations: BTreeSet::new(),
                effective_at: 900,
                expires_at: 2_000,
            },
            NOW,
        ))
    }

    fn exact_mapping(source: &VocabularyPack, target: &VocabularyPack) -> MappingSetWire {
        let mapping_id = id("local-to-esco", MappingId::new);
        let source_concept_id = source
            .wire()
            .concepts
            .keys()
            .next()
            .cloned()
            .unwrap_or_else(|| panic!("test pack must contain one concept"));
        let target_concept_id = target
            .wire()
            .concepts
            .keys()
            .next()
            .cloned()
            .unwrap_or_else(|| panic!("test pack must contain one concept"));
        MappingSetWire {
            schema_version: MAPPING_SET_SCHEMA.to_owned(),
            mapping_set_id: id("local-esco-map", MappingSetId::new),
            version: 1,
            source_pack_id: source.wire().pack_id.clone(),
            source_pack_version: source.wire().version,
            target_pack_id: target.wire().pack_id.clone(),
            target_pack_version: target.wire().version,
            mappings: BTreeMap::from([(
                mapping_id.clone(),
                GovernedMapping {
                    mapping_id,
                    source_concept_id,
                    target_concept_id,
                    relation: VocabularyRelationKind::ExactEquivalent,
                    allowed_uses: BTreeSet::from([
                        MappingUse::Discovery,
                        MappingUse::ContextDeclaration,
                    ]),
                    allowed_purposes: BTreeSet::from([id(
                        "collaboration-orientation",
                        RegisteredPurposeId::new,
                    )]),
                    evidence_sha256: format!("sha256:{}", "b".repeat(64)),
                    proposer_id: id("mapper", StewardId::new),
                    approver_id: id("mapping-reviewer", StewardId::new),
                    effective_at: 900,
                    expires_at: 1_500,
                },
            )]),
            effective_at: 900,
            expires_at: 1_500,
        }
    }

    #[test]
    fn vocabulary_pack_is_versioned_digest_bound_and_deterministic() {
        let pack = pack(
            "esco-core",
            "esco.software-testing",
            VocabularyPackKind::Esco,
        );
        let first = must(pack.fingerprint());
        let second = must(pack.fingerprint());
        assert_eq!(first, second);
        assert!(first.starts_with("sha256:"));
    }

    #[test]
    fn invalid_unknown_and_expired_pack_states_fail_closed() {
        let valid = pack(
            "esco-core",
            "esco.software-testing",
            VocabularyPackKind::Esco,
        );
        let mut wire = valid.wire().clone();
        wire.schema_version = "ratahq-vocabulary-pack/2".to_owned();
        assert!(matches!(
            VocabularyPack::admit(wire, NOW),
            Err(ContextContractError::UnknownSchema { .. })
        ));

        let mut wire = valid.wire().clone();
        wire.source_sha256 = "sha256:ABC".to_owned();
        assert_eq!(
            VocabularyPack::admit(wire, NOW),
            Err(ContextContractError::MalformedDigest)
        );

        let wire = valid.wire().clone();
        assert!(matches!(
            VocabularyPack::admit(wire, 2_000),
            Err(ContextContractError::OutsideLifecycle { .. })
        ));
    }

    #[test]
    fn incompatible_and_unreviewed_mappings_fail_closed() {
        let source = pack("local", "local.testing", VocabularyPackKind::ConsumerLocal);
        let target = pack("esco", "esco.testing", VocabularyPackKind::Esco);

        let mut wire = exact_mapping(&source, &target);
        let mapping = wire
            .mappings
            .values_mut()
            .next()
            .unwrap_or_else(|| panic!("test mapping set must contain one mapping"));
        mapping.relation = VocabularyRelationKind::Incompatible;
        assert_eq!(
            MappingSet::admit(wire, &source, &target, NOW),
            Err(ContextContractError::MappingUseIncompatible)
        );

        let mut wire = exact_mapping(&source, &target);
        let mapping = wire
            .mappings
            .values_mut()
            .next()
            .unwrap_or_else(|| panic!("test mapping set must contain one mapping"));
        mapping.approver_id = mapping.proposer_id.clone();
        assert_eq!(
            MappingSet::admit(wire, &source, &target, NOW),
            Err(ContextContractError::MappingReviewNotPlural)
        );
    }

    #[test]
    fn reliability_transfer_and_semantic_laundering_fail_closed() {
        let source = pack("local", "local.testing", VocabularyPackKind::ConsumerLocal);
        let target = pack("esco", "esco.testing", VocabularyPackKind::Esco);

        let mut wire = exact_mapping(&source, &target);
        wire.mappings
            .values_mut()
            .next()
            .unwrap_or_else(|| panic!("test mapping set must contain one mapping"))
            .allowed_uses
            .insert(MappingUse::ReliabilityTransfer);
        assert_eq!(
            MappingSet::admit(wire, &source, &target, NOW),
            Err(ContextContractError::ReliabilityTransferDisabled)
        );

        let mut wire = exact_mapping(&source, &target);
        let mapping = wire
            .mappings
            .values_mut()
            .next()
            .unwrap_or_else(|| panic!("test mapping set must contain one mapping"));
        mapping.relation = VocabularyRelationKind::Related;
        assert_eq!(
            MappingSet::admit(wire, &source, &target, NOW),
            Err(ContextContractError::MappingUseIncompatible)
        );
    }

    #[test]
    fn excessive_or_disconnected_mapping_paths_fail_closed() {
        let local = pack("local", "local.testing", VocabularyPackKind::ConsumerLocal);
        let esco = pack("esco", "esco.testing", VocabularyPackKind::Esco);
        let mapping_set = must(MappingSet::admit(
            exact_mapping(&local, &esco),
            &local,
            &esco,
            NOW,
        ));
        let mapping_set_id = mapping_set.wire().mapping_set_id.clone();
        let mapping_id = mapping_set
            .wire()
            .mappings
            .keys()
            .next()
            .cloned()
            .unwrap_or_else(|| panic!("test mapping set must contain one mapping"));
        let hop = MappingHop {
            mapping_set_id: mapping_set_id.clone(),
            mapping_set_version: 1,
            mapping_id: mapping_id.clone(),
        };
        let mapping_sets = BTreeMap::from([((mapping_set_id, 1), mapping_set)]);
        let packs = BTreeMap::from([
            (
                (local.wire().pack_id.clone(), local.wire().version),
                local.clone(),
            ),
            (
                (esco.wire().pack_id.clone(), esco.wire().version),
                esco.clone(),
            ),
        ]);
        let base = ContextDescriptorWire {
            schema_version: CONTEXT_DESCRIPTOR_SCHEMA.to_owned(),
            context_id: id("testing", ContextId::new),
            vocabulary_pack_id: local.wire().pack_id.clone(),
            vocabulary_pack_version: 1,
            concept_id: concept("local.testing"),
            purposes: BTreeSet::from([id("collaboration-orientation", RegisteredPurposeId::new)]),
            mapping_path: vec![hop.clone()],
            mapped_target: Some(VocabularyConceptRef {
                vocabulary_pack_id: esco.wire().pack_id.clone(),
                vocabulary_pack_version: esco.wire().version,
                concept_id: concept("esco.testing"),
            }),
        };
        assert!(ContextDescriptor::admit(base.clone(), &packs, &mapping_sets, NOW).is_ok());

        let mut excessive = base.clone();
        excessive.mapping_path.push(hop);
        assert_eq!(
            ContextDescriptor::admit(excessive, &packs, &mapping_sets, NOW),
            Err(ContextContractError::MappingPathExcessive)
        );

        let mut disconnected = base;
        disconnected.mapping_path[0].mapping_id = id("unknown-map", MappingId::new);
        assert_eq!(
            ContextDescriptor::admit(disconnected, &packs, &mapping_sets, NOW),
            Err(ContextContractError::MappingPathDisconnected)
        );
    }

    #[test]
    fn listed_and_unlisted_rooms_share_the_same_integrity_contract() {
        let pack = pack("esco", "esco.testing", VocabularyPackKind::Esco);
        let pack_key = (pack.wire().pack_id.clone(), pack.wire().version);
        let packs = BTreeMap::from([(pack_key, pack.clone())]);
        let context = ContextDescriptorWire {
            schema_version: CONTEXT_DESCRIPTOR_SCHEMA.to_owned(),
            context_id: id("testing", ContextId::new),
            vocabulary_pack_id: pack.wire().pack_id.clone(),
            vocabulary_pack_version: pack.wire().version,
            concept_id: concept("esco.testing"),
            purposes: BTreeSet::from([id("collaboration-orientation", RegisteredPurposeId::new)]),
            mapping_path: Vec::new(),
            mapped_target: None,
        };
        let declaration = |discoverability| RoomContextDeclarationWire {
            schema_version: ROOM_CONTEXT_DECLARATION_SCHEMA.to_owned(),
            declaration_id: id("room-context-1", RoomDeclarationId::new),
            application_id: must(ApplicationId::new("application-1")),
            room_id: id("room-1", RoomId::new),
            notice_version: id("notice-v1", NoticeVersion::new),
            discoverability,
            primary_context: context.clone(),
            secondary_contexts: Vec::new(),
            supported_event_types: BTreeSet::from([id(
                "typed-assessment",
                RegisteredEventType::new,
            )]),
            visibility_default: VisibilityDefault::ApplicationLocal,
            portability_default: PortabilityDefault::ApplicationLocal,
            effective_at: 900,
            expires_at: 1_500,
        };
        let listed = must(RoomContextDeclaration::admit(
            declaration(RoomDiscoverability::Listed),
            &packs,
            &BTreeMap::new(),
            NOW,
        ));
        let unlisted = must(RoomContextDeclaration::admit(
            declaration(RoomDiscoverability::Unlisted),
            &packs,
            &BTreeMap::new(),
            NOW,
        ));
        assert_eq!(listed.primary_context(), unlisted.primary_context());
    }

    #[test]
    fn room_secondary_context_bounds_and_justifications_fail_closed() {
        let pack = pack("esco", "esco.testing", VocabularyPackKind::Esco);
        let packs = BTreeMap::from([(
            (pack.wire().pack_id.clone(), pack.wire().version),
            pack.clone(),
        )]);
        let context = |name: &str| ContextDescriptorWire {
            schema_version: CONTEXT_DESCRIPTOR_SCHEMA.to_owned(),
            context_id: id(name, ContextId::new),
            vocabulary_pack_id: pack.wire().pack_id.clone(),
            vocabulary_pack_version: pack.wire().version,
            concept_id: concept("esco.testing"),
            purposes: BTreeSet::from([id("capability-evidence", RegisteredPurposeId::new)]),
            mapping_path: Vec::new(),
            mapped_target: None,
        };
        let base = RoomContextDeclarationWire {
            schema_version: ROOM_CONTEXT_DECLARATION_SCHEMA.to_owned(),
            declaration_id: id("room-context-1", RoomDeclarationId::new),
            application_id: must(ApplicationId::new("application-1")),
            room_id: id("room-1", RoomId::new),
            notice_version: id("notice-v1", NoticeVersion::new),
            discoverability: RoomDiscoverability::Listed,
            primary_context: context("primary"),
            secondary_contexts: Vec::new(),
            supported_event_types: BTreeSet::from([id(
                "typed-assessment",
                RegisteredEventType::new,
            )]),
            visibility_default: VisibilityDefault::ApplicationLocal,
            portability_default: PortabilityDefault::ApplicationLocal,
            effective_at: 900,
            expires_at: 1_500,
        };

        let mut unjustified = base.clone();
        unjustified
            .secondary_contexts
            .push(SecondaryRoomContextWire {
                context: context("secondary"),
                justification: "  ".to_owned(),
            });
        assert_eq!(
            RoomContextDeclaration::admit(unjustified, &packs, &BTreeMap::new(), NOW,),
            Err(ContextContractError::InvalidSecondaryJustification)
        );

        let mut excessive = base;
        excessive.secondary_contexts = (0..=MAX_ROOM_SECONDARY_CONTEXTS)
            .map(|index| SecondaryRoomContextWire {
                context: context(&format!("secondary-{index}")),
                justification: "Material supporting context".to_owned(),
            })
            .collect();
        assert!(matches!(
            RoomContextDeclaration::admit(excessive, &packs, &BTreeMap::new(), NOW),
            Err(ContextContractError::ExcessiveCollection {
                field: "secondary-contexts",
                ..
            })
        ));
    }

    #[test]
    fn unknown_json_fields_are_refused() {
        let json = r#"{
            "schema_version":"ratahq-context-descriptor/1",
            "context_id":"testing",
            "vocabulary_pack_id":"esco",
            "vocabulary_pack_version":1,
            "concept_id":"esco.testing",
            "purposes":["capability-evidence"],
            "mapping_path":[],
            "unexpected":true
        }"#;
        assert!(serde_json::from_str::<ContextDescriptorWire>(json).is_err());
    }

    fn concept_pack(pack_id: &str, concept_a: &str, concept_b: &str) -> VocabularyPackWire {
        let concept_a = concept(concept_a);
        let concept_b = concept(concept_b);
        VocabularyPackWire {
            schema_version: VOCABULARY_PACK_SCHEMA.to_owned(),
            pack_id: id(pack_id, VocabularyPackId::new),
            version: 1,
            kind: VocabularyPackKind::Esco,
            upstream_version: None,
            source_sha256: format!("sha256:{}", "a".repeat(64)),
            steward_id: id("vocabulary-steward", StewardId::new),
            concepts: BTreeMap::from([
                (
                    concept_a.clone(),
                    VocabularyConcept {
                        concept_id: concept_a,
                        preferred_label: "Concept A".to_owned(),
                        source_uri: None,
                    },
                ),
                (
                    concept_b.clone(),
                    VocabularyConcept {
                        concept_id: concept_b,
                        preferred_label: "Concept B".to_owned(),
                        source_uri: None,
                    },
                ),
            ]),
            relations: BTreeSet::new(),
            effective_at: 900,
            expires_at: 2_000,
        }
    }

    fn mapping_with(
        mapping_id: &str,
        source: &str,
        target: &str,
        relation: VocabularyRelationKind,
        allowed_uses: BTreeSet<MappingUse>,
    ) -> GovernedMapping {
        GovernedMapping {
            mapping_id: id(mapping_id, MappingId::new),
            source_concept_id: concept(source),
            target_concept_id: concept(target),
            relation,
            allowed_uses,
            allowed_purposes: BTreeSet::from([id(
                "collaboration-orientation",
                RegisteredPurposeId::new,
            )]),
            evidence_sha256: format!("sha256:{}", "b".repeat(64)),
            proposer_id: id("mapper", StewardId::new),
            approver_id: id("mapping-reviewer", StewardId::new),
            effective_at: 900,
            expires_at: 1_500,
        }
    }

    #[test]
    fn incompatibility_exclusivity_is_symmetric_in_both_directions() {
        // Pack admission: (A,B,Incompatible) plus (B,A,ExactEquivalent) is refused.
        let mut wire = concept_pack("pack-1", "concept-a", "concept-b");
        wire.relations = BTreeSet::from([
            VocabularyRelation {
                source_concept_id: concept("concept-a"),
                target_concept_id: concept("concept-b"),
                kind: VocabularyRelationKind::Incompatible,
            },
            VocabularyRelation {
                source_concept_id: concept("concept-b"),
                target_concept_id: concept("concept-a"),
                kind: VocabularyRelationKind::ExactEquivalent,
            },
        ]);
        assert_eq!(
            VocabularyPack::admit(wire.clone(), NOW),
            Err(ContextContractError::IncompatibleRelationPair)
        );
        // The reverse assignment direction is refused identically.
        wire.relations = BTreeSet::from([
            VocabularyRelation {
                source_concept_id: concept("concept-a"),
                target_concept_id: concept("concept-b"),
                kind: VocabularyRelationKind::ExactEquivalent,
            },
            VocabularyRelation {
                source_concept_id: concept("concept-b"),
                target_concept_id: concept("concept-a"),
                kind: VocabularyRelationKind::Incompatible,
            },
        ]);
        assert_eq!(
            VocabularyPack::admit(wire.clone(), NOW),
            Err(ContextContractError::IncompatibleRelationPair)
        );
        // A symmetric Broader/Narrower pair stays admissible.
        wire.relations = BTreeSet::from([
            VocabularyRelation {
                source_concept_id: concept("concept-a"),
                target_concept_id: concept("concept-b"),
                kind: VocabularyRelationKind::Broader,
            },
            VocabularyRelation {
                source_concept_id: concept("concept-b"),
                target_concept_id: concept("concept-a"),
                kind: VocabularyRelationKind::Narrower,
            },
        ]);
        must(VocabularyPack::admit(wire, NOW));

        // Mapping-set admission over one shared pack: the reverse direction is refused too.
        let pack = must(VocabularyPack::admit(
            concept_pack("shared", "concept-a", "concept-b"),
            NOW,
        ));
        let mut wire = exact_mapping(&pack, &pack);
        wire.mappings = BTreeMap::from([
            (
                id("map-forward", MappingId::new),
                mapping_with(
                    "map-forward",
                    "concept-a",
                    "concept-b",
                    VocabularyRelationKind::Incompatible,
                    BTreeSet::new(),
                ),
            ),
            (
                id("map-reverse", MappingId::new),
                mapping_with(
                    "map-reverse",
                    "concept-b",
                    "concept-a",
                    VocabularyRelationKind::ExactEquivalent,
                    BTreeSet::from([MappingUse::Discovery, MappingUse::ContextDeclaration]),
                ),
            ),
        ]);
        assert_eq!(
            MappingSet::admit(wire, &pack, &pack, NOW),
            Err(ContextContractError::IncompatibleRelationPair)
        );
    }

    #[test]
    fn pack_and_mapping_set_collection_bounds_fail_closed() {
        let mut wire = concept_pack("pack-1", "concept-a", "concept-b");
        for index in 0..MAX_PACK_CONCEPTS {
            let concept_id = concept(&format!("concept-fill-{index:03}"));
            wire.concepts.insert(
                concept_id.clone(),
                VocabularyConcept {
                    concept_id,
                    preferred_label: "Filler concept".to_owned(),
                    source_uri: None,
                },
            );
        }
        assert!(matches!(
            VocabularyPack::admit(wire, NOW),
            Err(ContextContractError::ExcessiveCollection {
                field: "concepts",
                ..
            })
        ));

        let mut wire = concept_pack("pack-2", "concept-a", "concept-b");
        // Fill to the concept bound exactly, then exceed the relation bound with distinct pairs.
        for index in 0..MAX_PACK_CONCEPTS - 2 {
            let concept_id = concept(&format!("concept-fill-{index:03}"));
            wire.concepts.insert(
                concept_id.clone(),
                VocabularyConcept {
                    concept_id,
                    preferred_label: "Filler concept".to_owned(),
                    source_uri: None,
                },
            );
        }
        let mut relations: BTreeSet<VocabularyRelation> = (0..MAX_PACK_CONCEPTS - 2)
            .map(|index| VocabularyRelation {
                source_concept_id: concept("concept-a"),
                target_concept_id: concept(&format!("concept-fill-{index:03}")),
                kind: VocabularyRelationKind::Related,
            })
            .collect();
        relations.insert(VocabularyRelation {
            source_concept_id: concept("concept-b"),
            target_concept_id: concept("concept-fill-000"),
            kind: VocabularyRelationKind::Related,
        });
        relations.insert(VocabularyRelation {
            source_concept_id: concept("concept-b"),
            target_concept_id: concept("concept-fill-001"),
            kind: VocabularyRelationKind::Related,
        });
        relations.insert(VocabularyRelation {
            source_concept_id: concept("concept-fill-000"),
            target_concept_id: concept("concept-a"),
            kind: VocabularyRelationKind::Related,
        });
        assert!(relations.len() > MAX_PACK_RELATIONS);
        wire.relations = relations;
        assert!(matches!(
            VocabularyPack::admit(wire, NOW),
            Err(ContextContractError::ExcessiveCollection {
                field: "relations",
                ..
            })
        ));

        let source = pack("local", "local.testing", VocabularyPackKind::ConsumerLocal);
        let target = pack("esco", "esco.testing", VocabularyPackKind::Esco);
        let mut wire = exact_mapping(&source, &target);
        for index in 0..MAX_MAPPINGS_PER_SET {
            let mapping_id = id(&format!("mapping-fill-{index:03}"), MappingId::new);
            let mut mapping = mapping_with(
                mapping_id.as_str(),
                "local.testing",
                "esco.testing",
                VocabularyRelationKind::ExactEquivalent,
                BTreeSet::from([MappingUse::Discovery, MappingUse::ContextDeclaration]),
            );
            mapping.mapping_id = mapping_id.clone();
            wire.mappings.insert(mapping_id, mapping);
        }
        assert!(matches!(
            MappingSet::admit(wire, &source, &target, NOW),
            Err(ContextContractError::ExcessiveCollection {
                field: "mappings",
                ..
            })
        ));
    }

    #[test]
    fn expired_mappings_dependency_windows_and_zero_versions_fail_closed() {
        let source = pack("local", "local.testing", VocabularyPackKind::ConsumerLocal);
        let target = pack("esco", "esco.testing", VocabularyPackKind::Esco);

        // A mapping expiring after its set fails the dependency window.
        let mut wire = exact_mapping(&source, &target);
        wire.mappings
            .values_mut()
            .next()
            .unwrap_or_else(|| panic!("test mapping set must contain one mapping"))
            .expires_at = 1_800;
        assert!(matches!(
            MappingSet::admit(wire, &source, &target, NOW),
            Err(ContextContractError::DependencyWindowMismatch { .. })
        ));

        // An expired individual mapping fails closed at the evaluated instant.
        let mut wire = exact_mapping(&source, &target);
        wire.mappings
            .values_mut()
            .next()
            .unwrap_or_else(|| panic!("test mapping set must contain one mapping"))
            .expires_at = 950;
        assert!(matches!(
            MappingSet::admit(wire, &source, &target, NOW),
            Err(ContextContractError::OutsideLifecycle { .. })
        ));

        // A mapping set outliving its source pack fails closed.
        let mut wire = exact_mapping(&source, &target);
        wire.expires_at = 2_500;
        assert!(matches!(
            MappingSet::admit(wire, &source, &target, NOW),
            Err(ContextContractError::DependencyWindowMismatch { .. })
        ));

        // Zero versions fail closed on both artifacts.
        let mut wire = exact_mapping(&source, &target);
        wire.version = 0;
        assert!(matches!(
            MappingSet::admit(wire, &source, &target, NOW),
            Err(ContextContractError::InvalidVersion { .. })
        ));
        let mut pack_wire = source.wire().clone();
        pack_wire.version = 0;
        assert!(matches!(
            VocabularyPack::admit(pack_wire, NOW),
            Err(ContextContractError::InvalidVersion { .. })
        ));

        // Empty concept and mapping collections fail closed.
        let mut pack_wire = source.wire().clone();
        pack_wire.concepts = BTreeMap::new();
        assert!(matches!(
            VocabularyPack::admit(pack_wire, NOW),
            Err(ContextContractError::EmptyCollection {
                field: "concepts",
                ..
            })
        ));
        let mut wire = exact_mapping(&source, &target);
        wire.mappings = BTreeMap::new();
        assert!(matches!(
            MappingSet::admit(wire, &source, &target, NOW),
            Err(ContextContractError::EmptyCollection {
                field: "mappings",
                ..
            })
        ));
    }

    #[test]
    fn descriptor_admission_refuses_related_mapping_laundering() {
        let local = pack("local", "local.testing", VocabularyPackKind::ConsumerLocal);
        let esco = pack("esco", "esco.testing", VocabularyPackKind::Esco);
        // A Related mapping admits with bounded uses, but can never declare context.
        let mut wire = exact_mapping(&local, &esco);
        let mapping = wire
            .mappings
            .values_mut()
            .next()
            .unwrap_or_else(|| panic!("test mapping set must contain one mapping"));
        mapping.relation = VocabularyRelationKind::Related;
        mapping.allowed_uses = BTreeSet::from([MappingUse::Discovery]);
        let mapping_set = must(MappingSet::admit(wire, &local, &esco, NOW));
        let mapping_set_id = mapping_set.wire().mapping_set_id.clone();
        let mapping_id = mapping_set
            .wire()
            .mappings
            .keys()
            .next()
            .cloned()
            .unwrap_or_else(|| panic!("test mapping set must contain one mapping"));
        let mapping_sets = BTreeMap::from([((mapping_set_id.clone(), 1), mapping_set)]);
        let packs = BTreeMap::from([
            (
                (local.wire().pack_id.clone(), local.wire().version),
                local.clone(),
            ),
            (
                (esco.wire().pack_id.clone(), esco.wire().version),
                esco.clone(),
            ),
        ]);
        let descriptor = ContextDescriptorWire {
            schema_version: CONTEXT_DESCRIPTOR_SCHEMA.to_owned(),
            context_id: id("testing", ContextId::new),
            vocabulary_pack_id: local.wire().pack_id.clone(),
            vocabulary_pack_version: 1,
            concept_id: concept("local.testing"),
            purposes: BTreeSet::from([id("collaboration-orientation", RegisteredPurposeId::new)]),
            mapping_path: vec![MappingHop {
                mapping_set_id,
                mapping_set_version: 1,
                mapping_id,
            }],
            mapped_target: Some(VocabularyConceptRef {
                vocabulary_pack_id: esco.wire().pack_id.clone(),
                vocabulary_pack_version: esco.wire().version,
                concept_id: concept("esco.testing"),
            }),
        };
        assert_eq!(
            ContextDescriptor::admit(descriptor, &packs, &mapping_sets, NOW),
            Err(ContextContractError::MappingPathDisconnected)
        );
    }

    #[test]
    fn excessive_purposes_and_event_types_fail_closed() {
        let pack = pack("esco", "esco.testing", VocabularyPackKind::Esco);
        let packs = BTreeMap::from([(
            (pack.wire().pack_id.clone(), pack.wire().version),
            pack.clone(),
        )]);
        let descriptor = ContextDescriptorWire {
            schema_version: CONTEXT_DESCRIPTOR_SCHEMA.to_owned(),
            context_id: id("testing", ContextId::new),
            vocabulary_pack_id: pack.wire().pack_id.clone(),
            vocabulary_pack_version: pack.wire().version,
            concept_id: concept("esco.testing"),
            purposes: (0..=MAX_CONTEXT_PURPOSES)
                .map(|index| id(&format!("purpose-{index}"), RegisteredPurposeId::new))
                .collect(),
            mapping_path: Vec::new(),
            mapped_target: None,
        };
        assert!(matches!(
            ContextDescriptor::admit(descriptor, &packs, &BTreeMap::new(), NOW),
            Err(ContextContractError::ExcessiveCollection {
                field: "purposes",
                ..
            })
        ));

        let context = ContextDescriptorWire {
            schema_version: CONTEXT_DESCRIPTOR_SCHEMA.to_owned(),
            context_id: id("testing", ContextId::new),
            vocabulary_pack_id: pack.wire().pack_id.clone(),
            vocabulary_pack_version: pack.wire().version,
            concept_id: concept("esco.testing"),
            purposes: BTreeSet::from([id("capability-evidence", RegisteredPurposeId::new)]),
            mapping_path: Vec::new(),
            mapped_target: None,
        };
        let declaration = RoomContextDeclarationWire {
            schema_version: ROOM_CONTEXT_DECLARATION_SCHEMA.to_owned(),
            declaration_id: id("room-context-1", RoomDeclarationId::new),
            application_id: must(ApplicationId::new("application-1")),
            room_id: id("room-1", RoomId::new),
            notice_version: id("notice-v1", NoticeVersion::new),
            discoverability: RoomDiscoverability::Listed,
            primary_context: context,
            secondary_contexts: Vec::new(),
            supported_event_types: (0..=MAX_ROOM_EVENT_TYPES)
                .map(|index| id(&format!("event-type-{index}"), RegisteredEventType::new))
                .collect(),
            visibility_default: VisibilityDefault::ApplicationLocal,
            portability_default: PortabilityDefault::ApplicationLocal,
            effective_at: 900,
            expires_at: 1_500,
        };
        assert!(matches!(
            RoomContextDeclaration::admit(declaration, &packs, &BTreeMap::new(), NOW),
            Err(ContextContractError::ExcessiveCollection {
                field: "supported-event-types",
                ..
            })
        ));
    }

    #[allow(clippy::type_complexity)]
    fn packs_and_sets(
        mapping_effective: u64,
        mapping_expires: u64,
        set_expires: u64,
        admit_at: u64,
    ) -> (
        BTreeMap<(VocabularyPackId, u64), VocabularyPack>,
        BTreeMap<(MappingSetId, u64), MappingSet>,
        MappingHop,
        VocabularyPack,
        VocabularyPack,
    ) {
        let local = pack("local", "local.testing", VocabularyPackKind::ConsumerLocal);
        let esco = pack("esco", "esco.testing", VocabularyPackKind::Esco);
        let mut wire = exact_mapping(&local, &esco);
        wire.expires_at = set_expires;
        let mapping = wire
            .mappings
            .values_mut()
            .next()
            .unwrap_or_else(|| panic!("test mapping set must contain one mapping"));
        mapping.effective_at = mapping_effective;
        mapping.expires_at = mapping_expires;
        let mapping_set = must(MappingSet::admit(wire, &local, &esco, admit_at));
        let hop = MappingHop {
            mapping_set_id: mapping_set.wire().mapping_set_id.clone(),
            mapping_set_version: mapping_set.wire().version,
            mapping_id: mapping_set
                .wire()
                .mappings
                .keys()
                .next()
                .cloned()
                .unwrap_or_else(|| panic!("test mapping set must contain one mapping")),
        };
        let mapping_sets = BTreeMap::from([(
            (hop.mapping_set_id.clone(), hop.mapping_set_version),
            mapping_set,
        )]);
        let packs = BTreeMap::from([
            (
                (local.wire().pack_id.clone(), local.wire().version),
                local.clone(),
            ),
            (
                (esco.wire().pack_id.clone(), esco.wire().version),
                esco.clone(),
            ),
        ]);
        (packs, mapping_sets, hop, local, esco)
    }

    fn mapped_descriptor(
        local: &VocabularyPack,
        esco: &VocabularyPack,
        hop: MappingHop,
    ) -> ContextDescriptorWire {
        ContextDescriptorWire {
            schema_version: CONTEXT_DESCRIPTOR_SCHEMA.to_owned(),
            context_id: id("testing", ContextId::new),
            vocabulary_pack_id: local.wire().pack_id.clone(),
            vocabulary_pack_version: local.wire().version,
            concept_id: concept("local.testing"),
            purposes: BTreeSet::from([id("collaboration-orientation", RegisteredPurposeId::new)]),
            mapping_path: vec![hop],
            mapped_target: Some(VocabularyConceptRef {
                vocabulary_pack_id: esco.wire().pack_id.clone(),
                vocabulary_pack_version: esco.wire().version,
                concept_id: concept("esco.testing"),
            }),
        }
    }

    fn mapped_room(
        descriptor: ContextDescriptorWire,
        effective_at: u64,
        expires_at: u64,
    ) -> RoomContextDeclarationWire {
        RoomContextDeclarationWire {
            schema_version: ROOM_CONTEXT_DECLARATION_SCHEMA.to_owned(),
            declaration_id: id("room-context-1", RoomDeclarationId::new),
            application_id: must(ApplicationId::new("application-1")),
            room_id: id("room-1", RoomId::new),
            notice_version: id("notice-v1", NoticeVersion::new),
            discoverability: RoomDiscoverability::Listed,
            primary_context: descriptor,
            secondary_contexts: Vec::new(),
            supported_event_types: BTreeSet::from([id(
                "typed-assessment",
                RegisteredEventType::new,
            )]),
            visibility_default: VisibilityDefault::ApplicationLocal,
            portability_default: PortabilityDefault::ApplicationLocal,
            effective_at,
            expires_at,
        }
    }

    #[test]
    fn remediation_math_07_expired_mapping_cannot_be_reused_through_active_set() {
        let (packs, mapping_sets, hop, local, esco) = packs_and_sets(900, 1_100, 1_500, 1_000);
        let descriptor = mapped_descriptor(&local, &esco, hop);
        must(ContextDescriptor::admit(
            descriptor.clone(),
            &packs,
            &mapping_sets,
            1_000,
        ));
        assert_eq!(
            ContextDescriptor::admit(descriptor, &packs, &mapping_sets, 1_200),
            Err(ContextContractError::OutsideLifecycle {
                artifact: "mapping"
            })
        );
    }

    #[test]
    fn remediation_math_07_exact_expiry_boundary_and_future_effective_mapping() {
        let (packs, mapping_sets, hop, local, esco) = packs_and_sets(900, 1_100, 1_500, 1_000);
        let descriptor = mapped_descriptor(&local, &esco, hop);
        assert_eq!(
            ContextDescriptor::admit(descriptor.clone(), &packs, &mapping_sets, 1_100),
            Err(ContextContractError::OutsideLifecycle {
                artifact: "mapping"
            })
        );
        must(ContextDescriptor::admit(
            descriptor,
            &packs,
            &mapping_sets,
            1_099,
        ));

        let (packs, mapping_sets, hop, local, esco) = packs_and_sets(1_200, 1_500, 1_500, 1_200);
        let descriptor = mapped_descriptor(&local, &esco, hop);
        assert_eq!(
            ContextDescriptor::admit(descriptor.clone(), &packs, &mapping_sets, 1_000),
            Err(ContextContractError::OutsideLifecycle {
                artifact: "mapping"
            })
        );
        must(ContextDescriptor::admit(
            descriptor,
            &packs,
            &mapping_sets,
            1_200,
        ));
    }

    #[test]
    fn remediation_math_07_room_cannot_outlive_selected_mapping() {
        let (packs, mapping_sets, hop, local, esco) = packs_and_sets(900, 1_100, 1_500, 1_000);
        let descriptor = mapped_descriptor(&local, &esco, hop);
        assert_eq!(
            RoomContextDeclaration::admit(
                mapped_room(descriptor.clone(), 900, 1_400),
                &packs,
                &mapping_sets,
                1_000,
            ),
            Err(ContextContractError::DependencyWindowMismatch {
                artifact: "room-context-declaration",
            })
        );
        must(RoomContextDeclaration::admit(
            mapped_room(descriptor, 900, 1_050),
            &packs,
            &mapping_sets,
            1_000,
        ));
    }

    #[test]
    fn remediation_math_07_secondary_context_and_equal_mapping_expiry() {
        let (packs, mapping_sets, hop, local, esco) = packs_and_sets(900, 1_100, 1_500, 1_000);
        let primary = ContextDescriptorWire {
            schema_version: CONTEXT_DESCRIPTOR_SCHEMA.to_owned(),
            context_id: id("primary", ContextId::new),
            vocabulary_pack_id: esco.wire().pack_id.clone(),
            vocabulary_pack_version: esco.wire().version,
            concept_id: concept("esco.testing"),
            purposes: BTreeSet::from([id("collaboration-orientation", RegisteredPurposeId::new)]),
            mapping_path: Vec::new(),
            mapped_target: None,
        };
        let mut long_room = mapped_room(primary, 900, 1_400);
        long_room.secondary_contexts.push(SecondaryRoomContextWire {
            context: mapped_descriptor(&local, &esco, hop.clone()),
            justification: "Mapped supporting context".to_owned(),
        });
        assert_eq!(
            RoomContextDeclaration::admit(long_room, &packs, &mapping_sets, 1_000),
            Err(ContextContractError::DependencyWindowMismatch {
                artifact: "room-context-declaration",
            })
        );

        let equal = mapped_descriptor(&local, &esco, hop.clone());
        must(RoomContextDeclaration::admit(
            mapped_room(equal, 900, 1_100),
            &packs,
            &mapping_sets,
            1_000,
        ));
        must(ContextDescriptor::admit(
            mapped_descriptor(&local, &esco, hop),
            &packs,
            &mapping_sets,
            900,
        ));
    }

    fn two_concept_pack(pack_id: &str, version: u64) -> VocabularyPack {
        let mut wire = concept_pack(pack_id, "x", "y");
        wire.version = version;
        must(VocabularyPack::admit(wire, NOW))
    }

    #[allow(clippy::too_many_arguments)]
    fn crossed_mapping_wire(
        source: &VocabularyPack,
        target: &VocabularyPack,
        first_source: &str,
        first_target: &str,
        first_relation: VocabularyRelationKind,
        first_uses: BTreeSet<MappingUse>,
        second_source: &str,
        second_target: &str,
        second_relation: VocabularyRelationKind,
        second_uses: BTreeSet<MappingUse>,
    ) -> MappingSetWire {
        let mut wire = exact_mapping(source, target);
        wire.mappings = BTreeMap::from([
            (
                id("map-forward", MappingId::new),
                mapping_with(
                    "map-forward",
                    first_source,
                    first_target,
                    first_relation,
                    first_uses,
                ),
            ),
            (
                id("map-reverse", MappingId::new),
                mapping_with(
                    "map-reverse",
                    second_source,
                    second_target,
                    second_relation,
                    second_uses,
                ),
            ),
        ]);
        wire
    }

    #[test]
    fn remediation_math_08_pack_qualified_endpoints_group_incompatibility() {
        let incompatible_uses = BTreeSet::new();
        let equivalent_uses =
            BTreeSet::from([MappingUse::Discovery, MappingUse::ContextDeclaration]);
        let cases = [
            (
                "cross-pack overlapping local ids",
                "pack-a",
                1,
                "pack-b",
                1,
                true,
            ),
            (
                "same-pack reverse conflict",
                "shared",
                1,
                "shared",
                1,
                false,
            ),
            (
                "differing versions of one pack",
                "shared",
                1,
                "shared",
                2,
                true,
            ),
        ];
        for (name, source_id, source_version, target_id, target_version, should_admit) in cases {
            let source = two_concept_pack(source_id, source_version);
            let target = if source_id == target_id && source_version == target_version {
                source.clone()
            } else {
                two_concept_pack(target_id, target_version)
            };
            let wire = crossed_mapping_wire(
                &source,
                &target,
                "x",
                "y",
                VocabularyRelationKind::Incompatible,
                incompatible_uses.clone(),
                "y",
                "x",
                VocabularyRelationKind::ExactEquivalent,
                equivalent_uses.clone(),
            );
            let result = MappingSet::admit(wire, &source, &target, NOW);
            if should_admit {
                assert!(result.is_ok(), "{name} must admit distinct endpoint pairs");
            } else {
                assert_eq!(
                    result,
                    Err(ContextContractError::IncompatibleRelationPair),
                    "{name} must refuse a true reverse conflict"
                );
            }
        }

        let source = two_concept_pack("pack-a", 1);
        let target = two_concept_pack("pack-b", 1);
        let same_directed = crossed_mapping_wire(
            &source,
            &target,
            "x",
            "y",
            VocabularyRelationKind::Incompatible,
            incompatible_uses,
            "x",
            "y",
            VocabularyRelationKind::ExactEquivalent,
            equivalent_uses,
        );
        assert_eq!(
            MappingSet::admit(same_directed, &source, &target, NOW),
            Err(ContextContractError::IncompatibleRelationPair)
        );
    }
}
