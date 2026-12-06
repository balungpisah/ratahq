//! Evidence-flow trust: `docs/plans/2026-11-10-trust-math-v2.md`.
//!
//! [`signal`] and [`parameters`] are the inputs (§3); [`graph`] builds one area's referral
//! matrix and each target's reports by fact (§4); [`chain`] runs the referral chain (§5);
//! [`view`] seeds it for the community or one viewer; [`opinion`] is the last step and its
//! publication (§6, §7);
//! [`explain`] says why; [`request`] ties them together for one self-contained request; and
//! [`number`] holds the two number systems every step is generic over (§7).

pub mod advisor;
pub mod chain;
pub mod direct_experience;
pub mod explain;
pub mod graph;
pub mod number;
pub mod opinion;
pub mod parameters;
pub mod request;
pub mod signal;
pub mod simulate;
pub mod view;

#[cfg(test)]
mod tests;
