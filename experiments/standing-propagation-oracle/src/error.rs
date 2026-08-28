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
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}
