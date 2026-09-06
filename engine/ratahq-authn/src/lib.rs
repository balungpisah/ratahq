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
//! per-application digest. Unkeyed handles are not dictionary-resistant against known
//! subject IDs; keyed derivation is available when that property is required. See
//! [`SubjectBinding`].
//!
//! A fact is also **not a standing capability**. It is not `Clone`, it is minted by consuming
//! a single-use admitted provider assertion, it is spent exactly once against the issuing
//! [`SessionAuthority`]'s own [`FactConsumptionLedger`], it records both family epochs at
//! mint time and refuses to issue once either family has advanced, it expires against a
//! declared maximum age, and its provider route and profile agreement are re-derived from live
//! configuration at the moment a session is minted. Revoking a subject's sessions therefore
//! also invalidates the evidence that would mint replacements.
//!
//! # IN-PROCESS TRUST BOUNDARY — what this crate does NOT establish
//!
//! Two statements that must be read together with everything else here.
//!
//! **1. A caller that constructs the evidence is asserting the ceremony happened.** A
//! [`ProviderAssertion`] is a plain struct with public fields: any code in this process can
//! write `verification_outcome: VerifiedByExternalVerifier` and invent a
//! `verifier_evidence_digest`. Sibling code **without** the route's configured adapter
//! verifying key cannot mint a [`VerifiedProviderAssertion`]:
//! [`ProviderRoute::accept`] requires a domain-separated ed25519 signature.
//! [`recovery::RecoveryFactor::AdditionalPasskey`] is accepted only when
//! [`recovery::RecoveryCeremony::challenge_factors`] consumes an admitted assertion whose
//! provider-scoped credential was independently enrolled to the exact subject/application/live
//! epoch pair in [`SessionAuthority`]. **This crate verifies no provider protocol signature,
//! token, PKCE verifier, `state`/`nonce` challenge, or attestation, and it verifies no recovery
//! factor except that passkey ownership path.** It bounds and shapes what such an assertion may
//! yield; it does not establish that the provider report is true.
//! Closing this requires a real provider verifier and real factor verifiers, owned outside
//! this crate. They do not exist yet.
//!
//! **2. Single use is per authority, and an authority is process-local unless the owning
//! service seals and restores it.** The consumption ledger, revocation state, session store,
//! route registry and journal are private fields of one [`SessionAuthority`], which is not
//! `Clone`. Within one authority a fact mints at most one session. Across two processes — or
//! two empty [`SessionAuthority::new`] calls — there are two ledgers, so **one fact can mint
//! one session per process**, and each of those sessions verifies against the authority that
//! minted it. [`SessionAuthority::restore_sealed`] closes the restart-forgets-spend gap when
//! the owning service persists a sealed snapshot and keeps the snapshot signing key in
//! custody outside the store; it does not coordinate separate processes or separate empty
//! authorities. Closing cross-process single use requires an owning service with shared
//! authoritative state (the selected stack's PostgreSQL record). It does not exist yet.
//!
//! Neither limitation is a formality, and neither is closed by anything below.
//!
//! # What a session is here
//!
//! An opaque 256-bit identifier whose digest indexes an authoritative server-side record.
//! The record's canonical [`SessionClaim`] carries a domain-separated ed25519 signature over
//! the subject binding, application, tenant, assurance profile, factor class, issuing fact
//! digest, issue and absolute expiry, idle bound, both family epochs and signing-key identity.
//!
//! The signature is an integrity binding on the server's own record, **not** a
//! self-contained authority artifact: [`SessionAuthority::verify`] reads the live
//! [`SessionStore`] and the live [`RevocationState`] the authority owns, and the whole
//! verification decision takes the live revocation state as a required argument, so no code
//! path accepts a well-signed claim without consulting current revocation. Revocation
//! propagates two ways — a per-session list and monotonic per-application and
//! per-subject-binding epochs — and both are checked before expiry is considered.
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
//! - It has **no database persistence**. The owning service can persist and restore a signed
//!   [`SealedAuthoritySnapshot`], but storage and serialization of live mutation are outside
//!   this crate. The selected PostgreSQL session record, keyed HMAC lookup verifier under a
//!   rotating key, and measured revocation-propagation bound remain a later wave.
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
pub mod authority_snapshot;
pub mod domain;
pub mod error;
pub mod fact;
pub mod journal;
pub mod provider;
pub mod recovery;
pub mod session;

pub use assurance::{AssuranceCatalog, AssuranceCatalogWire, AssuranceProfile, StepUpBoundary};
pub use authority_snapshot::{
    AuthoritySnapshotSigner, AuthoritySnapshotVerifyingKey,
    SESSION_AUTHORITY_SNAPSHOT_SCHEMA_VERSION, SESSION_AUTHORITY_SNAPSHOT_SIGNING_DOMAIN,
    SealedAuthoritySnapshot,
};
pub use domain::{
    ApplicationId, AssuranceProfileId, CeremonyId, CredentialHandle, FactorClass, ProviderIssuerId,
    ProviderNamespaceId, RecoveryAttemptId, SUBJECT_BINDING_DOMAIN, SUBJECT_BINDING_KEYED_DOMAIN,
    SessionEpoch, SigningKeyId, SubjectBinding, SubjectBindingHandle, SubjectBindingKey, TenantId,
    UnixSeconds,
};
pub use error::AuthnError;
pub use fact::{
    AUTHENTICATION_FACT_DIGEST_DOMAIN, AUTHENTICATION_FACT_SCHEMA_VERSION, AccountControlFact,
    AuthenticationFact, FactConsumptionLedger, FactOrigin,
};
pub use journal::{
    AUTHN_JOURNAL_DIGEST_DOMAIN, AUTHN_JOURNAL_GENESIS, AuthnEvent, AuthnEventKind, AuthnJournal,
};
pub use provider::{
    AdapterSigner, AssertionRejection, PROVIDER_ASSERTION_SCHEMA_VERSION,
    PROVIDER_ASSERTION_SIGNING_DOMAIN, PROVIDER_ROUTE_IDENTITY_DOMAIN, ProviderAssertion,
    ProviderRoute, ProviderRouteRegistry, ProviderRouteWire, ProviderVerificationOutcome,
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
