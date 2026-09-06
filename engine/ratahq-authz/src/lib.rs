//! Deny-by-default authorization and policy enforcement.
//!
//! This crate is the wave-1 implementation of
//! `knowledge/architecture/authorization-and-policy-enforcement.md` for the readiness row
//! "Architecture / authorization and policy". It answers exactly one question, for exactly
//! one protected action at a time: *may this actor, under this identity certainty, in this
//! tenant and application, take this action on this resource instance, for this declared
//! purpose, at this context epoch?*
//!
//! The answer is [`decision::Decision::Permit`] or [`decision::Decision::Deny`], and nothing
//! else. [`pdp::PolicyDecisionPoint::decide`] has no error arm: absence of policy, an unknown
//! actor, resource, action, or purpose, an uncertain identity, a retired policy version, a
//! moved context epoch, a corrupt policy set, or any other evaluation failure all produce a
//! deny with a fixed reason class. There is no allow-by-default anywhere in the crate and no
//! code path that returns a permit on error.
//!
//! # Shape
//!
//! - [`domain`] — validated identifiers, the identity-certainty vocabulary, and the four
//!   monotonic counters (policy version, revocation epoch, delegation-authority generation,
//!   context epoch).
//! - [`registry`] — the policy information point: the authoritative facts a decision is built
//!   from. Lookup only; it has no enumeration surface.
//! - [`policy`] — versioned, immutable, content-addressed policy sets, and the policy
//!   administration point that activates and retires them.
//! - [`delegation`] — explicit, bounded, non-widening, revocable grants.
//! - [`decision`] — the typed request, the typed decision, the closed deny vocabulary, and
//!   the audit trace.
//! - [`cache`] — decisions cached against four freshness axes, never served stale.
//! - [`event_log`] — a deterministic, append-only record of every activation, retirement,
//!   grant, revocation, and decision.
//! - [`pdp`] — the decision point that composes all of the above.
//!
//! # What this wave deliberately does NOT do
//!
//! These are absences, not oversights. Each one is something the contract card requires of
//! the finished module and this crate does not yet provide.
//!
//! - **There is no policy enforcement point, and no live enforcement integration.** Nothing
//!   in `ratahq-api`, `ratahq-cli`, or the store calls this crate. The card's central
//!   guarantee — that every protected operation is *mediated*, with no bypass through an
//!   alternate API, worker, export, or direct storage path — is therefore unevidenced. This
//!   crate can only prove that a decision it is *asked for* fails closed.
//! - **Obligations are named, not discharged.** A permit carries obligation identifiers; the
//!   enforcement point that would honour them does not exist yet.
//! - **`challenge` and `unavailable` are folded into deny.** The card names four results;
//!   this wave returns two. See [`decision`] for why that is fail-closed but lossy.
//! - **No multi-tenant traffic.** Tenancy is checked (an application belongs to exactly one
//!   tenant, and a mismatch denies), but nothing here has run against real concurrent
//!   multi-tenant load, so cross-tenant isolation is a structural claim, not a measured one.
//! - **No propagation bound is measured.** Revocation is immediate *within this process*
//!   because the ledger and the cache are the same object. The card requires a measured
//!   propagation bound across distributed enforcement points, caches, queues, and workers.
//!   There are no distributed enforcement points here to measure.
//! - **The event log is in memory.** It is deterministic and append-only, and it is the
//!   material a journaling seam will carry, but it is not persisted, signed, replicated, or
//!   tamper-evident. It is bounded and fail-closed — reaching its declared capacity refuses
//!   administration and denies every decision — but a bounded in-memory log that stops the
//!   world when full is a wave-1 shape, not an operable one; the answer is a persisted,
//!   rotating journal that does not exist yet.
//! - **This crate cannot defend against its own caller.** It is a library, in-process, and the
//!   caller supplies the state holders, the restore snapshot, and the actor and certainty a
//!   request asserts. At this layer that caller *is* the trusted party, by construction. See
//!   the readiness evidence's IN-PROCESS TRUST BOUNDARY limitation; closing it requires an
//!   owning service that holds authoritative state and authenticates actors, and there is no
//!   such service. Public restore must go through [`pdp::PolicyDecisionPoint::restore_sealed`],
//!   which verifies a domain-separated ed25519 signature before structural revalidation; whoever
//!   holds the snapshot signing key remains the trusted party for what may be rehydrated.
//! - **Administrative access to the policy administration point is unauthorized.** Who may
//!   activate or retire a policy, or grant a delegation, is not itself decided by this crate.
//! - **No control-metadata bootstrap, no root/genesis seam, no break-glass path.** The card's
//!   preliminary `control-permit` contract and its root transition/genesis seam are separate
//!   contracts and are entirely absent here.
//! - **Policy composition is a conjunction over one application's rule set.** The card's full
//!   precedence lattice — constitutional, platform, tenant, community, subject grant,
//!   recipient assurance, incident controls — is represented only by prohibitions outranking
//!   permissions within a single set.
//!
//! # One trusted construction path for authority
//!
//! The governing rule of this crate: **a type that carries or confers authority has exactly one
//! trusted construction path, and public `Deserialize` is never one of them.**
//!
//! Deriving `Deserialize` on such a type creates a second construction path that reaches a live
//! authority position having run none of the checks the first one runs. It is not a smaller
//! version of the same door; it is a door with no lock, and no amount of validation performed
//! *after* the value exists can recover what deserialization has already decided — a JSON object
//! repeating a key has collapsed to its last occurrence before any validator sees it.
//!
//! So every authority-carrying type here is `Serialize`-only:
//! [`policy::PolicySet`], [`policy::ActivatedPolicySet`], [`policy::ApplicationPolicyHistory`],
//! [`policy::PolicyRegistry`], [`delegation::DelegationGrant`], [`delegation::DelegationLedger`],
//! [`registry::ContextRegistry`], [`registry::ActorRecord`], [`cache::CacheEntry`],
//! [`cache::DecisionCache`], [`decision::AuthoritativePermit`], and [`decision::Authorization`].
//!
//! Persistence goes through private wire structs and a validating constructor that re-checks
//! every invariant before the value becomes usable:
//!
//! - [`policy::PolicyRegistry::restore`] and [`registry::ContextRegistry::restore`] take stored
//!   bytes and refuse anything the live constructors would have refused;
//! - a delegation ledger's admissibility is not a property of the ledger alone, so stored bytes
//!   become an inert [`delegation::StoredDelegationLedger`] and
//!   [`pdp::PolicyDecisionPoint::restore_sealed`] verifies a custody-separated ed25519 signature
//!   before [`pdp::PolicyDecisionPoint::restore`] replays every grant through the same derivation
//!   [`pdp::PolicyDecisionPoint::grant_delegation`] uses;
//! - [`decision::AuthoritativePermit`] has no restore path at all, because a permit is a
//!   capability rather than durable state; it is minted only by
//!   [`pdp::PolicyDecisionPoint::authorize`], and on its own it confers nothing — it names no
//!   obligations and has no "act" operation. Acting requires
//!   [`pdp::PolicyDecisionPoint::admit`], which consumes the permit, revalidates all five of its
//!   bindings against live state, and returns a [`decision::PermitToAct`] that borrows the
//!   decision point for its whole life. Revalidation is therefore not a check a caller can
//!   forget; it is the step that produces the capability.
//!
//! # Declared bounds
//!
//! Two in-memory collections grow with caller-driven volume, so both carry a declared capacity,
//! chosen at construction ([`pdp::PolicyDecisionPoint::with_declared_capacities`]). They fail in
//! opposite directions on purpose: the decision cache **evicts** at
//! [`cache::MAX_CACHED_DECISIONS`], because a recomputed decision is exactly as correct as a
//! cached one; the event log **refuses** at [`event_log::MAX_EVENT_LOG_RECORDS`] — administrative
//! operations return [`error::AuthzError::EventLogFull`] before mutating anything, and every
//! decision denies — because an effect whose audit record was silently dropped is the one
//! outcome an authorization component must never produce. Restore paths are bounded too: a
//! keyed collection in stored bytes is refused beyond a declared entry count, and decoding never
//! pre-allocates from a size hint the stored bytes control.
//!
//! Types that are *reports* or *inputs* — [`decision::Decision`], [`decision::DecisionRequest`],
//! [`decision::DecisionTrace`], [`delegation::DelegationRequest`], [`policy::PolicyRule`], and
//! the event-log types — keep `Deserialize`. None of them reaches a live authority position
//! except by passing through one of the validating constructors above.
//!
//! # Determinism
//!
//! Every collection is a `BTreeMap`/`BTreeSet`, rule evaluation walks rules in identifier
//! order, delegation chains resolve in identifier order, and every digest is taken over
//! canonical JSON. Two identical inputs produce byte-identical decisions, traces, and events.

pub mod cache;
pub mod decision;
pub mod delegation;
pub mod digest;
pub mod domain;
pub mod error;
pub mod event_log;
pub mod pdp;
pub mod policy;
pub mod registry;
pub mod snapshot;
pub(crate) mod wire;

pub use cache::{CacheEntry, CacheMiss, CacheStatistics, DecisionCache, MAX_CACHED_DECISIONS};
pub use decision::{
    AuthoritativePermit, Authorization, Decision, DecisionRequest, DecisionTrace, DenyReason,
    PermitStaleness, PermitToAct,
};
pub use delegation::{
    DelegationGrant, DelegationLedger, DelegationRequest, MAX_DELEGATION_DEPTH,
    StoredDelegationLedger,
};
pub use digest::{digest_of, digest_of_value};
pub use domain::{
    ActionId, ActorId, ApplicationId, ContextEpoch, DelegationAuthorityGeneration, DelegationId,
    IdentityCertainty, MAX_IDENTIFIER_BYTES, ObligationId, PolicySetId, PolicyVersion, PurposeId,
    ResourceClass, ResourceInstance, RevocationEpoch, RuleId, TenantId,
};
pub use error::AuthzError;
pub use event_log::{
    AuthzEvent, AuthzEventLog, AuthzEventRecord, DecisionOutcome, MAX_EVENT_LOG_RECORDS,
};
pub use pdp::PolicyDecisionPoint;
pub use policy::{
    ActivatedPolicySet, ApplicationPolicyHistory, POLICY_VERSION_ACTIVATION_CEILING,
    POLICY_VERSION_HEADROOM, POLICY_VERSION_LAST_ORDINARY, PolicyRegistry, PolicyRule, PolicySet,
    ResourceScope, RuleEffect,
};
pub use registry::{ActorRecord, ContextRegistry};
pub use snapshot::{
    PDP_SNAPSHOT_SCHEMA_VERSION, PDP_SNAPSHOT_SIGNING_DOMAIN, SealedPdpSnapshot, SnapshotSigner,
    SnapshotVerifyingKey,
};
