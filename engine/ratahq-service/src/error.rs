//! The service's refusal vocabulary.
//!
//! Every variant names a refusal the service makes on its own account. Refusals that belong to
//! a wave-one library are carried through unchanged rather than re-worded, so an operator
//! reading a service refusal can still find the library rule that produced it.

use ratahq_authn::{error::AuthnError, session::SessionRejection};
use ratahq_authz::{decision::PermitStaleness, error::AuthzError};
use ratahq_identity::error::IdentityError;

/// Why the service refused.
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    /// Startup refused before any state existed.
    #[error("service custody refused: {detail}")]
    CustodyRefused { detail: String },

    /// Startup refused for a reason other than custody.
    #[error("service start refused: {detail}")]
    StartRefused { detail: String },

    /// The presented session did not verify. The library's rejection is carried verbatim.
    #[error("session refused: {rejection:?}")]
    SessionRefused { rejection: SessionRejection },

    /// The session verified, but no principal is enrolled for its subject binding.
    ///
    /// A verified session proves who authenticated. It does not prove what they may do. A
    /// subject binding with no enrolled principal has no role at all, and the service will not
    /// invent one.
    #[error("no principal is enrolled for the presented subject binding")]
    PrincipalNotEnrolled,

    /// A maintenance token minted by one running instance was presented to another.
    ///
    /// The token binds to a digest over the key authority AND the instance id it was minted
    /// under, so this refusal covers two instances that share custody secrets but were
    /// configured with distinct instance ids, as well as instances under different keys.
    #[error("this maintenance token belongs to a different service instance")]
    MaintenanceTokenForeign,

    /// Ordinary durable commands cannot create the registry's initial state. Genesis must be
    /// completed through the typed, plan-bound operation first.
    #[error("the durable registry has not completed typed genesis")]
    GenesisRequired,

    /// This startup was not configured with a local approval for durable genesis.
    #[error("this service startup has no local genesis approval")]
    GenesisApprovalMissing,

    /// The public call did not match the exact locally approved attempt and complete plan.
    #[error("the genesis attempt or complete plan does not match local startup approval")]
    GenesisApprovalMismatch,

    /// The private capability did not match the attempt and complete-plan digest it authorized.
    #[error("the private genesis capability does not match this attempt and plan")]
    GenesisCapabilityMismatch,

    /// The store acknowledged or revealed a different revision from the exact publication
    /// revision staged into the durable genesis disposition.
    #[error(
        "genesis was staged for publication revision {expected}, but the store returned {found}"
    )]
    GenesisPublicationRevisionMismatch {
        expected: ratahq_store::SnapshotRevision,
        found: ratahq_store::SnapshotRevision,
    },

    /// An ordinary command attempted to alter the immutable completed genesis disposition.
    #[error("an ordinary command attempted to change the immutable genesis disposition")]
    GenesisDispositionChanged,

    /// The permission presented authorizes a different action than the command performs.
    ///
    /// Authorizing "view-status" and then registering a tenant is the substitution this
    /// refuses: a decision is about one action, and the effect must be that action.
    #[error("{action} requires a permission for that action, but {presented} was presented")]
    ActionMismatch {
        action: &'static str,
        presented: String,
    },

    /// The permission authorizes one tenant and application; the command names another.
    ///
    /// The action string matched, which is what made this reachable: two different targets can
    /// share one action name, so checking the action alone lets a permit for A change B.
    #[error("{action} is authorized for {authorized} but was attempted against {attempted}")]
    TargetMismatch {
        action: &'static str,
        authorized: String,
        attempted: String,
    },

    /// The enrolled principal's role is not competent for the requested command.
    #[error("the enrolled role {presented} is not competent for {action}")]
    RoleNotCompetent {
        action: &'static str,
        presented: &'static str,
    },

    /// The policy decision point denied the request.
    #[error("authorization denied for {action}: {reason}")]
    AuthorizationDenied {
        action: &'static str,
        reason: String,
    },

    /// The permit went stale between the decision and the effect.
    #[error("the permit for {action} went stale before the effect: {staleness:?}")]
    PermitStale {
        action: &'static str,
        staleness: PermitStaleness,
    },

    /// A sealed directory snapshot did not verify under the configured key.
    #[error("the sealed principal directory did not verify: {detail}")]
    DirectorySignatureInvalid { detail: String },

    /// Enrolment refused.
    #[error("principal enrolment refused: {detail}")]
    EnrolmentRefused { detail: String },

    /// A wave-one library refused. Carried through unchanged.
    #[error("identity refused: {0}")]
    Identity(#[from] IdentityError),

    /// A wave-one library refused. Carried through unchanged.
    #[error("authentication refused: {0}")]
    Authn(#[from] AuthnError),

    /// A wave-one library refused. Carried through unchanged.
    #[error("authorization refused: {0}")]
    Authz(#[from] AuthzError),

    /// Confidential workload authentication or authorization refused with its stable reason.
    #[error("client authority refused: {0}")]
    ClientAuth(#[from] crate::client_auth::ClientAuthError),

    /// Stable consumer-command refusal. `code` is transport-safe and remains unchanged when
    /// details gain precision.
    #[error("consumer request refused ({code}): {detail}")]
    ConsumerRefused { code: &'static str, detail: String },

    /// The change is absent from the store as far as can be observed: either the complete state
    /// could not be made publishable (sealing refused, or it exceeds the publication budget) so
    /// no write was attempted, or every write attempt failed and each readback still saw the
    /// prior state. The latter still poisons: a readback cannot rule out a sent COMMIT landing
    /// later, so only a restart settles durable truth.
    #[error("durable write failed and the store confirms the change is absent: {detail}")]
    PersistenceFailed { detail: String },

    /// A durable write did not take effect, and that is PROVEN: the store reported a failure
    /// before its commit was sent, or exact readback confirmed the durable state is still the
    /// pre-command revision.
    ///
    /// The staged candidate was never installed, so live memory is exactly the pre-command
    /// checkpoint and still a continuation of durable truth. The service is NOT poisoned; the
    /// identical command may be retried (consumer commands through the same idempotency key).
    /// Unlike [`Self::PersistenceUnobservable`], this refusal proves the command did not take
    /// effect.
    #[error("durable write did not take effect and may be retried: {detail}")]
    PersistenceRetryable { detail: String },

    /// Another writer changed the durable registry since this service last read it.
    ///
    /// The write was fenced and did not land, so durable state is intact — but this service's
    /// memory is no longer a continuation of it. Retrying would overwrite the other writer,
    /// which is the clobber the fence exists to prevent, so the service poisons instead.
    #[error("another writer owns the durable registry: {detail}")]
    PersistenceConflict { detail: String },

    /// A durable write failed and the store could not be read back to find out whether it landed.
    ///
    /// This refusal proves nothing about whether the command took effect. Restarting reloads
    /// whatever is actually durable, which is the only way to find out.
    #[error("durable write failed and could not be observed: {detail}")]
    PersistenceUnobservable { detail: String },

    /// A durable write failed earlier, was not recoverable in process, and the service has not
    /// been restarted.
    ///
    /// Reached only after the write was retried and the store was read back. Every command
    /// refuses until a restart, which reloads the last durable state and discards whatever
    /// memory held.
    #[error("the service is poisoned by an earlier failed durable write and must be restarted")]
    Poisoned,

    /// The pre-command checkpoint could not be reinstalled after a staging failure, so live
    /// memory is uncertain relative to durable state.
    ///
    /// The wrapper poisons rather than serving memory whose continuation of durable truth is
    /// unproven; a restart reloads durable state and discards whatever memory held.
    #[error("the pre-command checkpoint could not be reinstalled: {detail}")]
    CheckpointReinstallFailed { detail: String },

    /// Reading durable state at start-up failed.
    #[error("durable state could not be read at start-up: {detail}")]
    DurableStateUnreadable { detail: String },

    /// A sealed service state's revision is not the store's current revision.
    ///
    /// The revision is inside the signed state binding, so it cannot be rewritten without
    /// invalidating the seal. Restores are fresh when the store is reachable and the revision
    /// is current: a sealed revision behind the store's would roll durable state back to an
    /// older one, and a sealed revision the store has never reached belongs to another
    /// lineage. Both refuse. An unreachable store, or one that holds no snapshot, cannot
    /// supply a current revision at all, so it refuses the same way — there is no path that
    /// skips the comparison.
    #[error("the sealed service state is stale: {detail}")]
    StaleSealedState { detail: String },

    /// The tenant and application registry refused. Carried through unchanged.
    #[error("registry refused: {0}")]
    Tenancy(#[from] ratahq_tenancy::TenancyError),
}
