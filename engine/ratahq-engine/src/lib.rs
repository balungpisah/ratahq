//! RataHQ first-party (Level A) trust engine.
//!
//! [`trust`] computes evidence-flow trust as specified in
//! `docs/plans/2026-11-10-trust-math-v2.md`, over two number systems: exact rationals and
//! integer fixed-point enclosures that provably contain the exact value, never floats. [`beta`]
//! encloses the regularized incomplete Beta function and brackets its quantiles. Everything is
//! deterministic and fail-closed: missing or conflicting input refuses, it is never defaulted.
//!
//! This crate does not decide whether propagated standing is served: that rests on the owner's
//! dated risk acceptance recorded in `docs/plans/2026-11-10-codebase-untangling-pass-2.md`
//! (bounded, attributable anchor/insider influence). Nor does it verify who controls a member:
//! control classes are inputs, and hidden collusion is not detectable from them.

pub mod beta;
pub mod domain;
pub mod error;
pub mod rational;
pub mod trust;

pub use domain::{OperatorPrincipal, SubjectId};
pub use error::{EngineError, TrustError};
pub use rational::Rational;
