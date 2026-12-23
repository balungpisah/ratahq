//! Authenticated workload commands owned by the service.
//!
//! Consumer workloads submit typed contribution claims and their lifecycle events, register
//! and govern owner-presentation grants, file and decide application registrations, and read
//! authorized projections and history. Every write is an exactly-once operation scoped to the
//! authorized workload. The one propagated read is the trust opinion (`trust`), served only
//! under a governor-signed trust release and never merged with the direct-evidence projection.

mod access;
mod adjudication;
mod claims;
mod evidence;
mod grants;
mod history;
mod memberships;
mod onboarding;
mod operation;
mod projection;
mod proposals;
mod provider_routes;
mod registration;
mod subject_actions;
mod subject_invitations;
mod subject_passkeys;
mod trust;

#[cfg(test)]
pub(crate) use adjudication::case_embeds_subject as adjudication_case_embeds_subject;
pub use adjudication::{
    CanonicalizePersonCommand, CloseResolutionCaseCommand, CompleteRecoveryCommand,
    CompromisePersonCommand, IdentityAdjudicationOutcome, IdentityPersonState,
    OpenResolutionCaseCommand, PersonCanonicalizedResult, PersonCompromisedResult,
    RecoveryCompletedResult, ResolutionCaseClosedResult, ResolutionCaseOpenedResult,
    identity_problem_code, valid_reason_class,
};
pub(crate) use claims::{
    AdmittedTypedClaimCommand, LifecycleEventRows, TypedClaimRows, contribution_key,
    contribution_prefix_from, contribution_scope_key, parse_contribution_key,
};
pub use claims::{
    AffectedParties, ContributionClaimEnvelope, ContributionClaimState, ContributionClaimType,
    ContributionDomain, ContributionEvidenceKind, ContributionIncentiveContext,
    ContributionLifecycleEvent, ContributionLifecycleKind, ContributionOrigin, ContributionPeriod,
    ContributionPurpose, ContributionSensitivity, LifecycleEventResult,
    MAX_LIFECYCLE_EVENTS_PER_CLAIM, StampedContributionClaim, SubmitLifecycleEventCommand,
    SubmitTypedClaimCommand, TestimonyVantage, TypedClaimResult,
    UnstampedContributionClaimEnvelope, UnstampedTypedClaim,
};
pub(crate) use evidence::{EvidenceRecordPlan, EvidenceTransitionPlan};
pub use evidence::{
    EvidenceRecordRequest, EvidenceTransitionRequest, PlatformHandleAnswer,
    SubmittedEvidenceRecord, SubmittedProtectedReference, SubmittedProvenance,
};
pub use grants::{
    NarrowOwnerPresentationGrantCommand, OwnerPresentationGrantNarrowedResult,
    OwnerPresentationGrantResult, OwnerPresentationGrantStatus,
    OwnerPresentationGrantSupersededResult, OwnerPresentationGrantTerms,
    OwnerPresentationGrantWithdrawResult, RegisterOwnerPresentationGrantCommand, SubjectGrantsView,
    SupersedeOwnerPresentationGrantCommand, WithdrawOwnerPresentationGrantCommand,
};
pub use history::{
    AdjudicationSummary, AffectedHistoryScope, BusinessHistoryPageView, BusinessHistoryRequest,
    OperationHistoryDescriptor,
};
pub(crate) use history::{ClaimSummaryBindings, registration_history_scope};
pub use memberships::{
    EnrolMemberCommand, EnrolledMemberResult, MembershipView, PreparedClaimLink,
    SubjectClaimAcceptedResult,
};
pub use onboarding::{
    ApplicationActivationDecision, ApplicationLifecycleAction, ApplicationLifecycleCommand,
    ApplicationLifecycleResult, ApprovedConsumerPackage, ClientInventoryRow, ClientInventoryView,
    ClientLifecycleAction, ClientLifecycleCommand, ClientLifecycleResult,
    InitialAdjudicationAuthority, InitialManagementAuthority, ManagementOnboardingCommand,
    OnboardingResult,
};
pub(crate) use onboarding::{OnboardingPackageSummary, validate_onboarding_package};
pub use operation::{ConsumerOperationResult, OperationView};
pub(crate) use operation::{PreparedConsumerOperation, decode_operation_view};
pub(crate) use projection::{
    AdmittedMembership, AuthorizedSourceScope, ConsentWitness, MAX_PROJECTION_CURSOR_BYTES,
    ReliabilityDerivationPlan, RoomModerationPlan, is_workload_platform_handle,
    membership_not_admitted,
};
pub use projection::{
    ContributionCoverageState, DEFAULT_PASSPORT_LIMIT, DisputeState, MAX_PASSPORT_LIMIT,
    OwnerPresentedProjectionRequest, PassportProjection, PassportSignal,
    ReliabilityDerivationServingRequest, RoomModerationServingRequest, SignalTypeCounts,
};
pub use proposals::{
    DecideProposalCommand, IdentityProposalApprovedResult, IdentityProposalFiledResult,
    IdentityProposalRefusedResult, IdentityProposalResult, IdentityProposalView,
    IdentityProposalWithdrawnResult, MAX_PROPOSAL_ENTRIES, ProposalDecision, ProposeMergeCommand,
    ProposeSplitCommand,
};
pub(crate) use provider_routes::route_refusal;
pub use provider_routes::{
    ProviderKeyRefreshTarget, ProviderRouteKeysRotatedResult, ProviderRouteOutcome,
    ProviderRouteRegisteredResult, ProviderRouteView, ProviderRouteWithdrawnResult,
    RegisterProviderRouteCommand, RotateProviderRouteKeysCommand, WithdrawProviderRouteCommand,
};
pub use registration::{
    RegistrationDecision, RegistrationDecisionCommand, RegistrationDecisionResult,
    RegistrationFilingCommand, RegistrationFilingResult, RegistrationRequestListView,
    RegistrationRequestView,
};
pub use subject_actions::{
    SELF_VIEW_CLAIM_LIMIT, SubjectActionCommand, SubjectBindingLinkedResult,
    SubjectBindingUnlinkedResult, SubjectDepartureClosedResult, SubjectLeftResult,
    SubjectRecordClaim, SubjectRecordCounts, SubjectRecordMembership, SubjectRecordProjection,
    SubjectRecordView, SubjectRecoveryBegunResult, SubjectRecoveryCodesResult,
    SubjectRecoveryContestedResult,
};
pub(crate) use subject_actions::{
    binding_not_found, class_insufficient, confirmation_required, nothing_to_contest,
    self_view_projection_page, self_view_scope_key, step_up_required, subject_action_refusal,
};
pub use subject_invitations::{
    InvitationIssuedResult, InvitationRedeemedResult, IssueInvitationCommand,
    RedeemInvitationCommand, SUBJECT_ACTOR_CLIENT_ID, SubjectLoginRoute,
    TokenEndpointAuthentication,
};
pub(crate) use subject_invitations::{
    parse_route_coordinates as subject_invitations_coordinates, subject_refused,
};
pub use subject_passkeys::{
    SubjectPasskeyAddedResult, SubjectPasskeyRemovalCancelledResult,
    SubjectPasskeyRemovalRequestedResult, SubjectPasskeyView, SubjectPasskeysView,
};
pub(crate) use subject_passkeys::{parse_passkey_ref, passkey_refused};
pub(crate) use trust::{ReleaseCheck, TrustOpinionPlan, TrustServing};

pub const MANAGEMENT_SCOPE: &str = "management-onboard";
/// The separately accountable identity adjudicator's scope. Only a startup-installed
/// adjudicator client holds it; `management-onboard` never implies it and no onboarding or
/// registration path can grant it.
pub const ADJUDICATION_SCOPE: &str = "identity-adjudication";
pub const SUBMISSION_SCOPE: &str = "trust-submit";
