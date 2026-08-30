//! Typed, fail-closed identity failures.
//!
//! Every variant is a refusal. Nothing here degrades into a default person, a defaulted
//! membership state, a silently reactivated relation, or a partially applied merge. Two
//! refusals are deliberately non-enumerating: [`IdentityError::BindingKeyReserved`] and
//! [`IdentityError::PairReservationHeld`] name only what the caller already presented, never
//! the other canonical subject that holds the reservation.

use thiserror::Error;

/// Reason classes for a refused portable-influence query. They are stable operator-facing
/// tokens so a trust-side refusal can be compared against the identity fact that caused it.
///
/// The subject has no person record at all.
pub const REASON_INFLUENCE_SUBJECT_UNKNOWN: &str = "influence-subject-unknown";
/// The person root is still `provisional`: creation happened, adjudication did not.
pub const REASON_INFLUENCE_PERSON_PROVISIONAL: &str = "influence-person-provisional";
/// An open resolution case holds the person as a suspected duplicate.
pub const REASON_INFLUENCE_SUSPECTED_DUPLICATE: &str = "influence-suspected-duplicate";
/// An open resolution case holds the person as contested.
pub const REASON_INFLUENCE_CONTESTED: &str = "influence-contested";
/// The person root is superseded, refused, or retired: it is not a current canonical human.
pub const REASON_INFLUENCE_PERSON_NOT_CANONICAL: &str = "influence-person-not-canonical";
/// Person control is held for recovery, compromised, or absent.
pub const REASON_INFLUENCE_CONTROL_NOT_CURRENT: &str = "influence-control-not-current";
/// The person's current participation epoch is not active.
pub const REASON_INFLUENCE_EPOCH_NOT_ACTIVE: &str = "influence-participation-epoch-not-active";

/// Reason classes recorded on a refused or deferred create-or-bind ceremony.
///
/// The caller declined the ceremony or the participant abandoned it.
pub const REASON_CEREMONY_CANCELLED: &str = "ceremony-cancelled";
/// Proof was missing, stale, or below the policy's admissible class.
pub const REASON_CEREMONY_INSUFFICIENT_PROOF: &str = "ceremony-insufficient-proof";
/// The provider adapter could not answer; nothing may be guessed from its silence.
pub const REASON_CEREMONY_PROVIDER_UNAVAILABLE: &str = "ceremony-provider-unavailable";

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum IdentityError {
    /// An identifier failed canonical validation before any lifecycle work started.
    #[error("invalid identifier for {field}: {reason}")]
    InvalidIdentifier { field: &'static str, reason: String },
    /// A provider adapter cannot construct a canonical external key for the requested
    /// namespace scope. Identity fails closed rather than inventing a scope value.
    #[error("namespace scope is unsupported for this adapter: {detail}")]
    NamespaceUnsupported { detail: String },
    /// The Identity owner consumes `ApplicationId -> TenantId` from the registry and cannot
    /// invent it. An unregistered application has no owning tenant here.
    #[error("application {application} has no registry-resolved owning tenant")]
    ApplicationNotRegistered { application: String },
    /// An application's owning tenant is immutable for the lifetime of its `ApplicationId`.
    /// A tenant change is a successor application, never a mutation.
    #[error(
        "application {application} is owned by tenant {owning_tenant}; \
         it cannot be re-registered under {attempted_tenant}"
    )]
    ApplicationTenantImmutable {
        application: String,
        owning_tenant: String,
        attempted_tenant: String,
    },
    /// A login named a provider adapter that no privileged actor has registered. A caller
    /// cannot declare its own adapter into existence, so an unregistered provider mints
    /// nothing rather than falling back to a caller-supplied namespace declaration.
    #[error("no registered provider adapter for {provider_kind} at issuer {canonical_issuer}")]
    ProviderAdapterNotRegistered {
        provider_kind: String,
        canonical_issuer: String,
    },
    /// One (kind, canonical issuer) has exactly one registered adapter. Re-registering it would
    /// silently retarget every key already minted under the previous declaration; a namespace
    /// change is an explicit version advance instead.
    #[error(
        "a provider adapter for {provider_kind} at issuer {canonical_issuer} is already \
         registered; advance its namespace version instead of re-registering it"
    )]
    ProviderAdapterAlreadyRegistered {
        provider_kind: String,
        canonical_issuer: String,
    },
    /// A binding transition is legal in the binding table but illegal for the state of the
    /// membership the binding belongs to. A binding is subordinate to its membership: it can
    /// never be more alive than the relation it hangs off.
    #[error(
        "binding {binding} cannot {transition} while its membership {membership} is \
         {membership_state}"
    )]
    BindingMembershipStateIllegal {
        binding: String,
        membership: String,
        membership_state: &'static str,
        transition: &'static str,
    },
    /// A command named a canonical subject with no person record.
    #[error("no person record for subject {subject}")]
    UnknownSubject { subject: String },
    /// Person creation named a canonical subject that already exists. One human is intended
    /// to have at most one active canonical ID; a second create is never a silent bind.
    #[error("subject {subject} already has a person record")]
    SubjectAlreadyExists { subject: String },
    /// A create branch found an existing pair-reserving membership. Create is disjoint from
    /// reactivate: it returns the existing relation's state and never revives it.
    ///
    /// The subject named here is the one the caller already proved control of, so this
    /// refusal enumerates nothing the caller did not supply.
    #[error(
        "subject {subject} already holds a {state} membership in application {application}; \
         create does not reactivate"
    )]
    PairReservationHeld {
        subject: String,
        application: String,
        state: &'static str,
    },
    /// The exact principal or account key is already reserved to a membership. The holder's
    /// canonical subject is deliberately not disclosed: a conflict reveals no other person.
    #[error("external key {key} is already reserved in its exact namespace")]
    BindingKeyReserved { key: String },
    /// A command named a membership that does not exist.
    #[error("no membership record for {membership}")]
    UnknownMembership { membership: String },
    /// A command named a binding that does not exist.
    #[error("no binding record for {binding}")]
    UnknownBinding { binding: String },
    /// The membership state machine has no edge for this transition. Illegal transitions are
    /// refused by the table, never approximated by the nearest legal one.
    #[error("membership {membership} cannot {transition} from state {from}")]
    InvalidMembershipTransition {
        membership: String,
        from: &'static str,
        transition: &'static str,
    },
    /// The binding state machine has no edge for this transition.
    #[error("binding {binding} cannot {transition} from state {from}")]
    InvalidBindingTransition {
        binding: String,
        from: &'static str,
        transition: &'static str,
    },
    /// The actor's role does not carry the authority this action requires. Application
    /// operators, tenant administrators, and support personnel never become person-identity
    /// authorities through their ordinary roles.
    #[error("action {action} requires the {required} role; the actor presented {presented}")]
    AuthorityInsufficient {
        action: &'static str,
        required: &'static str,
        presented: &'static str,
    },
    /// A portable-influence query refused. Uncertainty never multiplies portable influence,
    /// and the refusal is the answer rather than a zeroed or defaulted eligibility.
    #[error("subject {subject} is not eligible for portable influence ({reason_class})")]
    InfluenceIneligible {
        subject: String,
        reason_class: &'static str,
    },
    /// The person has no participation-epoch record, so no membership can bind an epoch.
    #[error("subject {subject} has no participation-epoch record")]
    ParticipationEpochAbsent { subject: String },
    /// A transition presented a participation epoch that is not the subject's exact current
    /// one. The epoch is revalidated at every authoritative transition.
    #[error("membership {membership} binds participation epoch {bound}, not the current {current}")]
    ParticipationEpochMismatch {
        membership: String,
        bound: String,
        current: String,
    },
    /// A membership may enter `active` only under an active participation epoch.
    #[error("participation epoch {epoch} is {status}, so no membership may become active")]
    ParticipationEpochNotActive { epoch: String, status: &'static str },
    /// An authenticated principal was presented to an application other than the one its
    /// bounded control proof was established for.
    #[error("authenticated principal is scoped to application {scoped}, not {presented}")]
    ApplicationScopeMismatch { scoped: String, presented: String },
    /// A resolution case identifier is already open for this person.
    #[error("resolution case {case} is already open for subject {subject}")]
    ResolutionCaseOpen { case: String, subject: String },
    /// A close or exit named a resolution case that is not the person's open one.
    #[error("subject {subject} has no open resolution case {case}")]
    ResolutionCaseAbsent { case: String, subject: String },
    /// A merge case identifier was reused, or a split named a merge that never happened.
    #[error("merge case {case} {detail}")]
    MergeCaseRefused { case: String, detail: String },
    /// A split tried to assign a membership to a human other than the one it belonged to
    /// before the erroneous merge. Repair reattributes; it never launders a relation, and
    /// with it a claim history, onto a different person.
    #[error(
        "split would launder membership {membership}: it originated with {origin_subject} \
         and cannot be assigned to {attempted_subject}"
    )]
    ClaimLaunderingRefused {
        membership: String,
        origin_subject: String,
        attempted_subject: String,
    },
    /// A split left a merged-in membership unassigned. Silence is not an assignment; the
    /// whole split refuses rather than leaving a relation attributed by accident.
    #[error("split assignment is incomplete: membership {membership} was not assigned")]
    SplitAssignmentIncomplete { membership: String },
    /// A split named a membership the recorded merge never touched.
    #[error("split names membership {membership}, which merge case {case} did not move")]
    SplitAssignmentForeign { membership: String, case: String },
    /// Person control is not current, so no ordinary person-mediated transition may proceed.
    #[error("subject {subject} is under {control} control and cannot {action}")]
    ControlNotCurrent {
        subject: String,
        control: &'static str,
        action: &'static str,
    },
    /// An internal non-reassignment invariant was about to be broken: a membership handle or
    /// identifier was about to be issued twice. The register refuses instead of reusing it.
    #[error("identifier or handle {value} would be reassigned")]
    IdentifierReassignment { value: String },
    /// A structure could not be encoded to its canonical bytes, so no deterministic record
    /// exists and nothing is journalled.
    #[error("identity record could not be serialized: {reason}")]
    RecordSerialization { reason: String },
    /// A monotonic ordinal counter reached its representable ceiling. The register refuses to
    /// allocate rather than wrapping to a reused value or panicking on overflow.
    #[error("the {counter} ordinal counter has reached its ceiling and cannot advance")]
    OrdinalCeilingReached { counter: &'static str },
    /// A rehydrated aggregate failed an invariant recheck during `restore`. Deserialization is
    /// not trusted to preserve the register's invariants, so a snapshot that violates one is
    /// refused rather than installed as live state.
    #[error("restored identity register is invalid: {detail}")]
    RestoreInvariantViolated { detail: String },
    /// A configured snapshot verification key is malformed.
    #[error("snapshot authority refused: {detail}")]
    SnapshotAuthorityRefused { detail: String },
    /// A sealed snapshot signature is missing or does not verify.
    #[error("snapshot signature invalid: {detail}")]
    SnapshotSignatureInvalid { detail: String },
}

impl From<ratahq_engine::EngineError> for IdentityError {
    /// Canonical subject identifiers are validated by the engine crate, which owns
    /// [`ratahq_engine::SubjectId`]. Its refusal is carried through unchanged rather than
    /// re-described, so one identifier vocabulary is in force across both crates.
    fn from(error: ratahq_engine::EngineError) -> Self {
        match error {
            ratahq_engine::EngineError::InvalidIdentifier { field, reason } => {
                Self::InvalidIdentifier { field, reason }
            }
            other => Self::InvalidIdentifier {
                field: "subject_id",
                reason: other.to_string(),
            },
        }
    }
}
