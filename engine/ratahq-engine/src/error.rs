//! Typed, fail-closed engine failures.
//!
//! Every variant is a refusal: the engine never degrades an error into a default score or an
//! empty result.

use thiserror::Error;

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum EngineError {
    /// An identifier failed canonical validation before any computation started.
    #[error("invalid identifier for {field}: {reason}")]
    InvalidIdentifier { field: &'static str, reason: String },
}

/// Refusals of the trust arithmetic ([`crate::beta`], [`crate::trust`]). Separate from
/// [`EngineError`], which refuses identifiers.
#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum TrustError {
    /// A value is negative where only non-negative values exist, or falls outside the
    /// representable range of [`crate::trust::number::Interval64`]. Never wrapped or clamped.
    #[error("numeric value out of range: {context}")]
    NumericRange { context: String },
    /// A division whose divisor is not provably strictly positive.
    #[error("divisor is not provably positive: {context}")]
    DivisorNotProvablyPositive { context: String },
    /// A Beta-function argument outside its domain (`a, b > 0`, `0 < x < 1`, `0 <= p <= 1`).
    #[error("beta argument refused: {reason}")]
    BetaArgument { reason: String },
    /// The referral chain's input or parameters break the contract of
    /// `docs/plans/2026-11-10-trust-math-v2.md` §5.
    #[error("trust chain input refused: {reason}")]
    ChainInput { reason: String },
    /// A computation would exceed a configured resource ceiling; nothing is computed.
    #[error("trust resource ceiling exceeded: {resource} {requested} > {limit}")]
    ResourceCeiling {
        resource: &'static str,
        limit: usize,
        requested: usize,
    },
    /// A trust parameter set breaks a bound of `docs/plans/2026-11-10-trust-math-v2.md` §3 and
    /// is not admitted.
    #[error("trust parameter set refused: {reason}")]
    ParameterSet { reason: String },
    /// Area evidence or a view request is inconsistent (a member listed twice, one budget key
    /// with two control classes, contradictory judgement records, an unknown viewer).
    #[error("trust input refused: {reason}")]
    TrustInput { reason: String },
}
