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
