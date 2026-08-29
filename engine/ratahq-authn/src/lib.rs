//! RataHQ authentication, session and recovery — wave 1.
//!
//! This crate implements the contract in
//! `knowledge/architecture/authentication-session-and-recovery.md` under the stack chosen
//! in `knowledge/architecture/authentication-and-cryptographic-stack-decision.md`.
//!
//! # What a login proves here
//!
//! Exactly one thing: that an actor demonstrated control of an approved authenticator, of a
//! declared factor class, in a declared provider namespace, under a declared assurance
//! profile, at a stated time. That is [`AuthenticationFact`] — a closed set of
//! [`AccountControlFact`]s — and it is all a login yields.
//!
//! It is **not** identity truth, **not** proof of a new or unique human, and **not**
//! authorization. The separation is enforced by types: the fact struct has no field for a
//! canonical subject, a permission, a role, a score, or a provider attribute; it has no
//! public constructor; and the only subject identity anywhere in this crate is a
//! per-application digest that cannot be reversed or correlated across applications.
//!
//! A fact is also **not a standing capability**. It is not `Clone`, it is spent exactly once
//! against a [`FactConsumptionLedger`], it records the session epoch of its family at mint
//! time and refuses to issue once that epoch has advanced, it expires against a declared
//! maximum age, and its provider route and profile agreement are re-derived from live
//! configuration at the moment a session is minted. Revoking a subject's sessions therefore
//! also invalidates the evidence that would mint replacements.
//!
//! # What a session is here
//!
//! An opaque 256-bit identifier whose digest indexes an authoritative server-side record.
//! The record's canonical [`SessionClaim`] carries a domain-separated ed25519 signature over
//! the subject binding, application, tenant, assurance profile, factor class, issuing fact
//! digest, issue and absolute expiry, idle bound, session epoch and signing-key identity.
//!
//! The signature is an integrity binding on the server's own record, **not** a
//! self-contained authority artifact: [`SessionAuthority::verify`] requires the live
//! [`SessionStore`] and the live [`RevocationState`] as parameters, so no code path accepts
//! a well-signed claim without consulting current revocation. Revocation propagates two
//! ways — a per-session list and monotonic per-application and per-subject-binding epochs —
//! and both are checked before expiry is considered.
//!
//! # Module map
//!
//! - [`domain`] — canonical identifiers, time, epochs, factor classes, and the
//!   per-application subject binding that keeps the canonical subject out of every output.
//! - [`assurance`] — declared assurance profiles: factor class, permitted namespaces,
//!   lifetimes, step-up boundaries, and a total rank order. An unknown profile refuses.
//! - [`provider`] — the external-provider verification **boundary, as data**. OIDC and
//!   WebAuthn cryptography is explicitly out of local scope; what this module owns is the
//!   fail-closed, canonical, bounded, digest-bound admission of what an adapter reports.
//! - [`fact`] — the declared account-control facts a ceremony establishes.
//! - [`session`] — issue, verify, revoke, and the live revocation state.
//! - [`recovery`] — the explicit recovery state machine: bounded facts, mandatory session
//!   revocation, and a hard refusal of any assurance upgrade.
//! - [`journal`] — the deterministic, chained, append-only event log every transition
//!   writes to.
//!
//! # Honoured refusals from the stack decision
//!
//! No generic JWT or JOSE processing exists here; no decode-first parser and no
//! algorithm-from-input. No cryptographic primitive is written in this crate: ed25519 comes
//! from `ed25519-dalek` (with `verify_strict`), hashing from `sha2`, and constant-time
//! comparison from `subtle`. There is no master key and no permanent bootstrap secret: the
//! session signing key is supplied by configuration/custody per key identity. There is no
//! silent provider negotiation: an assertion is admitted only against a pre-registered
//! route with an exact issuer, namespace, application, tenant and audience.
//!
//! # What this wave does NOT do
//!
//! - It performs **no** provider cryptography. OIDC code exchange, nonce/PKCE/state
//!   handling, JWKS freshness, mix-up defense, and WebAuthn signature/origin/challenge
//!   checks live outside this crate and are modelled as an explicit boundary.
//! - It has **no** persistence. The session store, revocation state and journal are
//!   deterministic in-memory structures; the selected PostgreSQL session record, the keyed
//!   HMAC lookup verifier under a rotating key, and the measured revocation-propagation
//!   bound are a later wave.
//! - It does **not** replace `ratahq-api`'s interim operator token. That gate remains what
//!   its own author documented it to be: not the selected authentication stack.
//! - It implements **no** root-transition semantics, membership or participation cuts,
//!   canonical-person predicate, genesis ceremony, external binding lifecycle, cookie
//!   transport, rate limiting, or notification path. The epoch primitive here is what those
//!   rules would be expressed in; it is not those rules.
//! - It generates **no** randomness and holds **no** key lifecycle. Session identifiers
//!   arrive as 256 bits from the caller's operating-system CSPRNG, and key material arrives
//!   from configuration.

pub mod assurance;
pub mod domain;
pub mod error;
pub mod fact;
pub mod journal;
pub mod provider;
pub mod recovery;
pub mod session;

pub use assurance::{AssuranceCatalog, AssuranceCatalogWire, AssuranceProfile, StepUpBoundary};
pub use domain::{
    ApplicationId, AssuranceProfileId, CeremonyId, CredentialHandle, FactorClass, ProviderIssuerId,
    ProviderNamespaceId, RecoveryAttemptId, SUBJECT_BINDING_DOMAIN, SessionEpoch, SigningKeyId,
    SubjectBinding, SubjectBindingHandle, TenantId, UnixSeconds,
};
pub use error::AuthnError;
pub use fact::{
    AUTHENTICATION_FACT_DIGEST_DOMAIN, AccountControlFact, AuthenticationFact,
    FactConsumptionLedger, FactOrigin,
};
pub use journal::{
    AUTHN_JOURNAL_DIGEST_DOMAIN, AUTHN_JOURNAL_GENESIS, AuthnEvent, AuthnEventKind, AuthnJournal,
};
pub use provider::{
    AssertionRejection, PROVIDER_ASSERTION_SCHEMA_VERSION, ProviderAssertion, ProviderRoute,
    ProviderRouteRegistry, ProviderRouteWire, ProviderVerificationOutcome,
    VerifiedProviderAssertion,
};
pub use recovery::{
    RecoveryAttempt, RecoveryCeremony, RecoveryFactor, RecoveryPolicy, RecoveryState,
};
pub use session::{
    IssuedSession, RevocationCause, RevocationState, SESSION_CLAIM_SCHEMA_VERSION,
    SESSION_CLAIM_SIGNING_DOMAIN, SESSION_ID_VERIFIER_DOMAIN, SessionAuthority, SessionClaim,
    SessionId, SessionIdVerifier, SessionLifecycle, SessionRecord, SessionRejection, SessionSigner,
    SessionStore, SessionVerificationKey, VerifiedSession,
};
