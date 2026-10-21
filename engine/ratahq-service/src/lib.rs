//! The RataHQ owning service.
//!
//! The wave-one crates — `ratahq-identity`, `ratahq-authn`, `ratahq-authz` — each documented the
//! same residual limitation: a library cannot defend itself against the program that calls it.
//! Whoever constructed the register held the trust root for role minting. Whoever held a
//! snapshot decided what could be rehydrated. Whoever built a request decided which actor it
//! was about. Each crate closed what it could reach and named the rest.
//!
//! This crate is the party those notes pointed at. It exists to hold the things no library
//! could hold for itself.
//!
//! # What it owns
//!
//! [`service::RataHqService`] holds the only [`ratahq_identity::register::IdentityRegister`],
//! [`ratahq_authn::session::SessionAuthority`] and
//! [`ratahq_authz::pdp::PolicyDecisionPoint`] in the system, plus the
//! [`ratahq_identity::capability::ConstitutionalBootstrap`] and every signing key. There is one
//! constructor, [`service::RataHqService::start`], and no accessor returns the bootstrap or any
//! signer.
//!
//! One precision, because the difference matters.
//! [`ratahq_identity::capability::ConstitutionalBootstrap`] is a stateless token: nothing stops
//! a caller building its own register and minting itself any capability it likes. What stops it
//! reaching *this* service's state is that every mutating command needs
//! `&mut IdentityRegister`, and the service publishes its register only immutably. The
//! guarantee rests on the absence of a mutable path, not on the token being scarce.
//!
//! # The three things this closes
//!
//! **1. A caller can no longer name its own role.** Every privileged command runs through
//! `admit`, which derives the actor and role from the verified
//! session's subject binding by looking it up in the service's own
//! [`directory::PrincipalDirectory`]. [`service::RequestedPermission`] — the only request shape
//! a caller can build — has no field for an actor or a role, so there is nothing to forge.
//! The [`ratahq_identity::capability::RoleCapability`] is minted from the held bootstrap
//! *after* the permit is admitted, and never escapes the closure it is handed to.
//!
//! **2. A restore can no longer install unsigned state.** Every component of
//! [`service::SealedServiceState`] carries a signature verified before installation, the
//! principal directory included — see [`directory_snapshot`]. The verification keys come from
//! the operator's configuration through [`custody::ServiceCustody`], never from the snapshot
//! being restored, so a snapshot cannot nominate the key that authenticates it.
//!
//! **3. Signing keys are held, not passed.** [`custody::ServiceCustody`] refuses an all-zero
//! secret and refuses one secret reused across two signing domains, then keeps every signer
//! private. A caller that wants something signed asks the service to sign it.
//!
//! # Residual floors — what this crate still does NOT establish
//!
//! State these plainly. They are the reasons this crate does not by itself move any readiness
//! row past `documented`.
//!
//! - **Keys live in this process's memory.** [`custody::ServiceCustody`] holds real ed25519
//!   signing keys in the service's address space. There is no hardware security module, no key
//!   management service, no rotation ceremony, and no separation between the party that runs
//!   the service and the party that holds the keys. Anything that can read this process's
//!   memory can mint every artifact the service seals.
//!
//! - **No provider protocol is verified.** `ratahq-authn` verifies an adapter's ed25519
//!   signature over an assertion; it verifies no OIDC token, no PKCE verifier, no
//!   `state`/`nonce` challenge, and no WebAuthn attestation. This crate adds none of that. The
//!   adapter remains a trusted component, and whoever holds its key can assert that any
//!   ceremony happened. Closing this needs a real provider verifier against a real identity
//!   provider.
//!
//! - **The genesis seam is real.** Enrolment requires an administrator session; no
//!   administrator session can exist until someone is enrolled.
//!   [`service::RataHqService::enrol_genesis_principal`] is that seam. It refuses once any
//!   principal is enrolled, so it is not a back door after start-up — but whoever holds
//!   `&mut RataHqService` at start-up appoints the first administrator, and nothing in this
//!   process can check that they were entitled to.
//!
//! - **Policy, session AND registry administration are not routed through the pipeline.**
//!   [`service::RataHqService::policy_administration`],
//!   [`service::RataHqService::session_administration`] and
//!   [`service::RataHqService::registry_administration`] hand out `&mut` access. Who may
//!   activate a policy, withdraw a provider route, or seed the first tenant is a governance
//!   question the authorization contract does not answer, and the service will not invent one.
//!   All three now require a [`service::MaintenanceToken`], returned once by
//!   [`service::RataHqService::start`], so the bypass is reachable only from the code that
//!   started the service and every use of it is greppable — but a holder of that token
//!   bypasses authorization completely. Durable initialization does not expose that token:
//!   startup instead fixes one checked [`service::LocalGenesisApproval`] over an exact attempt
//!   and complete-plan digest. [`persistence::PersistedService::genesis`] accepts a typed plan
//!   and attempt only when they match that prior local approval. This is local operator
//!   configuration, not a claim of external custody or independent governance.
//!
//!   The token binds to a digest over the custody's key authority AND an operator-supplied
//!   [`service::InstanceId`], and the administration check compares against that
//!   instance-bound value. What the code holds is exactly: DISTINCT instance ids over
//!   identical custody secrets derive distinct tokens, because distinct inputs to the digest
//!   cannot collide. What it does NOT hold is the uniqueness of the ids themselves: two
//!   deployments handed the SAME id and the same secrets still share a token, and nothing in
//!   this process can observe the collision. Instance-id uniqueness is deployment-held, not
//!   code-enforced.
//!
//! - **Complete authoritative state survives a restart.** [`persistence::PersistedService`]
//!   writes one revision-bound composite containing registry, identity, session, directory,
//!   policy and confidential-workload authority. Contribution claims and lifecycle events are
//!   append-only rows published in the same transaction; the client authority seals their chain
//!   length and head digest instead of copying the ledger. Startup verifies every component and
//!   the six-way binding, then checks the durable chain head against the sealed count and digest
//!   in O(1), without replaying historical rows. Contribution reads query the store and verify
//!   returned row bytes; startup head verification alone does not detect altered historical
//!   bytes. Subject participation epochs are derived from the first admitted claim row, not
//!   sealed per subject. The v8 composite encodes all component snapshots as base64 strings.
//!   Typed genesis publishes the complete state at revision 1; this snapshot is the sole durable
//!   revision authority.
//!   Idempotency receipts live only in the store's operation table, atomically published with
//!   the snapshot. Public persisted command methods return exact stored receipts on retry without
//!   resealing or changing revision; the sealed client authority contains no per-operation map.
//!
//! - **The restore freshness anchor depends on the store.** The whole-state binding signs the
//!   store revision the state was sealed at, and
//!   [`service::RataHqService::restore_sealed_with_chain_head`] refuses any sealed state whose revision is not
//!   the store's current one. That claim is exactly: restores are fresh when the store is
//!   reachable and the revision is current. It is not more: with the store unreachable a
//!   restore refuses rather than skipping the check, and a writer that bypasses the store's
//!   revision fence (direct SQL that does not advance the revision) can make a read-back
//!   "current" revision wrong — the fence binds cooperative writers only.
//!
//! - **One writer is assumed, not enforced.** There is no transport, no leader election and no
//!   deployment. Commits are serialized within one [`persistence::PersistedService`] by `&mut
//!   self`, which is a fact about one in-process value rather than a guarantee the store makes:
//!   the registry write is fenced by a revision compare-and-set, so a second writer is refused
//!   rather than silently winning — but nothing elects which writer should exist. Everything above is a statement about one address space.
//!
//! The first four are the honest successors to the wave-one `IN-PROCESS TRUST BOUNDARY` notes.
//! They are smaller than what those notes described, and they are not gone.

pub mod client_auth;
pub mod consumer;
pub mod context_contracts;
pub mod contextual_evidence;
pub mod contextual_release;
pub mod custody;
pub mod directory;
pub mod directory_snapshot;
pub mod error;
pub mod evidence_contracts;
pub mod evidence_persistence;
pub mod persistence;
pub mod reliability_derivation;
pub mod room_moderation_projection;
mod sealed_bytes;
pub mod service;
#[cfg(test)]
mod test_fixtures;

pub use client_auth::{
    MAX_CONSUMER_IDENTIFIER_BYTES, MAX_IDEMPOTENCY_KEY_BYTES, MIN_IDEMPOTENCY_KEY_BYTES,
    RetentionPolicy, validate_consumer_identifier, validate_idempotency_key,
};

pub use contextual_release::{
    ContextualReleaseAuthority, ContextualReleaseRefusal, ExternalAuthorizationLifecycle,
    ExternalProductionAuthorization, FrozenTechnicalAdvancement, TWO_CHANNEL_CANDIDATE_ID,
    TWO_CHANNEL_PREREGISTRATION_SCHEMA,
};

pub use contextual_evidence::{
    ContextualEvidence, ContextualEvidenceCatalog, RoomServingConfig, ScopedParameterSet,
    TrustedEvidenceSigner,
};

pub use context_contracts::{
    CONTEXT_DESCRIPTOR_SCHEMA, ContextContractError, ContextDescriptor, ContextDescriptorWire,
    ContextId, GovernedMapping, MAPPING_SET_SCHEMA, MAX_CONTEXT_PURPOSES,
    MAX_CROSS_VOCABULARY_HOPS, MAX_MAPPINGS_PER_SET, MAX_PACK_CONCEPTS, MAX_PACK_RELATIONS,
    MAX_ROOM_EVENT_TYPES, MAX_ROOM_SECONDARY_CONTEXTS, MappingHop, MappingId, MappingSet,
    MappingSetId, MappingSetWire, MappingUse, NoticeVersion, PortabilityDefault,
    ROOM_CONTEXT_DECLARATION_SCHEMA, RegisteredEventType, RegisteredPurposeId,
    RoomContextDeclaration, RoomContextDeclarationWire, RoomDeclarationId, RoomDiscoverability,
    RoomId, SecondaryRoomContextWire, StewardId, VOCABULARY_PACK_SCHEMA, VisibilityDefault,
    VocabularyConcept, VocabularyConceptId, VocabularyConceptRef, VocabularyPack, VocabularyPackId,
    VocabularyPackKind, VocabularyPackWire, VocabularyRelation, VocabularyRelationKind,
};

pub use evidence_contracts::{
    ASSESSMENT_SCHEMA, Assessment, AssessmentContent, AssessmentDirection, AssessmentId,
    AssessmentMeaning, AssessmentWire, BOUNDARY_ACTION_SCHEMA, BoundaryAction,
    BoundaryActionContent, BoundaryActionId, BoundaryActionKind, BoundaryActionWire,
    CorroborationRef, DeliveryOutcome, EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA, EventId,
    EvidenceContextRef, EvidenceContractError, EvidenceEnvelope,
    EvidenceLifecycleTransitionContent, EvidenceLifecycleTransitionWire, EvidenceRecordRef,
    IdempotencyKey, LifecycleStatus, MAX_EVIDENCE_CONTEXTS, MAX_RE_ENTRIES,
    MAX_SAFETY_CORROBORATIONS, MembershipHandle, OUTCOME_SCHEMA, Outcome, OutcomeContent,
    OutcomeId, OutcomeTypeId, OutcomeWire, PORTABLE_CLAIM_SCHEMA, PortableClaim,
    PortableClaimContent, PortableClaimId, PortableClaimWire, RESOLUTION_SCHEMA, RegisteredClaimId,
    Resolution, ResolutionBearing, ResolutionContent, ResolutionId, ResolutionWire,
    SAFETY_REPORT_SCHEMA, SafetyReport, SafetyReportContent, SafetyReportId, SafetyReportWire,
    SuccessorRef, TYPED_INTERACTION_EVENT_SCHEMA, TransitionId, TransitionKind,
    TypedInteractionEvent, TypedInteractionEventContent, TypedInteractionEventWire,
    UnifiedEvidenceLedger, UpstreamFactId, VouchMeaning,
};

/// Additive disambiguating alias (K-S3): the evidence idempotency key re-exported under a name
/// that cannot collide with any other crate's `IdempotencyKey`. The bare name above is kept, so
/// this only adds an option, never removes one.
pub use evidence_contracts::IdempotencyKey as EvidenceIdempotencyKey;

pub use evidence_persistence::{
    CANONICAL_CONTINUITY_ROSTER_SCHEMA, CanonicalContinuityRosterContent,
    CanonicalContinuityRosterWire, ContinuityDisposition, ContinuityEntry, ControlBudgetView,
    ControlGroupId, DurableEvidenceLedger, EVIDENCE_PERSISTENCE_ENTRY_SCHEMA,
    EVIDENCE_STATE_MANIFEST_SCHEMA, EVIDENCE_TOMBSTONE_SCHEMA, EVIDENCE_TRANSITION_ENTRY_SCHEMA,
    EvidenceClock, EvidenceKeyRegistry, EvidencePersistenceError, EvidenceProvenance,
    EvidenceStateManifest, EvidenceSubmission, EvidenceWire, InspectionRequestor,
    MAX_AUTHORITY_CONFLICTS, MAX_AUTHORITY_PURPOSES, MAX_CONTINUITY_ENTRIES,
    MAX_INDEPENDENCE_DEPENDENCIES, MAX_PROTECTED_REFERENCES, ObservationOpportunityId,
    PersistedRecord, ProtectedContentReference, ProvenanceChannel, RecordAuthorityDeclaration,
    RetentionDisposition, RetentionPolicy as EvidenceRetentionPolicy, TransitionSubmission,
    publish_continuity_roster, record_kind_of, shared_control_budget, system_evidence_clock,
    verify_protected_content,
};

pub use consumer::{
    AffectedParties, ApplicationActivationDecision, ApplicationRosterView, ApprovedConsumerPackage,
    BusinessHistoryPageView, BusinessHistoryRequest, ClientInventoryRow, ClientInventoryView,
    ClientLifecycleAction, ClientLifecycleCommand, ClientLifecycleResult, ConfidenceBand,
    ConsumerOperationResult, ConsumerSubmissionCommand, ContextualAbstentionReason,
    ContextualOrientationChannel, ContextualOrientationContext, ContextualOrientationCoverage,
    ContextualOrientationLimitation, ContextualOrientationLineage, ContextualOrientationMode,
    ContextualOrientationOutcome, ContextualOrientationPurpose, ContributionClaimEnvelope,
    ContributionClaimState, ContributionClaimType, ContributionCoverageState, ContributionDomain,
    ContributionEvidenceKind, ContributionIncentiveContext, ContributionLifecycleEvent,
    ContributionLifecycleKind, ContributionOrigin, ContributionPeriod, ContributionPurpose,
    ContributionSensitivity, DEFAULT_PASSPORT_LIMIT, DisputeState, GraphEvidenceSufficiency,
    InitialManagementAuthority, LifecycleEventResult, MANAGEMENT_SCOPE, MAX_PASSPORT_LIMIT,
    ManagementOnboardingCommand, NarrowOwnerPresentationGrantCommand, OnboardingResult,
    OperationView, OrientationBand, OwnerPresentationGrantNarrowedResult,
    OwnerPresentationGrantResult, OwnerPresentationGrantStatus,
    OwnerPresentationGrantSupersededResult, OwnerPresentationGrantTerms,
    OwnerPresentationGrantWithdrawResult, OwnerPresentedProjectionRequest, PassportProjection,
    PassportSignal, RegisterOwnerPresentationGrantCommand, RegistrationDecision,
    RegistrationDecisionCommand, RegistrationDecisionResult, RegistrationFilingCommand,
    RegistrationFilingResult, RegistrationRequestListView, RegistrationRequestView,
    ReliabilityDerivationServingRequest, RoomModerationServingRequest, SUBMISSION_SCOPE,
    SignalTypeCounts, SnapshotInput, SubjectContextualOrientation, SubmitLifecycleEventCommand,
    SubmitTypedClaimCommand, SupersedeOwnerPresentationGrantCommand, TestimonyVantage, TrustResult,
    TypedClaimResult, TypedContributionClaim, WithdrawOwnerPresentationGrantCommand,
};
pub use custody::{ConsumerHistoryCursorMac, EvidenceCustodyMaterial, GovernorSeedMaterial};
pub use error::ServiceError;
pub use persistence::registration_status::{
    REGISTRATION_STATUS_CHALLENGE_TTL_SECONDS, REGISTRATION_STATUS_PROOF_AUDIENCE,
    REGISTRATION_STATUS_PROOF_TYPE, RegistrationStatusAuthority, RegistrationStatusChallengeView,
    RegistrationStatusView,
};
pub use persistence::{
    DurableGenesisReceipt, FetchedDisputeRead, FetchedHistoryDetailRead, FetchedHistoryRead,
    FetchedOperationRead, FetchedPassportRead, FetchedReliabilityDerivation, FetchedRoomModeration,
    PersistedService, PersistenceHealth, PersistenceStatus, PreparedDisputeRead,
    PreparedHistoryDetailRead, PreparedHistoryRead, PreparedOperationRead, PreparedPassportRead,
    PreparedReliabilityDerivation, PreparedRoomModeration,
};
pub use reliability_derivation::{
    AdverseMaterialSummary, BaselineMode, DerivationCaps, DerivedReliability, MappingLineage,
    PASSPORT_DERIVATION_PARAMETER_SCHEMA, PassportDerivationParameterSet,
    PassportDerivationParameterSetContent, PublishedReliability, RELIABILITY_METHOD_ID,
    RELIABILITY_SNAPSHOT_SCHEMA, ReliabilityAbstentionReason, ReliabilityComparators,
    ReliabilityCounts, ReliabilityDerivationError, ReliabilityDerivationInput, ReliabilityKey,
    ReliabilitySnapshot, ReliabilitySnapshotContent, SnapshotRecordLineage, StewardshipSummary,
    TRIAL_ELIGIBILITY_DECLARATION_SCHEMA, TrialEligibilityDeclaration,
    TrialEligibilityDeclarationContent, derive_reliability_snapshot, verify_snapshot,
};
pub use room_moderation_projection::{
    InfluenceBasis, MAX_GROUP_IDENTIFIER_BYTES, MAX_ROOM_PARTICIPANTS, ModerationWorkflow,
    ParticipantInfluence, ProjectionPresentation, ROOM_INFLUENCE_GROUPING_SCHEMA,
    ROOM_MODERATION_METHOD_ID, ROOM_MODERATION_POLICY_SCHEMA, ROOM_MODERATION_PROJECTION_SCHEMA,
    RoomInfluenceGrouping, RoomInfluenceGroupingContent, RoomInfluenceGroupingEntry,
    RoomModerationPolicy, RoomModerationPolicyContent, RoomModerationProjection,
    RoomModerationProjectionContent, RoomModerationProjectionError, RoomModerationProjectionInput,
    project_room_moderation, verify_room_moderation_projection,
};
pub use service::{
    IdentityMembershipProvisioning, InstanceId, LocalGenesisApproval, ProvisionedMembership,
    RataHqService, RequestedPermission, SealedServiceState, ServiceConfig,
};

pub mod snapshot_capacity;
