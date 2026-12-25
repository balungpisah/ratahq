//! Typed, fail-closed identity failures.
//!
//! Every variant is a refusal. Nothing here degrades into a default person, a defaulted
//! membership state, a silently reactivated relation, or a partially applied merge. Two
//! refusals are deliberately non-enumerating: [`IdentityError::BindingKeyReserved`] and
//! [`IdentityError::PairReservationHeld`] name only what the caller already presented, never
//! the other canonical subject that holds the reservation.

use thiserror::Error;

/// Reason class recorded on a refused create-or-bind ceremony: proof was missing, stale, or
/// below the policy's admissible class.
pub const REASON_CEREMONY_INSUFFICIENT_PROOF: &str = "ceremony-insufficient-proof";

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
    /// A close named a resolution case that is not the person's open one.
    #[error("subject {subject} has no open resolution case {case}")]
    ResolutionCaseAbsent { case: String, subject: String },
    /// A merge case identifier was reused, or a split named a merge that never happened.
    #[error("merge case {case} {detail}")]
    MergeCaseRefused { case: String, detail: String },
    /// A merge or a recorded compromise named somebody who no longer stands for themselves:
    /// merged away, retired or refused. Only adjudicators can cause it, so `now` says who stands
    /// for them, or which split must be repeated before anybody can say so.
    #[error("subject {subject} is {state}; {now}")]
    PersonStandsNoMore {
        subject: String,
        state: &'static str,
        now: String,
    },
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
    /// The listed chain cannot establish who left after a previous split.
    #[error(
        "It is unknown who left this membership. An ambiguous assignment separates the two people without opening a membership for either."
    )]
    SplitDepartureUndecided,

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
    /// A rehydrated aggregate failed an invariant recheck on load. Decoding is not trusted to
    /// preserve the register's invariants, so stored state that violates one is refused rather
    /// than installed as live state.
    #[error("restored identity register is invalid: {detail}")]
    RestoreInvariantViolated { detail: String },
    /// The constitutional bootstrap refused to mint a role it must never grant. The
    /// subject-controller role exists only inside a [`crate::subject::SubjectCapability`],
    /// minted from a verified login of that exact subject; no operator, adjudicator, or
    /// in-process caller can be granted it.
    #[error("the {role} role cannot be granted by the constitutional bootstrap")]
    RoleNotGrantable { role: &'static str },
    /// A subject command named a person, membership, or binding other than the one its
    /// subject capability was minted for, or the capability's epochs or session class no
    /// longer match current state. The refusal never says which other record exists.
    #[error("subject capability does not authorize {action}: {reason}")]
    SubjectMismatch {
        action: &'static str,
        reason: &'static str,
    },
    /// A verified login could not be turned into a subject capability of the requested
    /// session class. Non-enumerating: the reason is a fixed class, never a record id.
    #[error("subject capability refused: {reason}")]
    SubjectCapabilityRefused { reason: &'static str },
    /// A subject action that needs step-up (plan §4) was presented without a fresh step-up
    /// for exactly that action: none, another action's, or older than
    /// [`crate::subject::STEP_UP_MAX_AGE_SECONDS`].
    #[error("subject action {action} requires a fresh step-up")]
    SubjectStepUpRequired { action: &'static str },
    /// A recovery code, its attempt or its contest was refused. Non-enumerating: an unknown
    /// code, a wrong secret, a consumed set and a person who cannot begin look the same.
    #[error("recovery refused: {reason}")]
    RecoveryRefused { reason: &'static str },
    /// A recovery cannot complete before its quarantine ends.
    #[error("the recovery quarantine is still running")]
    RecoveryQuarantineActive,
    /// A contested recovery never completes.
    #[error("the recovery was contested")]
    RecoveryContested,
    /// The adjudicator recorded the compromise this recovery answers (no investigate-and-
    /// approve).
    #[error("this adjudicator may not complete this recovery")]
    RecoveryAdjudicatorConflict,
    /// A per-application provider route declaration failed validation or conflicts with
    /// registered state.
    #[error("provider route refused: {reason}")]
    ProviderRouteRefused { reason: String },
    /// A provider route command conflicts with registered state: the route id is taken, the
    /// route is withdrawn, or the key set is unchanged.
    #[error("provider route conflict: {reason}")]
    ProviderRouteConflict { reason: &'static str },
    /// A command named a provider route that is not registered for the application.
    #[error("no provider route {route} for application {application}")]
    ProviderRouteUnknown { application: String, route: String },
    /// A tenant administrator named an application its tenant does not own. Tenants never
    /// manage another tenant's provider trust material.
    #[error("application {application} is not owned by the caller's tenant")]
    ProviderRouteForeignTenant { application: String },
    /// An invitation could not be issued or redeemed. Non-enumerating: an unknown, expired,
    /// consumed or foreign invitation all refuse with the same shape.
    #[error("invitation refused: {reason}")]
    InvitationRefused { reason: &'static str },
    /// A passkey command was refused.
    #[error("passkey refused: {refusal}")]
    PasskeyRefused {
        refusal: crate::passkey::PasskeyRefusal,
    },
    /// A person links an account only while they have saved recovery codes for RataHQ itself.
    #[error("linking an account needs saved recovery codes")]
    LinkNeedsRecoveryCodes,
    /// The person already has an account in this application, and nobody has two.
    #[error("this person already has an account in {application}")]
    AccountAlreadyHeld { application: String },
    /// The account cannot be unlinked now.
    #[error("the account cannot be unlinked: {refusal}")]
    UnlinkRefused {
        refusal: crate::membership::UnlinkRefusal,
    },
    /// Whoever leaves RataHQ says for each linked account whether to unlink or to leave it. Some
    /// are missing, or one named is none of theirs.
    #[error("leaving RataHQ needs a decision for each linked account")]
    LinkedAccountsUndecided,
    /// The application asked for a permission on an account whose person linked it. Only they
    /// give one from then on.
    #[error("the account is linked: only its person permits its use")]
    PermissionNeedsPerson,
    /// A sign-in that confirms only its own membership asked for something that concerns the
    /// whole person, who has other accounts.
    #[error("{action} needs a RataHQ sign-in, because this person has other accounts")]
    ConfirmsOneMembership { action: &'static str },
    /// The person linked their account in this application, so no sign-in of the application
    /// opens anything for them any more.
    #[error("the account in {application} is linked: its own sign-in has ended")]
    ProductSignInEnded { application: String },
    /// A command about the return of an account was refused.
    #[error("account return refused: {refusal}")]
    ReturnRefused {
        refusal: crate::account_return::ReturnRefusal,
    },
    /// An ID token failed offline verification against the route's pinned trust material.
    #[error("provider login refused: {reason}")]
    ProviderLoginRefused { reason: &'static str },
}

impl From<ratahq_engine::EngineError> for IdentityError {
    /// Canonical subject identifiers are validated by the engine crate, which owns
    /// [`ratahq_engine::SubjectId`]. Its refusal is carried through unchanged rather than
    /// re-described, so one identifier vocabulary is in force across both crates.
    fn from(error: ratahq_engine::EngineError) -> Self {
        let ratahq_engine::EngineError::InvalidIdentifier { field, reason } = error;
        Self::InvalidIdentifier { field, reason }
    }
}
