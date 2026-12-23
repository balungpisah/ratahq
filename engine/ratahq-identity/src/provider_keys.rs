//! A provider's published key set (RFC 7517), reduced to the keys a route can pin.
//!
//! Offline: the service fetches the document from the address registered with the route and
//! hands the bytes here. Keys a route cannot pin — another use, another algorithm, another key
//! type, too small, or without a `kid` — are left out, as RFC 7517 §5 asks. What remains must
//! be a valid pinned key set on its own, or the whole document is refused.

use serde::Deserialize;

use crate::{
    error::IdentityError,
    provider_route::{PinnedKey, RouteAlgorithm, validate_keys},
};

/// How long a route's keys stay usable after their last recorded confirmation. That record may
/// be up to [`KEY_SET_CONFIRMATION_SECONDS`] older than the last successful refresh, so a
/// refresh that keeps failing stops sign-in through the route after six to seven days.
pub const KEY_SET_MAX_AGE_SECONDS: u64 = 7 * 24 * 60 * 60;
/// An unchanged key set is recorded again only once its confirmation is at least this old, so
/// a healthy route adds one journal event a day and not one per refresh.
pub const KEY_SET_CONFIRMATION_SECONDS: u64 = 24 * 60 * 60;

/// Where a route's keys are refreshed from, and how long the current ones may be used.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderKeySource {
    /// The provider's key-set address, fixed at registration.
    pub jwks_uri: String,
    pub keys_valid_until: u64,
}

/// A key an administrator dropped from a refreshed route. A refresh never takes it over again,
/// under this id or another; only an administrator setting it again does. Another key under its
/// id is refused too, until an administrator sets one.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct DroppedProviderKey {
    pub kid: String,
    /// SHA-256 of the key itself, without its id.
    pub digest: String,
    /// Whether a refresh also refuses any other key published under this id.
    pub id_refused: bool,
    /// Whether a refresh already skipped it, so that is recorded once and not at every refresh.
    pub skipped: bool,
}

/// What one refresh did to a route.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProviderKeyRefresh {
    /// A different key set, now at this version.
    Changed { key_set_version: u64 },
    /// The same keys, confirmed for longer.
    Confirmed,
    /// The same keys, confirmed recently.
    Unchanged,
    /// Every published key is one an administrator dropped: a failed refresh.
    OnlyDropped,
}

impl ProviderKeyRefresh {
    /// Whether the route's keys or their time limit moved.
    pub(crate) fn changes_route(self) -> bool {
        matches!(self, Self::Changed { .. } | Self::Confirmed)
    }
}

#[derive(Deserialize)]
struct PublishedKeySet {
    keys: Vec<PublishedKey>,
}

/// One published key. Members this profile does not read are ignored; a repeated member
/// refuses the document.
#[derive(Deserialize)]
struct PublishedKey {
    kty: String,
    kid: Option<String>,
    #[serde(rename = "use")]
    usage: Option<String>,
    key_ops: Option<Vec<String>>,
    alg: Option<String>,
    crv: Option<String>,
    x: Option<String>,
    n: Option<String>,
    e: Option<String>,
}

impl PublishedKey {
    fn pinnable(self) -> Option<PinnedKey> {
        let kid = self.kid?;
        let key = match self.kty.as_str() {
            "OKP" => PinnedKey::Okp {
                kid,
                crv: self.crv?,
                x: self.x?,
            },
            "RSA" => PinnedKey::Rsa {
                kid,
                n: self.n?,
                e: self.e?,
            },
            _ => return None,
        };
        let signs = self.usage.is_none_or(|usage| usage == "sig")
            && self
                .key_ops
                .is_none_or(|operations| operations.iter().any(|operation| operation == "verify"));
        let algorithm = self.alg.is_none_or(|alg| {
            alg == key.algorithm().jws_name()
                // RFC 9864 names the same algorithm by its curve.
                || (key.algorithm() == RouteAlgorithm::EdDsa && alg == "Ed25519")
        });
        (signs && algorithm && key.validate().is_ok()).then_some(key)
    }
}

/// The pinnable keys of a published key set, in `kid` order.
pub fn published_keys(document: &[u8]) -> Result<Vec<PinnedKey>, IdentityError> {
    let published: PublishedKeySet =
        serde_json::from_slice(document).map_err(|_| IdentityError::ProviderRouteRefused {
            reason: "the published key set is malformed".to_owned(),
        })?;
    let mut keys: Vec<PinnedKey> = published
        .keys
        .into_iter()
        .filter_map(PublishedKey::pinnable)
        .collect();
    keys.sort_by(|left, right| left.kid().cmp(right.kid()));
    validate_keys(&keys)?;
    Ok(keys)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;
    use serde_json::{Value, json};

    use super::*;
    use crate::provider_verify::test_tokens as tokens;

    fn jwk(key: &PinnedKey, extra: Value) -> Value {
        let mut jwk = serde_json::to_value(key).unwrap();
        for (name, value) in extra.as_object().unwrap() {
            jwk[name] = value.clone();
        }
        jwk
    }

    fn parsed(keys: Vec<Value>) -> Result<Vec<PinnedKey>, IdentityError> {
        published_keys(json!({"keys": keys, "more": 1}).to_string().as_bytes())
    }

    #[test]
    fn usable_keys_are_kept_in_key_id_order_and_others_are_left_out() {
        let (ed, rsa) = (tokens::ed_pinned("b", 7), tokens::rsa_pinned("a"));
        let published = vec![
            jwk(&ed, json!({"use": "sig", "alg": "EdDSA", "x5t": "ignored"})),
            jwk(&rsa, json!({"alg": "RS256", "key_ops": ["verify"]})),
            jwk(&tokens::ed_pinned("c", 8), json!({"use": "enc"})),
            jwk(&tokens::ed_pinned("d", 8), json!({"key_ops": ["encrypt"]})),
            jwk(&tokens::rsa_pinned("e"), json!({"alg": "RS512"})),
            jwk(&tokens::ed_pinned("f", 8), json!({"crv": "X25519"})),
            jwk(&tokens::rsa_pinned("g"), json!({"n": "AQAB"})),
            json!({"kty": "EC", "kid": "h", "crv": "P-256", "x": "AQ", "y": "AQ"}),
            json!({"kty": "OKP", "crv": "Ed25519", "x": "AQ"}),
        ];
        assert_eq!(parsed(published).unwrap(), [rsa, ed]);
    }

    #[test]
    fn a_document_without_one_valid_key_set_is_refused() {
        let key = |kid: &str, seed: u8| jwk(&tokens::ed_pinned(kid, seed), json!({}));
        assert!(parsed(vec![]).is_err());
        assert!(parsed(vec![key("a", 1), key("a", 2)]).is_err());
        assert!(parsed((0..9).map(|n| key(&format!("k{n}"), n)).collect()).is_err());
        for document in [
            "",
            "[]",
            "{}",
            r#"{"keys":[{"kty":"OKP","kid":"a","kid":"b","crv":"Ed25519","x":"AQ"}]}"#,
        ] {
            assert!(published_keys(document.as_bytes()).is_err(), "{document}");
        }
    }
}
