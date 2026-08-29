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

// --- session authority configuration ------------------------------------------------------

/// A configured session verification key is not a canonical ed25519 key in lowercase hex.
pub const REASON_SESSION_MALFORMED_KEY: &str = "session-malformed-verification-key";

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
}
