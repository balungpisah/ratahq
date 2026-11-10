use std::{
    borrow::Borrow,
    collections::{BTreeSet, hash_map::RandomState},
    fmt,
    hash::{BuildHasher, Hash},
    sync::{Arc, OnceLock},
};

const FANOUT_BITS: u32 = 6;
const FANOUT: usize = 1 << FANOUT_BITS;
const SLOT_MASK: u64 = (FANOUT as u64) - 1;

/// Number of 64-slot directory levels above the leaves, fixed for the life of a map.
///
/// See the crate documentation for the expected leaf occupancy at each depth.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Depth {
    /// 64 leaves; up to a few thousand entries.
    #[default]
    One,
    /// 4,096 leaves; up to about a million entries.
    Two,
    /// 262,144 leaves; population scale, to about 10^8 entries.
    Three,
}

impl Depth {
    const fn levels(self) -> u32 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
        }
    }
}

/// One touched key's difference from the base, from [`CowMap::changes_against`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change<'a, K, V> {
    Upsert(K, &'a V),
    Delete(K),
}

// Entries sit behind their own `Arc`, so copying a leaf copies pointers and bumps counts; it
// never clones a key or a value. `get_mut` then copies the one entry it hands out.
#[derive(Clone)]
pub(crate) struct Entry<K, V> {
    pub(crate) key: K,
    pub(crate) value: V,
}

/// Sorted by key; never empty while reachable from a map.
pub(crate) type Leaf<K, V> = Vec<Arc<Entry<K, V>>>;

pub(crate) enum Child<K, V> {
    Branch(Arc<Branch<K, V>>),
    Leaf(Arc<Leaf<K, V>>),
}

impl<K, V> Clone for Child<K, V> {
    fn clone(&self) -> Self {
        match self {
            Self::Branch(branch) => Self::Branch(Arc::clone(branch)),
            Self::Leaf(leaf) => Self::Leaf(Arc::clone(leaf)),
        }
    }
}

/// Slots at the last directory level hold leaves; slots above it hold branches. An empty
/// branch other than the root is never reachable, so equal content under one hash function
/// and depth always has equal shape.
pub(crate) struct Branch<K, V> {
    pub(crate) slots: [Option<Child<K, V>>; FANOUT],
}

impl<K, V> Clone for Branch<K, V> {
    fn clone(&self) -> Self {
        Self {
            slots: self.slots.clone(),
        }
    }
}

impl<K, V> Branch<K, V> {
    fn empty() -> Self {
        Self {
            slots: std::array::from_fn(|_| None),
        }
    }

    fn is_empty(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }
}

pub(crate) fn slot_index(hash: u64, level: u32) -> usize {
    ((hash >> (FANOUT_BITS * level)) & SLOT_MASK) as usize
}

// One SipHash key pair per process: placement differs between processes (so no input can be
// pre-computed to collide) but is shared by every map in the process, so equal maps of one
// depth have equal shape and can be compared subtree by subtree.
fn process_hasher() -> &'static RandomState {
    static HASHER: OnceLock<RandomState> = OnceLock::new();
    HASHER.get_or_init(RandomState::new)
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HashMode {
    Process,
    /// The process hash ANDed with the mask: `Masked(0)` sends every key to one leaf.
    Masked(u64),
}

/// A copy-on-write map with touched-key tracking. See the crate documentation.
pub struct CowMap<K, V> {
    root: Arc<Branch<K, V>>,
    depth: Depth,
    len: usize,
    dirty: BTreeSet<K>,
    #[cfg(test)]
    hash_mode: HashMode,
}

impl<K, V> CowMap<K, V> {
    /// An empty map of [`Depth::One`].
    pub fn new() -> Self {
        Self::with_depth(Depth::default())
    }

    pub fn with_depth(depth: Depth) -> Self {
        Self {
            root: Arc::new(Branch::empty()),
            depth,
            len: 0,
            dirty: BTreeSet::new(),
            #[cfg(test)]
            hash_mode: HashMode::Process,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether any key was touched since the last [`Self::take_dirty`] or
    /// [`Self::changes_against`].
    pub fn has_dirty(&self) -> bool {
        !self.dirty.is_empty()
    }

    /// Every entry, in an order that differs between processes. Only for folds whose result
    /// does not depend on order (lead decision 13).
    pub fn unordered_iter(&self) -> impl ExactSizeIterator<Item = (&K, &V)> {
        self.entries().map(|entry| (&entry.key, &entry.value))
    }

    pub(crate) fn entries(&self) -> Entries<'_, K, V> {
        Entries {
            stack: vec![self.root.slots.iter()],
            leaf: Default::default(),
            remaining: self.len,
        }
    }

    pub(crate) fn forget_dirty(&mut self) {
        self.dirty.clear();
    }
}

impl<K: Ord, V> CowMap<K, V> {
    /// Every entry in ascending key order. Collects and sorts: O(n log n).
    pub fn sorted_iter(&self) -> impl DoubleEndedIterator<Item = (&K, &V)> + ExactSizeIterator {
        let mut entries: Vec<(&K, &V)> = self.unordered_iter().collect();
        entries.sort_unstable_by(|left, right| left.0.cmp(right.0));
        entries.into_iter()
    }
}

impl<K: Ord + Hash, V> CowMap<K, V> {
    #[cfg(not(test))]
    fn hash<Q: Hash + ?Sized>(&self, key: &Q) -> u64 {
        process_hasher().hash_one(key)
    }

    #[cfg(test)]
    fn hash<Q: Hash + ?Sized>(&self, key: &Q) -> u64 {
        let hash = process_hasher().hash_one(key);
        match self.hash_mode {
            HashMode::Process => hash,
            HashMode::Masked(mask) => hash & mask,
        }
    }

    fn find<Q>(&self, hash: u64, key: &Q) -> Option<&Arc<Entry<K, V>>>
    where
        K: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        let mut branch = &*self.root;
        let mut level = 0;
        loop {
            match branch.slots[slot_index(hash, level)].as_ref()? {
                Child::Branch(next) => {
                    branch = next;
                    level += 1;
                }
                Child::Leaf(leaf) => {
                    let position = leaf
                        .binary_search_by(|entry| entry.key.borrow().cmp(key))
                        .ok()?;
                    return leaf.get(position);
                }
            }
        }
    }

    pub(crate) fn entry_arc<Q>(&self, key: &Q) -> Option<&Arc<Entry<K, V>>>
    where
        K: Borrow<Q>,
        Q: Hash + Ord + ?Sized,
    {
        self.find(self.hash(key), key)
    }

    pub fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Ord + ?Sized,
    {
        self.entry_arc(key).map(|entry| &entry.value)
    }

    pub fn contains_key<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Hash + Ord + ?Sized,
    {
        self.entry_arc(key).is_some()
    }
}

impl<K: Ord + Hash + Clone, V: Clone> CowMap<K, V> {
    fn mark<Q>(&mut self, key: &Q, owned: impl FnOnce() -> K)
    where
        K: Borrow<Q>,
        Q: Ord + ?Sized,
    {
        if !self.dirty.contains(key) {
            self.dirty.insert(owned());
        }
    }

    /// A mutable reference to the value, marking the key touched. The touch is recorded even if
    /// the caller changes nothing; [`Self::changes_against`] then finds the value equal and
    /// yields nothing for it. An absent key is neither touched nor copied.
    pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
        Q: Hash + Ord + ?Sized,
    {
        let hash = self.hash(key);
        let owned = self.find(hash, key)?.key.clone();
        self.mark(key, || owned);
        let leaf = leaf_mut(&mut self.root, self.depth.levels(), hash);
        let position = leaf
            .binary_search_by(|entry| entry.key.borrow().cmp(key))
            .ok()?;
        Some(&mut Arc::make_mut(leaf.get_mut(position)?).value)
    }

    /// Insert or replace, returning the previous value. A previous value still shared with a
    /// clone is returned as a copy.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        let hash = self.hash(&key);
        self.mark(&key, || key.clone());
        let leaf = leaf_mut(&mut self.root, self.depth.levels(), hash);
        match leaf.binary_search_by(|entry| entry.key.cmp(&key)) {
            Ok(position) => {
                let previous =
                    std::mem::replace(&mut leaf[position], Arc::new(Entry { key, value }));
                Some(Arc::unwrap_or_clone(previous).value)
            }
            Err(position) => {
                leaf.insert(position, Arc::new(Entry { key, value }));
                self.len += 1;
                None
            }
        }
    }

    /// The value under `key`, inserting `default()` first if it is absent; touches the key.
    pub fn get_or_insert_with(&mut self, key: K, default: impl FnOnce() -> V) -> &mut V {
        let hash = self.hash(&key);
        self.mark(&key, || key.clone());
        let leaf = leaf_mut(&mut self.root, self.depth.levels(), hash);
        let position = match leaf.binary_search_by(|entry| entry.key.cmp(&key)) {
            Ok(position) => position,
            Err(position) => {
                leaf.insert(
                    position,
                    Arc::new(Entry {
                        key,
                        value: default(),
                    }),
                );
                self.len += 1;
                position
            }
        };
        &mut Arc::make_mut(&mut leaf[position]).value
    }

    /// Remove, returning the previous value. An absent key is neither touched nor copied.
    pub fn remove<Q>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Ord + ?Sized,
    {
        let hash = self.hash(key);
        self.find(hash, key)?;
        let removed = remove_from(Arc::make_mut(&mut self.root), hash, 0, key)?;
        self.len -= 1;
        let Entry { key, value } = Arc::unwrap_or_clone(removed);
        self.dirty.insert(key);
        Some(value)
    }

    /// Remove every entry for which `keep` is false, touching each removed key. `keep` is called
    /// once per entry in an unspecified order, so it must not depend on order.
    pub fn retain(&mut self, mut keep: impl FnMut(&K, &V) -> bool) {
        let doomed: Vec<K> = self
            .unordered_iter()
            .filter(|(key, value)| !keep(key, value))
            .map(|(key, _)| key.clone())
            .collect();
        for key in doomed {
            self.remove(&key);
        }
    }

    /// Drain the touched keys, in ascending order.
    pub fn take_dirty(&mut self) -> Vec<K> {
        std::mem::take(&mut self.dirty).into_iter().collect()
    }

    /// Drain the touched keys and compare each against `base`: an upsert where `self` holds a
    /// value that `base` lacks or holds differently, a delete where only `base` holds one, and
    /// nothing where both agree. Ascending key order.
    ///
    /// Correct whenever every key at which `self` and `base` differ was touched. Extra touched
    /// keys only cost a comparison, which is why a clone inherits the touched set (see
    /// [`Clone`]).
    pub fn changes_against(&mut self, base: &Self) -> Vec<Change<'_, K, V>>
    where
        V: PartialEq,
    {
        let touched = std::mem::take(&mut self.dirty);
        let this = &*self;
        touched
            .into_iter()
            .filter_map(|key| match (base.get(&key), this.get(&key)) {
                (Some(before), Some(after)) if std::ptr::eq(before, after) || before == after => {
                    None
                }
                (_, Some(after)) => Some(Change::Upsert(key, after)),
                (Some(_), None) => Some(Change::Delete(key)),
                (None, None) => None,
            })
            .collect()
    }
}

/// The leaf for `hash`, creating the path to it and copying every shared node on it.
fn leaf_mut<K, V>(root: &mut Arc<Branch<K, V>>, levels: u32, hash: u64) -> &mut Leaf<K, V> {
    let mut branch = Arc::make_mut(root);
    let mut level = 0;
    loop {
        let child = branch.slots[slot_index(hash, level)].get_or_insert_with(|| {
            if level + 1 == levels {
                Child::Leaf(Arc::default())
            } else {
                Child::Branch(Arc::new(Branch::empty()))
            }
        });
        match child {
            Child::Branch(next) => {
                branch = Arc::make_mut(next);
                level += 1;
            }
            Child::Leaf(leaf) => return Arc::make_mut(leaf),
        }
    }
}

/// Remove `key` below `branch`, pruning any leaf or branch it empties. The caller has checked
/// that the key is present, so only nodes on its path are copied.
fn remove_from<K, V, Q>(
    branch: &mut Branch<K, V>,
    hash: u64,
    level: u32,
    key: &Q,
) -> Option<Arc<Entry<K, V>>>
where
    K: Borrow<Q>,
    Q: Ord + ?Sized,
{
    let slot = &mut branch.slots[slot_index(hash, level)];
    let (removed, emptied) = match slot.as_mut()? {
        Child::Branch(next) => {
            let next = Arc::make_mut(next);
            let removed = remove_from(next, hash, level + 1, key)?;
            (removed, next.is_empty())
        }
        Child::Leaf(leaf) => {
            let leaf = Arc::make_mut(leaf);
            let position = leaf
                .binary_search_by(|entry| entry.key.borrow().cmp(key))
                .ok()?;
            (leaf.remove(position), leaf.is_empty())
        }
    };
    if emptied {
        *slot = None;
    }
    Some(removed)
}

pub(crate) struct Entries<'a, K, V> {
    stack: Vec<std::slice::Iter<'a, Option<Child<K, V>>>>,
    leaf: std::slice::Iter<'a, Arc<Entry<K, V>>>,
    remaining: usize,
}

impl<'a, K, V> Iterator for Entries<'a, K, V> {
    type Item = &'a Arc<Entry<K, V>>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(entry) = self.leaf.next() {
                self.remaining = self.remaining.saturating_sub(1);
                return Some(entry);
            }
            let slots = self.stack.last_mut()?;
            match slots.next() {
                None => {
                    self.stack.pop();
                }
                Some(None) => {}
                Some(Some(Child::Branch(branch))) => self.stack.push(branch.slots.iter()),
                Some(Some(Child::Leaf(leaf))) => self.leaf = leaf.iter(),
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl<K, V> ExactSizeIterator for Entries<'_, K, V> {}

/// O(1): one reference-count increment shares the whole structure.
///
/// The clone inherits the touched keys. In the intended use the original is a committed base
/// whose set is empty, so the clone starts clean; when it is not (a working copy cloned again
/// for a nested transaction and then written back), inheriting keeps every earlier touch, where
/// starting empty would silently drop them from the next [`CowMap::changes_against`].
impl<K: Clone, V> Clone for CowMap<K, V> {
    fn clone(&self) -> Self {
        Self {
            root: Arc::clone(&self.root),
            depth: self.depth,
            len: self.len,
            dirty: self.dirty.clone(),
            #[cfg(test)]
            hash_mode: self.hash_mode,
        }
    }
}

impl<K, V> Default for CowMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

/// By content; the touched keys and the depth are not compared.
impl<K: Ord + Hash, V: PartialEq> PartialEq for CowMap<K, V> {
    fn eq(&self, other: &Self) -> bool {
        if self.len != other.len {
            return false;
        }
        if Arc::ptr_eq(&self.root, &other.root) {
            return true;
        }
        if self.same_placement(other) {
            return branches_equal(&self.root, &other.root);
        }
        self.unordered_iter()
            .all(|(key, value)| other.get(key) == Some(value))
    }
}

impl<K: Ord + Hash, V: Eq> Eq for CowMap<K, V> {}

impl<K, V> CowMap<K, V> {
    #[cfg(not(test))]
    fn same_placement(&self, other: &Self) -> bool {
        self.depth == other.depth
    }

    #[cfg(test)]
    fn same_placement(&self, other: &Self) -> bool {
        self.depth == other.depth && self.hash_mode == other.hash_mode
    }
}

fn branches_equal<K: Eq, V: PartialEq>(left: &Branch<K, V>, right: &Branch<K, V>) -> bool {
    left.slots
        .iter()
        .zip(right.slots.iter())
        .all(|pair| match pair {
            (None, None) => true,
            (Some(Child::Branch(left)), Some(Child::Branch(right))) => {
                Arc::ptr_eq(left, right) || branches_equal(left, right)
            }
            (Some(Child::Leaf(left)), Some(Child::Leaf(right))) => {
                Arc::ptr_eq(left, right)
                    || (left.len() == right.len()
                        && left.iter().zip(right.iter()).all(|(left, right)| {
                            Arc::ptr_eq(left, right)
                                || (left.key == right.key && left.value == right.value)
                        }))
            }
            _ => false,
        })
}

impl<K: Ord + fmt::Debug, V: fmt::Debug> fmt::Debug for CowMap<K, V> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_map().entries(self.sorted_iter()).finish()
    }
}

#[cfg(test)]
impl<K: Ord + Hash + Clone, V: Clone> CowMap<K, V> {
    pub(crate) fn with_hash_mode(depth: Depth, hash_mode: HashMode) -> Self {
        Self {
            hash_mode,
            ..Self::with_depth(depth)
        }
    }

    /// Nodes (branches and leaves) of `self` that are not the same allocation as the node in
    /// the same position of `other`.
    pub(crate) fn unshared_nodes_against(&self, other: &Self) -> usize {
        fn count<K, V>(mine: &Arc<Branch<K, V>>, theirs: Option<&Arc<Branch<K, V>>>) -> usize {
            if theirs.is_some_and(|theirs| Arc::ptr_eq(mine, theirs)) {
                return 0;
            }
            let below: usize = mine
                .slots
                .iter()
                .enumerate()
                .map(|(index, slot)| {
                    let counterpart = theirs.and_then(|theirs| theirs.slots[index].as_ref());
                    match (slot, counterpart) {
                        (None, _) => 0,
                        (Some(Child::Branch(mine)), Some(Child::Branch(theirs))) => {
                            count(mine, Some(theirs))
                        }
                        (Some(Child::Branch(mine)), _) => count(mine, None),
                        (Some(Child::Leaf(mine)), Some(Child::Leaf(theirs)))
                            if Arc::ptr_eq(mine, theirs) =>
                        {
                            0
                        }
                        (Some(Child::Leaf(_)), _) => 1,
                    }
                })
                .sum();
            1 + below
        }
        count(&self.root, Some(&other.root))
    }

    /// Entries of `self` that are not the same allocation as `other`'s entry for that key.
    pub(crate) fn unshared_entries_against(&self, other: &Self) -> usize {
        self.entries()
            .filter(|entry| {
                other
                    .entry_arc(&entry.key)
                    .is_none_or(|theirs| !Arc::ptr_eq(entry, theirs))
            })
            .count()
    }

    /// `(branches, leaves)`, the root included.
    pub(crate) fn node_counts(&self) -> (usize, usize) {
        fn count<K, V>(branch: &Branch<K, V>) -> (usize, usize) {
            branch
                .slots
                .iter()
                .fold((1, 0), |(branches, leaves), slot| match slot {
                    None => (branches, leaves),
                    Some(Child::Leaf(_)) => (branches, leaves + 1),
                    Some(Child::Branch(next)) => {
                        let (below_branches, below_leaves) = count(next);
                        (branches + below_branches, leaves + below_leaves)
                    }
                })
        }
        count(&self.root)
    }

    /// The structural invariants every operation must keep.
    pub(crate) fn assert_invariants(&self) {
        fn walk<K: Ord + Hash, V>(
            map: &CowMap<K, V>,
            branch: &Branch<K, V>,
            level: u32,
            path: u64,
            seen: &mut usize,
        ) {
            let last = map.depth.levels() - 1;
            assert!(level == 0 || !branch.is_empty(), "empty non-root branch");
            for (index, slot) in branch.slots.iter().enumerate() {
                let path = path | ((index as u64) << (FANOUT_BITS * level));
                match slot {
                    None => {}
                    Some(Child::Branch(next)) => {
                        assert!(level < last, "branch below the last directory level");
                        walk(map, next, level + 1, path, seen);
                    }
                    Some(Child::Leaf(leaf)) => {
                        assert_eq!(level, last, "leaf above the last directory level");
                        assert!(!leaf.is_empty(), "empty leaf");
                        assert!(
                            leaf.windows(2).all(|pair| pair[0].key < pair[1].key),
                            "leaf not strictly sorted"
                        );
                        let width = FANOUT_BITS * map.depth.levels();
                        for entry in leaf.iter() {
                            let placed = map.hash(&entry.key) & ((1_u64 << width) - 1);
                            assert_eq!(placed, path, "entry in the wrong leaf");
                        }
                        *seen += leaf.len();
                    }
                }
            }
        }
        let mut seen = 0;
        walk(self, &self.root, 0, 0, &mut seen);
        assert_eq!(seen, self.len, "len disagrees with the entries");
    }
}
