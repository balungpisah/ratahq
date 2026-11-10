use std::{borrow::Borrow, fmt, hash::Hash};

use crate::map::{Change, CowMap, Depth};

/// One touched key's difference from the base, from [`CowSet::changes_against`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SetChange<K> {
    Insert(K),
    Delete(K),
}

/// A copy-on-write set with touched-key tracking: a [`CowMap`] with unit values, with the same
/// clone, mutation, order and tracking rules.
pub struct CowSet<K> {
    pub(crate) map: CowMap<K, ()>,
}

impl<K> CowSet<K> {
    /// An empty set of [`Depth::One`].
    pub fn new() -> Self {
        Self::with_depth(Depth::default())
    }

    pub fn with_depth(depth: Depth) -> Self {
        Self {
            map: CowMap::with_depth(depth),
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn has_dirty(&self) -> bool {
        self.map.has_dirty()
    }

    /// Every key, in an order that differs between processes. Only for folds whose result does
    /// not depend on order (lead decision 13).
    pub fn unordered_iter(&self) -> impl ExactSizeIterator<Item = &K> {
        self.map.unordered_iter().map(|(key, ())| key)
    }
}

impl<K: Ord> CowSet<K> {
    /// Every key in ascending order. Collects and sorts: O(n log n).
    pub fn sorted_iter(&self) -> impl DoubleEndedIterator<Item = &K> + ExactSizeIterator {
        self.map.sorted_iter().map(|(key, ())| key)
    }
}

impl<K: Ord + Hash> CowSet<K> {
    pub fn contains<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Hash + Ord + ?Sized,
    {
        self.map.contains_key(key)
    }
}

impl<K: Ord + Hash + Clone> CowSet<K> {
    /// True if the key was not present. A key already present is neither touched nor copied.
    pub fn insert(&mut self, key: K) -> bool {
        if self.map.contains_key(&key) {
            return false;
        }
        self.map.insert(key, ());
        true
    }

    /// True if the key was present. An absent key is neither touched nor copied.
    pub fn remove<Q>(&mut self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Hash + Ord + ?Sized,
    {
        self.map.remove(key).is_some()
    }

    /// Remove every key for which `keep` is false. `keep` is called once per key in an
    /// unspecified order, so it must not depend on order.
    pub fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        self.map.retain(|key, ()| keep(key));
    }

    /// Drain the touched keys, in ascending order.
    pub fn take_dirty(&mut self) -> Vec<K> {
        self.map.take_dirty()
    }

    /// As [`CowMap::changes_against`]: drains the touched keys and yields, in ascending order,
    /// each one whose membership differs from `base`.
    pub fn changes_against(&mut self, base: &Self) -> Vec<SetChange<K>> {
        self.map
            .changes_against(&base.map)
            .into_iter()
            .map(|change| match change {
                Change::Upsert(key, ()) => SetChange::Insert(key),
                Change::Delete(key) => SetChange::Delete(key),
            })
            .collect()
    }
}

/// O(1), inheriting the touched keys, as [`CowMap`]'s clone.
impl<K: Clone> Clone for CowSet<K> {
    fn clone(&self) -> Self {
        Self {
            map: self.map.clone(),
        }
    }
}

impl<K> Default for CowSet<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Ord + Hash> PartialEq for CowSet<K> {
    fn eq(&self, other: &Self) -> bool {
        self.map == other.map
    }
}

impl<K: Ord + Hash> Eq for CowSet<K> {}

impl<K: Ord + fmt::Debug> fmt::Debug for CowSet<K> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_set().entries(self.sorted_iter()).finish()
    }
}
