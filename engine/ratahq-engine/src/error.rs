//! Typed, fail-closed engine failures.
//!
//! Every variant is a refusal: the engine never degrades an error into a default score,
//! an empty result, or a silently skipped subject.

use thiserror::Error;

/// Reason class attached to a refused subject, mirroring the experiment vocabulary so
/// operator-facing diagnostics stay stable across the research-to-engine boundary.
pub const REASON_ROSTER_ENTRY_ABSENT: &str = "first-party-roster-entry-absent";

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum EngineError {
    /// An identifier failed canonical validation before any computation started.
    #[error("invalid identifier for {field}: {reason}")]
    InvalidIdentifier { field: &'static str, reason: String },
    /// The roster does not cover a requested subject. The whole run refuses; there is no
    /// partial output. The subject and reason class are reported for the operator.
    #[error(
        "control roster is incomplete: subject {subject} is unknown-or-unavailable ({reason_class})"
    )]
    RosterIncomplete {
        subject: String,
        reason_class: &'static str,
    },
    /// The same subject was supplied more than once in one request.
    #[error("duplicate subject in request: {subject}")]
    DuplicateSubject { subject: String },
    /// A request carried no subjects at all.
    #[error("a control-disposition request requires at least one subject")]
    EmptySubjectSet,
}
