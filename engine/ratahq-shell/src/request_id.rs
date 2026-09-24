//! Process-minted request identity for correlation.
//!
//! One id is minted in outer `observe` middleware and stored on the request.
//! Handlers, fallbacks, middleware refusals, response headers, and logs read
//! that value. Caller-supplied `x-request-id` is never admitted.

use std::{
    convert::Infallible,
    sync::Arc,
    sync::atomic::{AtomicU64, Ordering},
};

use axum::{extract::FromRequestParts, http::request::Parts};
use sha2::{Digest, Sha256};

/// Distinguishes fallback identifiers; used only if the operating-system CSPRNG is unavailable.
static SEQUENCE: AtomicU64 = AtomicU64::new(1);

/// Correlation id for one HTTP request. Cheap to clone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestId(Arc<str>);

impl RequestId {
    /// Stable placeholder used only when observe did not install an id.
    /// Production traffic always has a minted id; this path must not mint,
    /// so a forgotten insert cannot hide behind a second sequence value.
    pub(crate) const UNASSIGNED: &'static str = "rqh-unassigned";

    pub(crate) fn minted(raw: impl Into<Arc<str>>) -> Self {
        Self(raw.into())
    }

    /// A random 64-bit correlation identifier, as in `ratahq-api`'s `next_request_id`: random
    /// rather than sequential so an unauthenticated caller cannot read the process's traffic
    /// volume from it (the demo surface answers the internet). The counter is only a fallback
    /// when the OS CSPRNG is unavailable, hashed with the clock so the value carries no
    /// visible sequence.
    pub(crate) fn mint() -> Self {
        let value = match getrandom::u64() {
            Ok(value) => value,
            Err(_) => {
                let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |elapsed| elapsed.as_nanos());
                let digest = Sha256::new()
                    .chain_update(b"ratahq-shell-request-id-fallback-v1")
                    .chain_update(sequence.to_be_bytes())
                    .chain_update(nanos.to_be_bytes())
                    .finalize();
                u64::from_be_bytes(digest[..8].try_into().unwrap_or_default())
            }
        };
        Self::minted(format!("rqh-{value:016x}"))
    }

    pub(crate) fn unassigned() -> Self {
        Self(Arc::from(Self::UNASSIGNED))
    }

    pub(crate) fn from_extensions(extensions: &axum::http::Extensions) -> Self {
        extensions
            .get::<Self>()
            .cloned()
            .unwrap_or_else(Self::unassigned)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    #[cfg(test)]
    pub(crate) fn is_minted_format(value: &str) -> bool {
        let Some(rest) = value.strip_prefix("rqh-") else {
            return false;
        };
        rest.len() == 16
            && rest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }
}

impl<S> FromRequestParts<S> for RequestId
where
    S: Send + Sync,
{
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        if let Some(id) = parts.extensions.get::<Self>() {
            return Ok(id.clone());
        }
        let id = Self::unassigned();
        parts.extensions.insert(id.clone());
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use axum::http::Extensions;

    #[test]
    fn remediation_sec_13_missing_extension_is_stable_unassigned() {
        let empty = Extensions::new();
        let id = RequestId::from_extensions(&empty);
        assert_eq!(id.as_str(), RequestId::UNASSIGNED);
        assert!(!RequestId::is_minted_format(id.as_str()));
        let again = RequestId::from_extensions(&empty);
        assert_eq!(again, id, "fallback must not mint a fresh sequence id");
    }

    #[test]
    fn remediation_sec_13_extension_id_is_reused() {
        let mut extensions = Extensions::new();
        let minted = RequestId::minted("rqh-00000000000000ab");
        extensions.insert(minted.clone());
        assert_eq!(RequestId::from_extensions(&extensions), minted);
        assert!(RequestId::is_minted_format(minted.as_str()));
    }

    #[test]
    fn remediation_sec_13_mint_is_unique_and_formatted() {
        let a = RequestId::mint();
        let b = RequestId::mint();
        assert!(RequestId::is_minted_format(a.as_str()));
        assert!(RequestId::is_minted_format(b.as_str()));
        assert_ne!(a, b);
    }

    #[test]
    fn remediation_sec_13_minted_format_rejects_caller_shapes() {
        assert!(RequestId::is_minted_format("rqh-0000000000000001"));
        assert!(RequestId::is_minted_format("rqh-deadbeefdeadbeef"));
        assert!(!RequestId::is_minted_format("rqh-DEADBEEFDEADBEEF"));
        assert!(!RequestId::is_minted_format("rqh-unassigned"));
        assert!(!RequestId::is_minted_format("rqh-1"));
        assert!(!RequestId::is_minted_format("attacker-supplied"));
        assert!(!RequestId::is_minted_format(""));
    }
}
