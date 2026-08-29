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
//! authority artifact: [`SessionAuthority::verify`] cannot be called without the live
//! [`SessionStore`] and the live [`RevocationState`], so there is no code path — not even a
//! mistaken one — that accepts a well-signed claim without consulting current revocation.
//! A stale claim can therefore never outlive the state that governs it, which is exactly
//! the "no self-contained JWT whose stale claims bypass current policy" refusal of the
//! selected stack.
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
//! # Recorded limitations — preserved, not solved
//!
//! - **In-memory store.** [`SessionStore`] is a deterministic `BTreeMap`. The selected
//!   stack puts authoritative session state in PostgreSQL with a keyed HMAC verifier under
//!   a rotating purpose-specific key; this wave uses an unkeyed domain-separated digest and
//!   no database. Persistence, the keyed verifier, cookie transport (`__Host-`, `Secure`,
//!   `HttpOnly`, `SameSite`), and the measured revocation-propagation bound are a later wave.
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
    assurance::AssuranceCatalog,
    domain::{
        ApplicationId, AssuranceProfileId, FactorClass, SessionEpoch, SigningKeyId,
        SubjectBindingHandle, TenantId, UnixSeconds, canonical_message, decode_hex, digest_of,
        encode_hex,
    },
    error::{
        AuthnError, REASON_ASSURANCE_PROFILE_UNKNOWN, REASON_SESSION_CATALOG_FINGERPRINT_MISMATCH,
        REASON_SESSION_IDENTIFIER_REUSE, REASON_SESSION_ISSUE_EPOCH_STALE,
        REASON_SESSION_LIFETIME_OVERFLOW, REASON_SESSION_MALFORMED_KEY,
    },
    fact::AuthenticationFact,
    journal::{AuthnEventKind, AuthnJournal},
};

/// Domain separator for the session-claim signing message. It is inside the signed bytes,
/// so a signature produced for any other RataHQ message — a control receipt, a different
/// claim version — cannot be replayed as a session.
pub const SESSION_CLAIM_SIGNING_DOMAIN: &str = "ratahq:authn:session-claim:v1";
/// Domain separator for the stored session-id verifier.
pub const SESSION_ID_VERIFIER_DOMAIN: &str = "ratahq:authn:session-id-verifier:v1";
/// The only claim schema this module issues and accepts.
pub const SESSION_CLAIM_SCHEMA_VERSION: &str = "ratahq-session-claim/1";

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
    pub session_epoch: SessionEpoch,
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
            self.session_epoch.to_string(),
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
}

// ---------------------------------------------------------------------------
// Records, store, revocation state.
// ---------------------------------------------------------------------------

/// The authoritative server-side record. The claim and signature are immutable after issue;
/// `last_used_at` is the mutable server state the idle bound is measured against.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SessionRecord {
    pub claim: SessionClaim,
    pub signature_hex: String,
    pub last_used_at: UnixSeconds,
}

/// The live session store.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct SessionStore {
    records: BTreeMap<SessionIdVerifier, SessionRecord>,
}

impl SessionStore {
    pub fn new() -> Self {
        Self::default()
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
/// - monotonic epochs per application and per subject binding. A claim recorded below the
///   effective epoch of its family is displaced without any record being touched.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct RevocationState {
    application_epochs: BTreeMap<ApplicationId, SessionEpoch>,
    binding_epochs: BTreeMap<SubjectBindingHandle, SessionEpoch>,
    revoked_sessions: BTreeMap<SessionIdVerifier, RevocationCause>,
}

impl RevocationState {
    pub fn new() -> Self {
        Self::default()
    }

    /// The epoch a session for this application and binding must have been issued at or
    /// above. It is the maximum of the two families, so advancing either displaces the
    /// session.
    pub fn effective_epoch(
        &self,
        application: &ApplicationId,
        binding: &SubjectBindingHandle,
    ) -> SessionEpoch {
        let application_epoch = self
            .application_epochs
            .get(application)
            .copied()
            .unwrap_or(SessionEpoch::GENESIS);
        let binding_epoch = self
            .binding_epochs
            .get(binding)
            .copied()
            .unwrap_or(SessionEpoch::GENESIS);
        application_epoch.max(binding_epoch)
    }

    pub fn revocation_cause(&self, verifier: &SessionIdVerifier) -> Option<RevocationCause> {
        self.revoked_sessions.get(verifier).copied()
    }

    fn record_session_revocation(&mut self, verifier: SessionIdVerifier, cause: RevocationCause) {
        // First cause wins: a session revoked for compromise is not relabelled as a logout
        // by a later duplicate call.
        self.revoked_sessions.entry(verifier).or_insert(cause);
    }

    fn advance_application_epoch(&mut self, application: &ApplicationId) -> SessionEpoch {
        let next = self
            .application_epochs
            .get(application)
            .copied()
            .unwrap_or(SessionEpoch::GENESIS)
            .next();
        self.application_epochs.insert(application.clone(), next);
        next
    }

    fn advance_binding_epoch(&mut self, binding: &SubjectBindingHandle) -> SessionEpoch {
        let next = self
            .binding_epochs
            .get(binding)
            .copied()
            .unwrap_or(SessionEpoch::GENESIS)
            .next();
        self.binding_epochs.insert(binding.clone(), next);
        next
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

/// The session authority: the configured verification key plus the declared assurance
/// catalog. Every lifecycle transition goes through it, and every transition writes to the
/// journal it is handed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionAuthority {
    verification_key: SessionVerificationKey,
    catalog: AssuranceCatalog,
}

impl SessionAuthority {
    pub fn new(verification_key: SessionVerificationKey, catalog: AssuranceCatalog) -> Self {
        Self {
            verification_key,
            catalog,
        }
    }

    pub fn catalog(&self) -> &AssuranceCatalog {
        &self.catalog
    }

    /// Issue a session from an authentication fact.
    ///
    /// The lifetimes come from the fact's declared assurance profile — the caller cannot
    /// name a duration — and the epoch is read from the live revocation state, so a session
    /// is never minted below the epoch that would immediately displace it.
    ///
    /// The argument list is long on purpose: every one of the signer, the live store, the
    /// live revocation state, the instant, and the journal is a dependency this transition
    /// must not be able to skip. Bundling them into a context struct would let a caller
    /// construct one with a stale or empty revocation state, which is exactly the failure
    /// this signature makes impossible.
    #[allow(clippy::too_many_arguments)]
    pub fn issue(
        &self,
        signer: &SessionSigner,
        fact: &AuthenticationFact,
        session_id: SessionId,
        store: &mut SessionStore,
        revocations: &RevocationState,
        now: UnixSeconds,
        journal: &mut AuthnJournal,
    ) -> Result<IssuedSession, AuthnError> {
        // Every refused issue transition appends exactly one journal entry before returning,
        // so the "complete" journal claim holds across issue as it does across verify,
        // revoke, and recovery. The fact names the application and subject binding even on a
        // refusal, so a refused issue is attributed rather than anonymous.
        let journal_refusal =
            |journal: &mut AuthnJournal, reason_class: &str, detail: BTreeMap<String, String>| {
                journal.append(
                    AuthnEventKind::SessionIssueRefused,
                    now,
                    fact.application(),
                    Some(fact.subject_binding()),
                    reason_class,
                    detail,
                );
            };
        if signer.key_id() != self.verification_key.key_id()
            || signer.verification_key_hex() != encode_hex(self.verification_key.key.as_bytes())
        {
            let detail = format!(
                "signer {} does not match the configured verification key {}",
                signer.key_id(),
                self.verification_key.key_id()
            );
            journal_refusal(
                journal,
                REASON_SESSION_MALFORMED_KEY,
                BTreeMap::from([("detail".to_owned(), detail.clone())]),
            );
            return Err(AuthnError::SessionAuthorityRefused {
                reason_class: REASON_SESSION_MALFORMED_KEY,
                detail,
            });
        }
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
            journal_refusal(
                journal,
                REASON_SESSION_CATALOG_FINGERPRINT_MISMATCH,
                BTreeMap::from([("detail".to_owned(), detail.clone())]),
            );
            return Err(AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_CATALOG_FINGERPRINT_MISMATCH,
                detail,
            });
        }
        let profile = match self.catalog.resolve(fact.assurance_profile()) {
            Ok(profile) => profile,
            Err(error) => {
                journal_refusal(
                    journal,
                    REASON_ASSURANCE_PROFILE_UNKNOWN,
                    BTreeMap::from([(
                        "assurance_profile".to_owned(),
                        fact.assurance_profile().to_string(),
                    )]),
                );
                return Err(error);
            }
        };
        let Some(absolute_expiry) =
            now.checked_add_seconds(profile.absolute_session_lifetime_seconds)
        else {
            journal_refusal(
                journal,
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
        let verifier = session_id.verifier();
        if store.records.contains_key(&verifier) {
            journal_refusal(
                journal,
                REASON_SESSION_IDENTIFIER_REUSE,
                BTreeMap::from([("session_id_verifier".to_owned(), verifier.to_string())]),
            );
            return Err(AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_IDENTIFIER_REUSE,
                detail: "a record already exists for this session identifier".to_owned(),
            });
        }
        let session_epoch = revocations.effective_epoch(fact.application(), fact.subject_binding());
        if revocations.revocation_cause(&verifier).is_some() {
            journal_refusal(
                journal,
                REASON_SESSION_ISSUE_EPOCH_STALE,
                BTreeMap::from([("session_id_verifier".to_owned(), verifier.to_string())]),
            );
            return Err(AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_ISSUE_EPOCH_STALE,
                detail: "this session identifier is already on the revocation list".to_owned(),
            });
        }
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
            session_epoch,
            signing_key_id: signer.key_id().clone(),
        };
        let signature_hex = signer.sign(&claim);
        store.records.insert(
            verifier.clone(),
            SessionRecord {
                claim: claim.clone(),
                signature_hex,
                last_used_at: now,
            },
        );
        journal.append(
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
                ("session_epoch".to_owned(), session_epoch.to_string()),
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

    /// The lifecycle position of a stored record against live state, without side effects.
    pub fn lifecycle(
        &self,
        record: &SessionRecord,
        revocations: &RevocationState,
        now: UnixSeconds,
    ) -> SessionLifecycle {
        if let Some(cause) = revocations.revocation_cause(&record.claim.session_id_verifier) {
            return SessionLifecycle::Revoked(cause);
        }
        if record.claim.session_epoch
            < revocations.effective_epoch(&record.claim.application, &record.claim.subject_binding)
        {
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
    /// The live [`SessionStore`] and [`RevocationState`] are required parameters. There is
    /// no overload that omits them, so a well-signed but revoked or epoch-displaced claim
    /// has no path to acceptance.
    ///
    /// Order of checks: existence, identifier binding, claim shape and key identity,
    /// signature, **revocation**, **epoch**, then time bounds. Revocation and epoch are
    /// checked before expiry so a revoked session is reported as revoked rather than as
    /// merely stale.
    pub fn verify(
        &self,
        presented: &SessionId,
        store: &mut SessionStore,
        revocations: &RevocationState,
        now: UnixSeconds,
        journal: &mut AuthnJournal,
    ) -> Result<VerifiedSession, SessionRejection> {
        let verifier = presented.verifier();
        let Some(record) = store.records.get(&verifier).cloned() else {
            // Nothing is journaled with a subject binding here: an unknown identifier names
            // no subject, and inventing one would leak whether an identifier exists.
            return Err(self.refuse_unbound(journal, now, SessionRejection::UnknownSession));
        };
        let claim = record.claim.clone();
        let application = claim.application.clone();
        let binding = claim.subject_binding.clone();

        let outcome = self.check(&record, &verifier, revocations, now);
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
                        ("session_epoch".to_owned(), claim.session_epoch.to_string()),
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
        &self,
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

    fn check(
        &self,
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
        if &claim.signing_key_id != self.verification_key.key_id() {
            return Err(SessionRejection::SigningKeyIdentityMismatch);
        }
        let signature_bytes = decode_hex::<SIGNATURE_BYTES>(&record.signature_hex)
            .ok_or(SessionRejection::MalformedSignature)?;
        self.verification_key
            .key
            .verify_strict(
                &claim.signing_message(),
                &Signature::from_bytes(&signature_bytes),
            )
            .map_err(|_| SessionRejection::SignatureInvalid)?;

        if let Some(cause) = revocations.revocation_cause(&claim.session_id_verifier) {
            return Err(SessionRejection::Revoked(cause));
        }
        if claim.session_epoch
            < revocations.effective_epoch(&claim.application, &claim.subject_binding)
        {
            return Err(SessionRejection::EpochDisplaced);
        }

        if self.catalog.resolve(&claim.assurance_profile).is_err() {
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
        &self,
        verifier: &SessionIdVerifier,
        cause: RevocationCause,
        store: &SessionStore,
        revocations: &mut RevocationState,
        now: UnixSeconds,
        journal: &mut AuthnJournal,
    ) {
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
        &self,
        application: &ApplicationId,
        binding: &SubjectBindingHandle,
        cause: RevocationCause,
        revocations: &mut RevocationState,
        now: UnixSeconds,
        journal: &mut AuthnJournal,
    ) -> SessionEpoch {
        let epoch = revocations.advance_binding_epoch(binding);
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
        &self,
        application: &ApplicationId,
        cause: RevocationCause,
        revocations: &mut RevocationState,
        now: UnixSeconds,
        journal: &mut AuthnJournal,
    ) -> SessionEpoch {
        let epoch = revocations.advance_application_epoch(application);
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
        &self,
        application: &ApplicationId,
        binding: &SubjectBindingHandle,
        implicated: Option<&SessionIdVerifier>,
        revocations: &mut RevocationState,
        now: UnixSeconds,
        journal: &mut AuthnJournal,
    ) -> SessionEpoch {
        if let Some(verifier) = implicated {
            revocations
                .record_session_revocation(verifier.clone(), RevocationCause::CredentialCompromise);
        }
        let epoch = revocations.advance_binding_epoch(binding);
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

    pub(crate) fn authority_for(signer: &SessionSigner) -> SessionAuthority {
        let key = SessionVerificationKey::from_configured_hex(
            &signer.verification_key_hex(),
            signer.key_id().clone(),
        )
        .unwrap();
        SessionAuthority::new(key, catalog())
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
    use crate::{fact::fixture::fact, journal::AuthnEventKind};

    const ISSUE_AT: UnixSeconds = UnixSeconds::new(1_010);

    struct World {
        authority: SessionAuthority,
        signer: SessionSigner,
        store: SessionStore,
        revocations: RevocationState,
        journal: AuthnJournal,
    }

    fn world() -> World {
        let signer = signer("primary", KEY_ID);
        World {
            authority: authority_for(&signer),
            signer,
            store: SessionStore::new(),
            revocations: RevocationState::new(),
            journal: AuthnJournal::new(),
        }
    }

    fn issue(world: &mut World, byte: u8) -> IssuedSession {
        world
            .authority
            .issue(
                &world.signer,
                &fact(),
                session_id(byte),
                &mut world.store,
                &world.revocations,
                ISSUE_AT,
                &mut world.journal,
            )
            .unwrap()
    }

    #[test]
    fn a_session_issues_verifies_and_records_only_declared_facts() {
        let mut world = world();
        let issued = issue(&mut world, 0x11);
        assert_eq!(world.store.len(), 1);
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
        assert_eq!(issued.claim.session_epoch, SessionEpoch::GENESIS);
        assert_eq!(
            issued.claim.authentication_fact_digest,
            fact().digest(),
            "the claim binds the exact fact that issued it"
        );

        let verified = world
            .authority
            .verify(
                &issued.session_id,
                &mut world.store,
                &world.revocations,
                UnixSeconds::new(1_100),
                &mut world.journal,
            )
            .unwrap();
        assert_eq!(verified.claim(), &issued.claim);
        assert_eq!(verified.subject_binding(), fact().subject_binding());
        assert_eq!(
            world.journal.kinds(),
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
            &world.store,
            &mut world.revocations,
            UnixSeconds::new(1_050),
            &mut world.journal,
        );
        for at in [1_060_u64, 1_070, 1_500] {
            assert_eq!(
                world
                    .authority
                    .verify(
                        &issued.session_id,
                        &mut world.store,
                        &world.revocations,
                        UnixSeconds::new(at),
                        &mut world.journal
                    )
                    .unwrap_err(),
                SessionRejection::Revoked(RevocationCause::Logout)
            );
        }
        assert_eq!(
            world.authority.lifecycle(
                world.store.get(&issued.verifier).unwrap(),
                &world.revocations,
                UnixSeconds::new(1_060)
            ),
            SessionLifecycle::Revoked(RevocationCause::Logout)
        );
        // The record itself was never mutated; revocation lives in the state the verifier
        // must consult.
        assert_eq!(world.store.len(), 1);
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
            &mut world.revocations,
            UnixSeconds::new(1_050),
            &mut world.journal,
        );
        assert_eq!(epoch, SessionEpoch::new(1));

        for issued in [&first, &second] {
            assert_eq!(
                world
                    .authority
                    .verify(
                        &issued.session_id,
                        &mut world.store,
                        &world.revocations,
                        UnixSeconds::new(1_060),
                        &mut world.journal
                    )
                    .unwrap_err(),
                SessionRejection::EpochDisplaced
            );
        }

        // A session issued after the bump carries the new epoch and verifies.
        let fresh = issue(&mut world, 0x33);
        assert_eq!(fresh.claim.session_epoch, SessionEpoch::new(1));
        assert!(
            world
                .authority
                .verify(
                    &fresh.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(1_060),
                    &mut world.journal
                )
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
            &mut world.revocations,
            UnixSeconds::new(1_050),
            &mut world.journal,
        );
        assert_eq!(
            world
                .authority
                .verify(
                    &issued.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(1_060),
                    &mut world.journal
                )
                .unwrap_err(),
            SessionRejection::EpochDisplaced
        );
        // A session of an unrelated application is untouched: the epoch is per family.
        let other = ApplicationId::new("app.unrelated").unwrap();
        assert_eq!(
            world
                .revocations
                .effective_epoch(&other, fact.subject_binding()),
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
                .verify(
                    &issued.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(1_010 + 900),
                    &mut world.journal
                )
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
                    .verify(
                        &issued.session_id,
                        &mut world.store,
                        &world.revocations,
                        UnixSeconds::new(at),
                        &mut world.journal
                    )
                    .is_ok(),
                "use at {at} is inside both bounds"
            );
        }
        assert_eq!(
            world
                .authority
                .verify(
                    &issued.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(4_610),
                    &mut world.journal
                )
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
                .verify(
                    &issued.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(1_000),
                    &mut world.journal
                )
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
                .verify(
                    &session_id(0x99),
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(1_020),
                    &mut world.journal
                )
                .unwrap_err(),
            SessionRejection::UnknownSession
        );
        let entry = world.journal.events().last().unwrap();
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
        if let Some(record) = world.store.records.get_mut(&issued.verifier) {
            record.signature_hex = impostor.sign(&record.claim);
        }
        assert_eq!(
            world
                .authority
                .verify(
                    &issued.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(1_020),
                    &mut world.journal
                )
                .unwrap_err(),
            SessionRejection::SignatureInvalid
        );
    }

    #[test]
    fn a_signature_over_the_wrong_domain_refuses() {
        let mut world = world();
        let issued = issue(&mut world, 0x82);
        let record = world.store.records.get(&issued.verifier).unwrap().clone();
        // The same fields, signed without the session-claim domain separator.
        let fields = record.claim.identity_fields();
        let undomained = canonical_message(
            "ratahq:control-receipt:v1",
            fields.iter().map(String::as_str),
        );
        let forged = encode_hex(&signer("primary", KEY_ID).key.sign(&undomained).to_bytes());
        if let Some(stored) = world.store.records.get_mut(&issued.verifier) {
            stored.signature_hex = forged;
        }
        assert_eq!(
            world
                .authority
                .verify(
                    &issued.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(1_020),
                    &mut world.journal
                )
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
        let original = world.store.records.get(&issued.verifier).unwrap().clone();

        // One mutated claim per signed field. The signing message covers all thirteen
        // fields, so mutating any one must make the record refuse — either directly as an
        // invalid signature, or earlier via the binding / schema / key-identity checks that
        // guard the same fields.
        let mut schema_version = original.claim.clone();
        schema_version.schema_version = "ratahq-session-claim/2".to_owned();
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
        let mut session_epoch = original.claim.clone();
        session_epoch.session_epoch = SessionEpoch::new(9);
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
            ("session_epoch", session_epoch),
            ("signing_key_id", signing_key_id),
        ] {
            if let Some(stored) = world.store.records.get_mut(&issued.verifier) {
                stored.claim = mutated.clone();
                stored.signature_hex = original.signature_hex.clone();
            }
            let rejection = world
                .authority
                .verify(
                    &issued.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(1_020),
                    &mut world.journal,
                )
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
        if let Some(stored) = world.store.records.get_mut(&issued.verifier) {
            stored.signature_hex = "not-hex".to_owned();
        }
        assert_eq!(
            world
                .authority
                .verify(
                    &issued.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(1_020),
                    &mut world.journal
                )
                .unwrap_err(),
            SessionRejection::MalformedSignature
        );

        let mut second = self::world();
        let world = &mut second;
        let issued = issue(world, 0x85);
        if let Some(stored) = world.store.records.get_mut(&issued.verifier) {
            stored.claim.signing_key_id = key_id("session-signing-key.v2");
        }
        assert_eq!(
            world
                .authority
                .verify(
                    &issued.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(1_020),
                    &mut world.journal
                )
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
        let stolen = world.store.records.get(&second.verifier).unwrap().clone();
        world.store.records.insert(first.verifier.clone(), stolen);
        assert_eq!(
            world
                .authority
                .verify(
                    &first.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(1_020),
                    &mut world.journal
                )
                .unwrap_err(),
            SessionRejection::IdentifierBindingMismatch
        );
    }

    #[test]
    fn issue_refuses_a_reused_identifier_and_a_mismatched_signer() {
        let mut world = world();
        issue(&mut world, 0xa1);
        let again = world.authority.issue(
            &world.signer,
            &fact(),
            session_id(0xa1),
            &mut world.store,
            &world.revocations,
            ISSUE_AT,
            &mut world.journal,
        );
        assert!(matches!(
            again.unwrap_err(),
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_IDENTIFIER_REUSE,
                ..
            }
        ));
        // Regression (finding 5): a refused issue appends exactly one attributed journal
        // entry, exactly as a refused verify or recovery does.
        let reuse_entry = world.journal.events().last().unwrap();
        assert_eq!(reuse_entry.kind, AuthnEventKind::SessionIssueRefused);
        assert_eq!(reuse_entry.outcome, REASON_SESSION_IDENTIFIER_REUSE);
        assert_eq!(
            reuse_entry.subject_binding.as_ref(),
            Some(fact().subject_binding()),
            "a refused issue is attributed to the fact's subject binding"
        );

        let foreign = signer("someone-else", KEY_ID);
        assert!(matches!(
            world
                .authority
                .issue(
                    &foreign,
                    &fact(),
                    session_id(0xa2),
                    &mut world.store,
                    &world.revocations,
                    ISSUE_AT,
                    &mut world.journal,
                )
                .unwrap_err(),
            AuthnError::SessionAuthorityRefused { .. }
        ));
        let signer_entry = world.journal.events().last().unwrap();
        assert_eq!(signer_entry.kind, AuthnEventKind::SessionIssueRefused);
        assert_eq!(signer_entry.outcome, REASON_SESSION_MALFORMED_KEY);

        // Every refused issue path journals: the two above, plus the one successful issue.
        assert_eq!(
            world.journal.kinds(),
            vec![
                AuthnEventKind::SessionIssued,
                AuthnEventKind::SessionIssueRefused,
                AuthnEventKind::SessionIssueRefused,
            ]
        );
    }

    #[test]
    fn issue_refuses_a_fact_validated_under_a_different_catalog() {
        // Regression (finding 2): a fact validated under one catalog cannot be issued under
        // an authority whose catalog differs, even when both declare the same profile name.
        // Without the fingerprint binding, the authority would re-resolve the profile in its
        // own catalog and issue lifetimes/factor-class agreement it never validated.
        let signer = signer("primary", KEY_ID);
        let mut variant_wire: crate::assurance::AssuranceCatalogWire =
            crate::assurance::fixture::catalog().into();
        if let Some(profile) =
            variant_wire
                .profiles
                .get_mut(&crate::assurance::fixture::profile_id(
                    crate::assurance::fixture::PROFILE_PASSKEY,
                ))
        {
            profile.absolute_session_lifetime_seconds += 100;
        }
        let variant = AssuranceCatalog::new(
            variant_wire.profiles,
            variant_wire.recovery_assurance_ceiling,
        )
        .unwrap();
        let key = SessionVerificationKey::from_configured_hex(
            &signer.verification_key_hex(),
            key_id(KEY_ID),
        )
        .unwrap();
        let authority = SessionAuthority::new(key, variant);
        let mut store = SessionStore::new();
        let revocations = RevocationState::new();
        let mut journal = AuthnJournal::new();

        // `fact()` is validated under the standard catalog; the authority above is not it.
        let error = authority
            .issue(
                &signer,
                &fact(),
                session_id(0xf1),
                &mut store,
                &revocations,
                ISSUE_AT,
                &mut journal,
            )
            .unwrap_err();
        assert!(matches!(
            error,
            AuthnError::SessionIssueRefused {
                reason_class: REASON_SESSION_CATALOG_FINGERPRINT_MISMATCH,
                ..
            }
        ));
        assert!(store.is_empty(), "nothing partial is written on a refusal");
        let entry = journal.events().last().unwrap();
        assert_eq!(entry.kind, AuthnEventKind::SessionIssueRefused);
        assert_eq!(entry.outcome, REASON_SESSION_CATALOG_FINGERPRINT_MISMATCH);

        // The same fact issues cleanly under an authority using the catalog it was validated
        // under, so the refusal is the catalog binding and nothing else.
        let mut world = world();
        assert!(
            world
                .authority
                .issue(
                    &world.signer,
                    &fact(),
                    session_id(0xf2),
                    &mut world.store,
                    &world.revocations,
                    ISSUE_AT,
                    &mut world.journal,
                )
                .is_ok()
        );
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
            &mut world.revocations,
            UnixSeconds::new(1_050),
            &mut world.journal,
        );
        assert_eq!(
            world
                .authority
                .verify(
                    &implicated.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(1_060),
                    &mut world.journal
                )
                .unwrap_err(),
            SessionRejection::Revoked(RevocationCause::CredentialCompromise)
        );
        assert_eq!(
            world
                .authority
                .verify(
                    &sibling.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(1_060),
                    &mut world.journal
                )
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
            serde_json::to_string(&world.store).unwrap(),
            serde_json::to_string(&issued.claim).unwrap(),
            serde_json::to_string(world.journal.events()).unwrap(),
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
}
