//! The RataHQ owning service.
//!
//! This crate owns the identity register, tenant/application registry, confidential-workload
//! authority and owner-presentation grants. The production consumer boundary authenticates
//! signed workload assertions and authorizes scoped bearer operations through [`client_auth`];
//! owner grants and their consent revisions live in [`owner_grants`].
//!
//! # What it owns
//!
//! [`service::RataHqService`] owns the mutable identity register, application registry,
//! client authority and owner grants through copy-on-write component Arcs, plus the
//! [`ratahq_identity::capability::ConstitutionalBootstrap`] and service custody. Immutable
//! [`persistence::ReadAuthority`] publications share those components, never the mutation
//! seams. Its constructor returns only the service; no accessor returns the bootstrap or
//! a signer.
//!
//! One precision, because the difference matters.
//! [`ratahq_identity::capability::ConstitutionalBootstrap`] is a stateless token: nothing stops
//! a caller building its own register and minting itself any capability it likes. What stops it
//! reaching *this* service's state is that every mutating command needs
//! `&mut IdentityRegister`, and the service publishes its register only immutably. The
//! guarantee rests on the absence of a mutable path, not on the token being scarce.
//!
//! # Authority and restore boundaries
//!
//! Consumer authority comes from authenticated workload registrations and scoped grants, never
//! a caller-selected role. Identity provisioning remains an explicit operator operation.
//!
//! Every authority row is authenticated before installation (R8 phase 5): each row carries a
//! MAC under the `authority_integrity` custody secret, and the signed head in the service
//! snapshot binds the set of rows (a keyed set sum), its count, the revision and the head
//! scalars. Start-up verifies the head, then every row and the set, before the component
//! loaders run. Verification keys come from operator configuration through
//! [`custody::ServiceCustody`], never from the store.
//!
//! Signing keys are held, not passed. [`custody::ServiceCustody`] refuses an all-zero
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
//! - **Workload authentication is not human authentication or consent.** The consumer boundary
//!   verifies EdDSA workload assertions and scoped bearer authority. Identity provisioning is
//!   operator-driven; this crate does not verify a human identity-provider ceremony.
//!
//! - **Genesis requires local approval.** Startup fixes one checked
//!   [`service::LocalGenesisApproval`] over an exact attempt and complete-plan digest.
//!   [`persistence::PersistedService::genesis`] accepts only that approved plan and attempt.
//!   This is local operator configuration, not external custody or independent governance.
//!
//! - **Complete authoritative state survives a restart.** [`persistence::PersistedService`]
//!   writes each command's changed authority rows (registry, identity, confidential-workload
//!   and owner-grant authority) and a signed format-11 head in one revision-bound commit.
//!   Contribution claims and lifecycle events are append-only rows published in the same
//!   transaction; the head carries their chain length and head digest instead of copying the
//!   ledger. Startup verifies the head, every row and the set, then checks the durable chain
//!   head against the head's count and digest in O(1), without replaying historical rows.
//!   Contribution reads query the store and verify returned row bytes; startup head
//!   verification alone does not detect altered historical bytes. Subject participation epochs
//!   are derived from the first admitted claim row, not stored per subject. Typed genesis
//!   publishes the complete state at revision 1; the head row is the sole durable revision
//!   authority.
//!   Idempotency receipts live only in the store's operation table, atomically published with
//!   the head. Public persisted command methods return exact stored receipts on retry without
//!   writing rows or changing revision; the client authority contains no per-operation map.
//!
//! - **The restore freshness anchor depends on the store.** The signed head carries the store
//!   revision it was written at, and [`persistence::PersistedService::start`] refuses any head
//!   whose revision is not the store's current one. That claim is exactly: restores are fresh
//!   when the store is reachable and the revision is current. It is not more: with the store
//!   unreachable start-up refuses rather than skipping the check, a complete older head with
//!   its complete row set still verifies (whole-authority rollback is out of scope), and a
//!   writer that bypasses the store's
//!   revision fence (direct SQL that does not advance the revision) can make a read-back
//!   "current" revision wrong — the fence binds cooperative writers only.
//!
//! - **One writer is assumed, not enforced.** There is no transport, no leader election and no
//!   deployment. Commits are serialized within one [`persistence::PersistedService`] by `&mut
//!   self`, which is a fact about one in-process value rather than a guarantee the store makes:
//!   the registry write is fenced by a revision compare-and-set, so a second writer is refused
//!   rather than silently winning — but nothing elects which writer should exist. Everything above is a statement about one address space.
//!

mod authority_integrity;
mod authority_rows;
pub mod client_auth;
pub mod consumer;
pub mod context_contracts;
pub mod contextual_evidence;
#[cfg(test)]
mod contextual_passport_tests;
pub mod custody;
pub mod error;
pub mod evidence_contracts;
pub mod evidence_intake;
#[cfg(test)]
mod evidence_intake_tests;
pub mod evidence_persistence;
pub mod owner_grants;
pub mod persistence;
pub mod reliability_derivation;
pub mod removals;
pub mod return_codes;
pub mod room_moderation_projection;
mod sealed_bytes;
pub mod service;
pub mod state_binding;
#[cfg(test)]
mod test_fixtures;
mod trust_evidence;
pub mod trust_opinion;
pub mod trust_release;
#[cfg(test)]
pub(crate) use crate as service_api;
#[cfg(test)]
#[path = "../tests/common/registry_persistence_fixture.rs"]
pub mod registry_persistence_fixture;
#[cfg(test)]
mod registry_persistence_tests;

pub use client_auth::{
    MAX_CONSUMER_IDENTIFIER_BYTES, MAX_IDEMPOTENCY_KEY_BYTES, MIN_IDEMPOTENCY_KEY_BYTES,
    RetentionPolicy, validate_consumer_identifier, validate_idempotency_key,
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
    SubmissionAuthority, SuccessorRef, TYPED_INTERACTION_EVENT_SCHEMA, TransitionId,
    TransitionKind, TypedInteractionEvent, TypedInteractionEventContent, TypedInteractionEventWire,
    UnifiedEvidenceLedger, UpstreamFactId, VouchMeaning, platform_handle_of,
};

/// Additive disambiguating alias (K-S3): the evidence idempotency key re-exported under a name
/// that cannot collide with any other crate's `IdempotencyKey`. The bare name above is kept, so
/// this only adds an option, never removes one.
pub use evidence_contracts::IdempotencyKey as EvidenceIdempotencyKey;

pub use evidence_intake::{
    EvidenceIntake, EvidenceRecordReceipt, EvidenceRecordSubmission, EvidenceTransitionReceipt,
};
pub use persistence::evidence::{PreparedEvidenceRecord, PreparedEvidenceTransition};
pub use persistence::trust::{FetchedTrustOpinion, PreparedTrustOpinion};
pub use trust_opinion::{
    DEFAULT_CACHED_AREAS, MAX_CACHED_AREAS, MAX_EXPLAINED_REFEREES, ParameterSource,
    TRUST_OPINION_METHOD_ID, TrustAbstention, TrustClassEvidence, TrustExplanation, TrustLineage,
    TrustOpinionAnswer, TrustOpinionRequest, TrustOpinionView, TrustPath, TrustRefereeExplanation,
};
pub use trust_release::{
    MAX_TRUST_RELEASE_ANCHORS, MAX_TRUST_RELEASE_VERIFIERS, PLATFORM_ANCHOR_GROUP,
    TRUST_DEFAULTS_ID, TRUST_RELEASE_SCHEMA, TrustRelease, TrustReleaseAnchor, TrustReleaseContent,
    TrustReleaseError,
};

pub use evidence_persistence::{
    CANONICAL_CONTINUITY_ROSTER_SCHEMA, CanonicalContinuityRosterContent,
    CanonicalContinuityRosterWire, ContinuityDisposition, ContinuityEntry, ControlGroupId,
    DurableEvidenceLedger, EVIDENCE_PERSISTENCE_ENTRY_SCHEMA, EVIDENCE_TOMBSTONE_SCHEMA,
    EVIDENCE_TRANSITION_ENTRY_SCHEMA, EvidenceAdmission, EvidenceClock, EvidenceKeyRegistry,
    EvidencePersistenceError, EvidenceProvenance, EvidenceSigner, EvidenceSubmission, EvidenceWire,
    MAX_AUTHORITY_CONFLICTS, MAX_AUTHORITY_PURPOSES, MAX_CONTINUITY_ENTRIES,
    MAX_INDEPENDENCE_DEPENDENCIES, MAX_PROTECTED_REFERENCES, ObservationOpportunityId,
    PersistedRecord, ProtectedContentReference, ProvenanceChannel, RecordAuthorityDeclaration,
    RetentionDisposition, RetentionPolicy as EvidenceRetentionPolicy, TransitionAdmission,
    TransitionSubmission, WorkloadSigningKey, publish_continuity_roster, record_kind_of,
    system_evidence_clock,
};

pub use client_auth::{
    IDENTITY_PROPOSAL_TTL_SECONDS, IdentityProposalOutcome, IdentityProposalPayload,
    MAX_OPEN_IDENTITY_PROPOSALS, MAX_RETAINED_CLOSED_IDENTITY_PROPOSALS, ReturnProposal,
};
pub use consumer::{
    ADJUDICATION_SCOPE, AccessAnswer, AccessEnds, AffectedParties, ApplicationActivationDecision,
    ApplicationLifecycleAction, ApplicationLifecycleCommand, ApplicationLifecycleResult,
    ApprovedConsumerPackage, BusinessHistoryPageView, BusinessHistoryRequest,
    CanonicalizePersonCommand, ClientInventoryRow, ClientInventoryView, ClientLifecycleAction,
    ClientLifecycleCommand, ClientLifecycleResult, CloseResolutionCaseCommand,
    CompleteRecoveryCommand, CompromisePersonCommand, ConsumerOperationResult,
    ContributionClaimEnvelope, ContributionClaimState, ContributionClaimType,
    ContributionCoverageState, ContributionDomain, ContributionEvidenceKind,
    ContributionIncentiveContext, ContributionLifecycleEvent, ContributionLifecycleKind,
    ContributionOrigin, ContributionPeriod, ContributionPurpose, ContributionSensitivity,
    DEFAULT_PASSPORT_LIMIT, DisputeState, EnrolMemberCommand, EnrolledMemberResult,
    IdentityAdjudicationOutcome, IdentityPersonState, InitialAdjudicationAuthority,
    InitialManagementAuthority, LifecycleEventResult, MANAGEMENT_SCOPE, MAX_PASSPORT_LIMIT,
    ManagementOnboardingCommand, MembershipView, NarrowOwnerPresentationGrantCommand,
    OnboardingResult, OpenResolutionCaseCommand, OperationView,
    OwnerPresentationGrantNarrowedResult, OwnerPresentationGrantResult,
    OwnerPresentationGrantStatus, OwnerPresentationGrantSupersededResult,
    OwnerPresentationGrantTerms, OwnerPresentationGrantWithdrawResult,
    OwnerPresentedProjectionRequest, PassportProjection, PassportSignal, PersonCanonicalizedResult,
    PersonCompromisedResult, RecoveryCompletedResult, RegisterOwnerPresentationGrantCommand,
    RegistrationDecision, RegistrationDecisionCommand, RegistrationDecisionResult,
    RegistrationFilingCommand, RegistrationFilingResult, RegistrationRequestListView,
    RegistrationRequestView, ReliabilityDerivationServingRequest, ResolutionCaseClosedResult,
    ResolutionCaseOpenedResult, RoomModerationServingRequest, SUBMISSION_SCOPE, SignalTypeCounts,
    StampedContributionClaim, SubmitLifecycleEventCommand, SubmitTypedClaimCommand,
    SupersedeOwnerPresentationGrantCommand, TestimonyVantage, TypedClaimResult,
    UnstampedContributionClaimEnvelope, UnstampedTypedClaim, WithdrawOwnerPresentationGrantCommand,
    identity_problem_code, valid_reason_class,
};
pub use consumer::{
    DecideProposalCommand, IdentityProposalApprovedResult, IdentityProposalFiledResult,
    IdentityProposalRefusedResult, IdentityProposalResult, IdentityProposalView,
    IdentityProposalWithdrawnResult, MAX_PROPOSAL_ENTRIES, ProposalDecision, ProposeMergeCommand,
    ProposeSplitCommand,
};
pub use consumer::{
    DecideReturnCommand, IdentityReturnCandidate, IdentityReturnCandidateView,
    IdentityReturnNotice, IdentityReturnOutcome, IdentityReturnView, OpenReturnView,
    ProposeReturnCommand, ReturnConfirmation, ReturnNoticeMadeResult, ReturnNoticeRecordedResult,
    ReturnObjectedResult, ReturnStoppedResult, ReturnableMembership,
};
pub use consumer::{
    EndingPermission, LinkedAccountDecision, SubjectAccount, SubjectAccountUnlinkedResult,
    SubjectAccountsView, SubjectUnlinkPreview,
};
pub use consumer::{
    EvidenceRecordRequest, EvidenceTransitionRequest, PlatformHandleAnswer,
    SubmittedEvidenceRecord, SubmittedProtectedReference, SubmittedProvenance,
};
pub use consumer::{
    InvitationIssuedResult, InvitationRedeemedResult, IssueInvitationCommand,
    RedeemInvitationCommand, SUBJECT_ACTOR_CLIENT_ID, SubjectLoginRoute,
    TokenEndpointAuthentication,
};
pub use consumer::{
    ProviderKeyRefreshTarget, ProviderRouteKeysRotatedResult, ProviderRouteOutcome,
    ProviderRouteRegisteredResult, ProviderRouteView, ProviderRouteWithdrawnResult,
    RegisterProviderRouteCommand, RotateProviderRouteKeysCommand, WithdrawProviderRouteCommand,
};
pub use consumer::{
    SELF_VIEW_CLAIM_LIMIT, SubjectActionCommand, SubjectBindingLinkedResult,
    SubjectBindingUnlinkedResult, SubjectDepartureClosedResult, SubjectLeftResult,
    SubjectOpenLeaveDecidedResult, SubjectPasskeyAddedResult, SubjectPasskeyRemovalCancelledResult,
    SubjectPasskeyRemovalRequestedResult, SubjectPasskeyView, SubjectPasskeysView,
    SubjectRecordClaim, SubjectRecordCounts, SubjectRecordMembership, SubjectRecordProjection,
    SubjectRecordView, SubjectRecoveryBegunResult, SubjectRecoveryCodesResult,
    SubjectRecoveryContestedResult, SubjectReturnCompletedResult,
};
pub use custody::{
    ConsumerHistoryCursorMac, EvidenceCustodyMaterial, GovernorSeedMaterial, ProviderClientSecret,
};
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
    PreparedReliabilityDerivation, PreparedRoomModeration, ReadAuthority, ReadAuthorityHandle,
    SharedPassportProjection,
};
pub use reliability_derivation::{
    AdverseMaterialSummary, BaselineMode, DerivationCaps, DerivedReliability, MappingLineage,
    PASSPORT_DERIVATION_PARAMETER_SCHEMA, PassportDerivationParameterSet,
    PassportDerivationParameterSetContent, PublishedReliability, RELIABILITY_METHOD_ID,
    RELIABILITY_SNAPSHOT_SCHEMA, ReliabilityAbstentionReason, ReliabilityComparators,
    ReliabilityCounts, ReliabilityDerivationError, ReliabilityDerivationInput, ReliabilityKey,
    ReliabilitySnapshot, ReliabilitySnapshotContent, SnapshotRecordLineage, StewardshipSummary,
    TRIAL_ELIGIBILITY_DECLARATION_SCHEMA, TrialEligibilityDeclaration,
    TrialEligibilityDeclarationContent,
};
pub use room_moderation_projection::{
    InfluenceBasis, MAX_GROUP_IDENTIFIER_BYTES, MAX_ROOM_PARTICIPANTS, ModerationWorkflow,
    ParticipantInfluence, ProjectionPresentation, ROOM_INFLUENCE_GROUPING_SCHEMA,
    ROOM_MODERATION_METHOD_ID, ROOM_MODERATION_POLICY_SCHEMA, ROOM_MODERATION_PROJECTION_SCHEMA,
    RoomInfluenceGrouping, RoomInfluenceGroupingContent, RoomInfluenceGroupingEntry,
    RoomModerationPolicy, RoomModerationPolicyContent, RoomModerationProjection,
    RoomModerationProjectionContent, RoomModerationProjectionError, RoomModerationProjectionInput,
};
pub use service::{
    IdentityMembershipProvisioning, InstanceId, LocalGenesisApproval, ProvisionedMembership,
    RataHqService, ServiceConfig,
};
