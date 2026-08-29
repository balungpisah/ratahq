//! Canonical Level-A domain vocabulary.
//!
//! Identifiers are validated once at the boundary and are canonical thereafter: nonempty,
//! at most 128 bytes, ASCII alphanumeric plus `-`, `_`, `.`, never starting or ending with
//! a separator. Ordering everywhere is `BTreeMap`/`BTreeSet` lexicographic so every derived
//! structure is deterministic.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::EngineError;

pub const MAX_IDENTIFIER_BYTES: usize = 128;

macro_rules! canonical_identifier {
    ($(#[$doc:meta])* $name:ident, $field:literal) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, EngineError> {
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
    /// One canonical human or acting subject inside the operator's population.
    SubjectId,
    "subject_id"
);
canonical_identifier!(
    /// The operator-scoped principal that administratively controls a subject.
    ControllerId,
    "controller_id"
);
canonical_identifier!(
    /// The operator's own principal namespace root, scoping every derived budget key.
    OperatorPrincipal,
    "operator_principal"
);

/// The decided control dispositions. `UnknownOrUnavailable` exists so refusals can name
/// what was missing; it never flows into a computation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "state", rename_all = "kebab-case")]
pub enum ControlDisposition {
    /// The controller holds exactly one subject in the requested population.
    KnownIndependent,
    /// The controller holds two or more subjects; all of them share one governed budget.
    KnownCommonControl { control_group: String },
    /// The roster has no entry for this subject. The run that produced this refuses.
    UnknownOrUnavailable { reason_class: String },
}

/// A subject's derived budget coordinates. The influence principal is always the
/// subject's own; only the budget key is shared under common control.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectControl {
    pub subject: SubjectId,
    pub disposition: ControlDisposition,
    pub influence_principal: String,
    pub budget_key: String,
    pub budget_class: BudgetClass,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BudgetClass {
    Human,
    CommonControl,
}

/// The subject's own influence principal: `principal:<subject>`.
pub fn influence_principal(subject: &SubjectId) -> String {
    format!("principal:{subject}")
}

/// The shared governed budget key for one controller's group:
/// `control-group:<operator>:<controller>`.
pub fn common_control_budget_key(
    operator: &OperatorPrincipal,
    controller: &ControllerId,
) -> String {
    format!("control-group:{operator}:{controller}")
}

fn validate_identifier(field: &'static str, value: &str) -> Result<(), EngineError> {
    let refuse = |reason: &str| {
        Err(EngineError::InvalidIdentifier {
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
    fn canonical_identifiers_validate_at_the_boundary() {
        assert!(SubjectId::new("alice-01").is_ok());
        for invalid in ["", "-alice", "alice-", "al ice", "a/b", &"x".repeat(129)] {
            assert!(SubjectId::new(invalid.to_owned()).is_err(), "{invalid:?}");
        }
        let parsed: SubjectId = serde_json::from_str("\"alice\"").unwrap();
        assert_eq!(parsed.as_str(), "alice");
        assert!(serde_json::from_str::<SubjectId>("\"-bad\"").is_err());
    }

    #[test]
    fn budget_coordinates_are_exact_formats() {
        let subject = SubjectId::new("alice").unwrap();
        let operator = OperatorPrincipal::new("operator-principal").unwrap();
        let controller = ControllerId::new("adversary").unwrap();
        assert_eq!(influence_principal(&subject), "principal:alice");
        assert_eq!(
            common_control_budget_key(&operator, &controller),
            "control-group:operator-principal:adversary"
        );
    }
}
