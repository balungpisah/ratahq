//! Scale and cost of a depth-3 `CowMap`: build, clone, and the per-command shape (clone the
//! base, touch keys, take the changes against the base, drop or keep the copy).
//!
//! `cargo run --release -p ratahq-state --example cow_scale [entries] [value_bytes] [baseline]`
//! A non-zero `baseline` also times a deep `BTreeMap` clone of the same content (and triples the
//! memory). Peak memory: run under `/usr/bin/time -l` (macOS) or `/usr/bin/time -v` (Linux).

use std::{collections::BTreeMap, hint::black_box, time::Instant};

use ratahq_state::{CowMap, Depth};

fn argument(position: usize, default: usize) -> usize {
    std::env::args()
        .nth(position)
        .and_then(|raw| raw.parse().ok())
        .unwrap_or(default)
}

fn key(index: usize) -> String {
    format!("membership-{index:016x}")
}

/// SplitMix64, so the touched keys are spread over the whole map.
fn spread(seed: &mut u64, bound: usize) -> usize {
    *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *seed;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    usize::try_from((z ^ (z >> 31)) % u64::try_from(bound).unwrap_or(u64::MAX)).unwrap_or(0)
}

fn per_op(label: &str, iterations: usize, started: Instant) {
    let total = started.elapsed();
    let each = total.as_secs_f64() * 1e9 / iterations as f64;
    println!("{label:<52} {each:>12.0} ns/op  ({iterations} ops, {total:.2?})");
}

fn main() {
    let entries = argument(1, 1_000_000);
    let value_bytes = argument(2, 300);
    let leaves = 64_f64.powi(3);
    let occupied = leaves * (1.0 - (-(entries as f64) / leaves).exp());
    println!("entries {entries}, value {value_bytes} bytes, depth 3");
    println!(
        "expected occupied leaves {occupied:.0} of {leaves:.0}; mean entries per occupied leaf {:.1}",
        entries as f64 / occupied
    );

    let started = Instant::now();
    let mut base: CowMap<String, Vec<u8>> = CowMap::with_depth(Depth::Three);
    for index in 0..entries {
        base.insert(
            key(index),
            vec![u8::try_from(index % 251).unwrap_or(0); value_bytes],
        );
    }
    base.take_dirty();
    println!("build {:.2?}", started.elapsed());

    let iterations = 100_000;
    let started = Instant::now();
    for _ in 0..iterations {
        black_box(base.clone());
    }
    per_op("clone", iterations, started);

    let mut seed = 7_u64;
    let started = Instant::now();
    for _ in 0..iterations {
        let mut working = base.clone();
        if let Some(value) = working.get_mut(&key(spread(&mut seed, entries))) {
            value[0] ^= 1;
        }
        black_box(working.changes_against(&base).len());
    }
    per_op(
        "clone + get_mut one key + changes_against + drop",
        iterations,
        started,
    );

    let started = Instant::now();
    for _ in 0..iterations {
        let mut working = base.clone();
        for _ in 0..12 {
            if let Some(value) = working.get_mut(&key(spread(&mut seed, entries))) {
                value[0] ^= 1;
            }
        }
        black_box(working.changes_against(&base).len());
    }
    per_op(
        "clone + get_mut twelve keys + changes_against + drop",
        iterations,
        started,
    );

    let started = Instant::now();
    for index in 0..iterations {
        let mut working = base.clone();
        working.insert(format!("new-{index}"), vec![0; value_bytes]);
        black_box(working.changes_against(&base).len());
    }
    per_op(
        "clone + insert one new key + changes_against + drop",
        iterations,
        started,
    );

    let started = Instant::now();
    for _ in 0..iterations {
        black_box(base.get(&key(spread(&mut seed, entries))));
    }
    per_op("get (includes formatting the key)", iterations, started);

    let started = Instant::now();
    for _ in 0..iterations {
        black_box(key(spread(&mut seed, entries)));
    }
    per_op("formatting the key alone", iterations, started);

    let started = Instant::now();
    let total: usize = base.unordered_iter().map(|(_, value)| value.len()).sum();
    println!(
        "unordered_iter fold {:.2?} (sum {total})",
        started.elapsed()
    );

    let started = Instant::now();
    let count = base.sorted_iter().count();
    println!("sorted_iter {:.2?} ({count} entries)", started.elapsed());

    if argument(3, 0) == 0 {
        return;
    }
    // The cost being removed: a full deep copy of the same content as a BTreeMap.
    let started = Instant::now();
    let legacy: BTreeMap<String, Vec<u8>> = base
        .sorted_iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    println!("BTreeMap build from sorted {:.2?}", started.elapsed());
    let started = Instant::now();
    let copy = legacy.clone();
    println!(
        "BTreeMap deep clone (the cost being removed) {:.2?}",
        started.elapsed()
    );
    black_box((copy.len(), legacy.len()));
}
