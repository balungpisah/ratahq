use thiserror::Error;

#[derive(Debug, Error)]
pub enum OracleError {
    #[error("manifest refused: {0}")]
    Refused(String),
    #[error("manifest invalid: {0}")]
    Invalid(String),
    #[error("resource budget exceeded: {0}")]
    Resource(String),
    #[error("internal conservation failure: {0}")]
    Conservation(String),
    /// A derived exact value exceeds the crate's own 64-digit canonical encoding
    /// bound. Emitting it would produce a document the crate's own parser refuses,
    /// so production refuses instead of serializing an unreadable result.
    #[error("derived exact value is not canonically encodable: {context}")]
    DerivedValueUnencodable { context: String },
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Fallible world-artifact boundary errors. These replace panics on malformed
/// deserialized or caller-built worlds.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum WorldArtifactError {
    #[error("{0}")]
    Invalid(String),
    #[error("present evidence observation counts overflowed the host integer")]
    OverflowingObservations,
    #[error("comparator projection requires a nonempty anchor set")]
    EmptyAnchors,
}

impl From<WorldArtifactError> for String {
    fn from(error: WorldArtifactError) -> Self {
        error.to_string()
    }
}
