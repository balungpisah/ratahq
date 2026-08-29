//! Canonical human identity, application membership, and conflict lifecycle.
//!
//! This crate implements the contract in
//! `knowledge/architecture/identity-context-and-external-account-binding.md` for the
//! readiness row *Identity and access / canonical human, membership, and conflict lifecycle*.
//! A canonical [`ratahq_engine::SubjectId`] denotes exactly one actual human; an application
//! membership binds that human to exactly one application, and therefore to that
//! application's one immutable owning tenant; an external principal or application account
//! binds to exactly one canonical subject.
//!
//! Everything is deterministic (`BTreeMap`/`BTreeSet` ordering everywhere), fail-closed
//! (missing, conflicting, or uncertain input refuses with a typed error and is never
//! defaulted), and journalled (every accepted transition appends one
//! [`event::IdentityEvent`] with a monotonic sequence, so a store adapter can persist the log
//! later).
//!
//! # What the types themselves enforce
//!
//! - **Authentication is never proof of uniqueness, truth, or authorization.**
//!   [`domain::AuthenticatedPrincipal`] is the whole result of a login and has no accessor
//!   that yields a subject, a membership, or an authority. The only route from it to a
//!   canonical person is [`register::IdentityRegister::create_or_bind`], which records which
//!   of the four ceremony branches was taken.
//! - **Callers cannot choose an external namespace.** [`domain::ExternalPrincipalRef`] has no
//!   public constructor; only a versioned [`domain::ProviderAdapter`] mints one, and it
//!   selects the namespace tag and value itself.
//! - **Uncertainty cannot multiply portable influence.**
//!   [`person::PortableInfluenceEligibility`] has no public constructor either, so a
//!   trust-side caller cannot hold one it did not obtain from a passing
//!   [`register::IdentityRegister::influence_eligibility`] check. Provisional, suspected
//!   duplicate, contested, non-current control, and a non-active participation epoch each
//!   refuse with their own reason class.
//! - **Invalid lifecycle transitions do not exist.** [`membership::next_membership_state`]
//!   and [`membership::next_binding_state`] are total functions over the card's tables; an
//!   edge that is not in the table returns `None` and the command refuses.
//! - **A false merge is repairable without claim laundering.**
//!   [`register::MergeRecord`] retains, per relation, the human it belonged to before the
//!   merge, and [`register::IdentityRegister::split_merge`] refuses to assign a relation to
//!   any other human.
//!
//! # Cross-application non-correlation: the honest Level-A scope
//!
//! An application receives only [`membership::ApplicationMembershipView`] — a per-application
//! [`domain::MembershipHandle`], the membership state, its two epochs, a coarsened
//! participation status, and that membership's own presentation aliases. No canonical
//! subject, participation epoch, internal membership ID, tenant, or other membership's alias
//! appears in it, and two applications holding views of the same human share no field value.
//!
//! What that claim does **not** cover, in this wave:
//!
//! - handles are derived deterministically from one operator-held
//!   [`domain::HandleDerivationKey`]. A party holding that key can correlate handles across
//!   applications. The operator already owns the canonical subject, so this adds no authority
//!   the operator lacks — but it is a key, and it is not held under a custody boundary here;
//! - a provider-public or tenant-scoped external key can be reserved by a membership in
//!   another application. Resolution reports that as `unbound` rather than disclosing the
//!   other application, but the subsequent create then refuses with a conflict, so a
//!   determined caller can distinguish "never seen" from "reserved elsewhere" behaviourally.
//!   Closing that channel requires application-scoped provider namespaces, which the adapter
//!   contract supports and this crate does not mandate;
//! - timing, error-shape, log, metric, support-tool, and export channels are outside a
//!   library and are not evidenced here at all. The row's paired privacy tests against a real
//!   deployment remain open.
//!
//! # Modeled as a boundary, not implemented
//!
//! - **Dependency fencing.** [`event::DependencyFence`] declares what each transition
//!   requires to be revoked, closed, or invalidated. Sessions, OAuth artifacts,
//!   subscriptions, deliveries, projections, and caches belong to modules that do not exist
//!   yet; this crate records the requirement and performs none of it.
//! - **The tenant and application registry.** `ApplicationId -> TenantId` is consumed through
//!   [`register::IdentityRegister::register_application`]. Application records, lifecycle,
//!   credentials, quotas, and genesis are a later wave.
//! - **The full canonical-person contract.** `PersonControlRisk`, `ControllerGrant`,
//!   `PersonDataDisposition`, retention, and erasure are represented here only by the
//!   [`person::ControlState`] axis and the `tombstoned` terminal states.
//! - **Participation epochs.** Modeled as an identifier plus a status with one reservation
//!   per subject; the epoch aggregate's own lifecycle is a separate card.
//! - **Cryptographic proof.** [`domain::ProofClass`] records what class of proof a caller
//!   asserts it performed. This crate verifies no signature, token, or challenge; OAuth and
//!   passkey verification live behind the versioned adapters and in `ratahq-authn`.
//! - **Concurrency and storage.** Every command here is a single-threaded mutation of an
//!   in-memory aggregate. Serializable reservation under real concurrency, crash/retry, and
//!   restore reconciliation are store-adapter obligations and are not evidenced.
//!
//! # What this crate does not claim
//!
//! It does not prove that two signups are or are not the same biological person, and it never
//! treats a name, email, device, activity, or graph similarity as identity truth: no such
//! input exists in its API. A duplicate canonical record is a possible integrity defect to
//! investigate and repair, never a legitimate way to multiply portable trust and never, by
//! suspicion alone, evidence of fraud.

pub mod domain;
pub mod error;
pub mod event;
pub mod membership;
pub mod person;
pub mod register;

pub use domain::{
    AdapterScope, ApplicationAccountRef, ApplicationId, ApplicationRole, AuthenticatedPrincipal,
    BindingId, BindingKey, ExternalPrincipalRef, HandleDerivationKey, MembershipHandle,
    MembershipId, NamespaceScopeKind, NamespaceVersion, ParticipationEpochId, PresentationAlias,
    ProofClass, ProviderAdapter, ProviderIssuer, ProviderKind, ProviderSubject, ResolutionCaseId,
    TenantId,
};
pub use error::IdentityError;
pub use event::{
    DependencyFence, IdentityActor, IdentityActorRole, IdentityEvent, IdentityEventKind,
};
pub use membership::{
    ApplicationMembershipView, BindingCause, BindingRecord, BindingState, BindingTransition,
    BoundedParticipationStatus, CreationRoute, MembershipRecord, MembershipState,
    MembershipTransition, next_binding_state, next_membership_state,
};
pub use person::{
    ControlState, ParticipationEpochRecord, ParticipationEpochStatus, PersonDisposition,
    PersonRecord, PortableInfluenceEligibility, ResolutionState, UncertaintyState,
};
pub use register::{
    CeremonyBranch, CeremonyRecord, CreateOrBindRequest, DuplicateRiskDecision, IdentityRegister,
    MergeAuthorization, MergeBindingOutcome, MergeMembershipOutcome, MergeRecord, MergedBinding,
    MergedMembership, ResolutionOutcome, SplitAssignment, SplitAuthorization,
};
