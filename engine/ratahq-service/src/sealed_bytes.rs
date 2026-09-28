//! Compact JSON encoding for opaque byte fields inside sealed state.
//!
//! `serde_json` renders a `Vec<u8>` as an array of integers, roughly three times the byte
//! length. Sealed service state nests such fields twice (record bytes inside the client
//! authority, the client authority inside the sealed composite), which made every commit hash,
//! sign and write about eleven times the payload it carried. These helpers keep the bytes
//! opaque and exact while encoding them as standard base64 strings.

use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::de::Error as _;
use serde::ser::SerializeMap;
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

pub(crate) mod byte_map {
    use super::*;

    pub(crate) fn serialize<S: Serializer>(
        value: &BTreeMap<String, Vec<u8>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        struct Bytes<'a>(&'a [u8]);
        impl Serialize for Bytes<'_> {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                bytes::serialize(&self.0, serializer)
            }
        }
        let mut map = serializer.serialize_map(Some(value.len()))?;
        for (key, value) in value {
            map.serialize_entry(key, &Bytes(value))?;
        }
        map.end()
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<String, Vec<u8>>, D::Error> {
        let encoded: BTreeMap<String, String> = BTreeMap::deserialize(deserializer)?;
        encoded
            .into_iter()
            .map(|(key, text)| match STANDARD.decode(text.as_bytes()) {
                Ok(bytes) => Ok((key, bytes)),
                Err(error) => Err(D::Error::custom(format!(
                    "sealed bytes for {key} are not base64: {error}"
                ))),
            })
            .collect()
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
        many: BTreeMap<String, Vec<u8>>,
    }

    #[test]
    fn bytes_round_trip_exactly_and_shrink_the_wire() {
        let payload: Vec<u8> = (0..=255).collect();
        let carrier = Carrier {
            one: payload.clone(),
            many: BTreeMap::from([
                ("k".to_owned(), payload.clone()),
                ("empty".to_owned(), vec![]),
            ]),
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
