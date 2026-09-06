//! The registry's refusal vocabulary.
//!
//! Every variant is written here, up front and complete, including the ones only one module
//! raises. A shared error enum that grows from several directions at once is a merge hazard and
//! a place for two near-identical variants to appear; there is one list, and it is this one.
//!
//! Refusals never carry secret material. A `CredentialReference` names custody; it is not a
//! credential, so it is safe to print in a refusal. No variant carries credential bytes.

use crate::domain::{
    ApplicationId, ApplicationLifecycleState, AttemptId, ConsequenceClass, CredentialEpoch,
    Environment, QuotaClass, RegistryRole, TenantId, UnixSeconds,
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
    /// the full lifetime of its identifier, including suspension, decommission and tombstone.
    #[error(
        "application {application} is owned by tenant {owning_tenant} and cannot be moved to \
         {attempted_tenant}; a reviewed tenant change registers a successor application"
    )]
    ApplicationTenantImmutable {
        application: ApplicationId,
        owning_tenant: TenantId,
        attempted_tenant: TenantId,
    },

    /// A tombstoned identifier is never reassigned.
    #[error("application identifier {application} is permanently reserved by a tombstone")]
    IdentifierReserved { application: ApplicationId },

    #[error(
        "tenant {tenant} is a system-created singleton and already owns application {existing}"
    )]
    SingletonTenantAlreadyOwnsAnApplication {
        tenant: TenantId,
        existing: ApplicationId,
    },

    /// The lifetime upper bound. A system-created singleton's one application is spent forever:
    /// tombstoning clears the current-ownership entry — it must, the record is gone — but the
    /// registry remembers the tenancy happened, and a second application under the same tenant
    /// refuses for the tenant's whole lifetime, not only while the first application lives.
    #[error(
        "tenant {tenant} is a system-created singleton and already held its one application \
         ({held}); a second is refused for the tenant's lifetime"
    )]
    SingletonTenantAlreadyHeldItsApplication {
        tenant: TenantId,
        held: ApplicationId,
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

    // -- succession ----------------------------------------------------------------------
    #[error(
        "successor registration requires predecessor {predecessor} to be decommissioning or \
         tombstoned, not {state:?}"
    )]
    SuccessorRequiresRetiredPredecessor {
        predecessor: ApplicationId,
        state: ApplicationLifecycleState,
    },

    /// A successor never inherits credentials, grants, memberships, handles, subscriptions or
    /// idempotency coordinates. Reuse of any of them is release-blocking.
    #[error("successor of {predecessor} reuses predecessor {what}, which never carries over")]
    SuccessorMustNotReusePredecessorMaterial {
        predecessor: ApplicationId,
        what: &'static str,
    },

    #[error("application {application} has no predecessor to succeed")]
    PredecessorNotFound { application: ApplicationId },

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

    /// Reactivation is never automatic after time elapses or payment resumes.
    #[error("reactivating {application} requires a new credential epoch")]
    ReactivationRequiresNewCredentialEpoch { application: ApplicationId },

    #[error("application {application} is tombstoned and can never transition again")]
    TerminalStateImmutable { application: ApplicationId },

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
    #[error("application {application} has no credential epoch {epoch}")]
    CredentialEpochNotFound {
        application: ApplicationId,
        epoch: CredentialEpoch,
    },

    #[error("credential epoch {epoch} of {application} is {state:?}, not active")]
    CredentialEpochNotActive {
        application: ApplicationId,
        epoch: CredentialEpoch,
        state: crate::domain::CredentialEpochState,
    },

    #[error("credential epoch {epoch} of {application} is already revoked")]
    CredentialAlreadyRevoked {
        application: ApplicationId,
        epoch: CredentialEpoch,
    },

    /// Shared credentials across applications or environments are prohibited outright.
    #[error(
        "credential reference {reference} is already bound to application {bound_to}; \
         credentials are never shared across applications"
    )]
    CredentialSharedAcrossApplications {
        reference: String,
        bound_to: ApplicationId,
    },

    #[error(
        "credential reference {reference} is already bound in {bound_in}; credentials are never \
         shared across environments"
    )]
    CredentialSharedAcrossEnvironments {
        reference: String,
        bound_in: Environment,
    },

    /// An expiry that precedes its own creation yields a credential that is never accepted.
    /// That is a configuration mistake, and a silently useless credential is worse than a
    /// refusal: it fails at first use, far from its cause.
    #[error("credential expiry is unusable: {detail}")]
    CredentialExpiryInvalid { detail: String },

    #[error("an overlapping rotation window must be declared explicitly")]
    RotationWindowNotDeclared,

    #[error("the declared rotation window is unusable: {detail}")]
    RotationWindowInvalid { detail: String },

    #[error("application {application} has no active credential epoch")]
    NoActiveCredential { application: ApplicationId },

    /// The presented reference is bound to no application at all.
    ///
    /// Distinct from [`Self::NoActiveCredential`], which is about an application whose
    /// credentials have lapsed. An unbound reference names nothing, so a refusal about it
    /// cannot name an application — an earlier version invented a placeholder identifier to
    /// fill this field, which could collide with a real application of that name.
    #[error("credential reference {reference} is bound to no application")]
    CredentialReferenceUnknown { reference: String },

    #[error("credential epoch numbering for {application} is exhausted")]
    CredentialEpochExhausted { application: ApplicationId },

    // -- policy, quota and capability ----------------------------------------------------
    /// Unresolved or contradictory policy makes the action unavailable, never permitted.
    #[error("no effective policy version resolves for {application}")]
    PolicyVersionUnresolved { application: ApplicationId },

    /// Tenant or application configuration may narrow but never widen superior authority.
    #[error("configuration would widen superior authority: {detail}")]
    PolicyWidensSuperiorAuthority { detail: String },

    #[error("quota profile does not declare the {missing:?} class")]
    QuotaProfileIncomplete { missing: QuotaClass },

    #[error("requested consequence class {requested:?} exceeds the declared ceiling {ceiling:?}")]
    ConsequenceCeilingExceeded {
        ceiling: ConsequenceClass,
        requested: ConsequenceClass,
    },

    #[error("application {application} has not declared the capability {capability}")]
    CapabilityNotDeclared {
        application: ApplicationId,
        capability: String,
    },

    // -- roles ---------------------------------------------------------------------------
    #[error("the role {presented:?} is not competent for {action}")]
    RoleNotCompetent {
        action: &'static str,
        presented: RegistryRole,
    },

    #[error("the role {role:?} may never reach subject or evidence data through the registry")]
    RoleMayNotReachSubjectData { role: RegistryRole },

    // -- bounds --------------------------------------------------------------------------
    #[error("the registry already holds its maximum of {limit} {what}")]
    RegistryCapacityExhausted { what: &'static str, limit: usize },

    // -- snapshots -----------------------------------------------------------------------
    /// The singleton lower bound, enforced at the persistence boundary. A snapshot is the
    /// contract's durable state, and a system-created singleton tenant necessarily exists for a
    /// moment before its application does; that window is legal in memory, but nothing in it
    /// may be sealed.
    #[error(
        "the registry cannot be sealed while system-created singleton tenant {tenant} holds \
         no application"
    )]
    SingletonTenantAwaitingApplication { tenant: TenantId },

    #[error("snapshot authority refused: {detail}")]
    SnapshotAuthorityRefused { detail: String },

    #[error("snapshot signature invalid: {detail}")]
    SnapshotSignatureInvalid { detail: String },

    #[error("a registry record did not serialize: {reason}")]
    RecordSerialization { reason: String },

    #[error("a restored registry snapshot is structurally invalid: {detail}")]
    RestoreRevalidationFailed { detail: String },
}
