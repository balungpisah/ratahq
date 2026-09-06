//! The RataHQ tenant and application registry.
//!
//! The control-plane source of truth for which applications may call RataHQ and under what
//! operational envelope. This is module 1 of
//! `knowledge/architecture/module-interface-catalog.md`; the contract is
//! `knowledge/architecture/tenant-and-application-registry.md`.
//!
//! # Shape
//!
//! Five modules, each of which can be read on its own:
//!
//! - [`record`] — the tenant and application records, which cannot be constructed in an invalid
//!   shape. Deserialization goes through the same checked constructor, so a record that arrived
//!   as bytes is as validated as one built in code.
//! - [`lifecycle`] — the transition machine over
//!   [`domain::ApplicationLifecycleState`]. Pure: it holds no records and no credentials.
//! - [`credential`] — credential epochs by reference, rotation, and revocation. It stores no
//!   secret and returns none.
//! - [`genesis`] — the one checked, non-reopenable tenancy transition that installs the exact
//!   first management tenant/application pair and records its complete-plan digest and durable
//!   publication revision.
//! - [`registry`] — the composition, and the only place the invariants *between* records live.
//!
//! # The release-blocking invariants
//!
//! The contract lists what blocks release. These are the ones this crate enforces, each with a
//! refusal rather than a convention:
//!
//! - An application has exactly one owning tenant, immutable for the whole lifetime of its
//!   identifier. There is no code path that mutates it; a tenant change registers a successor.
//! - A tombstoned identifier is never reassigned. The tombstone outlives the record it replaced.
//! - A system-created singleton tenant gets exactly one application over its whole lifetime:
//!   at most one at any instant, one eventually, and never a second — not even after the
//!   first is tombstoned. The brief in-memory window between the tenant's creation and its
//!   application's registration is legal in memory and is closed only at the persistence
//!   boundary: no snapshot may seal while a singleton tenant still awaits its application.
//! - A successor inherits nothing — not credentials, not attempt coordinates. The predecessor
//!   link is provenance and confers no authority.
//! - A credential reference is bound to one application and one environment, for all time, and
//!   the binding survives revocation so the reference can never be recycled.
//! - Suspension revokes the live credential. Revocation is final, so reactivation must mint a
//!   fresh epoch — the registry mints it, records the minted epoch number on the lifecycle
//!   signal, and restore re-checks that name against the ledger.
//! - Registry administration reaches no subject or evidence data.
//!   [`domain::RegistryRole::may_reach_subject_data`] is `false` for every role.
//!
//! # What this crate does NOT establish
//!
//! - **The actor's role is a caller-supplied enum.** Every operation takes a
//!   [`domain::RegistryRole`] and checks competence against it, but nothing proves the caller
//!   holds the grant it names. This is the same floor the wave-one crates documented, and it
//!   closes the same way: `ratahq-service` derives the role from a verified session and owns
//!   the state. Until a registry is held by that service, an in-process caller writes its own
//!   role for free.
//! - **Operator verification and approval independence are recorded, not checked.** A "verified
//!   operator" is a claim this crate stores. Two distinct approval references are two distinct
//!   strings, which is not two people.
//! - **Only the tenancy-owned genesis transition is here.** It atomically installs the exact
//!   management pair and records a signed-snapshot-persistent, non-reopenable disposition with
//!   its intended publication revision. `ratahq-service` owns the prior local-approval check,
//!   private capability consumption, detached staging, and durable revision/readback cross-check.
//!   This crate makes no claim about external custody, independent approval, or cross-owner
//!   atomicity.
//! - **Nothing is persisted.** One process's memory. The contract promises strong consistency
//!   on the owned aggregate and that identifiers and tombstones survive restore; both are
//!   properties of a store, and there is no store here. No revision race, no concurrency.
//! - **Quotas are declared, never metered.** Ceilings are recorded and readable. Nothing counts
//!   against them, so nothing returns a limit outcome.
//! - **Isolation is structural, not proven end to end.** [`registry::ApplicationContext`]
//!   exposes no path to another application, but the crate has no logs, metrics, search,
//!   caches, exports or support tooling, which is where the contract's isolation tests
//!   actually live.

pub mod credential;
pub mod domain;
pub mod error;
pub mod genesis;
pub mod lifecycle;
pub mod record;
pub mod registry;
pub mod snapshot;

pub use error::TenancyError;
pub use genesis::{
    GenesisDeploymentId, GenesisDisposition, GenesisIdentity, GenesisOwnerReceipt,
    GenesisPlanDigest, GenesisPublicationRevision, GenesisRegistryPlan, GenesisRegistryRequest,
};
pub use registry::{ApplicationContext, ApplicationRegistry, ResolutionOutcome};
