//! Serialised exactly as `BTreeMap` / `BTreeSet` are (`collect_map` / `collect_seq` over the
//! sorted entries with an exact length), so legacy snapshot bytes are unchanged. Deserialising
//! refuses a duplicate key, which `BTreeMap` would silently resolve to the last value.

use std::{fmt, hash::Hash, marker::PhantomData};

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error, MapAccess, SeqAccess, Visitor},
};

use crate::{CowMap, CowSet, Depth};

impl<K: Ord + Serialize, V: Serialize> Serialize for CowMap<K, V> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.sorted_iter())
    }
}

impl<K: Ord + Serialize> Serialize for CowSet<K> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.sorted_iter())
    }
}

impl<K, V> CowMap<K, V>
where
    K: Ord + Hash + Clone,
    V: Clone,
{
    /// As `Deserialize`, into a map of the given depth (the `Deserialize` impl uses the
    /// default). For a field: `#[serde(deserialize_with = "…")]` with a one-line wrapper.
    pub fn deserialize_with_depth<'de, D>(deserializer: D, depth: Depth) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
        K: Deserialize<'de>,
        V: Deserialize<'de>,
    {
        deserializer.deserialize_map(MapVisitor {
            depth,
            marker: PhantomData,
        })
    }
}

impl<'de, K, V> Deserialize<'de> for CowMap<K, V>
where
    K: Ord + Hash + Clone + Deserialize<'de>,
    V: Clone + Deserialize<'de>,
{
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::deserialize_with_depth(deserializer, Depth::default())
    }
}

struct MapVisitor<K, V> {
    depth: Depth,
    marker: PhantomData<fn() -> (K, V)>,
}

impl<'de, K, V> Visitor<'de> for MapVisitor<K, V>
where
    K: Ord + Hash + Clone + Deserialize<'de>,
    V: Clone + Deserialize<'de>,
{
    type Value = CowMap<K, V>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a map without duplicate keys")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
        let mut map = CowMap::with_depth(self.depth);
        while let Some((key, value)) = access.next_entry()? {
            if map.insert(key, value).is_some() {
                return Err(A::Error::custom("duplicate map key"));
            }
        }
        // A loaded map is a base, not a change.
        map.forget_dirty();
        Ok(map)
    }
}

impl<K> CowSet<K>
where
    K: Ord + Hash + Clone,
{
    /// As `Deserialize`, into a set of the given depth (the `Deserialize` impl uses the
    /// default).
    pub fn deserialize_with_depth<'de, D>(deserializer: D, depth: Depth) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
        K: Deserialize<'de>,
    {
        deserializer.deserialize_seq(SetVisitor {
            depth,
            marker: PhantomData,
        })
    }
}

impl<'de, K> Deserialize<'de> for CowSet<K>
where
    K: Ord + Hash + Clone + Deserialize<'de>,
{
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::deserialize_with_depth(deserializer, Depth::default())
    }
}

struct SetVisitor<K> {
    depth: Depth,
    marker: PhantomData<fn() -> K>,
}

impl<'de, K> Visitor<'de> for SetVisitor<K>
where
    K: Ord + Hash + Clone + Deserialize<'de>,
{
    type Value = CowSet<K>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a sequence without duplicate elements")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
        let mut set = CowSet::with_depth(self.depth);
        while let Some(key) = access.next_element()? {
            if !set.insert(key) {
                return Err(A::Error::custom("duplicate set element"));
            }
        }
        set.map.forget_dirty();
        Ok(set)
    }
}
