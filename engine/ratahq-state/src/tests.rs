#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};

use crate::{Change, CowMap, CowSet, Depth, SetChange, map::HashMode};

const DEPTHS: [Depth; 3] = [Depth::One, Depth::Two, Depth::Three];

fn levels(depth: Depth) -> usize {
    match depth {
        Depth::One => 1,
        Depth::Two => 2,
        Depth::Three => 3,
    }
}

/// SplitMix64: deterministic, so every failure reproduces from its seed.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn value(&mut self) -> String {
        format!("v{}", self.below(1_000))
    }
}

fn hash_modes() -> [HashMode; 3] {
    [
        HashMode::Process,
        // Every key in one leaf.
        HashMode::Masked(0),
        // Eight leaves at most, spread over two directory levels.
        HashMode::Masked(0b11 | (0b1 << 6)),
    ]
}

fn assert_matches_model(map: &CowMap<u32, String>, model: &BTreeMap<u32, String>) {
    assert_eq!(map.len(), model.len());
    assert_eq!(map.is_empty(), model.is_empty());
    let sorted: Vec<(u32, String)> = map.sorted_iter().map(|(k, v)| (*k, v.clone())).collect();
    let expected: Vec<(u32, String)> = model.iter().map(|(k, v)| (*k, v.clone())).collect();
    assert_eq!(sorted, expected);
    map.assert_invariants();
}

fn assert_key_agrees(map: &CowMap<u32, String>, model: &BTreeMap<u32, String>, key: u32) {
    assert_eq!(map.get(&key), model.get(&key), "get({key})");
    assert_eq!(map.contains_key(&key), model.contains_key(&key));
}

/// One random mutation applied to both the map and its model.
fn mutate(
    rng: &mut Rng,
    map: &mut CowMap<u32, String>,
    model: &mut BTreeMap<u32, String>,
    keys: u64,
) {
    let key = u32::try_from(rng.below(keys)).unwrap();
    match rng.below(100) {
        0..=34 => {
            let value = rng.value();
            assert_eq!(map.insert(key, value.clone()), model.insert(key, value));
        }
        35..=54 => assert_eq!(map.remove(&key), model.remove(&key)),
        55..=69 => {
            let change = rng.below(2) == 0;
            let got = map.get_mut(&key);
            let expected = model.get_mut(&key);
            assert_eq!(got.is_some(), expected.is_some());
            if let (Some(got), Some(expected)) = (got, expected)
                && change
            {
                got.push('+');
                expected.push('+');
            }
        }
        70..=79 => {
            let value = rng.value();
            let got = map.get_or_insert_with(key, || value.clone());
            let expected = model.entry(key).or_insert_with(|| value.clone());
            assert_eq!(got, expected);
            if rng.below(2) == 0 {
                got.push('*');
                expected.push('*');
            }
        }
        80..=81 => {
            let modulus = u32::try_from(rng.below(5) + 2).unwrap();
            let keep = |k: &u32, v: &String| {
                !(*k + u32::try_from(v.len()).unwrap()).is_multiple_of(modulus)
            };
            map.retain(keep);
            model.retain(|k, v| keep(k, v));
        }
        _ => {
            let value = rng.value();
            assert_eq!(map.insert(key, value.clone()), model.insert(key, value));
        }
    }
}

/// Model test against `BTreeMap` with clone isolation folded in: snapshots taken at random
/// points, and later mutated on their own, must keep matching their own models.
fn run_model(depth: Depth, hash_mode: HashMode, seed: u64, operations: usize, keys: u64) {
    let mut rng = Rng(seed);
    let mut map = CowMap::with_hash_mode(depth, hash_mode);
    let mut model = BTreeMap::new();
    let mut snapshots: Vec<(CowMap<u32, String>, BTreeMap<u32, String>)> = Vec::new();
    for step in 0..operations {
        match rng.below(20) {
            0 => {
                let snapshot = (map.clone(), model.clone());
                if snapshots.len() < 8 {
                    snapshots.push(snapshot);
                } else {
                    let slot = usize::try_from(rng.below(8)).unwrap();
                    snapshots[slot] = snapshot;
                }
            }
            1 if !snapshots.is_empty() => {
                let slot = usize::try_from(rng.below(snapshots.len() as u64)).unwrap();
                let (other, other_model) = &mut snapshots[slot];
                mutate(&mut rng, other, other_model, keys);
                assert_matches_model(other, other_model);
            }
            _ => mutate(&mut rng, &mut map, &mut model, keys),
        }
        assert_matches_model(&map, &model);
        assert_key_agrees(&map, &model, u32::try_from(rng.below(keys)).unwrap());
        if step % 64 == 0 {
            for (snapshot, snapshot_model) in &snapshots {
                assert_matches_model(snapshot, snapshot_model);
            }
        }
    }
    for (snapshot, snapshot_model) in &snapshots {
        assert_matches_model(snapshot, snapshot_model);
    }
    for key in 0..u32::try_from(keys).unwrap() {
        assert_key_agrees(&map, &model, key);
    }
}

#[test]
fn map_agrees_with_btree_map_under_random_operations_at_every_depth() {
    for depth in DEPTHS {
        for seed in 0..3 {
            run_model(depth, HashMode::Process, 0xC0FFEE + seed, 6_000, 512);
        }
        run_model(depth, HashMode::Process, 0xBEEF, 3_000, 40_000);
    }
}

#[test]
fn colliding_hashes_keep_every_operation_correct() {
    for depth in DEPTHS {
        for mode in hash_modes() {
            run_model(depth, mode, 0xDEAD, 4_000, 300);
        }
    }
    let mut collided: CowMap<u32, String> =
        CowMap::with_hash_mode(Depth::Three, HashMode::Masked(0));
    for key in 0..500 {
        collided.insert(key, key.to_string());
    }
    assert_eq!(collided.node_counts(), (3, 1), "every key in one leaf");
    let model: BTreeMap<u32, String> = (0..500).map(|k| (k, k.to_string())).collect();
    assert_eq!(
        serde_json::to_vec(&collided).unwrap(),
        serde_json::to_vec(&model).unwrap()
    );
}

#[test]
fn string_keys_are_found_by_str() {
    let mut map: CowMap<String, u64> = CowMap::with_depth(Depth::Two);
    map.insert("alpha".to_owned(), 1);
    map.insert("beta".to_owned(), 2);
    assert_eq!(map.get("alpha"), Some(&1));
    assert!(map.contains_key("beta"));
    *map.get_mut("beta").unwrap() += 10;
    assert_eq!(map.remove("beta"), Some(12));
    assert_eq!(map.remove("beta"), None);
    let mut set: CowSet<String> = CowSet::new();
    assert!(set.insert("x".to_owned()));
    assert!(!set.insert("x".to_owned()));
    assert!(set.contains("x"));
    assert!(set.remove("x"));
    assert!(!set.remove("x"));
}

#[test]
fn set_agrees_with_btree_set_under_random_operations() {
    for depth in DEPTHS {
        for mode in hash_modes() {
            let mut rng = Rng(0x5E7 + levels(depth) as u64);
            let mut set = CowSet {
                map: CowMap::with_hash_mode(depth, mode),
            };
            let mut model = BTreeSet::new();
            let mut snapshots: Vec<(CowSet<u32>, BTreeSet<u32>)> = Vec::new();
            for _ in 0..4_000 {
                let key = u32::try_from(rng.below(400)).unwrap();
                match rng.below(20) {
                    0..=8 => assert_eq!(set.insert(key), model.insert(key)),
                    9..=16 => assert_eq!(set.remove(&key), model.remove(&key)),
                    17 => {
                        let modulus = key % 5 + 2;
                        set.retain(|k| !k.is_multiple_of(modulus));
                        model.retain(|k| !k.is_multiple_of(modulus));
                    }
                    _ => snapshots.push((set.clone(), model.clone())),
                }
                assert_eq!(set.len(), model.len());
                assert_eq!(set.contains(&key), model.contains(&key));
                assert!(set.sorted_iter().eq(model.iter()));
                set.map.assert_invariants();
            }
            for (snapshot, snapshot_model) in &snapshots {
                assert!(snapshot.sorted_iter().eq(snapshot_model.iter()));
            }
        }
    }
}

#[test]
fn clones_are_isolated_from_later_mutation_of_original_and_other_clones() {
    for depth in DEPTHS {
        let mut original: CowMap<u32, String> = CowMap::with_depth(depth);
        for key in 0..2_000 {
            original.insert(key, key.to_string());
        }
        let frozen = original.clone();
        let frozen_model: BTreeMap<u32, String> =
            frozen.sorted_iter().map(|(k, v)| (*k, v.clone())).collect();
        let mut sibling = original.clone();
        // Original: remove, retain, replace, grow.
        for key in (0..2_000).step_by(3) {
            original.remove(&key);
        }
        original.retain(|key, _| !key.is_multiple_of(7));
        *original.get_mut(&1).unwrap() = "changed".to_owned();
        original.insert(9_999, "new".to_owned());
        // Sibling: its own different edits.
        sibling.retain(|key, _| key.is_multiple_of(2));
        sibling.get_or_insert_with(5, String::new).push('!');
        for key in 0..100 {
            sibling.insert(key, "sibling".to_owned());
        }
        assert_matches_model(&frozen, &frozen_model);
        assert!(frozen != original);
        assert!(frozen != sibling);
        assert_eq!(original.get(&1).map(String::as_str), Some("changed"));
        assert_eq!(sibling.get(&101), None);
        assert_eq!(frozen.get(&101).map(String::as_str), Some("101"));
        assert_eq!(sibling.get(&0).map(String::as_str), Some("sibling"));
        assert_eq!(frozen.get(&0).map(String::as_str), Some("0"));
    }
}

#[test]
fn a_mutation_after_clone_copies_at_most_one_path() {
    for (depth, size) in [
        (Depth::One, 3_000_u32),
        (Depth::Two, 60_000),
        (Depth::Three, 200_000),
    ] {
        let mut base: CowMap<u32, u64> = CowMap::with_depth(depth);
        for key in 0..size {
            base.insert(key, u64::from(key));
        }
        base.take_dirty();
        let bound = levels(depth) + 1;
        let fresh = base.clone();
        assert_eq!(fresh.unshared_nodes_against(&base), 0);
        assert_eq!(fresh.unshared_entries_against(&base), 0);

        type Edit = fn(&mut CowMap<u32, u64>);
        let edits: [(&str, Edit); 6] = [
            ("get_mut", |map| *map.get_mut(&17).unwrap() += 1),
            ("get_mut unchanged", |map| {
                map.get_mut(&17).unwrap();
            }),
            ("replace", |map| {
                map.insert(17, 0);
            }),
            ("insert new", |map| {
                map.insert(u32::MAX, 0);
            }),
            ("remove", |map| {
                map.remove(&17);
            }),
            ("get_or_insert_with", |map| {
                *map.get_or_insert_with(u32::MAX - 1, || 3) += 1
            }),
        ];
        for (name, edit) in edits {
            let mut working = base.clone();
            edit(&mut working);
            let unshared = working.unshared_nodes_against(&base);
            assert!(
                (1..=bound).contains(&unshared),
                "{name} at {depth:?}: {unshared} nodes copied, bound {bound}"
            );
            assert!(base.unshared_nodes_against(&working) <= bound, "{name}");
            assert!(working.unshared_entries_against(&base) <= 1, "{name}");
            working.assert_invariants();
        }

        // Absent keys copy nothing.
        let mut working = base.clone();
        assert!(working.get_mut(&u32::MAX).is_none());
        assert!(working.remove(&u32::MAX).is_none());
        working.retain(|_, _| true);
        assert_eq!(working.unshared_nodes_against(&base), 0);
        assert!(!working.has_dirty());

        // Retain copies one path per removed key at most.
        let mut working = base.clone();
        working.retain(|key, _| !(100..110).contains(key));
        assert!(working.unshared_nodes_against(&base) <= 10 * bound);
        assert_eq!(working.len(), base.len() - 10);
    }
}

#[test]
fn removing_the_last_entry_of_a_leaf_prunes_its_path() {
    for depth in DEPTHS {
        let mut map: CowMap<u32, u32> = CowMap::with_depth(depth);
        map.insert(1, 1);
        assert_eq!(map.node_counts(), (levels(depth), 1));
        map.remove(&1);
        assert_eq!(map.node_counts(), (1, 0));
        map.assert_invariants();
        assert_eq!(map, CowMap::with_depth(depth));
    }
}

fn owned_changes(changes: Vec<Change<'_, u32, String>>) -> Vec<(u32, Option<String>)> {
    changes
        .into_iter()
        .map(|change| match change {
            Change::Upsert(key, value) => (key, Some(value.clone())),
            Change::Delete(key) => (key, None),
        })
        .collect()
}

/// Option C of the design: the full diff of two maps, the oracle for `changes_against`.
fn full_diff(
    base: &CowMap<u32, String>,
    current: &CowMap<u32, String>,
) -> Vec<(u32, Option<String>)> {
    let before: BTreeMap<u32, String> = base.sorted_iter().map(|(k, v)| (*k, v.clone())).collect();
    let after: BTreeMap<u32, String> = current
        .sorted_iter()
        .map(|(k, v)| (*k, v.clone()))
        .collect();
    let keys: BTreeSet<u32> = before.keys().chain(after.keys()).copied().collect();
    keys.into_iter()
        .filter_map(|key| match (before.get(&key), after.get(&key)) {
            (Some(left), Some(right)) if left == right => None,
            (_, Some(right)) => Some((key, Some(right.clone()))),
            (Some(_), None) => Some((key, None)),
            (None, None) => None,
        })
        .collect()
}

#[test]
fn dirty_set_is_exactly_the_touched_keys() {
    let mut map: CowMap<u32, String> = CowMap::with_depth(Depth::Two);
    for key in 0..10 {
        map.insert(key, key.to_string());
    }
    assert_eq!(map.take_dirty(), (0..10).collect::<Vec<_>>());
    assert!(!map.has_dirty());
    map.insert(5, "5".to_owned()); // replace with equal value
    map.insert(20, "20".to_owned()); // new
    map.remove(&3); // present
    map.remove(&30); // absent: not touched
    map.get_mut(&7); // present, unchanged
    map.get_mut(&70); // absent: not touched
    map.get_or_insert_with(8, String::new); // present
    map.get_or_insert_with(80, String::new); // new
    map.retain(|key, _| *key != 1 && *key != 2);
    assert!(map.has_dirty());
    assert_eq!(map.take_dirty(), vec![1, 2, 3, 5, 7, 8, 20, 80]);
    assert!(map.take_dirty().is_empty());
}

#[test]
fn touches_that_change_nothing_yield_no_change() {
    let mut base: CowMap<u32, String> = CowMap::with_depth(Depth::Three);
    for key in 0..100 {
        base.insert(key, key.to_string());
    }
    base.take_dirty();

    let mut working = base.clone();
    assert!(!working.has_dirty(), "a clone of a clean base starts clean");
    working.get_mut(&4).unwrap();
    assert!(working.has_dirty());
    assert_eq!(working.changes_against(&base), vec![]);
    assert!(!working.has_dirty());

    let mut working = base.clone();
    working.insert(1_000, "new".to_owned());
    assert_eq!(working.remove(&1_000), Some("new".to_owned()));
    assert_eq!(working.changes_against(&base), vec![]);

    let mut working = base.clone();
    working.insert(9, "9".to_owned());
    let mut edited = working.get_mut(&10).unwrap().clone();
    edited.push('x');
    edited.pop();
    *working.get_mut(&10).unwrap() = edited;
    assert_eq!(working.changes_against(&base), vec![]);

    let mut working = base.clone();
    working.remove(&11);
    working.insert(11, "11".to_owned());
    assert_eq!(working.changes_against(&base), vec![]);

    let mut working = base.clone();
    working.get_mut(&12).unwrap().push('!');
    working.remove(&13);
    working.insert(200, "two hundred".to_owned());
    assert_eq!(
        owned_changes(working.changes_against(&base)),
        vec![
            (12, Some("12!".to_owned())),
            (13, None),
            (200, Some("two hundred".to_owned())),
        ]
    );
}

#[test]
fn a_dropped_working_copy_leaves_the_base_untouched() {
    let mut base: CowMap<u32, String> = CowMap::new();
    base.insert(1, "one".to_owned());
    base.take_dirty();
    let snapshot = base.clone();
    {
        let mut working = base.clone();
        working.insert(2, "two".to_owned());
        working.remove(&1);
    }
    assert_eq!(base, snapshot);
    assert!(!base.has_dirty());
    assert_eq!(base.get(&1).map(String::as_str), Some("one"));
}

/// The case that decides clone semantics: identity's `transact` clones a working copy that the
/// service already touched, and writes the inner clone back on success. Inheriting the touched
/// keys keeps the first touch; starting empty would lose key 1 below.
#[test]
fn a_clone_inherits_touched_keys_so_nested_working_copies_lose_nothing() {
    let mut committed: CowMap<u32, String> = CowMap::new();
    committed.insert(1, "one".to_owned());
    committed.insert(2, "two".to_owned());
    committed.take_dirty();

    let mut command = committed.clone();
    let mut first = command.clone();
    first.get_mut(&1).unwrap().push('!');
    command = first;
    let mut second = command.clone();
    assert!(second.has_dirty(), "inherits key 1");
    second.remove(&2);
    command = second;

    assert_eq!(
        owned_changes(command.changes_against(&committed)),
        vec![(1, Some("one!".to_owned())), (2, None)]
    );
}

#[test]
fn changes_against_equals_a_full_diff_on_random_sequences() {
    for depth in DEPTHS {
        for mode in hash_modes() {
            let mut rng = Rng(0xD1FF + levels(depth) as u64);
            let mut map = CowMap::with_hash_mode(depth, mode);
            let mut model = BTreeMap::new();
            for _ in 0..300 {
                mutate(&mut rng, &mut map, &mut model, 200);
            }
            map.take_dirty();
            for round in 0..200 {
                let base = map.clone();
                let mut model_copy = model.clone();
                for _ in 0..rng.below(12) {
                    mutate(&mut rng, &mut map, &mut model_copy, 200);
                }
                model = model_copy;
                let oracle = full_diff(&base, &map);
                let changes = owned_changes(map.changes_against(&base));
                assert_eq!(changes, oracle, "round {round} at {depth:?} {mode:?}");
                assert!(!map.has_dirty());
            }
        }
    }
}

#[test]
fn set_changes_against_reports_membership_differences() {
    let mut base: CowSet<u32> = CowSet::with_depth(Depth::Two);
    for key in 0..10 {
        base.insert(key);
    }
    base.take_dirty();
    let mut working = base.clone();
    assert!(!working.insert(3), "present: no touch");
    assert!(!working.remove(&42), "absent: no touch");
    assert!(!working.has_dirty());
    working.insert(11);
    working.remove(&4);
    working.insert(12);
    working.remove(&12);
    working.retain(|key| *key != 6);
    assert_eq!(
        working.changes_against(&base),
        vec![
            SetChange::Delete(4),
            SetChange::Delete(6),
            SetChange::Insert(11)
        ]
    );
}

#[test]
fn serialisation_is_byte_identical_to_btree_collections() {
    let mut rng = Rng(0x5E2D);
    for depth in DEPTHS {
        for size in [0, 1, 7, 300, 3_000] {
            let mut map: CowMap<String, u64> = CowMap::with_depth(depth);
            let mut model = BTreeMap::new();
            let mut numeric: CowMap<u64, Vec<String>> = CowMap::with_depth(depth);
            let mut numeric_model = BTreeMap::new();
            let mut set: CowSet<String> = CowSet::with_depth(depth);
            let mut set_model = BTreeSet::new();
            for _ in 0..size {
                let key = format!("key-{}", rng.below(10_000));
                let value = rng.next();
                map.insert(key.clone(), value);
                model.insert(key.clone(), value);
                let number = rng.below(1 << 40);
                numeric.insert(number, vec![key.clone()]);
                numeric_model.insert(number, vec![key.clone()]);
                set.insert(key.clone());
                set_model.insert(key);
            }
            let bytes = serde_json::to_vec(&map).unwrap();
            assert_eq!(bytes, serde_json::to_vec(&model).unwrap());
            assert_eq!(
                serde_json::to_vec_pretty(&map).unwrap(),
                serde_json::to_vec_pretty(&model).unwrap()
            );
            assert_eq!(
                serde_json::to_vec(&numeric).unwrap(),
                serde_json::to_vec(&numeric_model).unwrap()
            );
            let set_bytes = serde_json::to_vec(&set).unwrap();
            assert_eq!(set_bytes, serde_json::to_vec(&set_model).unwrap());
            assert_eq!(format!("{map:?}"), format!("{model:?}"));
            assert_eq!(format!("{set:?}"), format!("{set_model:?}"));

            let back: CowMap<String, u64> = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(back, map);
            assert!(!back.has_dirty(), "a loaded map is a base");
            assert_eq!(serde_json::to_vec(&back).unwrap(), bytes);
            let numeric_back: CowMap<u64, Vec<String>> =
                serde_json::from_slice(&serde_json::to_vec(&numeric).unwrap()).unwrap();
            assert_eq!(numeric_back, numeric);
            let set_back: CowSet<String> = serde_json::from_slice(&set_bytes).unwrap();
            assert_eq!(set_back, set);
            assert!(!set_back.has_dirty());

            let deep = CowMap::<String, u64>::deserialize_with_depth(
                &mut serde_json::Deserializer::from_slice(&bytes),
                Depth::Three,
            )
            .unwrap();
            assert_eq!(deep, map);
            deep.assert_invariants();
            let deep_set = CowSet::<String>::deserialize_with_depth(
                &mut serde_json::Deserializer::from_slice(&set_bytes),
                Depth::Three,
            )
            .unwrap();
            assert_eq!(deep_set, set);
        }
    }
}

#[test]
fn deserialising_refuses_duplicate_keys() {
    let duplicated = br#"{"a":1,"b":2,"a":3}"#;
    // The legacy collection silently keeps the last value; this one refuses.
    let legacy: BTreeMap<String, u64> = serde_json::from_slice(duplicated).unwrap();
    assert_eq!(legacy.len(), 2);
    let error = serde_json::from_slice::<CowMap<String, u64>>(duplicated).unwrap_err();
    assert!(error.to_string().contains("duplicate map key"), "{error}");
    let error = serde_json::from_slice::<CowSet<u32>>(b"[1,2,1]").unwrap_err();
    assert!(
        error.to_string().contains("duplicate set element"),
        "{error}"
    );
    assert!(serde_json::from_slice::<CowMap<String, u64>>(br#"[1]"#).is_err());
    assert!(serde_json::from_slice::<CowSet<u32>>(br#"{"a":1}"#).is_err());
    let empty: CowMap<String, u64> = serde_json::from_slice(b"{}").unwrap();
    assert!(empty.is_empty());
}

#[test]
fn equality_is_by_content_across_depths_and_histories() {
    let mut shallow: CowMap<u32, String> = CowMap::with_depth(Depth::One);
    let mut deep: CowMap<u32, String> = CowMap::with_depth(Depth::Three);
    for key in (0..500).rev() {
        shallow.insert(key, key.to_string());
    }
    for key in 0..600 {
        deep.insert(key, key.to_string());
    }
    deep.retain(|key, _| *key < 500);
    assert_eq!(shallow, deep);
    assert_eq!(deep, shallow);
    let mut rebuilt: CowMap<u32, String> = CowMap::with_depth(Depth::Three);
    for key in 0..500 {
        rebuilt.insert(key, key.to_string());
    }
    assert_eq!(
        rebuilt, deep,
        "same depth, different history: structural path"
    );
    rebuilt.get_mut(&250).unwrap().push('!');
    assert_ne!(rebuilt, deep);
    assert_ne!(shallow, rebuilt);
    let same = shallow.clone();
    assert_eq!(same, shallow);
    assert_eq!(
        CowMap::<u32, String>::default(),
        CowMap::with_depth(Depth::Three)
    );
    assert_eq!(CowSet::<u32>::default(), CowSet::with_depth(Depth::Two));
}

#[test]
fn sorted_iter_runs_both_ways_and_unordered_iter_covers_everything() {
    let mut map: CowMap<u32, u32> = CowMap::with_depth(Depth::Two);
    for key in [5, 3, 9, 1, 7] {
        map.insert(key, key * 10);
    }
    assert_eq!(map.sorted_iter().len(), 5);
    assert_eq!(map.sorted_iter().next_back(), Some((&9, &90)));
    assert_eq!(
        map.sorted_iter().map(|(k, _)| *k).collect::<Vec<_>>(),
        vec![1, 3, 5, 7, 9]
    );
    let unordered = map.unordered_iter();
    assert_eq!(unordered.len(), 5);
    let mut seen: Vec<u32> = unordered.map(|(k, _)| *k).collect();
    seen.sort_unstable();
    assert_eq!(seen, vec![1, 3, 5, 7, 9]);
}

/// The size sanity check at 10^6 entries; timings are in `examples/cow_scale.rs`.
#[test]
fn a_million_entries_at_depth_three_share_and_copy_one_path() {
    let mut base: CowMap<u64, u64> = CowMap::with_depth(Depth::Three);
    for key in 0..1_000_000_u64 {
        base.insert(key, key);
    }
    base.take_dirty();
    let (branches, leaves) = base.node_counts();
    assert_eq!(branches, 1 + 64 + 4_096, "every directory node occupied");
    // Expected occupied leaves: 262144 * (1 - e^(-1e6/262144)) ~= 256,500.
    assert!((250_000..=262_144).contains(&leaves), "{leaves} leaves");

    let mut working = base.clone();
    assert_eq!(working.unshared_nodes_against(&base), 0);
    *working.get_mut(&123_456).unwrap() += 1;
    assert_eq!(working.unshared_nodes_against(&base), 4);
    assert_eq!(working.unshared_entries_against(&base), 1);
    let changes = working.changes_against(&base);
    assert_eq!(changes, vec![Change::Upsert(123_456, &123_457)]);
    assert_eq!(base.get(&123_456), Some(&123_456));
}
