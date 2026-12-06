//! The single owner of RataHQ's canonical byte rules.
//!
//! Signatures and digests made by one crate are verified or compared by another, so the bytes
//! they cover must be produced by one implementation. Copies drift; a drifted copy breaks every
//! signature and digest already at rest. Each rule below is pinned by tests against
//! hand-computed vectors, and changing any output is a format change, not a refactor.
//!
//! 1. **Length-prefixed fields.** Each field is written as its byte length (`u64`, big-endian)
//!    followed by its bytes. The encoding is injective for arbitrary field contents, so no
//!    separator byte has to be forbidden inside a field. A **domain-separated signing message**
//!    is the same encoding with the domain string as the first field, so a signature made for
//!    one message kind cannot verify as another.
//! 2. **Strict lowercase hex.** Two lowercase digits per byte, no prefix, no separators.
//!    Decoding refuses uppercase, odd length, a wrong fixed length and any other character, so
//!    one byte string has exactly one accepted spelling.
//! 3. **SHA-256 digest strings.** `sha256:` followed by the 64-digit lowercase hex of the
//!    SHA-256 of the bytes.
//!
//! Errors are this crate's own [`CanonicalError`]; each adopting crate maps it into its own
//! error type.

use std::fmt;

use sha2::{Digest, Sha256};

/// The prefix of every digest string.
pub const SHA256_PREFIX: &str = "sha256:";
/// Length of a digest string: the prefix plus 64 hex digits.
pub const SHA256_DIGEST_STRING_LEN: usize = SHA256_PREFIX.len() + 2 * 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CanonicalError {
    /// The hex text has an odd length, or not the length a fixed-size value requires.
    HexLength { found: usize },
    /// The byte at `position` is not a lowercase hex digit.
    HexDigit { position: usize },
    /// A digest string does not start with `sha256:`.
    DigestPrefix,
}

impl fmt::Display for CanonicalError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HexLength { found } => {
                write!(formatter, "hex text of length {found} has the wrong length")
            }
            Self::HexDigit { position } => {
                write!(formatter, "byte {position} is not a lowercase hex digit")
            }
            Self::DigestPrefix => write!(formatter, "digest does not start with {SHA256_PREFIX}"),
        }
    }
}

impl std::error::Error for CanonicalError {}

/// Rule 1: every field as `u64` big-endian byte length followed by its bytes.
pub fn length_prefixed<I, F>(fields: I) -> Vec<u8>
where
    I: IntoIterator<Item = F>,
    F: AsRef<[u8]>,
{
    let mut message = Vec::new();
    for field in fields {
        let field = field.as_ref();
        message.extend_from_slice(&(field.len() as u64).to_be_bytes());
        message.extend_from_slice(field);
    }
    message
}

/// Rule 1 with domain separation: the domain is the first length-prefixed field.
pub fn signing_message<I, F>(domain: &str, fields: I) -> Vec<u8>
where
    I: IntoIterator<Item = F>,
    F: AsRef<[u8]>,
{
    let mut message = length_prefixed([domain]);
    for field in fields {
        let field = field.as_ref();
        message.extend_from_slice(&(field.len() as u64).to_be_bytes());
        message.extend_from_slice(field);
    }
    message
}

/// Rule 2: lowercase hex, two digits per byte.
pub fn encode_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

/// Rule 2: decode hex of any even length.
pub fn decode_hex(text: &str) -> Result<Vec<u8>, CanonicalError> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err(CanonicalError::HexLength { found: bytes.len() });
    }
    let mut out = vec![0_u8; bytes.len() / 2];
    decode_into(bytes, &mut out)?;
    Ok(out)
}

/// Rule 2: decode exactly `N` bytes from exactly `2 * N` hex digits.
pub fn decode_hex_fixed<const N: usize>(text: &str) -> Result<[u8; N], CanonicalError> {
    let bytes = text.as_bytes();
    if bytes.len() != 2 * N {
        return Err(CanonicalError::HexLength { found: bytes.len() });
    }
    let mut out = [0_u8; N];
    decode_into(bytes, &mut out)?;
    Ok(out)
}

fn decode_into(text: &[u8], out: &mut [u8]) -> Result<(), CanonicalError> {
    let (chunks, _) = text.as_chunks::<2>();
    for (index, (slot, pair)) in out.iter_mut().zip(chunks).enumerate() {
        let high = nibble(pair[0]).ok_or(CanonicalError::HexDigit {
            position: 2 * index,
        })?;
        let low = nibble(pair[1]).ok_or(CanonicalError::HexDigit {
            position: 2 * index + 1,
        })?;
        *slot = (high << 4) | low;
    }
    Ok(())
}

fn nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

/// The raw SHA-256 of the bytes.
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// The 64-digit lowercase hex SHA-256 of the bytes, without the `sha256:` prefix.
pub fn sha256_hex(bytes: &[u8]) -> String {
    encode_hex(&sha256(bytes))
}

/// Rule 3: `sha256:<64 lowercase hex>` of the bytes.
pub fn sha256_digest(bytes: &[u8]) -> String {
    let mut digest = String::with_capacity(SHA256_DIGEST_STRING_LEN);
    digest.push_str(SHA256_PREFIX);
    digest.push_str(&sha256_hex(bytes));
    digest
}

/// Rule 3: decode a digest string back to its 32 bytes, refusing every other spelling.
pub fn parse_sha256_digest(text: &str) -> Result<[u8; 32], CanonicalError> {
    let hex = text
        .strip_prefix(SHA256_PREFIX)
        .ok_or(CanonicalError::DigestPrefix)?;
    decode_hex_fixed::<32>(hex)
}

/// Rule 3: whether the text has the exact digest-string shape.
pub fn is_sha256_digest(text: &str) -> bool {
    parse_sha256_digest(text).is_ok()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// The 6-line copy that `ratahq-service::state_binding`, `ratahq-identity::snapshot` and
    /// `ratahq-tenancy::snapshot` each carry, reproduced verbatim as the reference adopters
    /// must keep matching.
    fn reference_canonical_message<'a>(
        domain: &'a str,
        fields: impl IntoIterator<Item = &'a str>,
    ) -> Vec<u8> {
        let mut message = Vec::new();
        for field in std::iter::once(domain).chain(fields) {
            message.extend_from_slice(&(field.len() as u64).to_be_bytes());
            message.extend_from_slice(field.as_bytes());
        }
        message
    }

    #[test]
    fn signing_message_has_the_exact_hand_computed_layout() {
        let message = signing_message("dom", ["ab", ""]);
        let mut expected = Vec::new();
        expected.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 3]);
        expected.extend_from_slice(b"dom");
        expected.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 2]);
        expected.extend_from_slice(b"ab");
        expected.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(message, expected);
        assert_eq!(signing_message("dom", Vec::<&str>::new()), {
            let mut only_domain = vec![0, 0, 0, 0, 0, 0, 0, 3];
            only_domain.extend_from_slice(b"dom");
            only_domain
        });
    }

    #[test]
    fn signing_message_matches_the_copies_it_replaces() {
        let digest = sha256_digest(b"snapshot");
        let hex = encode_hex(b"snapshot");
        for (domain, fields) in [
            (
                "ratahq:identity-register-snapshot:v1",
                vec![digest.as_str(), hex.as_str()],
            ),
            ("ratahq:tenancy-registry-snapshot:v1", vec![""]),
            ("", vec!["a", "", "multi\0byte\u{e9}"]),
            ("ratahq:service-state:v1", Vec::new()),
        ] {
            assert_eq!(
                signing_message(domain, fields.iter()),
                reference_canonical_message(domain, fields.iter().copied()),
                "{domain:?}"
            );
        }
    }

    #[test]
    fn length_prefixing_is_injective_where_separators_would_not_be() {
        assert_ne!(length_prefixed(["ab", "c"]), length_prefixed(["a", "bc"]));
        assert_eq!(
            length_prefixed([[0xff_u8].as_slice()]),
            vec![0, 0, 0, 0, 0, 0, 0, 1, 0xff]
        );
        let mut domained = length_prefixed(["dom"]);
        domained.extend(length_prefixed(["x", "y"]));
        assert_eq!(signing_message("dom", ["x", "y"]), domained);
    }

    #[test]
    fn hex_encodes_lowercase_and_decodes_strictly() {
        assert_eq!(encode_hex(&[0x00, 0x0f, 0xa0, 0xff]), "000fa0ff");
        assert_eq!(encode_hex(&[]), "");
        assert_eq!(
            decode_hex("000fa0ff").unwrap(),
            vec![0x00, 0x0f, 0xa0, 0xff]
        );
        assert_eq!(decode_hex("").unwrap(), Vec::<u8>::new());
        assert_eq!(decode_hex("0"), Err(CanonicalError::HexLength { found: 1 }));
        assert_eq!(
            decode_hex("0A"),
            Err(CanonicalError::HexDigit { position: 1 })
        );
        for invalid in ["0g", "+0", " 0", "0x", "\u{e9}"] {
            assert!(decode_hex(invalid).is_err(), "{invalid:?}");
        }
        assert_eq!(decode_hex_fixed::<2>("00ff"), Ok([0x00, 0xff]));
        assert_eq!(
            decode_hex_fixed::<2>("00f"),
            Err(CanonicalError::HexLength { found: 3 })
        );
        assert_eq!(
            decode_hex_fixed::<2>("00ff00"),
            Err(CanonicalError::HexLength { found: 6 })
        );
        assert_eq!(
            decode_hex_fixed::<2>("00FF"),
            Err(CanonicalError::HexDigit { position: 2 })
        );
        let every_byte: Vec<u8> = (0..=255).collect();
        assert_eq!(decode_hex(&encode_hex(&every_byte)).unwrap(), every_byte);
    }

    #[test]
    fn digest_strings_are_pinned_to_known_vectors() {
        assert_eq!(
            sha256_digest(b"abc"),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(sha256_digest(b"abc").len(), SHA256_DIGEST_STRING_LEN);
        assert_eq!(
            parse_sha256_digest(&sha256_digest(b"abc")).unwrap(),
            sha256(b"abc")
        );
        for text in [b"".as_slice(), b"abc", b"\0\xff"] {
            assert_eq!(
                sha256_digest(text),
                format!("sha256:{:x}", Sha256::digest(text))
            );
        }
    }

    #[test]
    fn digest_shape_refuses_every_other_spelling() {
        let valid = sha256_digest(b"abc");
        assert!(is_sha256_digest(&valid));
        let hex = &valid[SHA256_PREFIX.len()..];
        for invalid in [
            hex.to_owned(),
            format!("SHA256:{hex}"),
            format!("sha256:{}", hex.to_uppercase()),
            format!("sha256:{}", &hex[1..]),
            format!("{valid}0"),
            format!("sha256: {}", &hex[1..]),
            "sha256:".to_owned(),
        ] {
            assert!(!is_sha256_digest(&invalid), "{invalid:?}");
        }
        assert_eq!(parse_sha256_digest(hex), Err(CanonicalError::DigestPrefix));
    }
}
