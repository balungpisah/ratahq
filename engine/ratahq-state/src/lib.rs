//! Copy-on-write collections for the authority aggregates (R8 phase 0,
//! `docs/plans/2026-11-10-authority-rows-design.md` section 2, "The mechanism").
//!
//! [`CowMap`] and [`CowSet`] clone in O(1) and share structure with every clone. A mutation
//! copies only the directory nodes on its key's path and one leaf, so a clone taken before a
//! mutation never sees it. Each collection records the keys its mutating calls touched;
//! [`CowMap::changes_against`] turns those into upserts and deletes against a base copy.
//!
//! # Order
//!
//! Entries are placed by a per-process random hash, so the two iteration methods are named for
//! what they promise: [`CowMap::unordered_iter`] and [`CowMap::sorted_iter`]. There is no `iter`.
//! Lead decision 13 of the design: anything that feeds an output, a digest, a signature or a
//! stored byte uses `sorted_iter`; `unordered_iter` is only for order-insensitive folds.
//! `Serialize` and `Debug` are in sorted key order, byte-identical to `BTreeMap` / `BTreeSet`.
//!
//! # Depth
//!
//! A map has a fixed number of 64-way directory levels, chosen at construction ([`Depth`]); it
//! never changes as the map grows. Leaves are `64^depth`, so mean leaf occupancy is
//! `len / 64^depth`:
//!
//! | depth | leaves  | 10^3 | 10^5 | 10^6 | 10^7 | 10^8 |
//! |-------|---------|------|------|------|------|------|
//! | 1     | 64      | 16   | 1.6K | 16K  | –    | –    |
//! | 2     | 4,096   | <1   | 24   | 244  | 2.4K | –    |
//! | 3     | 262,144 | <1   | <1   | 3.8  | 38   | 381  |
//!
//! A mutation copies one leaf, whose cost is one pointer copy and one reference-count increment
//! per entry in it, so pick the depth that keeps the expected leaf below a few hundred entries.

#![forbid(unsafe_code)]

mod map;
mod serde_impls;
mod set;

#[cfg(test)]
mod tests;

pub use map::{Change, CowMap, Depth};
pub use set::{CowSet, SetChange};

/// One authority row to write or delete, as the design names it (section 2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RowChange {
    pub collection: &'static str,
    pub key: String,
    pub tenant: Option<String>,
    /// `None` deletes the row.
    pub value: Option<Vec<u8>>,
}
