//! Compact JSON encoding for opaque byte fields inside sealed state.
//!
//! `serde_json` renders a `Vec<u8>` as an array of integers, roughly three times the byte
//! length. Sealed service state nests such fields twice (record bytes inside the client
//! authority, the client authority inside the sealed composite), which made every commit hash,
//! sign and write about eleven times the payload it carried. These helpers keep the bytes
//! opaque and exact while encoding them as standard base64 strings.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ratahq_state::{CowMap, Depth};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub(crate) mod bytes {
    use super::*;

    pub(crate) fn serialize<S: Serializer>(
        value: &impl AsRef<[u8]>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&base64::display::Base64Display::new(
            value.as_ref(),
            &STANDARD,
        ))
    }

    pub(crate) fn deserialize_into<'de, D: Deserializer<'de>, B: From<Vec<u8>>>(
        deserializer: D,
    ) -> Result<B, D::Error> {
        deserialize(deserializer).map(B::from)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        STANDARD
            .decode(text.as_bytes())
            .map_err(|error| D::Error::custom(format!("sealed bytes are not base64: {error}")))
    }
}

/// A map of opaque byte values, in key order, each as [`bytes`] encodes it.
pub(crate) mod byte_map {
    use super::*;

    pub(crate) fn serialize<S: Serializer>(
        value: &CowMap<String, Vec<u8>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        struct Bytes<'a>(&'a [u8]);
        impl Serialize for Bytes<'_> {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                bytes::serialize(&self.0, serializer)
            }
        }
        serializer.collect_map(
            value
                .sorted_iter()
                .map(|(key, value)| (key, Bytes(value.as_slice()))),
        )
    }

    #[cfg(test)]
    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<CowMap<String, Vec<u8>>, D::Error> {
        deserialize_with_depth(deserializer, Depth::One)
    }

    /// Refuses a duplicate key and a value that is not base64. The map is a base: it holds no
    /// touched keys.
    pub(crate) fn deserialize_with_depth<'de, D: Deserializer<'de>>(
        deserializer: D,
        depth: Depth,
    ) -> Result<CowMap<String, Vec<u8>>, D::Error> {
        let encoded: CowMap<String, String> = CowMap::deserialize_with_depth(deserializer, depth)?;
        let mut decoded = CowMap::with_depth(depth);
        // In key order: the refusal names the first undecodable key.
        for (key, text) in encoded.sorted_iter() {
            let bytes = STANDARD.decode(text.as_bytes()).map_err(|error| {
                D::Error::custom(format!("sealed bytes for {key} are not base64: {error}"))
            })?;
            decoded.insert(key.clone(), bytes);
        }
        decoded.take_dirty();
        Ok(decoded)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
    struct Carrier {
        #[serde(with = "bytes")]
        one: Vec<u8>,
        #[serde(with = "byte_map")]
        many: CowMap<String, Vec<u8>>,
    }

    #[test]
    fn bytes_round_trip_exactly_and_shrink_the_wire() {
        let payload: Vec<u8> = (0..=255).collect();
        let mut many = CowMap::new();
        many.insert("k".to_owned(), payload.clone());
        many.insert("empty".to_owned(), vec![]);
        let carrier = Carrier {
            one: payload.clone(),
            many,
        };
        let encoded = serde_json::to_vec(&carrier).unwrap();
        assert_eq!(
            serde_json::from_slice::<Carrier>(&encoded).unwrap(),
            carrier
        );
        // Two copies of 256 bytes as integer arrays would exceed 1.8 KiB; base64 stays under 1 KiB.
        assert!(encoded.len() < 1024, "{}", encoded.len());
    }

    #[test]
    fn malformed_base64_is_refused_not_coerced() {
        assert!(serde_json::from_str::<Carrier>(r#"{"one":"not*base64","many":{}}"#).is_err());
        assert!(serde_json::from_str::<Carrier>(r#"{"one":"","many":{"k":[1,2]}}"#).is_err());
    }
}
