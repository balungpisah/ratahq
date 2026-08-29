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
//!
//! # Why decoding is bounded
//!
//! A restore path reads bytes it does not control, so its memory cost must not be a function of
//! what those bytes claim. Two bounds enforce that:
//!
//! - the pre-allocation ignores the decoder's `size_hint`, which for a self-describing format is
//!   attacker-influenced: a small object can announce a huge one and make the visitor reserve
//!   gigabytes before a single entry is read. [`PREALLOCATED_ENTRIES`] is used instead, and the
//!   `Vec` grows only as entries actually arrive;
//! - decoding refuses outright beyond [`MAX_RESTORED_COLLECTION_ENTRIES`] entries in any one
//!   collection, so a stored artifact cannot exhaust memory by being large rather than by
//!   claiming to be.
//!
//! Both are declared limits, not heuristics: exceeding the second is a typed refusal, never a
//! truncation, because silently dropping entries from a policy set or a ledger would discard
//! prohibitions and revocations.

use std::{fmt, marker::PhantomData};

use serde::{
    Deserialize, Deserializer,
    de::{Error as _, MapAccess, Visitor},
};

/// How many entries a restore-path collection pre-allocates, regardless of what the stored bytes
/// claim. Small on purpose: growth is cheap, and a hinted pre-allocation is not.
pub(crate) const PREALLOCATED_ENTRIES: usize = 16;

/// The declared maximum number of entries in any one restored keyed collection — rules in a
/// policy set, versions in a history, applications in a registry, grants in a ledger, actors in a
/// context registry. Decoding refuses beyond it rather than truncating.
pub(crate) const MAX_RESTORED_COLLECTION_ENTRIES: usize = 65_536;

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
            // Deliberately not `access.size_hint()`: the hint comes from the same untrusted bytes
            // as the data, so honouring it lets a short input demand an enormous allocation.
            let mut collected = Vec::with_capacity(PREALLOCATED_ENTRIES);
            while let Some(entry) = access.next_entry::<K, V>()? {
                if collected.len() >= MAX_RESTORED_COLLECTION_ENTRIES {
                    return Err(A::Error::custom(format!(
                        "stored collection exceeds the declared maximum of \
                         {MAX_RESTORED_COLLECTION_ENTRIES} entries"
                    )));
                }
                collected.push(entry);
            }
            Ok(collected)
        }
    }

    deserializer.deserialize_map(Entries(PhantomData))
}
