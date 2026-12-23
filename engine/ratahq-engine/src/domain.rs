//! Canonical Level-A domain vocabulary.
//!
//! Identifiers are validated once at the boundary and are canonical thereafter: nonempty,
//! at most 128 bytes, ASCII alphanumeric plus `-`, `_`, `.`, never starting or ending with
//! a separator. Ordering everywhere is `BTreeMap`/`BTreeSet` lexicographic so every derived
//! structure is deterministic.

use ratahq_identifiers::{
    IdentifierValidation, validate_identifier as validate_canonical_identifier,
};

use crate::error::EngineError;

pub const MAX_IDENTIFIER_BYTES: usize = ratahq_identifiers::MAX_IDENTIFIER_BYTES;

/// Every engine identifier type is declared through this one macro, so all of them share the
/// grammar above and differ only in the field name a refusal reports.
macro_rules! canonical_identifier {
    ($(#[$doc:meta])* $name:ident, $field:literal) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, $crate::error::EngineError> {
                let value = value.into();
                $crate::domain::validate_identifier($field, &value)?;
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(
                deserializer: D,
            ) -> Result<Self, D::Error> {
                let value = <String as serde::Deserialize>::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}
pub(crate) use canonical_identifier;

canonical_identifier!(
    /// One canonical human or acting subject inside the operator's population.
    SubjectId,
    "subject_id"
);
canonical_identifier!(
    /// The operator's own principal.
    OperatorPrincipal,
    "operator_principal"
);

pub(crate) fn validate_identifier(field: &'static str, value: &str) -> Result<(), EngineError> {
    let reason = match validate_canonical_identifier(value) {
        IdentifierValidation::Valid => return Ok(()),
        IdentifierValidation::Empty => "must be nonempty".to_owned(),
        IdentifierValidation::ExceedsMaximumBytes => {
            format!("exceeds {MAX_IDENTIFIER_BYTES} bytes")
        }
        IdentifierValidation::NonCanonicalCharacter => {
            "contains a non-canonical character".to_owned()
        }
        IdentifierValidation::InvalidBoundary => {
            "must start and end with an alphanumeric character".to_owned()
        }
    };
    Err(EngineError::InvalidIdentifier { field, reason })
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
}
