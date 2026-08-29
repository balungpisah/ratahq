//! RataHQ first-party (Level A) trust engine.
//!
//! This crate is the production implementation of the decided algorithm set recorded in
//! `knowledge/trust/first-party-engine-algorithm-register.md`. It serves one operator
//! running the system over its own population, with the operator's identity system as the
//! sole control authority. Everything is deterministic, exact (arbitrary-precision
//! rationals, never floats), and fail-closed: missing or conflicting input refuses, it is
//! never defaulted.
//!
//! What this crate deliberately does NOT do, per the register's open decisions:
//! - it ships no propagation rule — the rejected pilot rule `captured-anchor gain must
//!   equal 0` stands, and accepting bounded attributable insider injection is a written
//!   operator decision that does not live in this repository;
//! - it opens no production door of the quarantined experiment oracle;
//! - it verifies neither roster truthfulness nor authority-group configuration — those
//!   are operator inputs, and their known indistinguishable counterexamples (insider
//!   intent, hidden collusion, alias self-assertion) are recorded, not solved.
//!
//! Increment 1 implements the domain vocabulary, the exact rational core, and the
//! first-party control roster → disposition algorithm. Evidence admission, the
//! snapshot→manifest pipeline, attribution, and revocation follow as further increments.

pub mod domain;
pub mod error;
pub mod rational;
pub mod roster;

pub use domain::{
    BudgetClass, ControlDisposition, ControllerId, OperatorPrincipal, SubjectControl, SubjectId,
};
pub use error::EngineError;
pub use rational::Rational;
pub use roster::{ControlDispositionSet, FirstPartyControlRoster};
