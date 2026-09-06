//! Canonical authorization vocabulary.
//!
//! Identifiers follow the engine's boundary rule exactly: validated once, canonical
//! thereafter — nonempty, at most 128 bytes, ASCII alphanumeric plus `-`, `_`, `.`, never
//! starting or ending with a separator. Every collection in this crate is a
//! `BTreeMap`/`BTreeSet`, so evaluation order, digests, and event order are deterministic.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::AuthzError;

pub const MAX_IDENTIFIER_BYTES: usize = 128;

macro_rules! canonical_identifier {
    ($(#[$doc:meta])* $name:ident, $field:literal) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, AuthzError> {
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
    /// The authenticated principal a decision is about. An actor is a human subject, a
    /// workload, or an administrator; the crate does not distinguish them, because the
    /// authority to act comes from policy, never from the actor's kind.
    ActorId,
    "actor_id"
);
canonical_identifier!(
    /// The registry-owned tenant that owns an application. Never null, never invented by an
    /// enforcement point: it is supplied by the policy information point.
    TenantId,
    "tenant_id"
);
canonical_identifier!(
    /// One application inside exactly one tenant. Policy sets are scoped per application.
    ApplicationId,
    "application_id"
);
canonical_identifier!(
    /// The canonical type of the thing being acted on (`evidence-receipt`, `snapshot`, ...).
    ResourceClass,
    "resource_class"
);
canonical_identifier!(
    /// One instance inside a resource class.
    ResourceInstance,
    "resource_instance"
);
canonical_identifier!(
    /// The protected operation being attempted.
    ActionId,
    "action_id"
);
canonical_identifier!(
    /// A *governed* purpose identifier. Purpose is load-bearing here: a permission is issued
    /// for one purpose and is not transferable to another. Free text does not authorize use,
    /// which is why this is a registered identifier and not a caller-supplied string.
    PurposeId,
    "purpose_id"
);
canonical_identifier!(
    /// The name of a policy set, stable across its versions.
    PolicySetId,
    "policy_set_id"
);
canonical_identifier!(
    /// One rule inside one policy set version. Decisions name it in their trace.
    RuleId,
    "rule_id"
);
canonical_identifier!(
    /// One delegation grant.
    DelegationId,
    "delegation_id"
);
canonical_identifier!(
    /// An obligation the enforcement point must discharge before the permitted effect is
    /// externally visible. This crate names obligations; it does not enforce them, because
    /// it is not the enforcement point. See the crate documentation's limitations.
    ObligationId,
    "obligation_id"
);

/// How certain the identity system is that this actor denotes what it claims to denote.
///
/// The vocabulary is taken verbatim from the repository's identity contracts
/// (`knowledge/architecture/identity-context-and-external-account-binding.md` and
/// `knowledge/architecture/authoritative-state-and-lifecycle.md`), where the complete person
/// continuity-root dispositions are `provisional`, `canonical`, `superseded`, `refused`, and
/// `retired`, and unresolved uniqueness produces `suspected-duplicate` or `contested`.
///
/// Only [`IdentityCertainty::Canonical`] may reach a protected action. Every other state is
/// an open question about who the actor is, and an open question is not a permit.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum IdentityCertainty {
    /// The continuity root is established. This is the only state that can act.
    Canonical,
    /// Created through an authorized branch, but activation, proof, or review is incomplete.
    Provisional,
    /// Current evidence indicates a possible existing person; uniqueness is unresolved.
    SuspectedDuplicate,
    /// The record's identity is under adjudication.
    Contested,
    /// A merge moved this record's authority to a continuing canonical record.
    Superseded,
    /// The record was refused at creation.
    Refused,
    /// The record is no longer current.
    Retired,
}

impl IdentityCertainty {
    /// Deny by default: the answer is `true` for exactly one state, and adding a state to
    /// the enum therefore adds a denying state, never a permitting one.
    pub fn may_act(self) -> bool {
        matches!(self, IdentityCertainty::Canonical)
    }
}

macro_rules! canonical_counter {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(
            Clone, Copy, Debug, Default, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd,
            Serialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub u64);

        impl $name {
            pub fn value(self) -> u64 {
                self.0
            }

            /// The next position, or `None` when the counter has no next position because it
            /// would have to wrap onto a position already decided against. Advancing is
            /// fail-closed: a caller that cannot advance must invalidate rather than serve,
            /// never silently freeze onto a value it can no longer prove has moved.
            pub fn checked_next(self) -> Option<Self> {
                self.0.checked_add(1).map(Self)
            }

            /// True once the counter has reached its last representable position and can no
            /// longer advance. A freshness axis at this position can never again record a
            /// change, so any cache entry taken at it must be recomputed rather than served.
            pub fn is_saturated(self) -> bool {
                self.0 == u64::MAX
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(formatter, "{}", self.0)
            }
        }
    };
}

canonical_counter!(
    /// The version of an activated policy set. Strictly increasing per application; every
    /// decision names the exact version it was decided under.
    PolicyVersion
);
canonical_counter!(
    /// The revocation position of the delegation ledger. It advances on every revocation, so
    /// a cached decision taken before a revocation is detectably stale.
    RevocationEpoch
);
canonical_counter!(
    /// The delegation-authority generation. It advances on every grant and every revocation,
    /// so a cached denial taken before a later grant is detectably stale. Restore installs the
    /// persisted generation rather than inventing a new one: the snapshot already accounts for
    /// those mutations, and the process-local cache starts empty.
    DelegationAuthorityGeneration
);
canonical_counter!(
    /// The position of the surrounding request context (session, root, and lifecycle facts
    /// the policy information point owns). A request that does not name the current epoch is
    /// deciding against facts this crate cannot vouch for, and denies.
    ContextEpoch
);

fn validate_identifier(field: &'static str, value: &str) -> Result<(), AuthzError> {
    let refuse = |reason: &str| {
        Err(AuthzError::InvalidIdentifier {
            field,
            reason: reason.to_owned(),
        })
    };
    let bytes = value.as_bytes();
    if bytes.is_empty() {
        return refuse("must be nonempty");
    }
    if bytes.len() > MAX_IDENTIFIER_BYTES {
        return refuse("exceeds 128 bytes");
    }
    if !bytes
        .iter()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return refuse("contains a non-canonical character");
    }
    if !bytes[0].is_ascii_alphanumeric() || !bytes[bytes.len() - 1].is_ascii_alphanumeric() {
        return refuse("must start and end with an alphanumeric character");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn authorization_identifiers_validate_at_the_boundary() {
        assert!(ActorId::new("operator-01").is_ok());
        for invalid in ["", "-actor", "actor-", "ac tor", "a/b", &"x".repeat(129)] {
            assert!(ActorId::new(invalid.to_owned()).is_err(), "{invalid:?}");
        }
        let parsed: PurposeId = serde_json::from_str("\"trust-review\"").unwrap();
        assert_eq!(parsed.as_str(), "trust-review");
        assert!(serde_json::from_str::<PurposeId>("\"-bad\"").is_err());
    }

    #[test]
    fn only_canonical_identity_may_act() {
        assert!(IdentityCertainty::Canonical.may_act());
        for uncertain in [
            IdentityCertainty::Provisional,
            IdentityCertainty::SuspectedDuplicate,
            IdentityCertainty::Contested,
            IdentityCertainty::Superseded,
            IdentityCertainty::Refused,
            IdentityCertainty::Retired,
        ] {
            assert!(!uncertain.may_act(), "{uncertain:?}");
        }
    }
}
