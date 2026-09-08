//! Canonical digests.
//!
//! Everything digested here is built from `BTreeMap`/`BTreeSet`, so `serde_json`'s output is
//! byte-stable for equal content and the digest is a content address rather than a hash of
//! an incidental iteration order.

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::error::AuthzError;

/// Digest of arbitrary bytes, in the engine's `sha256:<hex>` shape.
pub fn digest_of(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("sha256:{:x}", hasher.finalize())
}

/// Digest of a serializable value's canonical JSON bytes.
pub fn digest_of_value<T: Serialize>(value: &T) -> Result<String, AuthzError> {
    let bytes = serde_json::to_vec(value).map_err(|error| AuthzError::Serialization {
        reason: error.to_string(),
    })?;
    Ok(digest_of(&bytes))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn empty_bytes_match_the_sha256_known_vector() {
        assert_eq!(
            digest_of(b""),
            "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn digest_has_the_engine_shape_and_is_hex() {
        let digest = digest_of(b"rule-x");
        assert!(digest.starts_with("sha256:"), "unexpected shape: {digest}");
        let hex = digest.strip_prefix("sha256:").unwrap();
        assert_eq!(hex.len(), 64);
        assert!(hex.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }

    #[test]
    fn distinct_inputs_have_distinct_digests() {
        assert_ne!(digest_of(b"permit"), digest_of(b"deny"));
    }

    #[test]
    fn map_key_insertion_order_does_not_change_the_digest() {
        let mut forward = BTreeMap::new();
        forward.insert("a", 1_u32);
        forward.insert("b", 2_u32);
        let mut backward = BTreeMap::new();
        backward.insert("b", 2_u32);
        backward.insert("a", 1_u32);
        assert_eq!(
            digest_of_value(&forward).unwrap(),
            digest_of_value(&backward).unwrap()
        );
    }

    #[test]
    fn value_digest_matches_the_digest_of_its_canonical_json_bytes() {
        let value = serde_json::json!({"rules": ["rule-a"], "version": 3_u64});
        let bytes = serde_json::to_vec(&value).unwrap();
        assert_eq!(digest_of_value(&value).unwrap(), digest_of(&bytes));
    }
}
