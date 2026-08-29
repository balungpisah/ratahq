//! Decoding primitives for the crate's restore paths.
//!
//! # Why a map may not be decoded as a map
//!
//! Every authority-carrying collection in this crate is stored as a JSON object keyed by an
//! identifier. Decoding such an object straight into a `BTreeMap` is unsafe on a restore path,
//! because JSON permits a repeated key and `BTreeMap`'s `Deserialize` keeps the **last** one.
//! A stored artifact naming `rule-x` twice — first a prohibition, then a permit — therefore
//! collapses to the permit *before* any validating constructor can see that a duplicate ever
//! existed, and no post-hoc check can recover the fact.
//!
//! [`entries`] decodes the same JSON object into a `Vec` of key/value pairs instead, so
//! repetition survives decoding and the accepting constructor can refuse it. Every wire struct
//! in this crate uses it for every keyed collection; none of them decodes into a map directly.

use std::{fmt, marker::PhantomData};

use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor},
};

/// Decode a JSON object into its key/value pairs **without** collapsing repeated keys.
///
/// The caller is responsible for refusing duplicates; this function's whole job is to make
/// sure they are still visible when it does.
pub(crate) fn entries<'de, D, K, V>(deserializer: D) -> Result<Vec<(K, V)>, D::Error>
where
    D: Deserializer<'de>,
    K: Deserialize<'de>,
    V: Deserialize<'de>,
{
    struct Entries<K, V>(PhantomData<(K, V)>);

    impl<'de, K, V> Visitor<'de> for Entries<K, V>
    where
        K: Deserialize<'de>,
        V: Deserialize<'de>,
    {
        type Value = Vec<(K, V)>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a map whose repeated keys are preserved rather than collapsed")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
            let mut collected = Vec::with_capacity(access.size_hint().unwrap_or(0));
            while let Some(entry) = access.next_entry::<K, V>()? {
                collected.push(entry);
            }
            Ok(collected)
        }
    }

    deserializer.deserialize_map(Entries(PhantomData))
}
