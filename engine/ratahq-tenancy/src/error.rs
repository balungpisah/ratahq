//! The registry's refusal vocabulary.
//!
//! Every variant is written here, up front and complete, including the ones only one module
//! raises. A shared error enum that grows from several directions at once is a merge hazard and
//! a place for two near-identical variants to appear; there is one list, and it is this one.
//!
//! Refusals never carry secret material. A `CredentialReference` names custody; it is not a
//! credential, so it is safe to print in a refusal. No variant carries credential bytes.

use crate::domain::{
    ApplicationId, ApplicationLifecycleState, AttemptId, Environment, QuotaClass, RegistryRole,
    TenantId, UnixSeconds,
};

/// Why the registry refused.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum TenancyError {
    #[error("{field} is not a canonical identifier: {reason}")]
    InvalidIdentifier { field: &'static str, reason: String },

    /// A record is structurally wrong in a way that is not about an identifier's shape — an
    /// empty required set, unusable display text, a self-referential ownership claim.
    ///
    /// Separate from [`Self::InvalidIdentifier`] on purpose: reporting "declared_capabilities is
    /// not a canonical identifier" for an empty set is a false statement about what went wrong,
    /// and a refusal that misdescribes itself sends the reader to the wrong place.
    #[error("{field} is malformed: {reason}")]
    RecordMalformed { field: &'static str, reason: String },

    // -- existence -----------------------------------------------------------------------
    #[error("no tenant {tenant} is registered")]
    TenantNotFound { tenant: TenantId },

    #[error("no application {application} is registered")]
    ApplicationNotFound { application: ApplicationId },

    #[error("tenant {tenant} is already registered")]
    TenantAlreadyExists { tenant: TenantId },

    #[error("application {application} is already registered")]
    ApplicationAlreadyExists { application: ApplicationId },

    /// The release-blocking invariant. An application belongs to exactly one owning tenant for
    /// the full lifetime of its identifier, including suspension.
    #[error(
        "application {application} is owned by tenant {owning_tenant} and cannot be moved to \
         {attempted_tenant}"
    )]
    ApplicationTenantImmutable {
        application: ApplicationId,
        owning_tenant: TenantId,
        attempted_tenant: TenantId,
    },

    #[error(
        "tenant {tenant} is a system-created singleton and already owns application {existing}"
    )]
    SingletonTenantAlreadyOwnsAnApplication {
        tenant: TenantId,
        existing: ApplicationId,
    },

    // -- idempotency ---------------------------------------------------------------------
    /// A different attempt against existing state. Never permission to guess or delete state.
    #[error("attempt {attempt} conflicts with existing registry state: {detail}")]
    AttemptConflict { attempt: String, detail: String },

    /// The same attempt with different content. Retry must be byte-identical to be a retry.
    #[error("attempt {attempt} was already recorded with different content")]
    AttemptDigestMismatch { attempt: String },

    // -- genesis -------------------------------------------------------------------------
    #[error("the tenancy genesis plan is malformed: {detail}")]
    GenesisPlanMalformed { detail: String },

    #[error("the tenancy genesis plan expired at {expires_at}; current time is {now}")]
    GenesisPlanExpired {
        expires_at: UnixSeconds,
        now: UnixSeconds,
    },

    #[error("the tenancy genesis plan digest mismatches: expected {expected}, computed {computed}")]
    GenesisPlanDigestMismatch { expected: String, computed: String },

    #[error("the tenancy genesis publication revision must be nonzero, not {revision}")]
    GenesisPublicationRevisionInvalid { revision: u64 },

    #[error(
        "the tenancy genesis publication revision mismatches: expected {expected}, presented {presented}"
    )]
    GenesisPublicationRevisionMismatch { expected: u64, presented: u64 },

    #[error("tenancy genesis requires a wholly empty registry")]
    GenesisRegistryNotEmpty,

    #[error("tenancy genesis was already consumed by attempt {attempt}")]
    GenesisAlreadyCompleted { attempt: AttemptId },

    #[error("typed genesis must complete before non-empty registry state can be sealed")]
    GenesisRequired,

    // -- environment and isolation -------------------------------------------------------
    #[error(
        "application {application} is registered in {registered} and cannot act in {attempted}"
    )]
    EnvironmentMismatch {
        application: ApplicationId,
        registered: Environment,
        attempted: Environment,
    },

    // -- lifecycle -----------------------------------------------------------------------
    #[error("no transition from {from:?} to {to:?} exists")]
    TransitionNotPermitted {
        from: ApplicationLifecycleState,
        to: ApplicationLifecycleState,
    },

    #[error(
        "the transition from {from:?} to {to:?} requires {required} approvals, {presented} presented"
    )]
    TransitionRequiresApprovals {
        from: ApplicationLifecycleState,
        to: ApplicationLifecycleState,
        required: usize,
        presented: usize,
    },

    #[error("effective time {presented} is not after the previous transition at {previous}")]
    EffectiveTimeNotMonotonic {
        previous: UnixSeconds,
        presented: UnixSeconds,
    },

    /// A history is one application's chain. Recording another application's transition would
    /// serialize, then refuse on restore — so the live preflight must refuse it too.
    #[error("lifecycle history of {history} cannot record a transition naming {presented}")]
    LifecycleTransitionApplicationMismatch {
        history: ApplicationId,
        presented: ApplicationId,
    },

    // -- credentials ---------------------------------------------------------------------
    /// Shared credentials across applications or environments are prohibited outright.
    #[error(
        "credential reference {reference} is already bound to application {bound_to}; \
         credentials are never shared across applications"
    )]
    CredentialSharedAcrossApplications {
        reference: String,
        bound_to: ApplicationId,
    },

    /// An expiry that precedes its own creation yields a credential that is never accepted.
    /// That is a configuration mistake, and a silently useless credential is worse than a
    /// refusal: it fails at first use, far from its cause.
    #[error("credential expiry is unusable: {detail}")]
    CredentialExpiryInvalid { detail: String },

    #[error("application {application} has no active credential")]
    NoActiveCredential { application: ApplicationId },

    /// The presented reference is bound to no application at all.
    ///
    /// Distinct from [`Self::NoActiveCredential`], which is about an application whose
    /// credentials have lapsed. An unbound reference names nothing, so a refusal about it
    /// cannot name an application — an earlier version invented a placeholder identifier to
    /// fill this field, which could collide with a real application of that name.
    #[error("credential reference {reference} is bound to no application")]
    CredentialReferenceUnknown { reference: String },

    // -- quota ----------------------------------------------------------------------------
    #[error("quota profile does not declare the {missing:?} class")]
    QuotaProfileIncomplete { missing: QuotaClass },

    // -- roles ---------------------------------------------------------------------------
    #[error("the role {presented:?} is not competent for {action}")]
    RoleNotCompetent {
        action: &'static str,
        presented: RegistryRole,
    },

    // -- bounds --------------------------------------------------------------------------
    #[error("the registry already holds its maximum of {limit} {what}")]
    RegistryCapacityExhausted { what: &'static str, limit: usize },

    // -- persistence ---------------------------------------------------------------------
    /// The singleton lower bound, enforced at the persistence boundary. The committed rows are
    /// the contract's durable state, and a system-created singleton tenant necessarily exists
    /// for a moment before its application does; that window is legal in memory, but nothing in
    /// it may be committed.
    #[error(
        "the registry cannot be sealed while system-created singleton tenant {tenant} holds \
         no application"
    )]
    SingletonTenantAwaitingApplication { tenant: TenantId },

    #[error("a registry record did not serialize: {reason}")]
    RecordSerialization { reason: String },

    #[error("a restored registry snapshot is structurally invalid: {detail}")]
    RestoreRevalidationFailed { detail: String },
}
