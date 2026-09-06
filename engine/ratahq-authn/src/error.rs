//! Typed, fail-closed authentication failures.
//!
//! Every variant is a refusal. Authentication never degrades a missing, stale, or
//! contradictory input into a weaker success: there is no "assume the default profile",
//! no "treat an unknown provider as public", and no partially issued session.
//!
//! Refusals that a caller must be able to compare across runs carry a stable
//! `reason_class` string constant rather than a formatted message, exactly as the engine's
//! admission refusals do.

use thiserror::Error;

// --- assurance configuration -----------------------------------------------------------

/// An assurance catalog with no profiles at all would make every session issue refuse
/// while looking configured. Refused at construction.
pub const REASON_ASSURANCE_CATALOG_EMPTY: &str = "assurance-catalog-empty";
/// A profile was filed in the catalog under an identifier it does not name.
pub const REASON_ASSURANCE_PROFILE_KEY_MISMATCH: &str = "assurance-profile-key-mismatch";
/// A profile declared a zero absolute lifetime, which would issue a session that is
/// already expired, or an idle bound above its own absolute bound, which is unreachable.
pub const REASON_ASSURANCE_LIFETIME_INCOHERENT: &str = "assurance-lifetime-incoherent";
/// A profile permitted no provider namespace at all, so nothing could ever satisfy it.
pub const REASON_ASSURANCE_NAMESPACE_SET_EMPTY: &str = "assurance-permitted-namespace-set-empty";
/// The catalog's recovery ceiling names a profile the catalog does not define.
pub const REASON_ASSURANCE_RECOVERY_CEILING_UNKNOWN: &str = "assurance-recovery-ceiling-unknown";
/// Two profiles claimed the same step-up rank, so "at least as strong as" is not an order.
pub const REASON_ASSURANCE_RANK_COLLISION: &str = "assurance-rank-collision";

// --- provider route configuration --------------------------------------------------------

/// A route permitted no factor class, so no assertion could ever satisfy it.
pub const REASON_ROUTE_FACTOR_CLASS_SET_EMPTY: &str = "provider-route-factor-class-set-empty";
/// A route declared a zero maximum assertion age; nothing is ever fresh enough.
pub const REASON_ROUTE_ZERO_MAX_AGE: &str = "provider-route-zero-max-assertion-age";
/// A route's configured adapter verifying key is not a canonical ed25519 key in lowercase hex.
pub const REASON_ROUTE_MALFORMED_ADAPTER_KEY: &str = "provider-route-malformed-adapter-key";

// --- recovery factor verification --------------------------------------------------------

/// Recovery challenged `AdditionalPasskey` without an admitted provider assertion to
/// consume for the enrolled credential.
pub const REASON_RECOVERY_PASSKEY_ASSERTION_REQUIRED: &str = "recovery-passkey-assertion-required";
/// The presented provider assertion is not a passkey ceremony for the recovery attempt's
/// exact application, audience, and tenant.
pub const REASON_RECOVERY_PASSKEY_ASSERTION_MISMATCH: &str = "recovery-passkey-assertion-mismatch";
/// No trusted-owner enrollment exists for the passkey credential named by a recovery
/// assertion.
pub const REASON_RECOVERY_PASSKEY_NOT_ENROLLED: &str = "recovery-passkey-not-enrolled";
/// A recovery assertion names a credential enrolled to another subject binding.
pub const REASON_RECOVERY_PASSKEY_OWNER_MISMATCH: &str = "recovery-passkey-owner-mismatch";
/// A recovery passkey enrollment was made under a family epoch that is no longer current.
pub const REASON_RECOVERY_PASSKEY_ENROLLMENT_STALE: &str = "recovery-passkey-enrollment-stale";
/// The provider ceremony funding an additional-passkey challenge was already consumed.
pub const REASON_RECOVERY_PASSKEY_CEREMONY_REPLAYED: &str = "recovery-passkey-ceremony-replayed";
/// Trusted-owner administration attempted to assign one credential to another subject
/// without first establishing a distinct application/provider-scoped credential identity.
pub const REASON_RECOVERY_PASSKEY_ENROLLMENT_CONFLICT: &str =
    "recovery-passkey-enrollment-conflict";

// --- session authority configuration ------------------------------------------------------

/// A configured session verification key is not a canonical ed25519 key in lowercase hex.
pub const REASON_SESSION_MALFORMED_KEY: &str = "session-malformed-verification-key";
/// A session authority was configured with a zero maximum authentication-fact age. Nothing
/// would ever be fresh enough, so the unsatisfiable configuration is refused at construction
/// rather than refusing every issue for a reason nobody declared.
pub const REASON_SESSION_ZERO_MAX_FACT_AGE: &str = "session-authority-zero-max-fact-age";

// --- session issue -----------------------------------------------------------------------

/// The requested assurance profile is not declared in the catalog. There is no default
/// profile: an unrecognised assurance name is a refusal, never a downgrade.
pub const REASON_ASSURANCE_PROFILE_UNKNOWN: &str = "assurance-profile-unknown";
/// The assertion's factor class is not the class the requested profile declares.
pub const REASON_PROFILE_FACTOR_CLASS_MISMATCH: &str = "assurance-profile-factor-class-mismatch";
/// The profile does not permit the provider namespace the assertion came from.
pub const REASON_PROFILE_NAMESPACE_NOT_PERMITTED: &str =
    "assurance-profile-namespace-not-permitted";
/// The profile requires user verification and the assertion does not carry it.
pub const REASON_PROFILE_USER_VERIFICATION_MISSING: &str =
    "assurance-profile-user-verification-missing";
/// The fact's application or tenant is not the one the session is being issued for.
pub const REASON_SESSION_BINDING_MISMATCH: &str = "session-binding-mismatch";
/// The session's absolute expiry would overflow, so no bounded lifetime exists.
pub const REASON_SESSION_LIFETIME_OVERFLOW: &str = "session-lifetime-overflow";
/// The issuing authority's assurance catalog is not the one the fact was validated under.
/// A fact validated under one catalog is never issued under another, whatever profile names
/// they happen to share, so factor-class/namespace/user-verification agreement cannot be
/// laundered across catalogs.
pub const REASON_SESSION_CATALOG_FINGERPRINT_MISMATCH: &str =
    "session-catalog-fingerprint-mismatch";
/// A session identifier was presented twice for issue. A reused identifier would let one
/// record be silently replaced by another.
pub const REASON_SESSION_IDENTIFIER_REUSE: &str = "session-identifier-reuse";
/// Issue was attempted at an epoch the live revocation state has already displaced, which
/// would mint a session that can never verify.
pub const REASON_SESSION_ISSUE_EPOCH_STALE: &str = "session-issue-epoch-stale";
/// An authentication fact was presented for issue a second time. A fact is single-use: it is
/// the value that mints sessions, so a reusable one would be a standing capability that
/// survives every revocation of the sessions it produced.
pub const REASON_SESSION_FACT_REPLAYED: &str = "session-authentication-fact-replayed";
/// An authentication fact is older than the authority's declared maximum accepted age, or
/// names an authentication instant in the future. A fact is evidence of a ceremony at an
/// instant, not a durable credential.
pub const REASON_SESSION_FACT_STALE: &str = "session-authentication-fact-stale";
/// An authentication fact was minted below the live epoch of its application or subject
/// binding family. A credential compromise, a logout-all, a recovery quarantine, or an
/// application suspension therefore invalidates the fact itself, not merely the sessions it
/// already produced.
pub const REASON_SESSION_FACT_EPOCH_STALE: &str = "session-authentication-fact-epoch-stale";
/// The provider route that admitted the fact's assertion is no longer registered with the
/// exact configuration it was admitted under. A route that was disabled or tightened must
/// stop issuing, not merely stop admitting new assertions.
pub const REASON_SESSION_FACT_ROUTE_UNREGISTERED: &str =
    "session-authentication-fact-route-unregistered";

// --- recovery ---------------------------------------------------------------------------

/// Recovery was asked to establish a strictly stronger assurance profile than the one it
/// is bounded by. Recovery restores bounded control; it never upgrades assurance.
pub const REASON_RECOVERY_ASSURANCE_UPGRADE: &str = "recovery-assurance-upgrade-refused";
/// A recovery transition was attempted from a state that does not permit it.
pub const REASON_RECOVERY_STATE_TRANSITION: &str = "recovery-illegal-state-transition";
/// Control restoration was attempted before the declared quarantine delay elapsed.
pub const REASON_RECOVERY_QUARANTINE_ACTIVE: &str = "recovery-quarantine-active";
/// A terminal recovery attempt cannot be reopened, resumed, or reused.
pub const REASON_RECOVERY_ATTEMPT_TERMINAL: &str = "recovery-attempt-terminal";
/// A recovery policy declared zero required independent factors. A recovery that challenges
/// nothing would establish control from nothing, so the vacuous policy is refused at
/// construction rather than at every attempt.
pub const REASON_RECOVERY_POLICY_ZERO_FACTORS: &str = "recovery-policy-zero-required-factors";
/// The quarantine delay could not be added to the current instant without overflowing, so
/// no bounded release time exists. Recovery fails closed rather than collapsing the delay.
pub const REASON_RECOVERY_QUARANTINE_OVERFLOW: &str = "recovery-quarantine-delay-overflow";
/// Recovery was asked to bound control to a profile that requires user verification, while
/// none of the presented independent factors performed a user-verifying ceremony. Recovery
/// refuses rather than restoring under a requirement it did not meet.
pub const REASON_RECOVERY_USER_VERIFICATION_UNSATISFIED: &str =
    "recovery-user-verification-unsatisfied";
/// Session-family generation is exhausted (`u64::MAX`). Advancing it would be a saturating
/// successful cut that displaces nothing, so the cut is refused and state is unchanged.
pub const REASON_SESSION_EPOCH_EXHAUSTED: &str = "session-family-epoch-exhausted";
/// Recovery challenged a passkey whose retained assertion expiry has elapsed, so the proof
/// cannot be promoted at restore-control.
pub const REASON_RECOVERY_PASSKEY_EXPIRED: &str = "recovery-passkey-assertion-expired";
/// Recovery tried to promote a passkey proof whose admitting route is no longer registered.
pub const REASON_RECOVERY_PASSKEY_ROUTE_UNREGISTERED: &str = "recovery-passkey-route-unregistered";
/// A recovery attempt identifier that this ceremony has already opened was presented again.
/// An attempt identifier names one ceremony; reusing it would let one challenge be replayed
/// under a name an operator has already seen, so the ceremony keeps a registry of the
/// identifiers it has opened and refuses a repeat.
pub const REASON_RECOVERY_ATTEMPT_ID_REUSE: &str = "recovery-attempt-identifier-reuse";

/// Every way this crate refuses.
#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum AuthnError {
    /// An identifier failed canonical validation at the boundary, before anything was
    /// looked up, verified, or issued.
    #[error("invalid identifier for {field}: {reason}")]
    InvalidIdentifier { field: &'static str, reason: String },
    /// An assurance catalog could not be applied honestly and is refused at construction,
    /// so the incoherent configuration is unrepresentable rather than rejected per call.
    #[error("assurance catalog refused ({reason_class}): {detail}")]
    AssuranceCatalogRefused {
        reason_class: &'static str,
        detail: String,
    },
    /// A provider route configuration could not be applied honestly.
    #[error("provider route {route} refused ({reason_class}): {detail}")]
    ProviderRouteRefused {
        route: String,
        reason_class: &'static str,
        detail: String,
    },
    /// A session signing or verification key could not be parsed from configuration.
    #[error("session authority refused ({reason_class}): {detail}")]
    SessionAuthorityRefused {
        reason_class: &'static str,
        detail: String,
    },
    /// An authentication fact could not be derived from the verified assertion under the
    /// requested assurance profile.
    #[error("authentication fact refused ({reason_class}): {detail}")]
    AuthenticationFactRefused {
        reason_class: &'static str,
        detail: String,
    },
    /// A session could not be issued. Nothing partial is written and no token exists.
    #[error("session issue refused ({reason_class}): {detail}")]
    SessionIssueRefused {
        reason_class: &'static str,
        detail: String,
    },
    /// A recovery transition is refused. The attempt keeps its previous state.
    #[error("recovery refused ({reason_class}): {detail}")]
    RecoveryRefused {
        reason_class: &'static str,
        detail: String,
    },
    /// A canonical structure could not be encoded to its canonical bytes, so no digest and
    /// no signable message exist and the transition refuses.
    #[error("canonical encoding failed for {context}: {reason}")]
    CanonicalEncoding {
        context: &'static str,
        reason: String,
    },
    /// A configured snapshot verification key is malformed.
    #[error("snapshot authority refused: {detail}")]
    SnapshotAuthorityRefused { detail: String },
    /// A sealed snapshot signature is missing or does not verify.
    #[error("snapshot signature invalid: {detail}")]
    SnapshotSignatureInvalid { detail: String },
}
