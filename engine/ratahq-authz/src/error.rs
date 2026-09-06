//! Typed, fail-closed authorization failures.
//!
//! Every variant here is an *administrative* refusal: a policy set, a delegation grant, or
//! a registry entry that cannot be admitted honestly. None of them is a decision.
//!
//! A protected-action decision never surfaces an [`AuthzError`]. Decisions are total: the
//! decision point returns [`crate::decision::Decision::Deny`] with a fixed reason class for
//! every input it cannot permit, including inputs that would have produced an error here.
//! There is no code path from an evaluation failure to a permit.

use thiserror::Error;

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum AuthzError {
    /// An identifier failed canonical validation at the boundary, before it could name
    /// anything in a policy, a grant, or a request.
    #[error("invalid identifier for {field}: {reason}")]
    InvalidIdentifier { field: &'static str, reason: String },

    /// The same actor was registered twice. The policy information point is authoritative
    /// for identity certainty; a silent overwrite would let a later registration downgrade
    /// or upgrade an actor without an event.
    #[error("actor {actor} is already registered")]
    DuplicateActor { actor: String },

    /// The same application was registered twice, possibly under a different tenant.
    #[error("application {application} is already registered")]
    DuplicateApplication { application: String },

    /// A resource instance was registered twice inside one resource class.
    #[error("resource instance {instance} is already registered in class {class}")]
    DuplicateResourceInstance { class: String, instance: String },

    /// An administrative operation named an actor the registry does not know.
    #[error("actor {actor} is not registered")]
    UnknownActor { actor: String },

    /// An administrative operation named an application the registry does not know.
    #[error("application {application} is not registered")]
    UnknownApplication { application: String },

    /// A policy set filed a rule under a key that is not the rule's own identifier.
    #[error("policy rule filed under key {key} declares identifier {rule}")]
    PolicyRuleKeyMismatch { key: String, rule: String },

    /// Two rules in one policy set declared the same identifier. Silently keeping the last one
    /// would let a duplicate replace a prohibition with a permit; the set is refused instead.
    #[error("policy set declares rule {rule} more than once")]
    DuplicateRuleId { rule: String },

    /// A stored policy registry filed an activated set under a version that is not the set's
    /// own, or its active/retired pointer named a version it does not hold. Placement is not
    /// trusted on restore: a mismatch is refused rather than evaluated.
    #[error("policy registry placement mismatch for application {application}: {detail}")]
    PolicyRegistryPlacementMismatch { application: String, detail: String },

    /// Stored bytes could not be decoded into the wire form of an authority-carrying artifact.
    /// Decoding is the *first* half of a restore; the artifact is not admitted until the
    /// accepting constructor has also re-checked every invariant.
    #[error("stored {artifact} could not be decoded: {reason}")]
    RestoreDecode {
        artifact: &'static str,
        reason: String,
    },

    /// A stored context registry filed an actor record under a key that is not the record's own
    /// actor identifier, repeated a key, or named a context epoch this crate never produces.
    #[error("context registry restore refused: {detail}")]
    ContextRegistryRestoreRefused { detail: String },

    /// A stored delegation ledger's grant could not be re-derived as admissible. Restore
    /// re-runs the *same* admissibility derivation a live grant goes through; a grant that
    /// would not be admitted today refuses the whole restore rather than being trusted because
    /// it is written down.
    #[error("delegation ledger restore refused at {delegation}: {detail}")]
    DelegationRestoreRefused { delegation: String, detail: String },

    /// A stored delegation ledger's revocation state is incoherent: it revokes a grant it does
    /// not hold, leaves a re-delegation of a revoked grant unrevoked, or records revocations at
    /// a revocation epoch that never advanced.
    #[error("delegation ledger revocation state refused: {detail}")]
    DelegationRevocationStateRefused { detail: String },

    /// Activation was attempted at or above the policy-version ceiling. A version there is a
    /// self-inflicted denial of service: the cache treats a saturated axis as never-fresh, so
    /// every lookup would evict, and activation is forward-only, so no successor could ever be
    /// activated again. It is refused rather than accepted.
    #[error(
        "policy version {proposed} for application {application} is at or above the activation ceiling {ceiling}"
    )]
    PolicyVersionAtCeiling {
        application: String,
        proposed: u64,
        ceiling: u64,
    },

    /// The application's last ordinary policy version has already been activated. The u64
    /// version domain is finite: there is no successor below the ceiling, and lowering the
    /// ceiling is not a rotation. Continued rotation requires a new versioned authority.
    #[error(
        "policy version domain for application {application} is exhausted at ordinary version {highest}; last ordinary version is {last_ordinary}"
    )]
    PolicyVersionDomainExhausted {
        application: String,
        highest: u64,
        last_ordinary: u64,
    },

    /// A rule named an application other than the set's own. A set is scoped to exactly one
    /// application; a stray rule would be evaluated for traffic it was not written for.
    #[error("rule {rule} names application {found}, but its policy set is scoped to {expected}")]
    PolicyRuleApplicationMismatch {
        rule: String,
        expected: String,
        found: String,
    },

    /// An empty policy set was offered for activation. An empty set is indistinguishable in
    /// effect from no policy at all, and activating one would hide the distinction between
    /// "deliberately grants nothing" and "was never written"; both deny, but only one is an
    /// accident. It is refused at activation so the accident is visible.
    #[error("policy set {policy_set} for application {application} contains no rules")]
    EmptyPolicySet {
        policy_set: String,
        application: String,
    },

    /// Activation must move forward. A version at or below the highest already activated
    /// would let a retired policy return without a new, explicitly approved version.
    #[error(
        "policy version {proposed} for application {application} does not exceed the highest activated version {highest}"
    )]
    PolicyVersionNotIncreasing {
        application: String,
        proposed: u64,
        highest: u64,
    },

    /// A policy set is immutable once activated. Re-activating a version with different
    /// content would silently rewrite decisions already explained by that version.
    #[error("policy version {version} for application {application} is already activated")]
    PolicyVersionAlreadyActivated { application: String, version: u64 },

    /// Retirement was requested for a version that is not the application's active one.
    #[error("policy version {version} is not the active version for application {application}")]
    RetireVersionNotActive { application: String, version: u64 },

    /// An application has no active policy for an administrative operation that requires one.
    #[error("application {application} has no active policy version")]
    NoActivePolicy { application: String },

    /// An activated policy set's declared content digest does not match its own bytes. The
    /// set is refused rather than evaluated; see [`crate::policy::ActivatedPolicySet`].
    #[error("policy set integrity failure: declared {declared}, recomputed {recomputed}")]
    PolicyIntegrityMismatch {
        declared: String,
        recomputed: String,
    },

    /// The same delegation identifier was granted twice.
    #[error("delegation {delegation} already exists")]
    DuplicateDelegation { delegation: String },

    /// A delegation whose delegator and delegate are the same actor grants nothing and would
    /// make chain-walking non-terminating.
    #[error("delegation {delegation} delegates from {actor} to itself")]
    SelfDelegation { delegation: String, actor: String },

    /// A delegation named a parent grant that does not exist.
    #[error("delegation {delegation} names unknown parent {parent}")]
    UnknownParentDelegation { delegation: String, parent: String },

    /// A delegator that holds the permission only through a delegation (not directly) tried to
    /// re-delegate it without naming a parent. A parentless grant is treated as a root and
    /// escapes subtree revocation of the grant that actually carries the delegator's authority;
    /// such a re-delegation must name that parent so revocation reaches it.
    #[error(
        "delegation {delegation} from delegated-only delegator {delegator} must name a parent grant"
    )]
    DelegatedAuthorityRequiresParent {
        delegation: String,
        delegator: String,
    },

    /// A re-delegation's delegator is not the parent grant's delegate, so the chain does not
    /// actually connect and the child would not be bounded by the parent.
    #[error("delegation {delegation} re-delegates {parent}, whose delegate is {parent_delegate}")]
    DelegationParentDelegateMismatch {
        delegation: String,
        parent: String,
        parent_delegate: String,
    },

    /// A re-delegation is broader than its parent on some dimension. Delegation may narrow
    /// and may repeat; it may never widen.
    #[error("delegation {delegation} widens its parent {parent} on {dimension}")]
    DelegationWidensScope {
        delegation: String,
        parent: String,
        dimension: &'static str,
    },

    /// A delegation chain exceeded the declared depth limit.
    #[error("delegation {delegation} would reach chain depth {depth}, above the limit of {limit}")]
    DelegationDepthExceeded {
        delegation: String,
        depth: usize,
        limit: usize,
    },

    /// The delegator does not currently hold the permission it tried to delegate. Authority
    /// is not created by delegation; it is passed along, narrowed or unchanged.
    #[error("delegation {delegation} refused: delegator {delegator} does not hold the permission")]
    DelegatorLacksPermission {
        delegation: String,
        delegator: String,
    },

    /// Revocation named a grant that does not exist. Revocation is not idempotent by
    /// silence: a caller must never believe it revoked something it did not.
    #[error("delegation {delegation} does not exist and cannot be revoked")]
    UnknownDelegation { delegation: String },

    /// The authorization event log has reached its declared capacity. An administrative
    /// operation that cannot be recorded does not happen: the check runs before the state
    /// change, so the log and the state never disagree. A *decision* cannot be refused this way
    /// — `decide` is total — so a full log denies every subsequent decision instead.
    #[error("authorization event log is full at its declared capacity of {capacity} records")]
    EventLogFull { capacity: usize },

    /// Content could not be encoded to its canonical bytes, so no digest exists.
    #[error("canonical serialization failed: {reason}")]
    Serialization { reason: String },

    /// A configured snapshot verification key is malformed.
    #[error("snapshot authority refused: {detail}")]
    SnapshotAuthorityRefused { detail: String },

    /// A sealed snapshot signature is missing or does not verify.
    #[error("snapshot signature invalid: {detail}")]
    SnapshotSignatureInvalid { detail: String },
}
