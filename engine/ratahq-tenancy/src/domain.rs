//! The registry vocabulary.
//!
//! Identifiers follow the same boundary rule as the rest of the workspace: validated once,
//! canonical thereafter — nonempty, at most 128 bytes, ASCII alphanumeric plus `-`, `_`, `.`,
//! never starting or ending with a separator.
//!
//! This crate owns [`TenantId`], [`ApplicationId`] and [`PolicyVersion`]. The registry
//! establishes tenant/application identity and records the effective policy version;
//! consumers share these canonical types rather than defining competing identifiers.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::TenancyError;

pub const MAX_IDENTIFIER_BYTES: usize = 128;

macro_rules! canonical_identifier {
    ($(#[$doc:meta])* $name:ident, $field:literal) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, TenancyError> {
                let value = value.into();
                validate_identifier($field, &value)?;
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(
                deserializer: D,
            ) -> Result<Self, D::Error> {
                let value = String::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

canonical_identifier!(
    /// The registry-owned tenant that owns an application.
    TenantId,
    "tenant_id"
);
canonical_identifier!(
    /// One application inside exactly one tenant.
    ApplicationId,
    "application_id"
);

/// The effective policy version recorded for an application.
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize,
)]
#[serde(transparent)]
pub struct PolicyVersion(pub u64);

impl PolicyVersion {
    pub fn value(self) -> u64 {
        self.0
    }

    /// Advance without wrapping onto a previously used version.
    pub fn checked_next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }

    pub fn is_saturated(self) -> bool {
        self.0 == u64::MAX
    }
}

impl fmt::Display for PolicyVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

canonical_identifier!(
    /// A reference to credential material held in approved custody.
    ///
    /// This is a *reference*, never the secret. The registry stores no reusable secret material
    /// and returns none: a read that could yield a usable credential would make every registry
    /// reader a credential holder.
    CredentialReference,
    "credential_reference"
);
canonical_identifier!(
    /// The accountable human or organization operating an application.
    OperatorReference,
    "operator_reference"
);
canonical_identifier!(
    /// An idempotency coordinate for one registration or transition attempt.
    ///
    /// Retry with the same attempt returns the same outcome. A different attempt against
    /// existing state is a conflict, never permission to guess.
    AttemptId,
    "attempt_id"
);
canonical_identifier!(
    /// A named quota and rate-limit profile.
    QuotaProfileId,
    "quota_profile_id"
);
canonical_identifier!(
    /// A named data residency and retention profile.
    ResidencyProfileId,
    "residency_profile_id"
);
canonical_identifier!(
    /// A named assurance tier.
    AssuranceTierId,
    "assurance_tier_id"
);
canonical_identifier!(
    /// A declared integration capability: a claim type, query, projection, lifecycle event, or
    /// subscription topic the application may use.
    IntegrationCapabilityId,
    "integration_capability_id"
);
canonical_identifier!(
    /// A redirect URI, origin, or endpoint the application declares.
    DeclaredEndpoint,
    "declared_endpoint"
);
canonical_identifier!(
    /// The reason recorded on a lifecycle transition. Every transition records one.
    TransitionReason,
    "transition_reason"
);
canonical_identifier!(
    /// An approval recorded against a reviewed transition.
    ApprovalReference,
    "approval_reference"
);

pub(crate) fn validate_identifier(field: &'static str, value: &str) -> Result<(), TenancyError> {
    if value.is_empty() {
        return Err(TenancyError::InvalidIdentifier {
            field,
            reason: "must not be empty".to_owned(),
        });
    }
    if value.len() > MAX_IDENTIFIER_BYTES {
        return Err(TenancyError::InvalidIdentifier {
            field,
            reason: format!("must be at most {MAX_IDENTIFIER_BYTES} bytes"),
        });
    }
    if !value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(TenancyError::InvalidIdentifier {
            field,
            reason: "must be ASCII alphanumeric with '-', '_' or '.'".to_owned(),
        });
    }
    let is_separator = |byte: u8| matches!(byte, b'-' | b'_' | b'.');
    if value.bytes().next().is_some_and(is_separator)
        || value.bytes().next_back().is_some_and(is_separator)
    {
        return Err(TenancyError::InvalidIdentifier {
            field,
            reason: "must not start or end with a separator".to_owned(),
        });
    }
    Ok(())
}

/// Why a tenant exists.
///
/// A standalone application receives a system-created singleton tenant. Absence of tenant
/// context is never `null`, never an empty value, and never an application identifier standing
/// in for a tenant — so there is no variant here that means "no tenant".
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TenantKind {
    /// Registered as an administrative and isolation namespace in its own right.
    Ordinary,
    /// Created by the system to own exactly one standalone application.
    SystemCreatedSingleton,
}

impl TenantKind {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Ordinary => "ordinary",
            Self::SystemCreatedSingleton => "system-created-singleton",
        }
    }
}

/// The realm an application belongs to.
///
/// Production, staging, development and local applications are distinct records with distinct
/// credentials, endpoints, quotas and data realms. Synthetic data cannot be silently joined to
/// production identities, so the environment is part of the record and never inferred.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Environment {
    Production,
    Staging,
    Development,
    Local,
}

impl Environment {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Production => "production",
            Self::Staging => "staging",
            Self::Development => "development",
            Self::Local => "local",
        }
    }
}

/// The lifecycle state of an application record.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ApplicationLifecycleState {
    /// Registered, not yet reviewed. No production credential exists.
    Proposed,
    /// Under review: operator control, purposes, data flows, endpoints, capabilities,
    /// consequence ceiling, security evidence and conflicts are being validated.
    InReview,
    Active,
    /// Capabilities, throughput, audiences or consequence ceiling narrowed while an
    /// investigation or remediation proceeds.
    Restricted,
    /// New sessions, commands, queries, deliveries and subscription changes are rejected.
    Suspended,
    /// Authority frozen, records exported, credentials and subscriptions revoked, governed
    /// retention started.
    Decommissioning,
    /// Configuration and secrets deleted. A minimal non-reusable identifier and disposition
    /// remain so the identifier can never be reassigned.
    Tombstoned,
}

impl ApplicationLifecycleState {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::InReview => "review",
            Self::Active => "active",
            Self::Restricted => "restricted",
            Self::Suspended => "suspended",
            Self::Decommissioning => "decommissioning",
            Self::Tombstoned => "tombstoned",
        }
    }

    /// Whether the application may serve ordinary product traffic in this state.
    ///
    /// `Restricted` is included: it is narrowed, not stopped. Everything else is closed.
    pub fn serves_ordinary_traffic(self) -> bool {
        matches!(self, Self::Active | Self::Restricted)
    }

    /// Whether this state is terminal. A tombstone is never left.
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Tombstoned)
    }
}

/// The classes a quota is measured in, separately.
///
/// Measuring them together would let bulk export consume the budget that subject-rights work
/// needs, which the contract forbids.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuotaClass {
    Authentication,
    IdentityResolution,
    Mutation,
    Query,
    Derivation,
    BulkExport,
    EventDelivery,
}

impl QuotaClass {
    /// Every class, in canonical order. A profile must declare all of them: an undeclared class
    /// would otherwise read as unlimited.
    pub const ALL: [Self; 7] = [
        Self::Authentication,
        Self::IdentityResolution,
        Self::Mutation,
        Self::Query,
        Self::Derivation,
        Self::BulkExport,
        Self::EventDelivery,
    ];

    pub fn as_token(self) -> &'static str {
        match self {
            Self::Authentication => "authentication",
            Self::IdentityResolution => "identity-resolution",
            Self::Mutation => "mutation",
            Self::Query => "query",
            Self::Derivation => "derivation",
            Self::BulkExport => "bulk-export",
            Self::EventDelivery => "event-delivery",
        }
    }
}

/// How consequential an operation is. Ordered, because an application declares a ceiling.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConsequenceClass {
    Informational,
    Ordinary,
    Consequential,
    Grave,
}

impl ConsequenceClass {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Informational => "informational",
            Self::Ordinary => "ordinary",
            Self::Consequential => "consequential",
            Self::Grave => "grave",
        }
    }
}

/// The roles the registry keeps separate.
///
/// The same legal organization may hold several, but each decision records the one invoked.
/// There is deliberately no "owner" variant: the contract forbids presenting one
/// undifferentiated super-role.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RegistryRole {
    /// Administers registration. Cannot link subjects, admit claims, view passports, or define
    /// constitutional policy.
    TenantApplicationAdministrator,
    CommunityAuthority,
    RecipientRelyingParty,
    Payer,
    ConstitutionalAuthority,
    IntegrationServiceAccount,
}

impl RegistryRole {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::TenantApplicationAdministrator => "tenant-application-administrator",
            Self::CommunityAuthority => "community-authority",
            Self::RecipientRelyingParty => "recipient-relying-party",
            Self::Payer => "payer",
            Self::ConstitutionalAuthority => "constitutional-authority",
            Self::IntegrationServiceAccount => "integration-service-account",
        }
    }

    /// Whether this role may reach subject or evidence data.
    ///
    /// Registry administration may not. A role that combined registry administration with
    /// unrestricted subject or evidence access is a release-blocking failure, so the answer is
    /// a method on the role rather than a policy someone must remember to write.
    pub fn may_reach_subject_data(self) -> bool {
        // No registry role does. Subject and evidence access is granted by the identity and
        // evidence modules against their own contracts; holding a registry role is never a
        // reason to reach either, and a payer's billing agreement least of all.
        false
    }

    /// Whether this role may administer the registry.
    pub fn may_administer_registry(self) -> bool {
        matches!(self, Self::TenantApplicationAdministrator)
    }
}

/// The state of one credential epoch.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CredentialEpochState {
    /// Current. Exactly one epoch of an application is `Active` at a time.
    Active,
    /// Superseded but still accepted inside a declared overlapping rotation window.
    RotatingOut,
    /// Revoked. Never accepted again, and never returned to any other state.
    Revoked,
}

impl CredentialEpochState {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::RotatingOut => "rotating-out",
            Self::Revoked => "revoked",
        }
    }

    /// Whether a credential in this state is accepted for authentication.
    pub fn is_accepted(self) -> bool {
        matches!(self, Self::Active | Self::RotatingOut)
    }
}

/// Every enum here renders as its stable token, so a refusal message and a serialized record
/// name a state the same way.
macro_rules! display_as_token {
    ($($name:ident),+ $(,)?) => {
        $(
            impl fmt::Display for $name {
                fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                    formatter.write_str(self.as_token())
                }
            }
        )+
    };
}

display_as_token!(
    TenantKind,
    Environment,
    ApplicationLifecycleState,
    QuotaClass,
    ConsequenceClass,
    RegistryRole,
    CredentialEpochState,
);

/// A wall-clock instant, in whole seconds since the Unix epoch.
///
/// Supplied by the caller. The registry reads no clock of its own: a library that samples time
/// cannot be replayed, and every transition here has to be reconstructible from its record.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct UnixSeconds(pub u64);

impl fmt::Display for UnixSeconds {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// A monotonically increasing credential epoch number within one application.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct CredentialEpoch(pub u32);

impl fmt::Display for CredentialEpoch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn identifiers_accept_the_canonical_shape_and_refuse_everything_else() {
        assert!(AttemptId::new("attempt-01.a_b").is_ok());
        for invalid in [
            "",
            "-leading",
            "trailing-",
            ".dot",
            "under_score_",
            "has space",
            "has/slash",
            "café",
        ] {
            assert!(AttemptId::new(invalid).is_err(), "{invalid:?}");
        }
        assert!(AttemptId::new("a".repeat(MAX_IDENTIFIER_BYTES)).is_ok());
        assert!(AttemptId::new("a".repeat(MAX_IDENTIFIER_BYTES + 1)).is_err());
    }

    #[test]
    fn an_identifier_refusal_names_its_field() {
        let error = CredentialReference::new("").unwrap_err();
        assert!(
            matches!(error, TenancyError::InvalidIdentifier { field, .. } if field == "credential_reference"),
            "{error:?}"
        );
    }

    #[test]
    fn only_active_and_restricted_serve_ordinary_traffic() {
        for state in [
            ApplicationLifecycleState::Active,
            ApplicationLifecycleState::Restricted,
        ] {
            assert!(state.serves_ordinary_traffic(), "{state:?}");
        }
        for state in [
            ApplicationLifecycleState::Proposed,
            ApplicationLifecycleState::InReview,
            ApplicationLifecycleState::Suspended,
            ApplicationLifecycleState::Decommissioning,
            ApplicationLifecycleState::Tombstoned,
        ] {
            assert!(!state.serves_ordinary_traffic(), "{state:?}");
        }
    }

    #[test]
    fn a_tombstone_is_the_only_terminal_state() {
        assert!(ApplicationLifecycleState::Tombstoned.is_terminal());
        for state in [
            ApplicationLifecycleState::Proposed,
            ApplicationLifecycleState::InReview,
            ApplicationLifecycleState::Active,
            ApplicationLifecycleState::Restricted,
            ApplicationLifecycleState::Suspended,
            ApplicationLifecycleState::Decommissioning,
        ] {
            assert!(!state.is_terminal(), "{state:?}");
        }
    }

    #[test]
    fn no_registry_role_may_reach_subject_data() {
        for role in [
            RegistryRole::TenantApplicationAdministrator,
            RegistryRole::CommunityAuthority,
            RegistryRole::RecipientRelyingParty,
            RegistryRole::Payer,
            RegistryRole::ConstitutionalAuthority,
            RegistryRole::IntegrationServiceAccount,
        ] {
            assert!(!role.may_reach_subject_data(), "{role:?}");
        }
    }

    #[test]
    fn exactly_one_role_administers_the_registry() {
        let administering: Vec<RegistryRole> = [
            RegistryRole::TenantApplicationAdministrator,
            RegistryRole::CommunityAuthority,
            RegistryRole::RecipientRelyingParty,
            RegistryRole::Payer,
            RegistryRole::ConstitutionalAuthority,
            RegistryRole::IntegrationServiceAccount,
        ]
        .into_iter()
        .filter(|role| role.may_administer_registry())
        .collect();
        assert_eq!(
            administering,
            vec![RegistryRole::TenantApplicationAdministrator]
        );
    }

    #[test]
    fn a_revoked_credential_epoch_is_never_accepted() {
        assert!(!CredentialEpochState::Revoked.is_accepted());
        assert!(CredentialEpochState::Active.is_accepted());
        assert!(CredentialEpochState::RotatingOut.is_accepted());
    }

    #[test]
    fn every_quota_class_appears_exactly_once_in_all() {
        let mut seen = QuotaClass::ALL.to_vec();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), QuotaClass::ALL.len());
    }

    #[test]
    fn consequence_classes_order_from_informational_to_grave() {
        assert!(ConsequenceClass::Informational < ConsequenceClass::Ordinary);
        assert!(ConsequenceClass::Ordinary < ConsequenceClass::Consequential);
        assert!(ConsequenceClass::Consequential < ConsequenceClass::Grave);
    }

    #[test]
    fn every_token_is_unique_within_its_enum() {
        let states: Vec<&str> = [
            ApplicationLifecycleState::Proposed,
            ApplicationLifecycleState::InReview,
            ApplicationLifecycleState::Active,
            ApplicationLifecycleState::Restricted,
            ApplicationLifecycleState::Suspended,
            ApplicationLifecycleState::Decommissioning,
            ApplicationLifecycleState::Tombstoned,
        ]
        .iter()
        .map(|state| state.as_token())
        .collect();
        let mut unique = states.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), states.len());
    }
}
