//! Authenticated workload commands owned by the service.
//!
//! Consumer workloads submit typed contribution claims and their lifecycle events, register
//! and govern owner-presentation grants, file and decide application registrations, and read
//! authorized projections and history. Every write is an exactly-once operation scoped to the
//! authorized workload. No consumer surface emits contextual-orientation or propagated-standing
//! output.

mod access;
mod claims;
mod grants;
mod history;
mod onboarding;
mod operation;
mod projection;
mod registration;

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
pub use grants::{
    NarrowOwnerPresentationGrantCommand, OwnerPresentationGrantNarrowedResult,
    OwnerPresentationGrantResult, OwnerPresentationGrantStatus,
    OwnerPresentationGrantSupersededResult, OwnerPresentationGrantTerms,
    OwnerPresentationGrantWithdrawResult, RegisterOwnerPresentationGrantCommand,
    SupersedeOwnerPresentationGrantCommand, WithdrawOwnerPresentationGrantCommand,
};
pub use history::{
    AffectedHistoryScope, BusinessHistoryPageView, BusinessHistoryRequest,
    OperationHistoryDescriptor,
};
pub(crate) use history::{ClaimSummaryBindings, registration_history_scope};
pub use onboarding::{
    ApplicationActivationDecision, ApplicationRosterView, ApprovedConsumerPackage,
    ClientInventoryRow, ClientInventoryView, ClientLifecycleAction, ClientLifecycleCommand,
    ClientLifecycleResult, InitialManagementAuthority, ManagementOnboardingCommand,
    OnboardingResult,
};
pub(crate) use onboarding::{
    OnboardingPackageSummary, application_authority_is_valid, validate_onboarding_package,
};
pub use operation::{ConsumerOperationResult, OperationView};
pub(crate) use operation::{PreparedConsumerOperation, decode_operation_view};
pub(crate) use projection::{
    AdmittedMembership, AuthorizedSourceScope, ConsentWitness, MAX_PROJECTION_CURSOR_BYTES,
    ReliabilityDerivationPlan, RoomModerationPlan,
};
pub use projection::{
    ContributionCoverageState, DEFAULT_PASSPORT_LIMIT, DisputeState, MAX_PASSPORT_LIMIT,
    OwnerPresentedProjectionRequest, PassportProjection, PassportSignal,
    ReliabilityDerivationServingRequest, RoomModerationServingRequest, SignalTypeCounts,
};
pub use registration::{
    RegistrationDecision, RegistrationDecisionCommand, RegistrationDecisionResult,
    RegistrationFilingCommand, RegistrationFilingResult, RegistrationRequestListView,
    RegistrationRequestView,
};

pub const MANAGEMENT_SCOPE: &str = "management-onboard";
pub const SUBMISSION_SCOPE: &str = "trust-submit";
