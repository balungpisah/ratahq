//! Cross-module tests of the evidence-flow trust computation
//! (`docs/plans/2026-11-10-trust-math-v2.md`).
#![allow(clippy::unwrap_used)]

mod attacks;
mod construction;
mod explain;
mod extremes;
mod generated;
mod opinion;
pub(super) mod support;
mod worked_vector;
