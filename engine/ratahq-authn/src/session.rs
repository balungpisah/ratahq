//! Session lifecycle: issue → active → revoked/expired, with server-side revocation that
//! propagates.
//!
//! # The token is not a bearer of authority
//!
//! A session is an **opaque** 256-bit random identifier. That identifier is the only thing
//! a client ever holds. It is never stored: what persists is its domain-separated digest,
//! the [`SessionIdVerifier`], so possession of the session store does not let anyone mint a
//! valid identifier, and the raw identifier never reaches a log, a journal entry, or a
//! serialized structure — [`SessionId`] implements neither `Serialize` nor `Display`, and
//! its `Debug` is redacted.
//!
//! Alongside the record the server signs a canonical [`SessionClaim`] with a
//! domain-separated ed25519 signature over subject binding, application, tenant, assurance
//! profile, factor class, the issuing authentication fact's digest, issue and absolute
//! expiry, idle lifetime, session epoch, and signing-key identity. The signature is an
//! integrity binding on the server's own record. It is deliberately **not** a self-contained
//! authority artifact: [`SessionAuthority::verify`] reads the live [`SessionStore`] and the
//! live [`RevocationState`] the authority **owns**, so there is no code path — not even a
//! mistaken one — that accepts a well-signed claim without consulting current revocation.
//! A stale claim can therefore never outlive the state that governs it, which is exactly
//! the "no self-contained JWT whose stale claims bypass current policy" refusal of the
//! selected stack.
//!
//! # One authority owns all of its authoritative state
//!
//! The session store, revocation state, registered provider routes, fact consumption ledger,
//! recovery-passkey enrollments, consumed recovery ceremonies, and journal are **private
//! fields of [`SessionAuthority`]**, not arguments. That is a correctness property and not
//! tidiness: when live state was supplied by callers, two ledgers (or one cloned before a
//! spend) could fund duplicate effects and caller-selected epochs could outlive revocation.
//! `SessionAuthority` is correspondingly **not `Clone`**: cloning it would fork exactly that
//! authority state.
//!
//! # IN-PROCESS TRUST BOUNDARY
//!
//! What the paragraph above buys is bounded, and the bound must be stated: single use holds
//! **per authority, and therefore per process unless the owning service seals and restores**.
//! Two processes, or two empty [`SessionAuthority::new`] calls, hold separate ledgers and
//! revocation state, so one authentication fact or provider ceremony can be spent once in each.
//! A restart that constructs a fresh empty authority forgets every spend.
//! [`SessionAuthority::restore_sealed`] closes the restart gap when the service persists a
//! signed snapshot and keeps snapshot-key custody outside the store; it does not coordinate
//! separate live authorities. Closing cross-process single use requires an owning service with
//! shared authoritative state. See also [`crate::provider`]: a caller constructing a provider
//! assertion is asserting the ceremony happened; this crate validates adapter custody and
//! declared bindings, not WebAuthn or OIDC itself.
//!
//! # Revocation propagates two ways
//!
//! - **One session:** its verifier is listed in [`RevocationState`], and verification of
//!   that exact session refuses forever after.
//! - **A whole family:** the epoch of an application, or of one subject binding, is
//!   advanced. Every claim recorded below the new epoch is displaced at once, without
//!   enumerating or touching the individual records. Recovery, compromise, logout-all, and
//!   application suspension all use this primitive.
//!
//! Both checks run on every verification, and both refuse before expiry is even considered.
//!
//! # What mints a session is governed by the same rule as the session
//!
//! Revoking sessions is not enough if the thing that mints them survives. An
//! [`AuthenticationFact`] is therefore single-use and re-validated against live state at the
//! moment of issue: it is not `Clone`, it records the epoch of its family at mint time and is
//! refused when that epoch has since advanced, it is spent against the authority's own
//! [`FactConsumptionLedger`], it is refused past the authority's declared maximum fact age,
//! its provider route must still be registered unchanged, and its profile's factor class,
//! namespace, and user-verification requirement are re-derived rather than trusted. A
//! credential compromise therefore invalidates the evidence as well as the sessions.
//!
//! # Recorded limitations — preserved, not solved
//!
//! - **In-memory store with sealed restart transfer.** [`SessionStore`] is a deterministic
//!   `BTreeMap`. The owning service can persist a signed authority snapshot and restore it,
//!   but the selected stack puts authoritative session state in PostgreSQL with a keyed HMAC
//!   verifier under a rotating purpose-specific key; this wave still has no database, keyed
//!   verifier, cookie transport (`__Host-`, `Secure`, `HttpOnly`, `SameSite`), or measured
//!   revocation-propagation bound.
//! - **No randomness is generated here.** The 256 bits come from the caller's operating-system
//!   CSPRNG. The selected stack forbids a custom random generator, so this crate takes the
//!   bytes rather than producing them, and cannot attest to their quality.
//! - **No root-transition semantics.** `RootSessionCompatibilityDecision`, root issuance and
//!   revalidation epochs, membership and participation cuts, and the canonical-person
//!   current-effect predicate are contract requirements this wave does not implement. The
//!   epoch mechanism below is the general primitive they would be expressed in, not those
//!   rules themselves.
//! - **Signature, not sender constraint.** Nothing here binds a session to a device, a TLS
//!   certificate, or a DPoP key. A stolen identifier is usable until revoked.

use std::collections::BTreeMap;

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use crate::{
    assurance::{AssuranceCatalog, AssuranceProfile},
    authority_snapshot::{
        AuthoritySnapshotRef, AuthoritySnapshotSigner, AuthoritySnapshotVerifyingKey,
        AuthoritySnapshotWire, SESSION_AUTHORITY_SNAPSHOT_SCHEMA_VERSION, SealedAuthoritySnapshot,
    },
    domain::{
        ApplicationId, AssuranceProfileId, CredentialHandle, FactorClass, ProviderIssuerId,
        ProviderNamespaceId, SessionEpoch, SigningKeyId, SubjectBinding, SubjectBindingHandle,
        TenantId, UnixSeconds, canonical_message, decode_hex, digest_of, encode_hex,
    },
    error::{
        AuthnError, REASON_ASSURANCE_PROFILE_UNKNOWN, REASON_PROFILE_FACTOR_CLASS_MISMATCH,
        REASON_PROFILE_NAMESPACE_NOT_PERMITTED, REASON_PROFILE_USER_VERIFICATION_MISSING,
        REASON_RECOVERY_PASSKEY_CEREMONY_REPLAYED, REASON_RECOVERY_PASSKEY_ENROLLMENT_CONFLICT,
        REASON_RECOVERY_PASSKEY_ENROLLMENT_STALE, REASON_RECOVERY_PASSKEY_NOT_ENROLLED,
        REASON_RECOVERY_PASSKEY_OWNER_MISMATCH, REASON_SESSION_CATALOG_FINGERPRINT_MISMATCH,
        REASON_SESSION_EPOCH_EXHAUSTED, REASON_SESSION_FACT_EPOCH_STALE,
        REASON_SESSION_FACT_REPLAYED, REASON_SESSION_FACT_ROUTE_UNREGISTERED,
        REASON_SESSION_FACT_STALE, REASON_SESSION_IDENTIFIER_REUSE,
        REASON_SESSION_ISSUE_EPOCH_STALE, REASON_SESSION_LIFETIME_OVERFLOW,
        REASON_SESSION_MALFORMED_KEY, REASON_SESSION_ZERO_MAX_FACT_AGE,
    },
    fact::{AuthenticationFact, FactConsumptionLedger, FactOrigin},
    journal::{AuthnEventKind, AuthnJournal},
    provider::{ProviderRoute, ProviderRouteRegistry, VerifiedProviderAssertion},
};

/// Domain separator for the session-claim signing message. It is inside the signed bytes,
/// so a signature produced for any other RataHQ message — a control receipt, a different
/// claim version — cannot be replayed as a session.
pub const SESSION_CLAIM_SIGNING_DOMAIN: &str = "ratahq:authn:session-claim:v1";
/// Domain separator for the stored session-id verifier.
pub const SESSION_ID_VERIFIER_DOMAIN: &str = "ratahq:authn:session-id-verifier:v1";
/// The only claim schema this module issues and accepts.
pub const SESSION_CLAIM_SCHEMA_VERSION: &str = "ratahq-session-claim/2";
const RECOVERY_PASSKEY_ENROLLMENT_KEY_DOMAIN: &str =
    "ratahq:authn:recovery-passkey-enrollment-key:v1";
const RECOVERY_PASSKEY_CEREMONY_CONSUMPTION_DOMAIN: &str =
    "ratahq:authn:recovery-passkey-ceremony-consumption:v1";

const VERIFICATION_KEY_BYTES: usize = 32;
const SIGNATURE_BYTES: usize = 64;
const SESSION_ID_BYTES: usize = 32;

// ---------------------------------------------------------------------------
// The opaque identifier and its stored verifier.
// ---------------------------------------------------------------------------

/// A 256-bit opaque session identifier.
///
/// The bytes come from the caller's operating-system CSPRNG. The type is deliberately
/// inert: no `Serialize`, no `Display`, no `as_bytes`, and a redacted `Debug`, so there is
/// no accidental path from a session identifier to a log line, a journal entry, or a
/// serialized document.
#[derive(Clone, Eq, PartialEq)]
pub struct SessionId([u8; SESSION_ID_BYTES]);

impl SessionId {
    /// Take 256 bits from the caller. This crate generates no randomness and cannot attest
    /// to the quality of what it is given.
    pub fn from_csprng_bytes(bytes: [u8; SESSION_ID_BYTES]) -> Self {
        Self(bytes)
    }

    /// Parse the transport form: 64 lowercase hex characters.
    pub fn parse_hex(value: &str) -> Result<Self, AuthnError> {
        decode_hex::<SESSION_ID_BYTES>(value)
            .map(Self)
            .ok_or(AuthnError::InvalidIdentifier {
                field: "session_id",
                reason: "must be 64 lowercase hex characters".to_owned(),
            })
    }

    /// The transport form, for handing the identifier back to the client exactly once.
    /// Named to make an accidental log call read wrong.
    pub fn expose_transport_hex(&self) -> String {
        encode_hex(&self.0)
    }

    /// The stored, non-secret verifier: a domain-separated digest of the identifier.
    pub fn verifier(&self) -> SessionIdVerifier {
        SessionIdVerifier(digest_of(
            SESSION_ID_VERIFIER_DOMAIN,
            [encode_hex(&self.0).as_str()],
        ))
    }
}

impl std::fmt::Debug for SessionId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("SessionId(<redacted>)")
    }
}

/// The stored digest of a session identifier, `sha256:<hex>`.
///
/// The verifier is not secret — it cannot be inverted to the 256-bit identifier — but it is
/// still compared with a constant-time primitive at the point where a presented identifier
/// is asserted to be *this* record's, so the comparison cannot become an oracle if a future
/// change ever makes a verifier secret.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct SessionIdVerifier(String);

impl SessionIdVerifier {
    pub fn parse(value: impl Into<String>) -> Result<Self, AuthnError> {
        let value = value.into();
        let refuse = || AuthnError::InvalidIdentifier {
            field: "session_id_verifier",
            reason: "must be sha256:<64 lowercase hex>".to_owned(),
        };
        let hex = value.strip_prefix("sha256:").ok_or_else(refuse)?;
        decode_hex::<32>(hex).ok_or_else(refuse)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Constant-time equality.
    ///
    /// The primitive is `subtle::ConstantTimeEq`, not a hand-written loop: the selected
    /// stack's avoid list forbids RataHQ writing its own constant-time comparison. Lengths
    /// are compared first because two different lengths are already distinguishable to an
    /// attacker from the parse step.
    pub fn constant_time_eq(&self, other: &Self) -> bool {
        let (left, right) = (self.0.as_bytes(), other.0.as_bytes());
        if left.len() != right.len() {
            return false;
        }
        left.ct_eq(right).into()
    }
}

impl<'de> Deserialize<'de> for SessionIdVerifier {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::parse(value).map_err(serde::de::Error::custom)
    }
}

impl std::fmt::Display for SessionIdVerifier {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

// ---------------------------------------------------------------------------
// The signed claim.
// ---------------------------------------------------------------------------

/// The canonical session claim the server signs.
///
/// It records what the session *is*, never what it may do. There is no scope, permission,
/// role, or entitlement field: authorization is a separate module's decision, taken at
/// effect time against current policy.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SessionClaim {
    pub schema_version: String,
    pub session_id_verifier: SessionIdVerifier,
    pub subject_binding: SubjectBindingHandle,
    pub application: ApplicationId,
    pub tenant: TenantId,
    pub assurance_profile: AssuranceProfileId,
    pub factor_class: FactorClass,
    /// The digest of the authentication fact this session was issued from, so a session can
    /// never be re-pointed at a different fact than the one that produced it.
    pub authentication_fact_digest: String,
    pub issued_at: UnixSeconds,
    pub absolute_expiry: UnixSeconds,
    /// Idle bound in seconds. The *last use* it is measured against is server-side state,
    /// deliberately outside the signed claim, so the token cannot carry its own freshness.
    pub idle_lifetime_seconds: u64,
    /// Application-family epoch in force at mint. Verification requires this to be at least
    /// the live application epoch.
    pub application_epoch: SessionEpoch,
    /// Subject-binding family epoch in force at mint. Verification requires this to be at
    /// least the live binding epoch.
    pub binding_epoch: SessionEpoch,
    pub signing_key_id: SigningKeyId,
}

impl SessionClaim {
    fn identity_fields(&self) -> Vec<String> {
        vec![
            self.schema_version.clone(),
            self.session_id_verifier.as_str().to_owned(),
            self.subject_binding.as_str().to_owned(),
            self.application.to_string(),
            self.tenant.to_string(),
            self.assurance_profile.to_string(),
            self.factor_class.tag().to_owned(),
            self.authentication_fact_digest.clone(),
            self.issued_at.to_string(),
            self.absolute_expiry.to_string(),
            self.idle_lifetime_seconds.to_string(),
            self.application_epoch.to_string(),
            self.binding_epoch.to_string(),
            self.signing_key_id.to_string(),
        ]
    }

    /// The exact bytes the server signs.
    pub fn signing_message(&self) -> Vec<u8> {
        let fields = self.identity_fields();
        canonical_message(
            SESSION_CLAIM_SIGNING_DOMAIN,
            fields.iter().map(String::as_str),
        )
    }
}

// ---------------------------------------------------------------------------
// Keys, supplied by configuration.
// ---------------------------------------------------------------------------

/// The server's session signing key, supplied by custody/configuration.
///
/// No `Serialize`, no `Clone` of the secret out, redacted `Debug`. This crate never
/// generates, stores, or rotates key material; the selected stack puts that behind the
/// `CryptoCustody` port, which is not implemented in this wave.
pub struct SessionSigner {
    key: SigningKey,
    key_id: SigningKeyId,
}

impl SessionSigner {
    pub fn from_custody_secret(secret: [u8; 32], key_id: SigningKeyId) -> Self {
        Self {
            key: SigningKey::from_bytes(&secret),
            key_id,
        }
    }

    pub fn key_id(&self) -> &SigningKeyId {
        &self.key_id
    }

    /// The public half, as it would be recorded in verification configuration.
    pub fn verification_key_hex(&self) -> String {
        encode_hex(self.key.verifying_key().as_bytes())
    }

    fn sign(&self, claim: &SessionClaim) -> String {
        encode_hex(&self.key.sign(&claim.signing_message()).to_bytes())
    }
}

impl std::fmt::Debug for SessionSigner {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SessionSigner")
            .field("key_id", &self.key_id)
            .field("key", &"<redacted>")
            .finish()
    }
}

/// The configured session verification key. Supplied by policy, never by a token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionVerificationKey {
    key: VerifyingKey,
    key_id: SigningKeyId,
}

impl SessionVerificationKey {
    /// Parse a configured key: 64 lowercase hex characters of a valid ed25519 point.
    pub fn from_configured_hex(hex: &str, key_id: SigningKeyId) -> Result<Self, AuthnError> {
        let refuse = |detail: String| AuthnError::SessionAuthorityRefused {
            reason_class: REASON_SESSION_MALFORMED_KEY,
            detail,
        };
        let bytes = decode_hex::<VERIFICATION_KEY_BYTES>(hex)
            .ok_or_else(|| refuse(format!("key {key_id} is not 64 lowercase hex characters")))?;
        let key = VerifyingKey::from_bytes(&bytes)
            .map_err(|_| refuse(format!("key {key_id} is not a canonical ed25519 key")))?;
        Ok(Self { key, key_id })
    }

    pub fn key_id(&self) -> &SigningKeyId {
        &self.key_id
    }

    /// The public half, as lowercase hex for verification configuration and snapshot wire.
    pub fn verification_key_hex(&self) -> String {
        encode_hex(self.key.as_bytes())
    }
}

// ---------------------------------------------------------------------------
// Records, store, revocation state.
// ---------------------------------------------------------------------------

/// The authoritative server-side record. The claim and signature are immutable after issue;
/// `last_used_at` is the mutable server state the idle bound is measured against.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SessionRecord {
    pub claim: SessionClaim,
    pub signature_hex: String,
    pub last_used_at: UnixSeconds,
}

/// The live session store.
///
/// Owned by exactly one [`SessionAuthority`] and readable through
/// [`SessionAuthority::store`]. There is no public constructor and no API that accepts one,
/// so a caller cannot present a store of its own choosing to a lifecycle transition.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SessionStore {
    records: BTreeMap<SessionIdVerifier, SessionRecord>,
}

impl SessionStore {
    pub(crate) fn new() -> Self {
        Self {
            records: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn get(&self, verifier: &SessionIdVerifier) -> Option<&SessionRecord> {
        self.records.get(verifier)
    }

    pub fn verifiers(&self) -> impl Iterator<Item = &SessionIdVerifier> {
        self.records.keys()
    }
}

/// Why a session or family was revoked.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RevocationCause {
    /// The subject logged out of this one session.
    Logout,
    /// "Log out everywhere" for one subject binding.
    LogoutAll,
    /// A credential was removed, replaced, or reported compromised.
    CredentialCompromise,
    /// Recovery entered quarantine.
    RecoveryQuarantine,
    /// The application was suspended.
    ApplicationSuspension,
    /// A policy action revoked the family.
    PolicyAction,
}

/// The live revocation state a verifier must consult.
///
/// Two independent primitives, both checked on every verification:
///
/// - a per-session revocation list, keyed by verifier;
/// - monotonic epochs per application and per subject binding. A claim is displaced when
///   either recorded family epoch is below the live epoch of that family. Both axes are
///   checked; the maximum of the two is not a cut.
///
/// Owned by exactly one [`SessionAuthority`] and readable through
/// [`SessionAuthority::revocations`]. There is no public constructor and no API that accepts
/// one: a caller-supplied "current state" is not current state, and a hand-built one whose
/// family epoch sat *above* the live epoch used to let a fact be minted with an epoch that no
/// later revocation could displace.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RevocationState {
    application_epochs: BTreeMap<ApplicationId, SessionEpoch>,
    binding_epochs: BTreeMap<SubjectBindingHandle, SessionEpoch>,
    revoked_sessions: BTreeMap<SessionIdVerifier, RevocationCause>,
}

impl RevocationState {
    pub(crate) fn new() -> Self {
        Self {
            application_epochs: BTreeMap::new(),
            binding_epochs: BTreeMap::new(),
            revoked_sessions: BTreeMap::new(),
        }
    }

    /// The epoch of one application family, or genesis if that family has never been cut.
    pub fn application_family_epoch(&self, application: &ApplicationId) -> SessionEpoch {
        self.application_epochs
            .get(application)
            .copied()
            .unwrap_or(SessionEpoch::GENESIS)
    }

    /// The epoch of one subject-binding family, or genesis if that family has never been cut.
    pub fn binding_family_epoch(&self, binding: &SubjectBindingHandle) -> SessionEpoch {
        self.binding_epochs
            .get(binding)
            .copied()
            .unwrap_or(SessionEpoch::GENESIS)
    }

    /// Whether a recorded pair is below either live family. Both axes are required; the
    /// maximum of the two is not a cut.
    pub fn pair_displaces(
        &self,
        application: &ApplicationId,
        binding: &SubjectBindingHandle,
        recorded_application_epoch: SessionEpoch,
        recorded_binding_epoch: SessionEpoch,
    ) -> bool {
        // A recorded epoch at saturation can never be shown current: the family cannot cut
        // again, so the pair comparison would admit that session forever. Fail closed.
        recorded_application_epoch.is_saturated()
            || recorded_binding_epoch.is_saturated()
            || recorded_application_epoch < self.application_family_epoch(application)
            || recorded_binding_epoch < self.binding_family_epoch(binding)
    }

    pub fn revocation_cause(&self, verifier: &SessionIdVerifier) -> Option<RevocationCause> {
        self.revoked_sessions.get(verifier).copied()
    }

    fn record_session_revocation(&mut self, verifier: SessionIdVerifier, cause: RevocationCause) {
        // First cause wins: a session revoked for compromise is not relabelled as a logout
        // by a later duplicate call.
        self.revoked_sessions.entry(verifier).or_insert(cause);
    }

    fn advance_application_epoch(
        &mut self,
        application: &ApplicationId,
    ) -> Result<SessionEpoch, AuthnError> {
        let current = self.application_family_epoch(application);
        let Some(next) = current.checked_next() else {
            return Err(AuthnError::SessionAuthorityRefused {
                reason_class: REASON_SESSION_EPOCH_EXHAUSTED,
                detail: format!(
                    "application family {application} is at epoch {current}; advancing would \
                     saturate rather than cut"
                ),
            });
        };
        self.application_epochs.insert(application.clone(), next);
        Ok(next)
    }

    fn advance_binding_epoch(
        &mut self,
        binding: &SubjectBindingHandle,
    ) -> Result<SessionEpoch, AuthnError> {
        let current = self.binding_family_epoch(binding);
        let Some(next) = current.checked_next() else {
            return Err(AuthnError::SessionAuthorityRefused {
                reason_class: REASON_SESSION_EPOCH_EXHAUSTED,
                detail: format!(
                    "binding family {binding} is at epoch {current}; advancing would saturate \
                     rather than cut"
                ),
            });
        };
        self.binding_epochs.insert(binding.clone(), next);
        Ok(next)
    }

    #[cfg(test)]
    pub(crate) fn force_application_epoch(
        &mut self,
        application: ApplicationId,
        epoch: SessionEpoch,
    ) {
        self.application_epochs.insert(application, epoch);
    }

    #[cfg(test)]
    pub(crate) fn force_binding_epoch(
        &mut self,
        binding: SubjectBindingHandle,
        epoch: SessionEpoch,
    ) {
        self.binding_epochs.insert(binding, epoch);
    }
}

/// The lifecycle position of a record, derived from the record plus live state. It is never
/// stored on the record, so there is no way for a stored status to disagree with the state
/// that governs it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionLifecycle {
    Active,
    Revoked(RevocationCause),
    EpochDisplaced,
    Expired,
}

/// Why a presented session did not verify.
///
/// Distinguishable internally so an operator can tell a misconfiguration from an attack;
/// callers are expected to collapse them into one non-enumerating outcome at the edge.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SessionRejection {
    /// No record exists for the presented identifier.
    UnknownSession,
    /// The record's claim does not bind the presented identifier.
    IdentifierBindingMismatch,
    /// The claim's schema version is not the one this module accepts.
    SchemaVersionUnknown,
    /// The claim names a different signing key than the configured one.
    SigningKeyIdentityMismatch,
    /// The signature field is not 128 lowercase hex characters.
    MalformedSignature,
    /// The signature does not verify under the configured key over the domain-separated
    /// claim bytes.
    SignatureInvalid,
    /// This exact session is on the revocation list.
    Revoked(RevocationCause),
    /// The claim's epoch is below the live epoch of its application or binding family.
    EpochDisplaced,
    /// The absolute expiry has passed.
    AbsoluteExpiry,
    /// The idle bound elapsed since the last recorded use.
    IdleExpiry,
    /// The claim was presented before its own issue time.
    NotYetValid,
    /// The claim's assurance profile is no longer declared in the catalog.
    AssuranceProfileUndeclared,
}

impl SessionRejection {
    /// The stable reason class recorded in the journal.
    pub fn reason_class(self) -> &'static str {
        match self {
            Self::UnknownSession => "session-unknown",
            Self::IdentifierBindingMismatch => "session-identifier-binding-mismatch",
            Self::SchemaVersionUnknown => "session-claim-schema-unknown",
            Self::SigningKeyIdentityMismatch => "session-signing-key-identity-mismatch",
            Self::MalformedSignature => "session-signature-malformed",
            Self::SignatureInvalid => "session-signature-invalid",
            Self::Revoked(_) => "session-revoked",
            Self::EpochDisplaced => "session-epoch-displaced",
            Self::AbsoluteExpiry => "session-absolute-expiry",
            Self::IdleExpiry => "session-idle-expiry",
            Self::NotYetValid => "session-not-yet-valid",
            Self::AssuranceProfileUndeclared => "session-assurance-profile-undeclared",
        }
    }
}

/// What a successful issue produces. The identifier is returned exactly once, to be handed
/// to the client; the store keeps only its verifier.
#[derive(Debug)]
pub struct IssuedSession {
    pub session_id: SessionId,
    pub verifier: SessionIdVerifier,
    pub claim: SessionClaim,
}

/// A session that verified against the live store and revocation state.
///
/// It carries the declared control facts of the session and no authority. A consumer that
/// wants to know whether an action is permitted asks the authorization module with this in
/// hand; it never reads permission out of this value, because there is none to read.
///
/// It **is** `Clone`, deliberately, and that is not a second right: it is the *result* of one
/// verification at `verified_at`, it grants nothing, and it cannot be presented to anything —
/// only a [`SessionId`] can, and only through [`SessionAuthority::verify`] against live state.
/// A copy of it is as stale as the original, which is why a consumer re-verifies per use
/// rather than retaining one of these.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedSession {
    claim: SessionClaim,
    verified_at: UnixSeconds,
}

impl VerifiedSession {
    pub fn claim(&self) -> &SessionClaim {
        &self.claim
    }

    pub fn subject_binding(&self) -> &SubjectBindingHandle {
        &self.claim.subject_binding
    }

    pub fn assurance_profile(&self) -> &AssuranceProfileId {
        &self.claim.assurance_profile
    }

    pub fn verified_at(&self) -> UnixSeconds {
        self.verified_at
    }
}

// ---------------------------------------------------------------------------
// The authority.
// ---------------------------------------------------------------------------

/// Trusted-owner evidence that one provider-scoped credential belongs to one subject binding.
///
/// The record is private authority state. Recovery callers can present an assertion, but they
/// cannot stamp that assertion with an owner: only [`SessionAuthority::enroll_recovery_passkey`]
/// creates or refreshes this record, at the live application/binding epoch pair.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecoveryPasskeyEnrollment {
    provider_namespace: ProviderNamespaceId,
    provider_issuer: ProviderIssuerId,
    credential_handle: CredentialHandle,
    application: ApplicationId,
    subject_binding: SubjectBindingHandle,
    application_epoch: SessionEpoch,
    binding_epoch: SessionEpoch,
    enrolled_at: UnixSeconds,
}

fn recovery_passkey_enrollment_key(
    application: &ApplicationId,
    provider_namespace: &ProviderNamespaceId,
    provider_issuer: &ProviderIssuerId,
    credential_handle: &CredentialHandle,
) -> String {
    digest_of(
        RECOVERY_PASSKEY_ENROLLMENT_KEY_DOMAIN,
        [
            application.as_str(),
            provider_namespace.as_str(),
            provider_issuer.as_str(),
            credential_handle.as_str(),
        ],
    )
}

fn recovery_passkey_ceremony_key(verified: &VerifiedProviderAssertion) -> String {
    let assertion = verified.assertion();
    digest_of(
        RECOVERY_PASSKEY_CEREMONY_CONSUMPTION_DOMAIN,
        [
            assertion.application.as_str(),
            assertion.provider_namespace.as_str(),
            assertion.issuer.as_str(),
            assertion.ceremony.as_str(),
        ],
    )
}

/// The session authority: the configured verification key, the declared assurance catalog,
/// the declared maximum age of an authentication fact it will mint a session from — and all
/// of the live state those decisions are taken against.
///
/// # It owns its state, and is therefore not `Clone`
///
/// The registered provider routes, session store, revocation state, fact consumption ledger,
/// recovery-passkey ownership records, recovery-ceremony consumption ledger, and journal are
/// private fields. Nothing accepts them as arguments, so callers cannot select the "current"
/// state a decision uses. Cloning an authority would recreate exactly that fork, so
/// `SessionAuthority` is not `Clone`.
///
/// **The bound on that guarantee:** it is per authority, and an authority lives in one
/// process. See the module's *IN-PROCESS TRUST BOUNDARY* section.
#[derive(Debug)]
pub struct SessionAuthority {
    verification_key: SessionVerificationKey,
    catalog: AssuranceCatalog,
    max_authentication_fact_age_seconds: u64,
    routes: ProviderRouteRegistry,
    store: SessionStore,
    revocations: RevocationState,
    consumed: FactConsumptionLedger,
    recovery_passkey_enrollments: BTreeMap<String, RecoveryPasskeyEnrollment>,
    consumed_recovery_passkey_ceremonies: BTreeMap<String, UnixSeconds>,
    journal: AuthnJournal,
}

impl SessionAuthority {
    /// Build an authority, with the provider routes the operator has registered.
    ///
    /// `max_authentication_fact_age_seconds` is operator configuration, not a constant
    /// invented here: it is the window inside which a ceremony's evidence may still be spent
    /// for a session. Zero is refused, because a zero window would refuse every issue for a
    /// reason no configuration named.
    ///
    /// The store, revocation state, consumption ledgers, recovery-passkey enrollments, and
    /// journal start empty and belong to this authority for its lifetime.
    pub fn new(
        verification_key: SessionVerificationKey,
        catalog: AssuranceCatalog,
        max_authentication_fact_age_seconds: u64,
        routes: ProviderRouteRegistry,
    ) -> Result<Self, AuthnError> {
        if max_authentication_fact_age_seconds == 0 {
            return Err(AuthnError::SessionAuthorityRefused {
                reason_class: REASON_SESSION_ZERO_MAX_FACT_AGE,
                detail: "a zero maximum authentication-fact age is never satisfiable".to_owned(),
            });
        }
        Ok(Self {
            verification_key,
            catalog,
            max_authentication_fact_age_seconds,
            routes,
            store: SessionStore::new(),
            revocations: RevocationState::new(),
            consumed: FactConsumptionLedger::new(),
            recovery_passkey_enrollments: BTreeMap::new(),
            consumed_recovery_passkey_ceremonies: BTreeMap::new(),
            journal: AuthnJournal::new(),
        })
    }

    pub fn catalog(&self) -> &AssuranceCatalog {
        &self.catalog
    }

    pub fn max_authentication_fact_age_seconds(&self) -> u64 {
        self.max_authentication_fact_age_seconds
    }

    /// This authority's live session store. Read-only to a caller.
    pub fn store(&self) -> &SessionStore {
        &self.store
    }

    /// This authority's live revocation state. Read-only to a caller: it is advanced only by
    /// this authority's own revocation transitions.
    pub fn revocations(&self) -> &RevocationState {
        &self.revocations
    }

    /// The provider routes registered with this authority right now.
    pub fn routes(&self) -> &ProviderRouteRegistry {
        &self.routes
    }

    /// This authority's fact consumption ledger. Read-only: a fact is spent by
    /// [`issue`](Self::issue) and by nothing else.
    pub fn consumption_ledger(&self) -> &FactConsumptionLedger {
        &self.consumed
    }

    /// The chained event log of every transition this authority has taken.
    pub fn journal(&self) -> &AuthnJournal {
        &self.journal
    }

    /// Enroll a provider-scoped recovery passkey for a subject under this authority's trusted
    /// owner-administration boundary.
    ///
    /// Enrollment is deliberately separate from challenge input: a recovery caller may present
    /// an admitted assertion, but cannot declare who owns its credential. The authority records
    /// the live application/binding epoch pair. Any later family cut makes this enrollment stale
    /// until trusted administration explicitly refreshes it.
    pub fn enroll_recovery_passkey(
        &mut self,
        binding: &SubjectBinding,
        provider_namespace: ProviderNamespaceId,
        provider_issuer: ProviderIssuerId,
        credential_handle: CredentialHandle,
        now: UnixSeconds,
    ) -> Result<(), AuthnError> {
        let application_epoch = self
            .revocations
            .application_family_epoch(binding.application());
        let binding_epoch = self.revocations.binding_family_epoch(binding.handle());
        if application_epoch.is_saturated() || binding_epoch.is_saturated() {
            self.journal.append(
                AuthnEventKind::RecoveryRefused,
                now,
                binding.application(),
                Some(binding.handle()),
                REASON_RECOVERY_PASSKEY_ENROLLMENT_STALE,
                BTreeMap::from([
                    (
                        "application_epoch".to_owned(),
                        application_epoch.to_string(),
                    ),
                    ("binding_epoch".to_owned(), binding_epoch.to_string()),
                ]),
            );
            return Err(AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_PASSKEY_ENROLLMENT_STALE,
                detail: "recovery passkeys cannot be enrolled against a saturated family epoch"
                    .to_owned(),
            });
        }
        let key = recovery_passkey_enrollment_key(
            binding.application(),
            &provider_namespace,
            &provider_issuer,
            &credential_handle,
        );
        if let Some(existing) = self.recovery_passkey_enrollments.get(&key)
            && (existing.application != *binding.application()
                || existing.subject_binding != *binding.handle()
                || existing.provider_namespace != provider_namespace
                || existing.provider_issuer != provider_issuer
                || existing.credential_handle != credential_handle)
        {
            self.journal.append(
                AuthnEventKind::RecoveryRefused,
                now,
                binding.application(),
                Some(binding.handle()),
                REASON_RECOVERY_PASSKEY_ENROLLMENT_CONFLICT,
                BTreeMap::from([("enrollment_key".to_owned(), key.clone())]),
            );
            return Err(AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_PASSKEY_ENROLLMENT_CONFLICT,
                detail: format!(
                    "credential {credential_handle} is already enrolled to another subject binding"
                ),
            });
        }
        self.recovery_passkey_enrollments.insert(
            key.clone(),
            RecoveryPasskeyEnrollment {
                provider_namespace,
                provider_issuer,
                credential_handle,
                application: binding.application().clone(),
                subject_binding: binding.handle().clone(),
                application_epoch,
                binding_epoch,
                enrolled_at: now,
            },
        );
        self.journal.append(
            AuthnEventKind::RecoveryPasskeyEnrolled,
            now,
            binding.application(),
            Some(binding.handle()),
            "accepted",
            BTreeMap::from([
                ("enrollment_key".to_owned(), key),
                (
                    "application_epoch".to_owned(),
                    application_epoch.to_string(),
                ),
                ("binding_epoch".to_owned(), binding_epoch.to_string()),
            ]),
        );
        Ok(())
    }

    /// Validate trusted-owner enrollment for a recovery assertion and durably consume its
    /// provider ceremony. Crate-private so only the recovery state machine can spend this
    /// namespace.
    pub(crate) fn consume_recovery_passkey_challenge(
        &mut self,
        verified: &VerifiedProviderAssertion,
        application: &ApplicationId,
        subject_binding: &SubjectBindingHandle,
        now: UnixSeconds,
    ) -> Result<(SessionEpoch, SessionEpoch), AuthnError> {
        let assertion = verified.assertion();
        let enrollment_key = recovery_passkey_enrollment_key(
            &assertion.application,
            &assertion.provider_namespace,
            &assertion.issuer,
            &assertion.credential_handle,
        );
        let Some(enrollment) = self.recovery_passkey_enrollments.get(&enrollment_key) else {
            return Err(AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_PASSKEY_NOT_ENROLLED,
                detail: format!(
                    "credential {} has no trusted-owner recovery enrollment for application {}",
                    assertion.credential_handle, assertion.application
                ),
            });
        };
        if enrollment.application != *application
            || enrollment.subject_binding != *subject_binding
            || enrollment.provider_namespace != assertion.provider_namespace
            || enrollment.provider_issuer != assertion.issuer
            || enrollment.credential_handle != assertion.credential_handle
        {
            return Err(AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_PASSKEY_OWNER_MISMATCH,
                detail: format!(
                    "credential {} is not enrolled to recovery subject binding {} in application {}",
                    assertion.credential_handle, subject_binding, application
                ),
            });
        }
        let live_application_epoch = self.revocations.application_family_epoch(application);
        let live_binding_epoch = self.revocations.binding_family_epoch(subject_binding);
        if enrollment.application_epoch != live_application_epoch
            || enrollment.binding_epoch != live_binding_epoch
            || self.revocations.pair_displaces(
                application,
                subject_binding,
                enrollment.application_epoch,
                enrollment.binding_epoch,
            )
        {
            return Err(AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_PASSKEY_ENROLLMENT_STALE,
                detail: format!(
                    "credential {} enrolled at {} had epoch pair ({}, {}) but the live pair is ({}, {})",
                    assertion.credential_handle,
                    enrollment.enrolled_at,
                    enrollment.application_epoch,
                    enrollment.binding_epoch,
                    live_application_epoch,
                    live_binding_epoch
                ),
            });
        }
        let ceremony_key = recovery_passkey_ceremony_key(verified);
        if let Some(consumed_at) = self
            .consumed_recovery_passkey_ceremonies
            .get(&ceremony_key)
            .copied()
        {
            return Err(AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_PASSKEY_CEREMONY_REPLAYED,
                detail: format!(
                    "provider ceremony {} was already consumed for recovery at {consumed_at}",
                    assertion.ceremony
                ),
            });
        }
        self.consumed_recovery_passkey_ceremonies
            .insert(ceremony_key, now);
        Ok((live_application_epoch, live_binding_epoch))
    }

    /// Seal this authority for persistence under a custody-held signing key.
    pub fn seal(
        &self,
        signer: &AuthoritySnapshotSigner,
    ) -> Result<SealedAuthoritySnapshot, AuthnError> {
        let wire = self.snapshot_ref();
        let snapshot =
            serde_json::to_vec(&wire).map_err(|error| AuthnError::CanonicalEncoding {
                context: "session-authority-snapshot",
                reason: error.to_string(),
            })?;
        let signature_hex = signer.sign_snapshot(&snapshot);
        Ok(SealedAuthoritySnapshot {
            snapshot,
            signature_hex,
        })
    }

    /// Rehydrate an authority from a signed snapshot.
    ///
    /// Verifies the domain-separated ed25519 signature, then rebuilds routes, catalog, and
    /// verification key from wire form so registry fingerprints are re-derived and malformed
    /// configuration is refused. Public callers must use this path; unsealed bytes are accepted
    /// only through the crate-private `restore` helper used in tests.
    pub fn restore_sealed(
        sealed: &SealedAuthoritySnapshot,
        verifying_key: &AuthoritySnapshotVerifyingKey,
    ) -> Result<Self, AuthnError> {
        if sealed.signature_hex.is_empty() {
            return Err(AuthnError::SnapshotSignatureInvalid {
                detail: "signature is missing".to_owned(),
            });
        }
        verifying_key.verify_snapshot(&sealed.snapshot, &sealed.signature_hex)?;
        Self::restore(&sealed.snapshot)
    }

    /// Rehydrate an authority from unsealed bytes. Crate-private: tests and [`Self::restore_sealed`].
    pub(crate) fn restore(serialized: &[u8]) -> Result<Self, AuthnError> {
        let wire: AuthoritySnapshotWire = serde_json::from_slice(serialized).map_err(|error| {
            AuthnError::SnapshotAuthorityRefused {
                detail: format!("snapshot bytes are not a valid authority snapshot: {error}"),
            }
        })?;
        if wire.schema_version != SESSION_AUTHORITY_SNAPSHOT_SCHEMA_VERSION {
            return Err(AuthnError::SnapshotAuthorityRefused {
                detail: format!(
                    "session authority snapshot schema {} is not accepted",
                    wire.schema_version
                ),
            });
        }
        if wire.max_authentication_fact_age_seconds == 0 {
            return Err(AuthnError::SessionAuthorityRefused {
                reason_class: REASON_SESSION_ZERO_MAX_FACT_AGE,
                detail: "a zero maximum authentication-fact age is never satisfiable".to_owned(),
            });
        }
        let verification_key = SessionVerificationKey::from_configured_hex(
            &wire.session_verification_key_hex,
            wire.session_verification_key_id,
        )?;
        let catalog = AssuranceCatalog::try_from(wire.catalog)?;
        let mut routes = ProviderRouteRegistry::new();
        for route_wire in wire.routes {
            routes.register(ProviderRoute::new(route_wire)?);
        }
        for record in wire.store.records.values() {
            if record.claim.schema_version != SESSION_CLAIM_SCHEMA_VERSION {
                return Err(AuthnError::SnapshotAuthorityRefused {
                    detail: format!(
                        "session claim schema {} is not accepted; v1 claims refuse restore",
                        record.claim.schema_version
                    ),
                });
            }
        }
        for (key, enrollment) in &wire.recovery_passkey_enrollments {
            let expected = recovery_passkey_enrollment_key(
                &enrollment.application,
                &enrollment.provider_namespace,
                &enrollment.provider_issuer,
                &enrollment.credential_handle,
            );
            if key != &expected {
                return Err(AuthnError::SnapshotAuthorityRefused {
                    detail: format!(
                        "recovery passkey enrollment key {key} does not bind its record"
                    ),
                });
            }
        }
        for key in wire.recovery_passkey_ceremony_consumption.keys() {
            let canonical = key
                .strip_prefix("sha256:")
                .and_then(decode_hex::<32>)
                .is_some();
            if !canonical {
                return Err(AuthnError::SnapshotAuthorityRefused {
                    detail: format!(
                        "recovery passkey ceremony consumption key {key} is not canonical"
                    ),
                });
            }
        }
        Ok(Self {
            verification_key,
            catalog,
            max_authentication_fact_age_seconds: wire.max_authentication_fact_age_seconds,
            routes,
            store: wire.store,
            revocations: wire.revocations,
            consumed: FactConsumptionLedger::from_consumed_map(wire.fact_consumption_ledger),
            recovery_passkey_enrollments: wire.recovery_passkey_enrollments,
            consumed_recovery_passkey_ceremonies: wire.recovery_passkey_ceremony_consumption,
            journal: wire.journal,
        })
    }

    /// Write a snapshot without copying the growing authority ledgers or signing it.
    pub fn write_snapshot(&self, writer: impl std::io::Write) -> serde_json::Result<()> {
        serde_json::to_writer(writer, &self.snapshot_ref())
    }

    fn snapshot_ref(&self) -> AuthoritySnapshotRef<'_> {
        AuthoritySnapshotRef {
            schema_version: SESSION_AUTHORITY_SNAPSHOT_SCHEMA_VERSION.to_owned(),
            session_verification_key_id: self.verification_key.key_id().clone(),
            session_verification_key_hex: self.verification_key.verification_key_hex(),
            catalog: self.catalog.clone().into(),
            max_authentication_fact_age_seconds: self.max_authentication_fact_age_seconds,
            routes: self.routes.routes_wire(),
            store: &self.store,
            revocations: &self.revocations,
            fact_consumption_ledger: self.consumed.consumed_map(),
            recovery_passkey_enrollments: &self.recovery_passkey_enrollments,
            recovery_passkey_ceremony_consumption: &self.consumed_recovery_passkey_ceremonies,
            journal: &self.journal,
        }
    }

    #[cfg(test)]
    fn snapshot_wire(&self) -> AuthoritySnapshotWire {
        AuthoritySnapshotWire {
            schema_version: SESSION_AUTHORITY_SNAPSHOT_SCHEMA_VERSION.to_owned(),
            session_verification_key_id: self.verification_key.key_id().clone(),
            session_verification_key_hex: self.verification_key.verification_key_hex(),
            catalog: self.catalog.clone().into(),
            max_authentication_fact_age_seconds: self.max_authentication_fact_age_seconds,
            routes: self.routes.routes_wire(),
            store: self.store.clone(),
            revocations: self.revocations.clone(),
            fact_consumption_ledger: self.consumed.consumed_map().clone(),
            recovery_passkey_enrollments: self.recovery_passkey_enrollments.clone(),
            recovery_passkey_ceremony_consumption: self
                .consumed_recovery_passkey_ceremonies
                .clone(),
            journal: self.journal.clone(),
        }
    }

    pub(crate) fn journal_mut(&mut self) -> &mut AuthnJournal {
        &mut self.journal
    }

    /// Crate-private, test-only mutable access to the store, so a test can tamper with a
    /// stored record the way a compromised database would. It is `pub(crate)` and behind
    /// `cfg(test)`, so no caller of this crate can reach it.
    #[cfg(test)]
    pub(crate) fn store_mut(&mut self) -> &mut SessionStore {
        &mut self.store
    }

    #[cfg(test)]
    pub(crate) fn revocations_mut(&mut self) -> &mut RevocationState {
        &mut self.revocations
    }

    /// Register a provider route additively. An edited configuration inserts a new
    /// fingerprint and leaves the previous one registered. Use [`Self::replace_route`]
    /// when rotation must make the old fingerprint unusable for issuance.
    pub fn register_route(&mut self, route: ProviderRoute) -> &mut Self {
        self.routes.register(route);
        self
    }

    /// Atomically replace the route for this configuration's stable identity. The previous
    /// fingerprint for that identity is removed and is unusable for issuance.
    pub fn replace_route(&mut self, route: ProviderRoute) -> Option<ProviderRoute> {
        self.routes.replace(route)
    }

    /// Withdraw a route by fingerprint. A fact admitted under it stops issuing.
    pub fn withdraw_route(&mut self, fingerprint: &str) -> bool {
        self.routes.withdraw(fingerprint)
    }

    /// Issue a session from an authentication fact.
    ///
    /// The lifetimes come from the fact's declared assurance profile — the caller cannot
    /// name a duration — and both family epochs are read from the live revocation state, so a
    /// session is never minted below an epoch that would immediately displace it.
    ///
    /// # The fact is re-validated here, not trusted here
    ///
    /// A fact records what agreed with what at ceremony time. That is evidence of a past
    /// state, and a past state is not authority to act now, so every load-bearing property is
    /// re-derived against live state before anything is minted:
    ///
    /// - the fact's validating **catalog** must still be this authority's catalog, and the
    ///   profile it names must still resolve, still declare the fact's factor class, still
    ///   permit its provider namespace, and — the check whose absence let a recovery restore
    ///   under a requirement it never met — have its `requires_user_verification` actually
    ///   satisfied by the fact's control facts;
    /// - the **provider route** that admitted the ceremony must still be registered with the
    ///   exact configuration it was admitted under, so a withdrawn or tightened route stops
    ///   issuing rather than merely stopping new admissions;
    /// - the fact must be **fresh** relative to the authority's declared maximum fact age;
    /// - the fact's recorded **application and binding epochs** must each be at least the
    ///   live epoch of that family, so a compromise, logout-all, quarantine, or suspension
    ///   invalidates the minting evidence and not only the sessions already minted from it;
    /// - the fact must be **unspent**, and it is spent here, so one ceremony mints at most
    ///   one session ever. The spend is recorded only after every other check has passed, so
    ///   a refusal never burns a fact a caller could still legitimately use.
    ///
    /// Only the signer, the fact, the identifier and the instant are arguments. The live
    /// store, revocation state, route registry, consumption ledger and journal are this
    /// authority's own fields. An earlier version took each of them per call, which meant the
    /// **caller** decided which consumption ledger a fact was spent against — so two ledgers,
    /// or one cloned before the spend, minted two sessions from one fact in a single process.
    /// One authority now has exactly one of each, and a fact cannot be spent twice against it.
    pub fn issue(
        &mut self,
        signer: &SessionSigner,
        fact: &AuthenticationFact,
        session_id: SessionId,
        now: UnixSeconds,
    ) -> Result<IssuedSession, AuthnError> {
        self.check_issue_signer(signer, fact, now)?;
        let profile = self.resolve_fact_profile(fact, now)?;
        self.check_fact_route(fact, now)?;
        self.check_fact_freshness(fact, now)?;
        self.check_fact_epochs(fact, now)?;
        self.check_fact_unspent(fact, now)?;
        let absolute_expiry = self.absolute_expiry(fact, now, &profile)?;
        let verifier = session_id.verifier();
        self.check_session_identifier(&verifier, fact, now)?;
        let (application_epoch, binding_epoch) = self.current_family_epochs(fact, now)?;
        let claim = SessionClaim {
            schema_version: SESSION_CLAIM_SCHEMA_VERSION.to_owned(),
            session_id_verifier: verifier.clone(),
            subject_binding: fact.subject_binding().clone(),
            application: fact.application().clone(),
            tenant: fact.tenant().clone(),
            assurance_profile: fact.assurance_profile().clone(),
            factor_class: fact.factor_class(),
            authentication_fact_digest: fact.digest(),
            issued_at: now,
            absolute_expiry,
            idle_lifetime_seconds: profile.idle_session_lifetime_seconds,
            application_epoch,
            binding_epoch,
            signing_key_id: signer.key_id().clone(),
        };
        let signature_hex = signer.sign(&claim);
        // The fact is spent only now, once every refusal path is behind us: a refused issue
        // must never burn evidence the caller could still legitimately present.
        self.consumed.consume(fact, now);
        self.store.records.insert(
            verifier.clone(),
            SessionRecord {
                claim: claim.clone(),
                signature_hex,
                last_used_at: now,
            },
        );
        self.journal.append(
            AuthnEventKind::SessionIssued,
            now,
            fact.application(),
            Some(fact.subject_binding()),
            "accepted",
            BTreeMap::from([
                ("session_id_verifier".to_owned(), verifier.to_string()),
                (
                    "assurance_profile".to_owned(),
                    fact.assurance_profile().to_string(),
                ),
                ("factor_class".to_owned(), fact.factor_class().to_string()),
                (
                    "application_epoch".to_owned(),
                    application_epoch.to_string(),
                ),
                ("binding_epoch".to_owned(), binding_epoch.to_string()),
                (
                    "authentication_fact_digest".to_owned(),
                    claim.authentication_fact_digest.clone(),
                ),
                (
                    "recovery_established".to_owned(),
                    fact.is_recovery_established().to_string(),
                ),
            ]),
        );
        Ok(IssuedSession {
            session_id,
            verifier,
            claim,
        })
    }

    // Every refused issue transition appends exactly one journal entry before returning,
    // so the "complete" journal claim holds across issue as it does across verify,
    // revoke, and recovery. The fact names the application and subject binding even on a
    // refusal, so a refused issue is attributed rather than anonymous.
    fn journal_issue_refusal(
        &mut self,
        fact: &AuthenticationFact,
        now: UnixSeconds,
        reason_class: &str,
        detail: BTreeMap<String, String>,
    ) {
        self.journal.append(
            AuthnEventKind::SessionIssueRefused,
            now,
            fact.application(),
            Some(fact.subject_binding()),
            reason_class,
            detail,
        );
    }

    fn refuse_issue(
        &mut self,
        fact: &AuthenticationFact,
        now: UnixSeconds,
        reason_class: &'static str,
        detail: String,
        key: &str,
        value: String,
    ) -> AuthnError {
        self.journal_issue_refusal(
            fact,
            now,
            reason_class,
            BTreeMap::from([(key.to_owned(), value)]),
        );
        AuthnError::SessionIssueRefused {
            reason_class,
            detail,
        }
    }

    fn check_issue_signer(
        &mut self,
        signer: &SessionSigner,
        fact: &AuthenticationFact,
        now: UnixSeconds,
    ) -> Result<(), AuthnError> {
        if signer.key_id() != self.verification_key.key_id()
            || signer.verification_key_hex() != encode_hex(self.verification_key.key.as_bytes())
        {
            let detail = format!(
                "signer {} does not match the configured verification key {}",
                signer.key_id(),
                self.verification_key.key_id()
            );
            self.journal_issue_refusal(
                fact,
                now,
                REASON_SESSION_MALFORMED_KEY,
                BTreeMap::from([("detail".to_owned(), detail.clone())]),
            );
            return Err(AuthnError::SessionAuthorityRefused {
                reason_class: REASON_SESSION_MALFORMED_KEY,
                detail,
            });
        }
        Ok(())
    }

    fn resolve_fact_profile(
        &mut self,
        fact: &AuthenticationFact,
        now: UnixSeconds,
    ) -> Result<AssuranceProfile, AuthnError> {
        // The fact must have been validated under this authority's own catalog. A fact
        // validated under a different catalog — even one that declares a profile of the same
        // name — is refused, so factor-class/namespace/user-verification agreement cannot be
        // laundered across catalogs by resolving the profile name in a second catalog here.
        if fact.catalog_fingerprint() != self.catalog.fingerprint() {
            let detail = format!(
                "fact was validated under catalog {} but this authority uses catalog {}",
                fact.catalog_fingerprint(),
                self.catalog.fingerprint()
            );
            self.journal_issue_refusal(
                fact,
                now,
                REASON_SESSION_CATALOG_FINGERPRINT_MISMATCH,
                BTreeMap::from([("detail".to_owned(), detail.clone())]),
            );
            return Err(AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_CATALOG_FINGERPRINT_MISMATCH,
                detail,
            });
        }
        let profile = match self.catalog.resolve(fact.assurance_profile()) {
            Ok(profile) => profile.clone(),
            Err(error) => {
                self.journal_issue_refusal(
                    fact,
                    now,
                    REASON_ASSURANCE_PROFILE_UNKNOWN,
                    BTreeMap::from([(
                        "assurance_profile".to_owned(),
                        fact.assurance_profile().to_string(),
                    )]),
                );
                return Err(error);
            }
        };
        // Fact-versus-profile agreement, re-derived here rather than trusted from the fact.
        // The fact's own constructor checked these for a provider ceremony; a recovery-origin
        // fact never went through that constructor at all, so without these three checks a
        // recovery could bind itself to a profile whose factor class, namespace, or
        // user-verification requirement it does not satisfy.
        if profile.factor_class != fact.factor_class() {
            return Err(self.refuse_issue(
                fact,
                now,
                REASON_PROFILE_FACTOR_CLASS_MISMATCH,
                format!(
                    "profile {} declares {} but the fact records {}",
                    fact.assurance_profile(),
                    profile.factor_class,
                    fact.factor_class()
                ),
                "factor_class",
                fact.factor_class().to_string(),
            ));
        }
        if !profile
            .permitted_provider_namespaces
            .contains(fact.provider_namespace())
        {
            return Err(self.refuse_issue(
                fact,
                now,
                REASON_PROFILE_NAMESPACE_NOT_PERMITTED,
                format!(
                    "profile {} does not permit namespace {}",
                    fact.assurance_profile(),
                    fact.provider_namespace()
                ),
                "provider_namespace",
                fact.provider_namespace().to_string(),
            ));
        }
        if profile.requires_user_verification && !fact.establishes_user_verification() {
            return Err(self.refuse_issue(
                fact,
                now,
                REASON_PROFILE_USER_VERIFICATION_MISSING,
                format!(
                    "profile {} requires user verification and the fact establishes none",
                    fact.assurance_profile()
                ),
                "assurance_profile",
                fact.assurance_profile().to_string(),
            ));
        }
        Ok(profile)
    }

    // The route that admitted the ceremony must still be registered, unchanged.
    fn check_fact_route(
        &mut self,
        fact: &AuthenticationFact,
        now: UnixSeconds,
    ) -> Result<(), AuthnError> {
        if let FactOrigin::ProviderCeremony {
            route_fingerprint, ..
        } = fact.origin()
            && !self.routes.contains_fingerprint(route_fingerprint)
        {
            return Err(self.refuse_issue(
                fact,
                now,
                REASON_SESSION_FACT_ROUTE_UNREGISTERED,
                format!(
                    "route {route_fingerprint} is not registered with this exact configuration"
                ),
                "route_fingerprint",
                route_fingerprint.clone(),
            ));
        }
        Ok(())
    }

    // Freshness. A fact naming an instant in the future is refused by the same check, so
    // a clock disagreement cannot buy an unbounded window.
    fn check_fact_freshness(
        &mut self,
        fact: &AuthenticationFact,
        now: UnixSeconds,
    ) -> Result<(), AuthnError> {
        let authenticated_at = fact.authenticated_at();
        let stale = now < authenticated_at
            || now.as_u64().saturating_sub(authenticated_at.as_u64())
                > self.max_authentication_fact_age_seconds;
        if stale {
            return Err(self.refuse_issue(
                fact,
                now,
                REASON_SESSION_FACT_STALE,
                format!(
                    "fact authenticated at {authenticated_at} is outside the declared \
                     maximum age of {} seconds at {now}",
                    self.max_authentication_fact_age_seconds
                ),
                "authenticated_at",
                authenticated_at.to_string(),
            ));
        }
        Ok(())
    }

    // Both family epochs in force when the fact was minted, against both live families.
    fn check_fact_epochs(
        &mut self,
        fact: &AuthenticationFact,
        now: UnixSeconds,
    ) -> Result<(), AuthnError> {
        if self.revocations.pair_displaces(
            fact.application(),
            fact.subject_binding(),
            fact.application_epoch(),
            fact.binding_epoch(),
        ) {
            return Err(self.refuse_issue(
                fact,
                now,
                REASON_SESSION_FACT_EPOCH_STALE,
                format!(
                    "fact was minted at application epoch {} / binding epoch {} but live \
                     families have advanced",
                    fact.application_epoch(),
                    fact.binding_epoch()
                ),
                "fact_binding_epoch",
                fact.binding_epoch().to_string(),
            ));
        }
        Ok(())
    }

    // Single use.
    fn check_fact_unspent(
        &mut self,
        fact: &AuthenticationFact,
        now: UnixSeconds,
    ) -> Result<(), AuthnError> {
        if let Some(spent_at) = self.consumed.spent_at(fact) {
            return Err(self.refuse_issue(
                fact,
                now,
                REASON_SESSION_FACT_REPLAYED,
                format!("this authentication fact was already spent at {spent_at}"),
                "authentication_fact_digest",
                fact.digest(),
            ));
        }
        Ok(())
    }

    fn absolute_expiry(
        &mut self,
        fact: &AuthenticationFact,
        now: UnixSeconds,
        profile: &AssuranceProfile,
    ) -> Result<UnixSeconds, AuthnError> {
        let Some(absolute_expiry) =
            now.checked_add_seconds(profile.absolute_session_lifetime_seconds)
        else {
            self.journal_issue_refusal(
                fact,
                now,
                REASON_SESSION_LIFETIME_OVERFLOW,
                BTreeMap::from([(
                    "detail".to_owned(),
                    format!("absolute lifetime overflows at {now}"),
                )]),
            );
            return Err(AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_LIFETIME_OVERFLOW,
                detail: format!("absolute lifetime overflows at {now}"),
            });
        };
        Ok(absolute_expiry)
    }

    fn check_session_identifier(
        &mut self,
        verifier: &SessionIdVerifier,
        fact: &AuthenticationFact,
        now: UnixSeconds,
    ) -> Result<(), AuthnError> {
        if self.store.records.contains_key(verifier) {
            self.journal_issue_refusal(
                fact,
                now,
                REASON_SESSION_IDENTIFIER_REUSE,
                BTreeMap::from([("session_id_verifier".to_owned(), verifier.to_string())]),
            );
            return Err(AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_IDENTIFIER_REUSE,
                detail: "a record already exists for this session identifier".to_owned(),
            });
        }
        if self.revocations.revocation_cause(verifier).is_some() {
            self.journal_issue_refusal(
                fact,
                now,
                REASON_SESSION_ISSUE_EPOCH_STALE,
                BTreeMap::from([("session_id_verifier".to_owned(), verifier.to_string())]),
            );
            return Err(AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_ISSUE_EPOCH_STALE,
                detail: "this session identifier is already on the revocation list".to_owned(),
            });
        }
        Ok(())
    }

    fn current_family_epochs(
        &mut self,
        fact: &AuthenticationFact,
        now: UnixSeconds,
    ) -> Result<(SessionEpoch, SessionEpoch), AuthnError> {
        let application_epoch = self
            .revocations
            .application_family_epoch(fact.application());
        let binding_epoch = self
            .revocations
            .binding_family_epoch(fact.subject_binding());
        if application_epoch.is_saturated() || binding_epoch.is_saturated() {
            // An exhausted family has lost its ability to cut. Minting here would create a
            // session no logout-all or compromise cut could ever displace.
            return Err(self.refuse_issue(
                fact,
                now,
                REASON_SESSION_EPOCH_EXHAUSTED,
                "the session family is exhausted; no session can be issued until the family is \
                 re-established under a new authority"
                    .to_owned(),
                "subject_binding",
                fact.subject_binding().to_string(),
            ));
        }
        Ok((application_epoch, binding_epoch))
    }

    /// The lifecycle position of a stored record against this authority's live state, without
    /// side effects.
    pub fn lifecycle(&self, record: &SessionRecord, now: UnixSeconds) -> SessionLifecycle {
        let revocations = &self.revocations;
        if let Some(cause) = revocations.revocation_cause(&record.claim.session_id_verifier) {
            return SessionLifecycle::Revoked(cause);
        }
        if revocations.pair_displaces(
            &record.claim.application,
            &record.claim.subject_binding,
            record.claim.application_epoch,
            record.claim.binding_epoch,
        ) {
            return SessionLifecycle::EpochDisplaced;
        }
        if now >= record.claim.absolute_expiry
            || now.as_u64()
                >= record
                    .last_used_at
                    .as_u64()
                    .saturating_add(record.claim.idle_lifetime_seconds)
        {
            return SessionLifecycle::Expired;
        }
        SessionLifecycle::Active
    }

    /// Verify a presented session identifier.
    ///
    /// The live [`SessionStore`] and [`RevocationState`] this reads are the authority's own,
    /// and `check` — the whole of the decision — takes the live revocation
    /// state as a required parameter. There is no path, and no overload, by which a
    /// well-signed but revoked or epoch-displaced claim is accepted.
    ///
    /// Order of checks: existence, identifier binding, claim shape and key identity,
    /// signature, **revocation**, **epoch**, then time bounds. Revocation and epoch are
    /// checked before expiry so a revoked session is reported as revoked rather than as
    /// merely stale.
    pub fn verify(
        &mut self,
        presented: &SessionId,
        now: UnixSeconds,
    ) -> Result<VerifiedSession, SessionRejection> {
        let Self {
            verification_key,
            catalog,
            store,
            revocations,
            journal,
            ..
        } = self;
        let verifier = presented.verifier();
        let Some(record) = store.records.get(&verifier).cloned() else {
            // Nothing is journaled with a subject binding here: an unknown identifier names
            // no subject, and inventing one would leak whether an identifier exists.
            return Err(Self::refuse_unbound(
                journal,
                now,
                SessionRejection::UnknownSession,
            ));
        };
        let claim = record.claim.clone();
        let application = claim.application.clone();
        let binding = claim.subject_binding.clone();

        let outcome = Self::check(
            verification_key,
            catalog,
            &record,
            &verifier,
            revocations,
            now,
        );
        match outcome {
            Err(rejection) => {
                journal.append(
                    AuthnEventKind::SessionVerificationRefused,
                    now,
                    &application,
                    Some(&binding),
                    rejection.reason_class(),
                    BTreeMap::from([("session_id_verifier".to_owned(), verifier.to_string())]),
                );
                Err(rejection)
            }
            Ok(()) => {
                if let Some(stored) = store.records.get_mut(&verifier) {
                    stored.last_used_at = now;
                }
                journal.append(
                    AuthnEventKind::SessionVerified,
                    now,
                    &application,
                    Some(&binding),
                    "accepted",
                    BTreeMap::from([
                        ("session_id_verifier".to_owned(), verifier.to_string()),
                        (
                            "assurance_profile".to_owned(),
                            claim.assurance_profile.to_string(),
                        ),
                        (
                            "application_epoch".to_owned(),
                            claim.application_epoch.to_string(),
                        ),
                        ("binding_epoch".to_owned(), claim.binding_epoch.to_string()),
                    ]),
                );
                Ok(VerifiedSession {
                    claim,
                    verified_at: now,
                })
            }
        }
    }

    fn refuse_unbound(
        journal: &mut AuthnJournal,
        now: UnixSeconds,
        rejection: SessionRejection,
    ) -> SessionRejection {
        // An application identifier is structurally required by a journal entry; the
        // unknown-session entry uses the reserved name below rather than guessing one.
        if let Ok(unattributed) = ApplicationId::new("unattributed") {
            journal.append(
                AuthnEventKind::SessionVerificationRefused,
                now,
                &unattributed,
                None,
                rejection.reason_class(),
                BTreeMap::new(),
            );
        }
        rejection
    }

    /// The whole verification decision, over one stored record and the **live revocation
    /// state**. It is an associated function taking the state explicitly rather than reading
    /// it from `&self`, so the dependency is visible in the signature: there is no way to
    /// reach a verdict here without the revocation state being present.
    fn check(
        verification_key: &SessionVerificationKey,
        catalog: &AssuranceCatalog,
        record: &SessionRecord,
        presented_verifier: &SessionIdVerifier,
        revocations: &RevocationState,
        now: UnixSeconds,
    ) -> Result<(), SessionRejection> {
        let claim = &record.claim;
        if !claim
            .session_id_verifier
            .constant_time_eq(presented_verifier)
        {
            return Err(SessionRejection::IdentifierBindingMismatch);
        }
        if claim.schema_version != SESSION_CLAIM_SCHEMA_VERSION {
            return Err(SessionRejection::SchemaVersionUnknown);
        }
        if &claim.signing_key_id != verification_key.key_id() {
            return Err(SessionRejection::SigningKeyIdentityMismatch);
        }
        let signature_bytes = decode_hex::<SIGNATURE_BYTES>(&record.signature_hex)
            .ok_or(SessionRejection::MalformedSignature)?;
        verification_key
            .key
            .verify_strict(
                &claim.signing_message(),
                &Signature::from_bytes(&signature_bytes),
            )
            .map_err(|_| SessionRejection::SignatureInvalid)?;

        if let Some(cause) = revocations.revocation_cause(&claim.session_id_verifier) {
            return Err(SessionRejection::Revoked(cause));
        }
        if revocations.pair_displaces(
            &claim.application,
            &claim.subject_binding,
            claim.application_epoch,
            claim.binding_epoch,
        ) {
            return Err(SessionRejection::EpochDisplaced);
        }

        if catalog.resolve(&claim.assurance_profile).is_err() {
            return Err(SessionRejection::AssuranceProfileUndeclared);
        }
        if now < claim.issued_at {
            return Err(SessionRejection::NotYetValid);
        }
        if now >= claim.absolute_expiry {
            return Err(SessionRejection::AbsoluteExpiry);
        }
        if now.as_u64()
            >= record
                .last_used_at
                .as_u64()
                .saturating_add(claim.idle_lifetime_seconds)
        {
            return Err(SessionRejection::IdleExpiry);
        }
        Ok(())
    }

    /// Revoke exactly one session. Idempotent in effect: the first recorded cause stands.
    pub fn revoke_session(
        &mut self,
        verifier: &SessionIdVerifier,
        cause: RevocationCause,
        now: UnixSeconds,
    ) {
        let Self {
            store,
            revocations,
            journal,
            ..
        } = self;
        let record = store.get(verifier);
        let application = record.map(|record| record.claim.application.clone());
        let binding = record.map(|record| record.claim.subject_binding.clone());
        revocations.record_session_revocation(verifier.clone(), cause);
        let fallback = ApplicationId::new("unattributed").ok();
        if let Some(application) = application.as_ref().or(fallback.as_ref()) {
            journal.append(
                AuthnEventKind::SessionRevoked,
                now,
                application,
                binding.as_ref(),
                "accepted",
                BTreeMap::from([
                    ("session_id_verifier".to_owned(), verifier.to_string()),
                    ("cause".to_owned(), format!("{cause:?}")),
                ]),
            );
        }
    }

    /// Revoke every session of one subject binding by advancing its epoch. No record is
    /// read or written: every claim below the new epoch is displaced at once.
    pub fn revoke_binding_family(
        &mut self,
        application: &ApplicationId,
        binding: &SubjectBindingHandle,
        cause: RevocationCause,
        now: UnixSeconds,
    ) -> SessionEpoch {
        let Self {
            revocations,
            journal,
            ..
        } = self;
        let epoch = match revocations.advance_binding_epoch(binding) {
            Ok(epoch) => epoch,
            Err(_) => return revocations.binding_family_epoch(binding),
        };
        journal.append(
            AuthnEventKind::SessionFamilyRevoked,
            now,
            application,
            Some(binding),
            "accepted",
            BTreeMap::from([
                ("family".to_owned(), "subject-binding".to_owned()),
                ("cause".to_owned(), format!("{cause:?}")),
                ("new_epoch".to_owned(), epoch.to_string()),
            ]),
        );
        epoch
    }

    /// Revoke every session of one application by advancing its epoch.
    pub fn revoke_application_family(
        &mut self,
        application: &ApplicationId,
        cause: RevocationCause,
        now: UnixSeconds,
    ) -> SessionEpoch {
        let Self {
            revocations,
            journal,
            ..
        } = self;
        let epoch = match revocations.advance_application_epoch(application) {
            Ok(epoch) => epoch,
            Err(_) => return revocations.application_family_epoch(application),
        };
        journal.append(
            AuthnEventKind::SessionFamilyRevoked,
            now,
            application,
            None,
            "accepted",
            BTreeMap::from([
                ("family".to_owned(), "application".to_owned()),
                ("cause".to_owned(), format!("{cause:?}")),
                ("new_epoch".to_owned(), epoch.to_string()),
            ]),
        );
        epoch
    }

    /// Record a credential or session compromise: the subject's whole family is revoked,
    /// and the named session, if any, is additionally listed.
    pub fn record_compromise(
        &mut self,
        application: &ApplicationId,
        binding: &SubjectBindingHandle,
        implicated: Option<&SessionIdVerifier>,
        now: UnixSeconds,
    ) -> SessionEpoch {
        let Self {
            revocations,
            journal,
            ..
        } = self;
        if let Some(verifier) = implicated {
            revocations
                .record_session_revocation(verifier.clone(), RevocationCause::CredentialCompromise);
        }
        let epoch = match revocations.advance_binding_epoch(binding) {
            Ok(epoch) => epoch,
            Err(_) => {
                journal.append(
                    AuthnEventKind::CompromiseRecorded,
                    now,
                    application,
                    Some(binding),
                    REASON_SESSION_EPOCH_EXHAUSTED,
                    BTreeMap::from([(
                        "implicated_session".to_owned(),
                        implicated.map_or_else(String::new, ToString::to_string),
                    )]),
                );
                return revocations.binding_family_epoch(binding);
            }
        };
        journal.append(
            AuthnEventKind::CompromiseRecorded,
            now,
            application,
            Some(binding),
            "accepted",
            BTreeMap::from([
                ("new_epoch".to_owned(), epoch.to_string()),
                (
                    "implicated_session".to_owned(),
                    implicated.map_or_else(String::new, ToString::to_string),
                ),
            ]),
        );
        epoch
    }
}

#[cfg(test)]
pub(crate) mod fixture {
    #![allow(clippy::unwrap_used)]

    use sha2::{Digest, Sha256};

    use super::*;
    use crate::assurance::fixture::catalog;

    pub(crate) const KEY_ID: &str = "session-signing-key.v1";

    pub(crate) fn key_id(value: &str) -> SigningKeyId {
        SigningKeyId::new(value).unwrap()
    }

    /// Deterministic test-only signer. Production key material comes from custody; this
    /// crate never generates it.
    pub(crate) fn signer(seed: &str, id: &str) -> SessionSigner {
        let secret: [u8; 32] = Sha256::digest(seed.as_bytes()).into();
        SessionSigner::from_custody_secret(secret, key_id(id))
    }

    /// The fixture authority's declared maximum authentication-fact age. Wide enough that the
    /// fixtures' fact (authenticated at 1_000) is fresh at the fixture issue instants, narrow
    /// enough that a test can step past it deliberately.
    pub(crate) const MAX_FACT_AGE: u64 = 300;

    /// An authority over the fixture catalog, with the fixture provider route registered.
    pub(crate) fn authority_for(signer: &SessionSigner) -> SessionAuthority {
        let key = SessionVerificationKey::from_configured_hex(
            &signer.verification_key_hex(),
            signer.key_id().clone(),
        )
        .unwrap();
        SessionAuthority::new(
            key,
            catalog(),
            MAX_FACT_AGE,
            crate::provider::fixture::registry(),
        )
        .unwrap()
    }

    pub(crate) fn session_id(byte: u8) -> SessionId {
        SessionId::from_csprng_bytes([byte; 32])
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::{fixture::*, *};
    use crate::{
        authority_snapshot::{AuthoritySnapshotSigner, AuthoritySnapshotVerifyingKey},
        fact::fixture::{fact, fact_from},
        journal::AuthnEventKind,
        provider::fixture::registry,
    };

    const ISSUE_AT: UnixSeconds = UnixSeconds::new(1_010);

    /// One authority and the custody signer that matches it. Every piece of live state — the
    /// store, the revocation state, the routes, the consumption ledger, the journal — lives
    /// inside the authority now, so a test cannot hand a transition a state of its own
    /// choosing any more than a caller can.
    struct World {
        authority: SessionAuthority,
        signer: SessionSigner,
    }

    fn world() -> World {
        let signer = signer("primary", KEY_ID);
        World {
            authority: authority_for(&signer),
            signer,
        }
    }

    /// Issue from a fresh fact of a distinct ceremony. A fact is single-use, so every issue
    /// in a test needs its own ceremony exactly as every login would in production.
    fn issue(world: &mut World, byte: u8) -> IssuedSession {
        let fact = fact_from(&world.authority, &format!("ceremony.{byte:04x}"));
        issue_fact(world, &fact, byte, ISSUE_AT).unwrap()
    }

    fn issue_fact(
        world: &mut World,
        fact: &AuthenticationFact,
        byte: u8,
        at: UnixSeconds,
    ) -> Result<IssuedSession, AuthnError> {
        world
            .authority
            .issue(&world.signer, fact, session_id(byte), at)
    }

    /// The last journal entry must be exactly one attributed `SessionIssueRefused` carrying
    /// this reason class. Attribution matters: a refused issue that named no subject would be
    /// unusable to an operator investigating a replay.
    fn assert_refusal(world: &World, reason_class: &str, binding: &SubjectBindingHandle) {
        assert_refusal_on(&world.authority, reason_class, binding);
    }

    /// The same assertion against a named authority. Each authority keeps its own journal, so
    /// a refusal taken by one is never visible in another's.
    fn assert_refusal_on(
        authority: &SessionAuthority,
        reason_class: &str,
        binding: &SubjectBindingHandle,
    ) {
        let entry = authority.journal().events().last().unwrap();
        assert_eq!(entry.kind, AuthnEventKind::SessionIssueRefused);
        assert_eq!(entry.outcome, reason_class);
        assert_eq!(
            entry.subject_binding.as_ref(),
            Some(binding),
            "a refused issue is attributed to the fact's subject binding"
        );
        assert!(
            !entry.detail.is_empty(),
            "a refusal names what it refused, not only that it refused"
        );
    }

    /// An authority over a catalog that differs from the fixture's by one lifetime, so its
    /// fingerprint differs while every profile name is the same.
    fn variant_authority(signer: &SessionSigner) -> SessionAuthority {
        let mut wire: crate::assurance::AssuranceCatalogWire =
            crate::assurance::fixture::catalog().into();
        if let Some(profile) = wire
            .profiles
            .get_mut(&crate::assurance::fixture::profile_id(
                crate::assurance::fixture::PROFILE_PASSKEY,
            ))
        {
            profile.absolute_session_lifetime_seconds += 100;
        }
        let variant =
            AssuranceCatalog::new(wire.profiles, wire.recovery_assurance_ceiling).unwrap();
        let key = SessionVerificationKey::from_configured_hex(
            &signer.verification_key_hex(),
            key_id(KEY_ID),
        )
        .unwrap();
        SessionAuthority::new(key, variant, MAX_FACT_AGE, registry()).unwrap()
    }

    /// A recovery-origin fact built directly, so a session test can reach the `issue`
    /// branches that no provider-origin fact can express — an undeclared profile name, a
    /// profile whose class or namespace disagrees, and an unverified fact under a profile
    /// that requires verification. It carries the fixture catalog's fingerprint, so the
    /// fingerprint check passes and the branch under test is what refuses.
    fn recovery_fact(
        profile: &str,
        ceremony: &str,
        attempt: &str,
        established_at: UnixSeconds,
        binding_epoch: SessionEpoch,
        user_verification: bool,
    ) -> AuthenticationFact {
        AuthenticationFact::from_bounded_recovery(
            &crate::fact::fixture::binding(),
            crate::provider::fixture::tenant(),
            crate::assurance::fixture::profile_id(profile),
            crate::assurance::fixture::namespace(crate::assurance::fixture::NAMESPACE_RECOVERY),
            crate::domain::CeremonyId::new(ceremony).unwrap(),
            crate::domain::RecoveryAttemptId::new(attempt).unwrap(),
            established_at,
            user_verification,
            crate::assurance::fixture::catalog().fingerprint(),
            SessionEpoch::GENESIS,
            binding_epoch,
        )
    }

    #[test]
    fn a_session_issues_verifies_and_records_only_declared_facts() {
        let mut world = world();
        let fact = fact_from(&world.authority, "ceremony.0001");
        let issued = issue_fact(&mut world, &fact, 0x11, ISSUE_AT).unwrap();
        assert_eq!(world.authority.store().len(), 1);
        assert_eq!(
            issued.claim.session_id_verifier,
            issued.session_id.verifier()
        );
        assert_eq!(
            issued.claim.assurance_profile.as_str(),
            crate::assurance::fixture::PROFILE_PASSKEY
        );
        assert_eq!(
            issued.claim.absolute_expiry,
            UnixSeconds::new(1_010 + 3_600)
        );
        assert_eq!(issued.claim.idle_lifetime_seconds, 900);
        assert_eq!(issued.claim.application_epoch, SessionEpoch::GENESIS);
        assert_eq!(issued.claim.binding_epoch, SessionEpoch::GENESIS);
        assert_eq!(
            issued.claim.authentication_fact_digest,
            fact.digest(),
            "the claim binds the exact fact that issued it"
        );

        let verified = world
            .authority
            .verify(&issued.session_id, UnixSeconds::new(1_100))
            .unwrap();
        assert_eq!(verified.claim(), &issued.claim);
        assert_eq!(verified.subject_binding(), fact.subject_binding());
        assert_eq!(
            world.authority.journal().kinds(),
            vec![
                AuthnEventKind::SessionIssued,
                AuthnEventKind::SessionVerified
            ]
        );
    }

    #[test]
    fn a_revoked_session_never_verifies_again() {
        let mut world = world();
        let issued = issue(&mut world, 0x22);
        world.authority.revoke_session(
            &issued.verifier,
            RevocationCause::Logout,
            UnixSeconds::new(1_050),
        );
        for at in [1_060_u64, 1_070, 1_500] {
            assert_eq!(
                world
                    .authority
                    .verify(&issued.session_id, UnixSeconds::new(at))
                    .unwrap_err(),
                SessionRejection::Revoked(RevocationCause::Logout)
            );
        }
        assert_eq!(
            world.authority.lifecycle(
                world.authority.store().get(&issued.verifier).unwrap(),
                UnixSeconds::new(1_060)
            ),
            SessionLifecycle::Revoked(RevocationCause::Logout)
        );
        // The record itself was never mutated; revocation lives in the state the verifier
        // must consult.
        assert_eq!(world.authority.store().len(), 1);
    }

    #[test]
    fn advancing_a_binding_epoch_displaces_every_session_of_that_subject() {
        let mut world = world();
        let first = issue(&mut world, 0x31);
        let second = issue(&mut world, 0x32);
        let fact = fact();

        let epoch = world.authority.revoke_binding_family(
            fact.application(),
            fact.subject_binding(),
            RevocationCause::LogoutAll,
            UnixSeconds::new(1_050),
        );
        assert_eq!(epoch, SessionEpoch::new(1));

        for issued in [&first, &second] {
            assert_eq!(
                world
                    .authority
                    .verify(&issued.session_id, UnixSeconds::new(1_060))
                    .unwrap_err(),
                SessionRejection::EpochDisplaced
            );
        }

        // A session issued after the bump carries the new epoch and verifies.
        let fresh = issue(&mut world, 0x33);
        assert_eq!(fresh.claim.binding_epoch, SessionEpoch::new(1));
        assert_eq!(fresh.claim.application_epoch, SessionEpoch::GENESIS);
        assert!(
            world
                .authority
                .verify(&fresh.session_id, UnixSeconds::new(1_060))
                .is_ok()
        );
    }

    #[test]
    fn advancing_an_application_epoch_displaces_the_whole_application_family() {
        let mut world = world();
        let issued = issue(&mut world, 0x41);
        let fact = fact();
        world.authority.revoke_application_family(
            fact.application(),
            RevocationCause::ApplicationSuspension,
            UnixSeconds::new(1_050),
        );
        assert_eq!(
            world
                .authority
                .verify(&issued.session_id, UnixSeconds::new(1_060))
                .unwrap_err(),
            SessionRejection::EpochDisplaced
        );
        // A session of an unrelated application is untouched: the epoch is per family.
        let other = ApplicationId::new("app.unrelated").unwrap();
        assert_eq!(
            world
                .authority
                .revocations()
                .application_family_epoch(&other),
            SessionEpoch::GENESIS
        );
    }

    #[test]
    fn both_expiry_bounds_refuse_and_use_slides_only_the_idle_bound() {
        let mut world = world();
        let issued = issue(&mut world, 0x51);

        // Idle bound: 900s of silence from the last use.
        assert_eq!(
            world
                .authority
                .verify(&issued.session_id, UnixSeconds::new(1_010 + 900))
                .unwrap_err(),
            SessionRejection::IdleExpiry
        );

        // Use inside the bound slides it forward, but never past the absolute bound.
        let mut sliding = self::world();
        let issued = issue(&mut sliding, 0x52);
        let world = &mut sliding;
        for at in [1_500_u64, 2_300, 3_100, 3_900, 4_500] {
            assert!(
                world
                    .authority
                    .verify(&issued.session_id, UnixSeconds::new(at))
                    .is_ok(),
                "use at {at} is inside both bounds"
            );
        }
        assert_eq!(
            world
                .authority
                .verify(&issued.session_id, UnixSeconds::new(4_610))
                .unwrap_err(),
            SessionRejection::AbsoluteExpiry,
            "the absolute bound is not extended by use"
        );
    }

    #[test]
    fn a_session_presented_before_its_issue_time_refuses() {
        let mut world = world();
        let issued = issue(&mut world, 0x61);
        assert_eq!(
            world
                .authority
                .verify(&issued.session_id, UnixSeconds::new(1_000))
                .unwrap_err(),
            SessionRejection::NotYetValid
        );
    }

    #[test]
    fn an_unknown_identifier_refuses_without_naming_a_subject() {
        let mut world = world();
        issue(&mut world, 0x71);
        assert_eq!(
            world
                .authority
                .verify(&session_id(0x99), UnixSeconds::new(1_020))
                .unwrap_err(),
            SessionRejection::UnknownSession
        );
        let entry = world.authority.journal().events().last().unwrap();
        assert_eq!(entry.kind, AuthnEventKind::SessionVerificationRefused);
        assert_eq!(
            entry.subject_binding, None,
            "an unknown identifier names no subject"
        );
        assert!(entry.detail.is_empty());
    }

    #[test]
    fn a_token_signed_by_the_wrong_key_refuses() {
        let mut world = world();
        let issued = issue(&mut world, 0x81);
        // Re-sign the exact same claim with a different key under the same key identity.
        let impostor = signer("impostor", KEY_ID);
        if let Some(record) = world
            .authority
            .store_mut()
            .records
            .get_mut(&issued.verifier)
        {
            record.signature_hex = impostor.sign(&record.claim);
        }
        assert_eq!(
            world
                .authority
                .verify(&issued.session_id, UnixSeconds::new(1_020))
                .unwrap_err(),
            SessionRejection::SignatureInvalid
        );
    }

    #[test]
    fn a_signature_over_the_wrong_domain_refuses() {
        let mut world = world();
        let issued = issue(&mut world, 0x82);
        let record = world
            .authority
            .store()
            .records
            .get(&issued.verifier)
            .unwrap()
            .clone();
        // The same fields, signed without the session-claim domain separator.
        let fields = record.claim.identity_fields();
        let undomained = canonical_message(
            "ratahq:control-receipt:v1",
            fields.iter().map(String::as_str),
        );
        let forged = encode_hex(&signer("primary", KEY_ID).key.sign(&undomained).to_bytes());
        if let Some(stored) = world
            .authority
            .store_mut()
            .records
            .get_mut(&issued.verifier)
        {
            stored.signature_hex = forged;
        }
        assert_eq!(
            world
                .authority
                .verify(&issued.session_id, UnixSeconds::new(1_020))
                .unwrap_err(),
            SessionRejection::SignatureInvalid
        );
        assert!(
            record
                .claim
                .signing_message()
                .windows(SESSION_CLAIM_SIGNING_DOMAIN.len())
                .any(|window| window == SESSION_CLAIM_SIGNING_DOMAIN.as_bytes()),
            "the domain separator is part of the signed bytes"
        );
    }

    #[test]
    fn every_mutated_claim_field_invalidates_the_signature() {
        let mut world = world();
        let issued = issue(&mut world, 0x83);
        let original = world
            .authority
            .store()
            .records
            .get(&issued.verifier)
            .unwrap()
            .clone();

        // One mutated claim per signed field. The signing message covers all fourteen
        // fields, so mutating any one must make the record refuse — either directly as an
        // invalid signature, or earlier via the binding / schema / key-identity checks that
        // guard the same fields.
        let mut schema_version = original.claim.clone();
        schema_version.schema_version = "ratahq-session-claim/1".to_owned();
        let mut session_id_verifier = original.claim.clone();
        session_id_verifier.session_id_verifier = session_id(0x00).verifier();
        let mut subject_binding = original.claim.clone();
        subject_binding.subject_binding = crate::domain::SubjectBinding::new(
            ratahq_engine::SubjectId::new("someone-else").unwrap(),
            original.claim.application.clone(),
        )
        .handle()
        .clone();
        let mut application = original.claim.clone();
        application.application = ApplicationId::new("app.elsewhere").unwrap();
        let mut tenant = original.claim.clone();
        tenant.tenant = TenantId::new("tenant.other").unwrap();
        let mut assurance_profile = original.claim.clone();
        assurance_profile.assurance_profile =
            crate::assurance::fixture::profile_id(crate::assurance::fixture::PROFILE_RECOVERY);
        let mut factor_class = original.claim.clone();
        factor_class.factor_class = FactorClass::RecoveryCredential;
        let mut authentication_fact_digest = original.claim.clone();
        authentication_fact_digest.authentication_fact_digest =
            "sha256:00".to_owned() + &"0".repeat(62);
        let mut issued_at = original.claim.clone();
        issued_at.issued_at = UnixSeconds::new(500);
        let mut absolute_expiry = original.claim.clone();
        absolute_expiry.absolute_expiry = UnixSeconds::new(9_999_999);
        let mut idle_lifetime_seconds = original.claim.clone();
        idle_lifetime_seconds.idle_lifetime_seconds = 999_999;
        let mut application_epoch = original.claim.clone();
        application_epoch.application_epoch = SessionEpoch::new(9);
        let mut binding_epoch = original.claim.clone();
        binding_epoch.binding_epoch = SessionEpoch::new(9);
        let mut signing_key_id = original.claim.clone();
        signing_key_id.signing_key_id = key_id("session-signing-key.v2");

        for (field, mutated) in [
            ("schema_version", schema_version),
            ("session_id_verifier", session_id_verifier),
            ("subject_binding", subject_binding),
            ("application", application),
            ("tenant", tenant),
            ("assurance_profile", assurance_profile),
            ("factor_class", factor_class),
            ("authentication_fact_digest", authentication_fact_digest),
            ("issued_at", issued_at),
            ("absolute_expiry", absolute_expiry),
            ("idle_lifetime_seconds", idle_lifetime_seconds),
            ("application_epoch", application_epoch),
            ("binding_epoch", binding_epoch),
            ("signing_key_id", signing_key_id),
        ] {
            if let Some(stored) = world
                .authority
                .store_mut()
                .records
                .get_mut(&issued.verifier)
            {
                stored.claim = mutated.clone();
                stored.signature_hex = original.signature_hex.clone();
            }
            let rejection = world
                .authority
                .verify(&issued.session_id, UnixSeconds::new(1_020))
                .unwrap_err();
            assert!(
                matches!(
                    rejection,
                    SessionRejection::SignatureInvalid
                        | SessionRejection::IdentifierBindingMismatch
                        | SessionRejection::SchemaVersionUnknown
                        | SessionRejection::SigningKeyIdentityMismatch
                ),
                "mutating the signed field {field} must refuse, got {rejection:?}"
            );
        }
    }

    #[test]
    fn a_malformed_signature_and_a_foreign_key_identity_refuse_before_verification() {
        let mut world = world();
        let issued = issue(&mut world, 0x84);
        if let Some(stored) = world
            .authority
            .store_mut()
            .records
            .get_mut(&issued.verifier)
        {
            stored.signature_hex = "not-hex".to_owned();
        }
        assert_eq!(
            world
                .authority
                .verify(&issued.session_id, UnixSeconds::new(1_020))
                .unwrap_err(),
            SessionRejection::MalformedSignature
        );

        let mut second = self::world();
        let world = &mut second;
        let issued = issue(world, 0x85);
        if let Some(stored) = world
            .authority
            .store_mut()
            .records
            .get_mut(&issued.verifier)
        {
            stored.claim.signing_key_id = key_id("session-signing-key.v2");
        }
        assert_eq!(
            world
                .authority
                .verify(&issued.session_id, UnixSeconds::new(1_020))
                .unwrap_err(),
            SessionRejection::SigningKeyIdentityMismatch
        );
    }

    #[test]
    fn an_identifier_that_does_not_bind_the_record_refuses() {
        let mut world = world();
        let first = issue(&mut world, 0x91);
        let second = issue(&mut world, 0x92);
        // Move the second record under the first identifier: the claim no longer binds it.
        let stolen = world
            .authority
            .store()
            .records
            .get(&second.verifier)
            .unwrap()
            .clone();
        world
            .authority
            .store_mut()
            .records
            .insert(first.verifier.clone(), stolen);
        assert_eq!(
            world
                .authority
                .verify(&first.session_id, UnixSeconds::new(1_020))
                .unwrap_err(),
            SessionRejection::IdentifierBindingMismatch
        );
    }

    /// Every declared refusal branch of `issue`, each asserted to journal exactly one
    /// attributed `SessionIssueRefused` entry carrying its own stable reason class.
    ///
    /// The point of enumerating them here is that the reason class is the thing an operator
    /// reads: a branch that refused with a neighbour's class, or that refused without
    /// journaling, would be invisible to the ledger this crate claims is complete.
    #[test]
    fn issue_refuses_a_reused_identifier_and_a_mismatched_signer() {
        let mut world = world();

        // --- signer identity ------------------------------------------------------------
        let foreign = signer("someone-else", KEY_ID);
        let fact = fact_from(&world.authority, "ceremony.signer");
        let error = world
            .authority
            .issue(&foreign, &fact, session_id(0xa2), ISSUE_AT)
            .unwrap_err();
        assert!(matches!(
            error,
            AuthnError::SessionAuthorityRefused {
                reason_class: REASON_SESSION_MALFORMED_KEY,
                ..
            }
        ));
        assert_refusal(&world, REASON_SESSION_MALFORMED_KEY, fact.subject_binding());
        assert!(
            !world.authority.consumption_ledger().is_spent(&fact),
            "a refused issue must not burn the fact"
        );

        // --- catalog fingerprint --------------------------------------------------------
        let mut variant = variant_authority(&world.signer);
        let error = variant
            .issue(&world.signer, &fact, session_id(0xa3), ISSUE_AT)
            .unwrap_err();
        assert!(matches!(
            error,
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_CATALOG_FINGERPRINT_MISMATCH,
                ..
            }
        ));
        assert!(variant.store().is_empty(), "nothing partial is written");
        // The refusal is journaled by the authority that took it. The variant authority owns
        // its own journal, exactly as it owns its own ledger and revocation state.
        assert_refusal_on(
            &variant,
            REASON_SESSION_CATALOG_FINGERPRINT_MISMATCH,
            fact.subject_binding(),
        );

        // --- unknown profile ------------------------------------------------------------
        // Reachable only from a recovery-origin fact, whose profile name is not resolved by
        // the fact's own constructor. It carries this authority's catalog fingerprint, so the
        // fingerprint check above passes and the profile lookup is what refuses.
        let undeclared = recovery_fact(
            "assurance.undeclared.v1",
            "ceremony.unknown-profile",
            "recovery.unknown",
            ISSUE_AT,
            SessionEpoch::GENESIS,
            true,
        );
        assert!(matches!(
            issue_fact(&mut world, &undeclared, 0xa4, ISSUE_AT).unwrap_err(),
            AuthnError::AuthenticationFactRefused {
                reason_class: REASON_ASSURANCE_PROFILE_UNKNOWN,
                ..
            }
        ));
        assert_refusal(
            &world,
            REASON_ASSURANCE_PROFILE_UNKNOWN,
            undeclared.subject_binding(),
        );

        // --- factor class, namespace, user verification ----------------------------------
        // A recovery-origin fact records the recovery credential class and the recovery
        // namespace, so pointing it at the passkey profile fails the class check, and a fact
        // with no user verification fails the recovery profile's requirement.
        let wrong_class = recovery_fact(
            crate::assurance::fixture::PROFILE_PASSKEY,
            "ceremony.wrong-class",
            "recovery.wrong-class",
            ISSUE_AT,
            SessionEpoch::GENESIS,
            true,
        );
        assert!(matches!(
            issue_fact(&mut world, &wrong_class, 0xa5, ISSUE_AT).unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_PROFILE_FACTOR_CLASS_MISMATCH,
                ..
            }
        ));
        assert_refusal(
            &world,
            REASON_PROFILE_FACTOR_CLASS_MISMATCH,
            wrong_class.subject_binding(),
        );

        let wrong_namespace = AuthenticationFact::from_bounded_recovery(
            &crate::fact::fixture::binding(),
            crate::provider::fixture::tenant(),
            crate::assurance::fixture::profile_id(crate::assurance::fixture::PROFILE_RECOVERY),
            crate::assurance::fixture::namespace(crate::assurance::fixture::NAMESPACE_FIRST_PARTY),
            crate::domain::CeremonyId::new("ceremony.wrong-namespace").unwrap(),
            crate::domain::RecoveryAttemptId::new("recovery.wrong-namespace").unwrap(),
            ISSUE_AT,
            true,
            world.authority.catalog().fingerprint(),
            SessionEpoch::GENESIS,
            SessionEpoch::GENESIS,
        );
        assert!(matches!(
            issue_fact(&mut world, &wrong_namespace, 0xa6, ISSUE_AT).unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_PROFILE_NAMESPACE_NOT_PERMITTED,
                ..
            }
        ));
        assert_refusal(
            &world,
            REASON_PROFILE_NAMESPACE_NOT_PERMITTED,
            wrong_namespace.subject_binding(),
        );

        let unverified = recovery_fact(
            crate::assurance::fixture::PROFILE_RECOVERY,
            "ceremony.unverified",
            "recovery.unverified",
            ISSUE_AT,
            SessionEpoch::GENESIS,
            false,
        );
        assert!(matches!(
            issue_fact(&mut world, &unverified, 0xa7, ISSUE_AT).unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_PROFILE_USER_VERIFICATION_MISSING,
                ..
            }
        ));
        assert_refusal(
            &world,
            REASON_PROFILE_USER_VERIFICATION_MISSING,
            unverified.subject_binding(),
        );

        // --- lifetime overflow ------------------------------------------------------------
        // A fact authenticated at the far end of the clock is fresh (its age is zero) but the
        // profile's absolute lifetime cannot be added to it.
        let brink = UnixSeconds::new(u64::MAX - 1);
        let overflowing = recovery_fact(
            crate::assurance::fixture::PROFILE_RECOVERY,
            "ceremony.overflow",
            "recovery.overflow",
            brink,
            SessionEpoch::GENESIS,
            true,
        );
        assert!(matches!(
            issue_fact(&mut world, &overflowing, 0xa8, brink).unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_LIFETIME_OVERFLOW,
                ..
            }
        ));
        assert_refusal(
            &world,
            REASON_SESSION_LIFETIME_OVERFLOW,
            overflowing.subject_binding(),
        );

        // --- identifier reuse -------------------------------------------------------------
        issue(&mut world, 0xa1);
        let again = fact_from(&world.authority, "ceremony.reuse");
        assert!(matches!(
            issue_fact(&mut world, &again, 0xa1, ISSUE_AT).unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_IDENTIFIER_REUSE,
                ..
            }
        ));
        assert_refusal(
            &world,
            REASON_SESSION_IDENTIFIER_REUSE,
            again.subject_binding(),
        );
        assert!(
            !world.authority.consumption_ledger().is_spent(&again),
            "a refused issue must not burn the fact"
        );

        // --- pre-revoked identifier -------------------------------------------------------
        world.authority.revoke_session(
            &session_id(0xa9).verifier(),
            RevocationCause::PolicyAction,
            ISSUE_AT,
        );
        let pre_revoked = fact_from(&world.authority, "ceremony.pre-revoked");
        assert!(matches!(
            issue_fact(&mut world, &pre_revoked, 0xa9, ISSUE_AT).unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_ISSUE_EPOCH_STALE,
                ..
            }
        ));
        assert_refusal(
            &world,
            REASON_SESSION_ISSUE_EPOCH_STALE,
            pre_revoked.subject_binding(),
        );

        // Every branch above journaled: one accepted issue, one revocation, and one refusal
        // per branch, in order.
        assert_eq!(
            world.authority.journal().kinds(),
            vec![
                AuthnEventKind::SessionIssueRefused,
                AuthnEventKind::SessionIssueRefused,
                AuthnEventKind::SessionIssueRefused,
                AuthnEventKind::SessionIssueRefused,
                AuthnEventKind::SessionIssueRefused,
                AuthnEventKind::SessionIssueRefused,
                AuthnEventKind::SessionIssued,
                AuthnEventKind::SessionIssueRefused,
                AuthnEventKind::SessionRevoked,
                AuthnEventKind::SessionIssueRefused,
            ],
            "the catalog-fingerprint refusal is missing here on purpose: it was taken by the \
             variant authority and is in that authority's journal"
        );
        assert_eq!(
            world.authority.store().len(),
            1,
            "only the accepted issue wrote a record"
        );
    }

    #[test]
    fn issue_refuses_a_fact_validated_under_a_different_catalog() {
        // Regression (finding 2): a fact validated under one catalog cannot be issued under
        // an authority whose catalog differs, even when both declare the same profile name.
        // Without the fingerprint binding, the authority would re-resolve the profile in its
        // own catalog and issue lifetimes/factor-class agreement it never validated.
        let signer = signer("primary", KEY_ID);
        let mut authority = variant_authority(&signer);

        // `fact()` is validated under the standard catalog; the authority above is not it.
        let error = authority
            .issue(&signer, &fact(), session_id(0xf1), ISSUE_AT)
            .unwrap_err();
        assert!(matches!(
            error,
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_CATALOG_FINGERPRINT_MISMATCH,
                ..
            }
        ));
        assert!(
            authority.store().is_empty(),
            "nothing partial is written on a refusal"
        );
        let entry = authority.journal().events().last().unwrap();
        assert_eq!(entry.kind, AuthnEventKind::SessionIssueRefused);
        assert_eq!(entry.outcome, REASON_SESSION_CATALOG_FINGERPRINT_MISMATCH);

        // The same fact issues cleanly under an authority using the catalog it was validated
        // under, so the refusal is the catalog binding and nothing else.
        let mut world = world();
        assert!(issue_fact(&mut world, &fact(), 0xf2, ISSUE_AT).is_ok());
    }

    #[test]
    fn an_authentication_fact_mints_at_most_one_session_ever() {
        // Regression (blocker 1, replay arm): `AuthenticationFact` used to be `Clone` and
        // carried no consumption record, so one ceremony's evidence could be presented again
        // and again — with a fresh session identifier each time — and `issue` would mint a
        // valid session every time. A fact is single-use now.
        let mut world = world();
        let fact = fact_from(&world.authority, "ceremony.single-use");
        assert!(issue_fact(&mut world, &fact, 0x01, ISSUE_AT).is_ok());
        assert!(world.authority.consumption_ledger().is_spent(&fact));

        let error = issue_fact(&mut world, &fact, 0x02, ISSUE_AT).unwrap_err();
        assert!(
            matches!(
                error,
                AuthnError::SessionIssueRefused {
                    reason_class: REASON_SESSION_FACT_REPLAYED,
                    ..
                }
            ),
            "got {error:?}"
        );
        assert_refusal(&world, REASON_SESSION_FACT_REPLAYED, fact.subject_binding());
        assert_eq!(
            world.authority.store().len(),
            1,
            "the replay minted nothing"
        );

        // A second, distinct fact rebuilt from the *same single-use ceremony* is refused too:
        // the ledger spends the ceremony, not only the exact digest, so re-admitting one
        // assertion cannot be laundered into a second fact.
        let same_ceremony = fact_from(&world.authority, "ceremony.single-use");
        assert!(matches!(
            issue_fact(&mut world, &same_ceremony, 0x03, ISSUE_AT).unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_FACT_REPLAYED,
                ..
            }
        ));
        // An unrelated ceremony is unaffected.
        let other = fact_from(&world.authority, "ceremony.other");
        assert!(issue_fact(&mut world, &other, 0x04, ISSUE_AT).is_ok());
    }

    #[test]
    fn one_fact_against_one_authority_mints_exactly_one_session() {
        // Regression (third adversarial review, ledger arm): `issue` used to spend the fact
        // against whichever `FactConsumptionLedger` the caller passed, and the ledger was
        // public, `Clone` and `Default`. Two ledgers — or one cloned before the spend — minted
        // two verifying sessions from one fact inside a single process. The ledger is now a
        // private field of the authority, so there is no second ledger to present and no
        // argument at which to present it.
        let mut world = world();
        let fact = fact_from(&world.authority, "ceremony.one-ledger");

        let first = issue_fact(&mut world, &fact, 0x21, ISSUE_AT).unwrap();
        assert_eq!(world.authority.consumption_ledger().len(), 2);
        assert!(world.authority.consumption_ledger().is_spent(&fact));

        // The second attempt against the same authority refuses, whatever identifier it
        // brings and whenever it is made inside the fact's age window.
        for (byte, at) in [(0x22_u8, ISSUE_AT), (0x23, UnixSeconds::new(1_100))] {
            let error = issue_fact(&mut world, &fact, byte, at).unwrap_err();
            assert!(
                matches!(
                    error,
                    AuthnError::SessionIssueRefused {
                        reason_class: REASON_SESSION_FACT_REPLAYED,
                        ..
                    }
                ),
                "got {error:?}"
            );
        }
        assert_eq!(
            world.authority.store().len(),
            1,
            "exactly one session exists for this fact"
        );
        assert!(
            world
                .authority
                .verify(&first.session_id, UnixSeconds::new(1_100))
                .is_ok()
        );
    }

    #[test]
    fn a_second_authority_is_a_second_ledger_which_is_the_documented_process_boundary() {
        // This test records a LIMITATION rather than a guarantee, because pretending it is
        // closed would be the dishonest half of the previous claim.
        //
        // Single use holds per authority. An empty [`SessionAuthority::new`] is still a second
        // realm: a second process, a second call to `::new`, or a restart that does not
        // [`SessionAuthority::restore_sealed`] holds a second, empty consumption ledger, and
        // the same fact mints one session there too. Sealed restore is how an owning service
        // keeps one realm across restart when it persists a signed snapshot and keeps snapshot-key
        // custody outside the store; it does not coordinate two separate empty authorities.
        // Closing cross-process single use needs shared authoritative state owned by a service,
        // which does not exist yet.
        let mut world = world();
        let fact = fact_from(&world.authority, "ceremony.two-processes");
        assert!(issue_fact(&mut world, &fact, 0x31, ISSUE_AT).is_ok());
        assert!(
            matches!(
                issue_fact(&mut world, &fact, 0x32, ISSUE_AT).unwrap_err(),
                AuthnError::SessionIssueRefused {
                    reason_class: REASON_SESSION_FACT_REPLAYED,
                    ..
                }
            ),
            "within one authority, the fact is spent"
        );

        // A second authority over the same configuration: its ledger has never seen the fact.
        let mut elsewhere = self::world();
        // The documented boundary: a second authority is a second ledger, so this succeeds.
        let issued = issue_fact(&mut elsewhere, &fact, 0x31, ISSUE_AT).unwrap();
        assert!(
            elsewhere
                .authority
                .verify(&issued.session_id, UnixSeconds::new(1_100))
                .is_ok(),
            "and the session it minted verifies, which is exactly why this is stated as a \
             limitation rather than left unsaid"
        );
        assert_eq!(world.authority.store().len(), 1);
        assert_eq!(elsewhere.authority.store().len(), 1);
    }

    fn snapshot_signer() -> AuthoritySnapshotSigner {
        AuthoritySnapshotSigner::from_custody_secret([9u8; 32])
    }

    fn snapshot_verifying(signer: &AuthoritySnapshotSigner) -> AuthoritySnapshotVerifyingKey {
        AuthoritySnapshotVerifyingKey::from_configured_hex(&signer.verification_key_hex()).unwrap()
    }

    #[test]
    fn sealed_authority_roundtrip_preserves_consumption_ledger() {
        let mut world = world();
        let fact = fact_from(&world.authority, "ceremony.sealed-roundtrip");
        issue_fact(&mut world, &fact, 0x41, ISSUE_AT).unwrap();

        let ledger_len = world.authority.consumption_ledger().len();
        assert!(world.authority.consumption_ledger().is_spent(&fact));

        let signer = snapshot_signer();
        let verifying = snapshot_verifying(&signer);
        let sealed = world.authority.seal(&signer).unwrap();
        let restored = SessionAuthority::restore_sealed(&sealed, &verifying).unwrap();

        assert_eq!(restored.consumption_ledger().len(), ledger_len);
        assert!(restored.consumption_ledger().is_spent(&fact));
    }

    #[test]
    fn sealed_authority_restore_refuses_replayed_fact() {
        let mut world = world();
        let fact = fact_from(&world.authority, "ceremony.sealed-replay");
        issue_fact(&mut world, &fact, 0x42, ISSUE_AT).unwrap();

        let snapshot_signer = snapshot_signer();
        let verifying = snapshot_verifying(&snapshot_signer);
        let sealed = world.authority.seal(&snapshot_signer).unwrap();
        let mut restored_world = World {
            authority: SessionAuthority::restore_sealed(&sealed, &verifying).unwrap(),
            signer: signer("primary", KEY_ID),
        };

        assert!(matches!(
            issue_fact(&mut restored_world, &fact, 0x43, ISSUE_AT).unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_FACT_REPLAYED,
                ..
            }
        ));
    }

    #[test]
    fn sealed_authority_snapshot_requires_versioned_recovery_security_state() {
        let world = world();
        let signer = snapshot_signer();
        let verifying = snapshot_verifying(&signer);
        let sealed = world.authority.seal(&signer).unwrap();
        let document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        assert_eq!(
            document["schema_version"].as_str(),
            Some(SESSION_AUTHORITY_SNAPSHOT_SCHEMA_VERSION)
        );

        for required in [
            "schema_version",
            "recovery_passkey_enrollments",
            "recovery_passkey_ceremony_consumption",
        ] {
            let mut missing = document.clone();
            missing.as_object_mut().unwrap().remove(required);
            let snapshot = serde_json::to_vec(&missing).unwrap();
            let missing = SealedAuthoritySnapshot {
                signature_hex: signer.sign_snapshot(&snapshot),
                snapshot,
            };
            assert!(
                matches!(
                    SessionAuthority::restore_sealed(&missing, &verifying).unwrap_err(),
                    AuthnError::SnapshotAuthorityRefused { .. }
                ),
                "absent security state {required} must refuse rather than default empty"
            );
        }

        let mut unknown = document;
        unknown["schema_version"] = serde_json::json!("ratahq-session-authority-snapshot/1");
        let snapshot = serde_json::to_vec(&unknown).unwrap();
        let unknown = SealedAuthoritySnapshot {
            signature_hex: signer.sign_snapshot(&snapshot),
            snapshot,
        };
        assert!(matches!(
            SessionAuthority::restore_sealed(&unknown, &verifying).unwrap_err(),
            AuthnError::SnapshotAuthorityRefused { .. }
        ));
    }

    #[test]
    fn sealed_authority_bad_signature_refused() {
        let world = world();
        let signer = snapshot_signer();
        let verifying = snapshot_verifying(&signer);
        let sealed = world.authority.seal(&signer).unwrap();
        let mut tampered = sealed;
        tampered.signature_hex = "00".repeat(128);

        assert!(matches!(
            SessionAuthority::restore_sealed(&tampered, &verifying).unwrap_err(),
            AuthnError::SnapshotSignatureInvalid { .. }
        ));
    }

    #[test]
    fn sealed_authority_wrong_key_refused() {
        let world = world();
        let signer = snapshot_signer();
        let sealed = world.authority.seal(&signer).unwrap();
        let wrong_signer = AuthoritySnapshotSigner::from_custody_secret([10u8; 32]);
        let wrong = AuthoritySnapshotVerifyingKey::from_configured_hex(
            &wrong_signer.verification_key_hex(),
        )
        .unwrap();

        assert!(matches!(
            SessionAuthority::restore_sealed(&sealed, &wrong).unwrap_err(),
            AuthnError::SnapshotSignatureInvalid { .. }
        ));
    }

    #[test]
    fn a_fact_minted_before_a_compromise_cannot_issue_a_session_after_it() {
        // Regression (blocker 1, epoch arm): recording a compromise advanced the binding
        // epoch, which killed the subject's existing sessions — and did nothing at all to the
        // authentication fact that minted them. The holder of the pre-compromise fact simply
        // presented it again with a fresh identifier and received a session at the NEW epoch,
        // which then verified. Revocation killed the sessions but not the thing that mints
        // them.
        let mut world = world();
        let stale_fact = fact_from(&world.authority, "ceremony.pre-compromise");
        assert_eq!(stale_fact.binding_epoch(), SessionEpoch::GENESIS);

        world.authority.record_compromise(
            fact().application(),
            fact().subject_binding(),
            None,
            UnixSeconds::new(1_020),
        );

        let error = issue_fact(&mut world, &stale_fact, 0xe1, UnixSeconds::new(1_030)).unwrap_err();
        assert!(
            matches!(
                error,
                AuthnError::SessionIssueRefused {
                    reason_class: REASON_SESSION_FACT_EPOCH_STALE,
                    ..
                }
            ),
            "got {error:?}"
        );
        assert_refusal(
            &world,
            REASON_SESSION_FACT_EPOCH_STALE,
            stale_fact.subject_binding(),
        );
        assert!(world.authority.store().is_empty(), "no session was minted");

        // A fact from a ceremony performed *after* the compromise carries the new epoch and
        // issues normally, so the refusal is the staleness and not a blanket lockout.
        let fresh = fact_from(&world.authority, "ceremony.post-compromise");
        assert_eq!(fresh.binding_epoch(), SessionEpoch::new(1));
        let issued = issue_fact(&mut world, &fresh, 0xe2, UnixSeconds::new(1_030)).unwrap();
        assert!(
            world
                .authority
                .verify(&issued.session_id, UnixSeconds::new(1_040))
                .is_ok()
        );
    }

    #[test]
    fn a_fact_older_than_the_declared_maximum_age_never_issues_again() {
        // Regression (blocker 1, age arm): with no age bound, a fact remained spendable for
        // as long as its holder kept it. It expires against declared configuration now.
        let mut world = world();
        let fact = fact_from(&world.authority, "ceremony.aging");
        let authenticated_at = fact.authenticated_at();

        // Inside the declared window it issues.
        let inside = UnixSeconds::new(authenticated_at.as_u64() + MAX_FACT_AGE);
        assert!(issue_fact(&mut world, &fact, 0xd1, inside).is_ok());

        // One second past it, a fresh fact of the same shape does not.
        let mut later = self::world();
        let fact = fact_from(&later.authority, "ceremony.aging");
        let outside = UnixSeconds::new(authenticated_at.as_u64() + MAX_FACT_AGE + 1);
        assert!(matches!(
            issue_fact(&mut later, &fact, 0xd2, outside).unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_FACT_STALE,
                ..
            }
        ));
        assert_refusal(&later, REASON_SESSION_FACT_STALE, fact.subject_binding());

        // A fact whose authentication instant is in the future is refused by the same bound,
        // so a disagreeing clock cannot buy an unbounded window.
        let mut ahead = self::world();
        let fact = fact_from(&ahead.authority, "ceremony.aging");
        assert!(matches!(
            issue_fact(&mut ahead, &fact, 0xd3, UnixSeconds::new(1)).unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_FACT_STALE,
                ..
            }
        ));

        // And a zero-age authority is refused at construction rather than refusing every
        // issue for a reason no configuration named.
        let signer = signer("primary", KEY_ID);
        let key = SessionVerificationKey::from_configured_hex(
            &signer.verification_key_hex(),
            key_id(KEY_ID),
        )
        .unwrap();
        assert!(matches!(
            SessionAuthority::new(key, crate::assurance::fixture::catalog(), 0, registry())
                .unwrap_err(),
            AuthnError::SessionAuthorityRefused {
                reason_class: REASON_SESSION_ZERO_MAX_FACT_AGE,
                ..
            }
        ));
    }

    #[test]
    fn a_fact_whose_provider_route_was_withdrawn_or_tightened_stops_issuing() {
        // Regression (finding 3): the route fingerprint was recorded on the fact and never
        // re-checked, so a fact admitted under a route that was later disabled — or edited to
        // require user verification, or to accept a narrower freshness window — kept minting
        // sessions under the old policy.
        let mut world = world();
        let fact = fact_from(&world.authority, "ceremony.route");

        // The operator withdraws the route.
        let route = crate::provider::fixture::route();
        assert!(world.authority.withdraw_route(&route.fingerprint()));
        let error = issue_fact(&mut world, &fact, 0xc1, ISSUE_AT).unwrap_err();
        assert!(
            matches!(
                error,
                AuthnError::SessionIssueRefused {
                    reason_class: REASON_SESSION_FACT_ROUTE_UNREGISTERED,
                    ..
                }
            ),
            "got {error:?}"
        );
        assert_refusal(
            &world,
            REASON_SESSION_FACT_ROUTE_UNREGISTERED,
            fact.subject_binding(),
        );

        // Tightening the route is the same refusal: the fingerprint the fact names is no
        // longer the registered configuration, even though a route for that issuer exists.
        let mut tightened: crate::provider::ProviderRouteWire = route.clone().into();
        tightened.max_assertion_age_seconds = 30;
        world
            .authority
            .register_route(crate::provider::ProviderRoute::new(tightened).unwrap());
        assert!(matches!(
            issue_fact(&mut world, &fact, 0xc2, ISSUE_AT).unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_FACT_ROUTE_UNREGISTERED,
                ..
            }
        ));

        // Re-registering the exact configuration restores issuance, so the check is the
        // fingerprint and nothing coarser.
        world.authority.register_route(route);
        assert!(issue_fact(&mut world, &fact, 0xc3, ISSUE_AT).is_ok());
    }

    #[test]
    fn recording_a_compromise_revokes_the_named_session_and_the_whole_family() {
        let mut world = world();
        let implicated = issue(&mut world, 0xb1);
        let sibling = issue(&mut world, 0xb2);
        let fact = fact();
        world.authority.record_compromise(
            fact.application(),
            fact.subject_binding(),
            Some(&implicated.verifier),
            UnixSeconds::new(1_050),
        );
        assert_eq!(
            world
                .authority
                .verify(&implicated.session_id, UnixSeconds::new(1_060))
                .unwrap_err(),
            SessionRejection::Revoked(RevocationCause::CredentialCompromise)
        );
        assert_eq!(
            world
                .authority
                .verify(&sibling.session_id, UnixSeconds::new(1_060))
                .unwrap_err(),
            SessionRejection::EpochDisplaced
        );
    }

    #[test]
    fn session_identifiers_and_verifiers_keep_secrets_out_of_every_serialized_form() {
        let mut world = world();
        let issued = issue(&mut world, 0xc1);
        let raw = issued.session_id.expose_transport_hex();
        assert_eq!(raw.len(), 64);

        // The identifier is redacted in Debug and absent from the store, the claim, and the
        // journal; only its digest appears.
        assert_eq!(format!("{:?}", issued.session_id), "SessionId(<redacted>)");
        for document in [
            serde_json::to_string(world.authority.store()).unwrap(),
            serde_json::to_string(&issued.claim).unwrap(),
            serde_json::to_string(world.authority.journal().events()).unwrap(),
        ] {
            assert!(!document.contains(&raw), "a raw session identifier escaped");
            assert!(document.contains(issued.verifier.as_str()));
        }
        // The verifier is a digest of the identifier and cannot be read back to it.
        assert_ne!(issued.verifier.as_str(), raw);
        assert_eq!(
            SessionId::parse_hex(&raw).unwrap().verifier(),
            issued.verifier
        );
    }

    #[test]
    fn verifier_comparison_is_constant_time_and_still_exactly_equality() {
        let one = session_id(0x01).verifier();
        let same = session_id(0x01).verifier();
        let other = session_id(0x02).verifier();
        assert!(one.constant_time_eq(&same));
        assert!(!one.constant_time_eq(&other));
        // Agrees with structural equality on every pair, so the constant-time primitive is
        // not silently weaker or stronger than `==`.
        for (left, right) in [(&one, &same), (&one, &other), (&other, &other)] {
            assert_eq!(left.constant_time_eq(right), left == right);
        }
        assert!(SessionIdVerifier::parse("sha256:zz").is_err());
        assert!(SessionIdVerifier::parse(one.as_str()).is_ok());
    }

    #[test]
    fn a_claim_round_trips_through_serde_and_refuses_an_extended_shape() {
        let mut world = world();
        let issued = issue(&mut world, 0xd1);
        let encoded = serde_json::to_string(&issued.claim).unwrap();
        let decoded: SessionClaim = serde_json::from_str(&encoded).unwrap();
        assert_eq!(issued.claim, decoded);
        assert_eq!(decoded.signing_message(), issued.claim.signing_message());
        assert!(
            serde_json::from_str::<SessionClaim>(&encoded.replace('{', "{\"extra\":1,")).is_err()
        );
    }

    #[test]
    fn a_configured_verification_key_must_be_a_canonical_ed25519_point() {
        assert!(matches!(
            SessionVerificationKey::from_configured_hex("00ff", key_id(KEY_ID)).unwrap_err(),
            AuthnError::SessionAuthorityRefused {
                reason_class: REASON_SESSION_MALFORMED_KEY,
                ..
            }
        ));
        assert!(
            SessionVerificationKey::from_configured_hex(&"F".repeat(64), key_id(KEY_ID)).is_err(),
            "uppercase hex is not the canonical configured form"
        );
        let signer = signer("primary", KEY_ID);
        assert!(
            SessionVerificationKey::from_configured_hex(
                &signer.verification_key_hex(),
                key_id(KEY_ID)
            )
            .is_ok()
        );
    }

    fn issue_for_subject(
        world: &mut World,
        subject: &str,
        ceremony: &str,
        byte: u8,
    ) -> IssuedSession {
        let route = crate::provider::fixture::route();
        let mut assertion = crate::provider::fixture::assertion();
        assertion.ceremony = crate::domain::CeremonyId::new(ceremony).unwrap();
        let verified =
            crate::provider::fixture::accept_assertion(&route, &assertion, UnixSeconds::new(1_010));
        let binding = crate::domain::SubjectBinding::new(
            ratahq_engine::SubjectId::new(subject).unwrap(),
            crate::provider::fixture::application(),
        );
        let fact = AuthenticationFact::from_verified_assertion(
            verified,
            &binding,
            &world.authority,
            &crate::assurance::fixture::profile_id(crate::assurance::fixture::PROFILE_PASSKEY),
        )
        .unwrap();
        world
            .authority
            .issue(&world.signer, &fact, session_id(byte), ISSUE_AT)
            .unwrap()
    }

    #[test]
    fn remediation_sec_01_spent_ceremony_remains_spent_across_restore() {
        let mut world = world();
        let fact = fact_from(&world.authority, "ceremony.spent-restore");
        issue_fact(&mut world, &fact, 0x51, ISSUE_AT).unwrap();
        let snapshot_key = snapshot_signer();
        let verifying = snapshot_verifying(&snapshot_key);
        let sealed = world.authority.seal(&snapshot_key).unwrap();
        let mut restored = World {
            authority: SessionAuthority::restore_sealed(&sealed, &verifying).unwrap(),
            signer: signer("primary", KEY_ID),
        };
        assert!(matches!(
            issue_fact(&mut restored, &fact, 0x52, ISSUE_AT).unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_FACT_REPLAYED,
                ..
            }
        ));
    }

    #[test]
    fn remediation_sec_02_alternating_families_displace_the_lagging_cut() {
        let mut world = world();
        let first = issue(&mut world, 0x01);
        world.authority.revoke_application_family(
            fact().application(),
            RevocationCause::ApplicationSuspension,
            UnixSeconds::new(1_050),
        );
        let after_app = issue(&mut world, 0x02);
        assert_eq!(after_app.claim.application_epoch, SessionEpoch::new(1));
        assert_eq!(after_app.claim.binding_epoch, SessionEpoch::GENESIS);
        assert_eq!(
            world
                .authority
                .verify(&first.session_id, UnixSeconds::new(1_060))
                .unwrap_err(),
            SessionRejection::EpochDisplaced
        );
        assert!(
            world
                .authority
                .verify(&after_app.session_id, UnixSeconds::new(1_060))
                .is_ok()
        );

        world.authority.revoke_binding_family(
            fact().application(),
            fact().subject_binding(),
            RevocationCause::LogoutAll,
            UnixSeconds::new(1_070),
        );
        assert_eq!(
            world
                .authority
                .verify(&after_app.session_id, UnixSeconds::new(1_080))
                .unwrap_err(),
            SessionRejection::EpochDisplaced,
            "advancing the lagging family must displace the session minted after the other cut"
        );
        let after_both = issue(&mut world, 0x03);
        assert_eq!(after_both.claim.application_epoch, SessionEpoch::new(1));
        assert_eq!(after_both.claim.binding_epoch, SessionEpoch::new(1));
        assert!(
            world
                .authority
                .verify(&after_both.session_id, UnixSeconds::new(1_080))
                .is_ok()
        );
    }

    #[test]
    fn remediation_sec_02_repeated_one_family_then_the_other() {
        let mut world = world();
        let original = issue(&mut world, 0x11);
        for _ in 0..3 {
            world.authority.revoke_application_family(
                fact().application(),
                RevocationCause::ApplicationSuspension,
                UnixSeconds::new(1_050),
            );
        }
        let after_apps = issue(&mut world, 0x12);
        assert_eq!(after_apps.claim.application_epoch, SessionEpoch::new(3));
        assert_eq!(after_apps.claim.binding_epoch, SessionEpoch::GENESIS);
        world.authority.revoke_binding_family(
            fact().application(),
            fact().subject_binding(),
            RevocationCause::LogoutAll,
            UnixSeconds::new(1_060),
        );
        assert_eq!(
            world
                .authority
                .verify(&after_apps.session_id, UnixSeconds::new(1_070))
                .unwrap_err(),
            SessionRejection::EpochDisplaced
        );
        assert_eq!(
            world
                .authority
                .verify(&original.session_id, UnixSeconds::new(1_070))
                .unwrap_err(),
            SessionRejection::EpochDisplaced
        );
        world.authority.revoke_application_family(
            fact().application(),
            RevocationCause::ApplicationSuspension,
            UnixSeconds::new(1_080),
        );
        let fresh = issue(&mut world, 0x13);
        assert_eq!(fresh.claim.application_epoch, SessionEpoch::new(4));
        assert_eq!(fresh.claim.binding_epoch, SessionEpoch::new(1));
        assert!(
            world
                .authority
                .verify(&fresh.session_id, UnixSeconds::new(1_090))
                .is_ok()
        );
    }

    #[test]
    fn remediation_sec_02_multiple_bindings_recovery_restart_and_near_max() {
        let mut world = world();
        let alice = issue_for_subject(&mut world, "canonical-subject-0001", "ceremony.alice", 0x21);
        let bob = issue_for_subject(&mut world, "canonical-subject-0002", "ceremony.bob", 0x22);
        world.authority.revoke_binding_family(
            &alice.claim.application,
            &alice.claim.subject_binding,
            RevocationCause::LogoutAll,
            UnixSeconds::new(1_050),
        );
        assert_eq!(
            world
                .authority
                .verify(&alice.session_id, UnixSeconds::new(1_060))
                .unwrap_err(),
            SessionRejection::EpochDisplaced
        );
        assert!(
            world
                .authority
                .verify(&bob.session_id, UnixSeconds::new(1_060))
                .is_ok(),
            "a second binding is not displaced by the first binding's cut"
        );

        world.authority.record_compromise(
            &bob.claim.application,
            &bob.claim.subject_binding,
            Some(&bob.verifier),
            UnixSeconds::new(1_070),
        );
        assert_eq!(
            world
                .authority
                .verify(&bob.session_id, UnixSeconds::new(1_080))
                .unwrap_err(),
            SessionRejection::Revoked(RevocationCause::CredentialCompromise)
        );

        let signer = snapshot_signer();
        let verifying = snapshot_verifying(&signer);
        let sealed = world.authority.seal(&signer).unwrap();
        let mut restored = SessionAuthority::restore_sealed(&sealed, &verifying).unwrap();
        assert_eq!(
            restored
                .verify(&alice.session_id, UnixSeconds::new(1_090))
                .unwrap_err(),
            SessionRejection::EpochDisplaced
        );

        let mut near = self::world();
        let issued = issue(&mut near, 0x31);
        near.authority.revocations_mut().force_binding_epoch(
            issued.claim.subject_binding.clone(),
            SessionEpoch::new(u64::MAX - 1),
        );
        let cut = near.authority.revoke_binding_family(
            &issued.claim.application,
            &issued.claim.subject_binding,
            RevocationCause::LogoutAll,
            UnixSeconds::new(1_050),
        );
        assert_eq!(cut, SessionEpoch::new(u64::MAX));
        assert_eq!(
            near.authority
                .verify(&issued.session_id, UnixSeconds::new(1_060))
                .unwrap_err(),
            SessionRejection::EpochDisplaced
        );
        let kinds_before = near.authority.journal().kinds().len();
        let exhausted = near.authority.revoke_binding_family(
            &issued.claim.application,
            &issued.claim.subject_binding,
            RevocationCause::LogoutAll,
            UnixSeconds::new(1_070),
        );
        assert_eq!(exhausted, SessionEpoch::new(u64::MAX));
        assert_eq!(
            near.authority.journal().kinds().len(),
            kinds_before,
            "exhaustion must not journal a successful cut"
        );
        // Fail closed: an exhausted family can mint nothing, so there is no session that a
        // failed later cut could leave usable. (Pre-fix, a session minted at MAX verified.)
        let fact = fact_from(&near.authority, "ceremony.0032");
        let refused = issue_fact(&mut near, &fact, 0x32, ISSUE_AT).unwrap_err();
        // The fact was minted at the saturated epoch, so the pair check refuses it as stale
        // before the family-exhaustion refusal is reached; either way nothing is minted.
        assert!(
            matches!(
                refused,
                AuthnError::SessionIssueRefused { reason_class, .. }
                    if reason_class == REASON_SESSION_EPOCH_EXHAUSTED
                        || reason_class == REASON_SESSION_FACT_EPOCH_STALE
            ),
            "{refused:?}"
        );
        // A claim that somehow carries a saturated epoch is displaced on verification too.
        near.authority.revocations_mut().force_application_epoch(
            issued.claim.application.clone(),
            SessionEpoch::new(u64::MAX - 1),
        );
        let app_cut = near.authority.revoke_application_family(
            &issued.claim.application,
            RevocationCause::ApplicationSuspension,
            UnixSeconds::new(1_090),
        );
        assert_eq!(app_cut, SessionEpoch::new(u64::MAX));
        assert!(
            near.authority.revocations_mut().pair_displaces(
                &issued.claim.application,
                &issued.claim.subject_binding,
                SessionEpoch::new(u64::MAX),
                SessionEpoch::new(u64::MAX),
            ),
            "a saturated recorded epoch never proves currency"
        );
        let app_exhausted = near.authority.revoke_application_family(
            &issued.claim.application,
            RevocationCause::ApplicationSuspension,
            UnixSeconds::new(1_110),
        );
        assert_eq!(app_exhausted, SessionEpoch::new(u64::MAX));
    }

    #[test]
    fn remediation_sec_02_v1_claims_refuse_verify_and_restore() {
        let mut world = world();
        let issued = issue(&mut world, 0x41);
        if let Some(stored) = world
            .authority
            .store_mut()
            .records
            .get_mut(&issued.verifier)
        {
            stored.claim.schema_version = "ratahq-session-claim/1".to_owned();
        }
        assert_eq!(
            world
                .authority
                .verify(&issued.session_id, UnixSeconds::new(1_020))
                .unwrap_err(),
            SessionRejection::SchemaVersionUnknown
        );

        let mut second = self::world();
        let issued = issue(&mut second, 0x42);
        let mut wire = second.authority.snapshot_wire();
        let verifier = issued.verifier.clone();
        wire.store
            .records
            .get_mut(&verifier)
            .unwrap()
            .claim
            .schema_version = "ratahq-session-claim/1".to_owned();
        let bytes = serde_json::to_vec(&wire).unwrap();
        assert!(
            SessionAuthority::restore(&bytes).is_err(),
            "v1 claims refuse restore"
        );
        let v1_shape = serde_json::json!({
            "schema_version": "ratahq-session-claim/1",
            "session_id_verifier": issued.claim.session_id_verifier.as_str(),
            "subject_binding": issued.claim.subject_binding.as_str(),
            "application": issued.claim.application.as_str(),
            "tenant": issued.claim.tenant.as_str(),
            "assurance_profile": issued.claim.assurance_profile.as_str(),
            "factor_class": "passkey",
            "authentication_fact_digest": issued.claim.authentication_fact_digest,
            "issued_at": 1010,
            "absolute_expiry": 4610,
            "idle_lifetime_seconds": 900,
            "session_epoch": 0,
            "signing_key_id": KEY_ID,
        });
        assert!(
            serde_json::from_value::<SessionClaim>(v1_shape).is_err(),
            "the v1 field set with session_epoch cannot restore as a v2 claim"
        );
    }

    #[test]
    fn remediation_sec_11_replace_route_stops_issuance_under_the_old_fingerprint() {
        let mut world = world();
        let fact = fact_from(&world.authority, "ceremony.replace");
        let old = crate::provider::fixture::route();
        let old_fingerprint = old.fingerprint();
        let mut tightened: crate::provider::ProviderRouteWire = old.clone().into();
        tightened.max_assertion_age_seconds = 30;
        let tightened = crate::provider::ProviderRoute::new(tightened).unwrap();
        world.authority.replace_route(tightened);
        assert!(
            !world
                .authority
                .routes()
                .contains_fingerprint(&old_fingerprint)
        );
        assert!(matches!(
            issue_fact(&mut world, &fact, 0xc8, ISSUE_AT).unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_FACT_ROUTE_UNREGISTERED,
                ..
            }
        ));
    }
}
