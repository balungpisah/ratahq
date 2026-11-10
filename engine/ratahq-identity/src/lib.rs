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
//! Everything is deterministic (every output, error choice and stored byte follows key order;
//! the copy-on-write collections of `ratahq_state` say which iterations may not), fail-closed
//! (missing, conflicting, or uncertain input refuses with a typed error and is never
//! defaulted), and journalled (every accepted transition appends one
//! [`event::IdentityEvent`] with a monotonic sequence, so a store adapter can persist the log
//! later).
//!
//! # The governing rule: a capability is only as strong as its weakest input
//!
//! A token is unforgeable only if EVERY input to the mint that produces it is also
//! unforgeable. Removing `Deserialize` from a token while its source record keeps public
//! fields and a public constructor closes nothing at all — the forger simply builds the
//! record and calls the mint. Each capability below is therefore gated end to end: the
//! mint requires a value only the register (or a privileged registration step) can produce,
//! and every persistence path goes through a crate-private wire type plus a revalidating
//! `restore`.
//!
//! # What the types themselves enforce
//!
//! - **Authentication is never proof of uniqueness, truth, or authorization.**
//!   [`domain::AuthenticatedPrincipal`] is the whole result of a login and has no accessor
//!   that yields a subject, a membership, or an authority. The only route from it to a
//!   canonical person is [`register::IdentityRegister::create_or_bind`], which records which
//!   of the four ceremony branches was taken.
//! - **A login result cannot be constructed at all outside this crate.**
//!   [`domain::AuthenticatedPrincipal`] has no public constructor and no `Deserialize`. Its
//!   only public entry points are
//!   [`register::IdentityRegister::login_session_capability`] and the other login entries, which consume an ID token
//!   verified offline against a tenant-registered [`provider_route::ProviderRoute`], and
//!   [`register::IdentityRegister::authenticate_account_login`], which only the operator
//!   provisioning role may call and which requires the registry-consumed
//!   `ApplicationId -> TenantId` fact.
//! - **Person-mediated commands are bound to one subject.** Leave, close-departure, link,
//!   unlink and begin-recovery take a [`subject::SubjectCapability`], minted only by
//!   [`register::IdentityRegister::login_session_capability`] from a verified provider login and
//!   refused for any other person, membership, binding or moved epoch. The constitutional
//!   bootstrap cannot grant the subject-controller role.
//! - **Callers cannot choose an external namespace.** [`domain::ExternalPrincipalRef`] has no
//!   public constructor; only [`domain::ProviderAdapter`] mints one, and an adapter itself has
//!   no public constructor and no `Deserialize`. An adapter exists only because a tenant
//!   administrator or the constitutional policy authority registered a
//!   [`domain::ProviderAdapterConfig`] through
//!   [`register::IdentityRegister::register_provider_adapter`]. The scope kind, sector,
//!   issuer, and canonicalization version are that operator's declaration, never a per-login
//!   input, and the tenant a `tenant`-scoped namespace uses is the register's own resolved
//!   owning tenant.
//! - **Invalid lifecycle transitions do not exist.** [`membership::next_membership_state`]
//!   and [`membership::next_binding_state`] are total functions over the card's tables; an
//!   edge that is not in the table returns `None` and the command refuses. A binding
//!   transition is additionally refused when it is illegal for the state of the membership the
//!   binding hangs off, so a binding can never be more alive than its relation.
//! - **A false merge is repairable without claim laundering.**
//!   [`register::MergeRecord`] retains, per relation, the human it belonged to before the
//!   merge, and [`register::IdentityRegister::split_merge`] refuses to assign a relation to
//!   any other human. A split releases the reservation of every definitively reattributed
//!   binding that still holds one, in whatever legal state it is in.
//! - **No counter wraps and no command half-applies.** Every monotonic counter — ordinals,
//!   person epochs, membership epochs, binding epochs, binding revisions, rejoin ordinals, and
//!   the event sequence — is `checked_add`-guarded, refuses the advance that would publish
//!   unrestorable `u64::MAX`, and is validated BEFORE the first mutation of its command.
//!   Multi-record commands prove every refusal before their first write; merge and split, whose
//!   chains of individually authorized transitions are not preflighted as a whole, run on a
//!   working copy committed only on full success. Every successful seal restores.
//! - **No decision reads the event journal.** It is a bounded recent window
//!   ([`register::MAX_RETAINED_IDENTITY_EVENTS`]) for a store adapter; every fact a command
//!   needs (who recorded a compromise, which bindings a departure fenced) is state. Restore
//!   reads it once, for a snapshot written before those facts were state: each is taken
//!   from the retained journal where it is still there, and a compromise whose recorder is
//!   gone admits no recovery until it is recorded again.
//!
//! # What restore does and does not recheck
//!
//! [`register::IdentityRegister`] has no `Deserialize`. Public rehydration goes through
//! [`register::IdentityRegister::restore_sealed`], which verifies a domain-separated ed25519
//! signature and then maps a crate-private snapshot into the live aggregate and rechecks: that every keyed map is filed under the identity its own record
//! carries (a person under its own subject, a membership under its own membership ID, a binding
//! under its own binding ID, a merge under its own case), so a lookup can never answer with a
//! record naming something other than what was asked for; every ordinal counter and every
//! per-record epoch against its ceiling; every pair reservation and key reservation in both
//! directions; that every membership names a known person; that every membership handle is exactly the one the
//! register's own deriver produces from that membership's key, that no two memberships share
//! one, and that the issued-handle set is exactly the set of membership handles; and that every
//! registered provider adapter is filed under its own identity and would still pass its
//! registration validator; that every membership's stored tenant still matches the
//! consumed `ApplicationId -> TenantId` map, using the same validator live commands use; that
//! the retained journal is within its bound and strictly increasing; that the split set is
//! exactly the set of repairs the merge records name, each named once; and that a recorded
//! departure-fence cause sits only on a binding that fence revoked. The derived lookup
//! indexes are rebuilt from the records, never read from the bytes.
//! [`register::RegisterLoader`] runs the same checks over the register's rows, after
//! deriving the reservation maps, the issued handles and the split set from the records.
//!
//! It is NOT a proof that the restored aggregate is semantically identical to the one that was
//! written. It does not replay the event log against the state, does not verify that each
//! record's epochs are consistent with the events that claim to have advanced them, and does
//! not check predecessor/successor lineage, merge manifests beyond their repair link, or
//! creation routes. Signature
//! verification proves custody of the snapshot signing key and integrity of the bytes, not that
//! the snapshot is historically true. This crate has no store, so none of that is exercised
//! against a real one either.
//!
//! # THE IN-PROCESS TRUST BOUNDARY
//!
//! State this plainly, because two residual floors remain even after capability sealing and
//! snapshot signing:
//!
//! - **Privileged commands require a minted [`capability::RoleCapability`], not a hand-built
//!   [`event::IdentityActor`].** Sibling in-process callers can no longer forge
//!   `TenantAdministrator` or `IdentityAdjudicator` by constructing an actor record. They still
//!   cannot be stopped from calling privileged methods if whoever holds
//!   [`capability::ConstitutionalBootstrap`] from [`register::IdentityRegister::new`] grants
//!   them a capability. That bootstrap holder is the in-process trust root for role minting:
//!   role capabilities are operator-managed grants, not bound to any authenticated session —
//!   no human authentication protocol is implemented or claimed anywhere in this workspace.
//!   Identity recovery methods are administrative ledger transitions: an adjudicator
//!   capability is not evidence that a passkey or other authenticator was verified.
//! - **Whoever holds the snapshot signing key is the trusted party for restore.** Public callers
//!   must use [`register::IdentityRegister::restore_sealed`], which verifies a signature before
//!   structural revalidation. A caller with the signing key can still seal any structurally
//!   coherent past; verification proves custody and byte integrity, not historical truth.
//!
//! [`event::IdentityActor`] remains on the journal as an audit assertion recorded from a
//! capability at command time, not as an input gate.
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
//!   the operator lacks. The type redacts `Debug`/`Display` and does not serialize on its
//!   public API; sealed snapshots still carry the key under custody. Signing those bytes is
//!   integrity, not encryption — at-rest encryption and backup exposure belong to the store
//!   adapter. It is not held under a custody boundary *in this crate*;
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
//! - **Cryptographic proof — the residual trust assumption, stated plainly.**
//!   Provider logins are verified: [`provider_verify::verify_id_token`] checks the ID token's
//!   signature against keys a tenant administrator pinned for the exact route, plus issuer,
//!   audience, `azp`, expiry, `iat`, nonce and (when requested) `auth_time`. It does NOT run
//!   the authorization-code exchange, PKCE, redirect binding, discovery or JWKS refresh;
//!   those belong to the code-flow transaction of the owning service and are not in this
//!   crate. Application-local logins remain unverified: a caller holding the provisioning
//!   role can still assert an arbitrary application account through
//!   [`register::IdentityRegister::authenticate_account_login`], and this crate claims
//!   nothing about that credential.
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

pub mod capability;
pub mod domain;
pub mod error;
pub mod event;
pub mod invitation;
pub mod membership;
pub mod person;
pub mod provider_route;
pub mod provider_verify;
pub mod recovery;
pub mod register;
pub mod snapshot;
pub mod subject;

pub use capability::{
    ConstitutionalBootstrap, EnrolmentCapability, EnrolmentOrigin, RoleCapability,
};
pub use domain::{
    AccountNamespace, ActorRef, ApplicationAccountRef, ApplicationId, ApplicationRole,
    ApplicationUserId, AuthenticatedPrincipal, BindingId, BindingKey, ExternalPrincipalRef,
    HandleDerivationKey, MembershipHandle, MembershipId, NamespaceScopeKind, NamespaceVersion,
    ParticipationEpochId, PresentationAlias, ProofClass, ProviderAdapter, ProviderAdapterConfig,
    ProviderIssuer, ProviderKind, ProviderRouteId, ProviderSubject, ResolutionCaseId, TenantId,
};
pub use error::IdentityError;
pub use event::{
    DependencyFence, IdentityActor, IdentityActorRole, IdentityEvent, IdentityEventKind,
};
pub use invitation::{InvitationRecord, InvitationRedemption, InvitationSecret};
pub use membership::{
    ApplicationMembershipView, BindingCause, BindingFence, BindingRecord, BindingState,
    BindingTransition, BoundedParticipationStatus, CreationRoute, MembershipRecord,
    MembershipState, MembershipTransition, next_binding_state, next_membership_state,
};
pub use person::{
    ControlState, ParticipationEpochRecord, ParticipationEpochStatus, PersonDisposition,
    PersonRecord, ResolutionState, UncertaintyState,
};
pub use provider_route::{PinnedKey, ProviderRoute, ProviderRouteConfig};
pub use provider_verify::{
    LoginExpectation, ProviderLoginRejection, VerifiedProviderLogin, verify_id_token,
};
pub use register::DualControlApproval;
pub use register::{
    CeremonyBranch, CeremonyRecord, CreateOrBindRequest, DuplicateRiskDecision, Events,
    IDENTITY_COLLECTIONS, IdentityRegister, MergeAuthorization, MergeBindingOutcome,
    MergeMembershipOutcome, MergeRecord, MergedBinding, MergedMembership, RegisterLoader,
    ResolutionOutcome, RetainedEvents, SplitAssignment, SplitAuthorization,
    required_membership_roles,
};
pub use snapshot::{
    REGISTER_SNAPSHOT_SIGNING_DOMAIN, SealedRegisterSnapshot, SnapshotSigner, SnapshotVerifyingKey,
};
pub use subject::{
    STEP_UP_MAX_AGE_SECONDS, StepUp, StepUpAction, SubjectCapability, SubjectSessionAnchor,
    SubjectSessionClass,
};
