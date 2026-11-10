//! The canonical identifier grammar shared by the domain crates.
//!
//! This crate deliberately depends on `std` only.  It owns the byte-level grammar and its
//! validation result, but it does not own any domain identifier newtype or domain error.  Each
//! caller maps [`IdentifierValidation`] into its own public error vocabulary so constructor,
//! deserialization, and error wording remain domain-specific.
//!
//! Callers rely on the grammar excluding `|`: identity and tenancy file records under
//! `left|right` map keys built from canonical identifiers, and such a key is unambiguous only
//! because no identifier can contain the separator.

/// The maximum UTF-8 byte length of a canonical identifier.
pub const MAX_IDENTIFIER_BYTES: usize = 128;

/// The result of checking one value against the canonical identifier grammar.
///
/// The variants are ordered to document the validation precedence: empty values are checked
/// first, then the byte bound, then the character set, and finally the boundary characters.
/// This is intentionally a value rather than a domain error so identity, tenancy, and the
/// first-party engine can preserve their existing error types and exact wording.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IdentifierValidation {
    /// The value is nonempty, within the byte bound, canonical ASCII, and bounded by
    /// alphanumeric characters.
    Valid,
    /// The value has no bytes.
    Empty,
    /// The value exceeds [`MAX_IDENTIFIER_BYTES`] bytes.
    ExceedsMaximumBytes,
    /// The value contains a byte outside ASCII alphanumeric, `-`, `_`, or `.`.
    NonCanonicalCharacter,
    /// The first or last byte is a separator rather than an ASCII alphanumeric character.
    InvalidBoundary,
}

/// Check one value against the shared canonical identifier grammar.
///
/// Validation is byte-oriented by design: canonical identifiers are ASCII alphanumeric plus
/// `-`, `_`, and `.`, are nonempty, are at most [`MAX_IDENTIFIER_BYTES`] UTF-8 bytes, and start
/// and end with an ASCII alphanumeric byte.  The result preserves the exact failure class while
/// leaving field names and user-facing error wording to each domain crate.
pub fn validate_identifier(value: &str) -> IdentifierValidation {
    let bytes = value.as_bytes();
    if bytes.is_empty() {
        return IdentifierValidation::Empty;
    }
    if bytes.len() > MAX_IDENTIFIER_BYTES {
        return IdentifierValidation::ExceedsMaximumBytes;
    }
    if !bytes
        .iter()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return IdentifierValidation::NonCanonicalCharacter;
    }
    if !bytes[0].is_ascii_alphanumeric() || !bytes[bytes.len() - 1].is_ascii_alphanumeric() {
        return IdentifierValidation::InvalidBoundary;
    }
    IdentifierValidation::Valid
}

/// Convenience predicate for callers that only need to accept or refuse a value.
pub fn is_valid_identifier(value: &str) -> bool {
    matches!(validate_identifier(value), IdentifierValidation::Valid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_reports_the_shared_precedence() {
        assert_eq!(validate_identifier(""), IdentifierValidation::Empty);
        assert_eq!(
            validate_identifier(&"x".repeat(MAX_IDENTIFIER_BYTES + 1)),
            IdentifierValidation::ExceedsMaximumBytes
        );
        assert_eq!(
            validate_identifier("a/b"),
            IdentifierValidation::NonCanonicalCharacter
        );
        assert_eq!(
            validate_identifier("-a"),
            IdentifierValidation::InvalidBoundary
        );
        assert_eq!(validate_identifier("a-b_c.d9"), IdentifierValidation::Valid);
    }

    #[test]
    fn the_map_key_separator_is_never_part_of_an_identifier() {
        for value in ["a|b", "|", "a|", "|a", "tenant|app", "a||b"] {
            assert_eq!(
                validate_identifier(value),
                IdentifierValidation::NonCanonicalCharacter,
                "{value}"
            );
        }
        // So `left|right` splits back into exactly the two identifiers it joined.
        let (left, right) = ("tenant-1.a_b", "app-2");
        let key = format!("{left}|{right}");
        assert_eq!(key.split('|').collect::<Vec<_>>(), [left, right]);
        assert!(is_valid_identifier(left) && is_valid_identifier(right));
    }

    #[test]
    fn bound_is_measured_in_bytes() {
        assert_eq!(
            validate_identifier(&"a".repeat(MAX_IDENTIFIER_BYTES)),
            IdentifierValidation::Valid
        );
        assert_eq!(
            validate_identifier(&"a".repeat(MAX_IDENTIFIER_BYTES + 1)),
            IdentifierValidation::ExceedsMaximumBytes
        );
        assert_eq!(
            validate_identifier("é"),
            IdentifierValidation::NonCanonicalCharacter
        );
    }
}
