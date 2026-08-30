//! One error type for the whole shell, and its single mapping onto HTTP.
//!
//! The shell decides no outcome: every failure it reports was produced by the engine, by
//! the store, or by the transport itself (a body that is not the declared JSON, a path
//! segment that is not a canonical identifier, a missing or wrong operator token). The
//! refusal text from the engine and the store passes through **verbatim** — that vocabulary
//! is the product's honest answer, and paraphrasing it here would invent a second one.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use ratahq_engine::EngineError;
use ratahq_store::StoreError;
use serde::Serialize;
use thiserror::Error;

/// The JSON problem body every failure produces: the verbatim message and a stable machine
/// kind. There is no third shape and no HTML error page.
#[derive(Debug, Serialize)]
pub struct ProblemBody {
    pub error: String,
    pub kind: &'static str,
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum ApiError {
    /// No `authorization: Bearer <token>` header, or one that does not match the operator
    /// token this process was started with.
    #[error("operator token missing or invalid")]
    Unauthorized,
    /// The requested record does not exist. Named so the operator knows which lookup missed.
    #[error("{resource} not found")]
    NotFound { resource: String },
    /// A path segment is not a canonical identifier, so no record could be named by it.
    #[error("invalid path segment for {field}: {reason}")]
    InvalidPath { field: &'static str, reason: String },
    /// The request body or query string is not the declared shape. This includes a value
    /// that fails an engine identifier's own deserialization guard: that refusal happens
    /// while decoding the transport payload, before any domain call exists.
    #[error("malformed request: {reason}")]
    MalformedRequest { reason: String },
    /// The engine refused. Fail-closed by construction: every `EngineError` is a refusal.
    #[error(transparent)]
    Engine(#[from] EngineError),
    /// The store refused, conflicted, or failed.
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl ApiError {
    /// The status this failure maps to, and the machine-readable kind reported with it.
    pub fn status_and_kind(&self) -> (StatusCode, &'static str) {
        match self {
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            Self::NotFound { .. } => (StatusCode::NOT_FOUND, "not-found"),
            Self::InvalidPath { .. } | Self::MalformedRequest { .. } => {
                (StatusCode::BAD_REQUEST, "malformed-request")
            }
            // Every engine failure is a refusal of the submitted content, never a transport
            // fault: the content was well-formed and the domain declined it.
            Self::Engine(_) => (StatusCode::UNPROCESSABLE_ENTITY, "refused"),
            Self::Store(StoreError::RecordRefused { .. }) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "refused")
            }
            Self::Store(StoreError::ImmutableConflict { .. }) => {
                (StatusCode::CONFLICT, "immutable-conflict")
            }
            // Another writer advanced the row. The submitted content was fine and nothing was
            // written, so this is a conflict to resolve by re-reading, not a refusal of content
            // and not a backend fault.
            Self::Store(StoreError::RevisionConflict { .. }) => {
                (StatusCode::CONFLICT, "revision-conflict")
            }
            Self::Store(StoreError::Backend { .. }) => {
                (StatusCode::SERVICE_UNAVAILABLE, "backend-unavailable")
            }
            Self::Store(StoreError::Serialization { .. }) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "serialization")
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, kind) = self.status_and_kind();
        // Backend failures are infrastructure detail (driver text, hosts, relation
        // names), not the operator's refusal vocabulary: log the detail server-side and
        // return a generic body. Every other error passes its exact text through.
        let error = if matches!(self, Self::Store(StoreError::Backend { .. })) {
            eprintln!("ratahq-api backend failure: {self}");
            "storage backend unavailable".to_owned()
        } else {
            self.to_string()
        };
        (status, Json(ProblemBody { error, kind })).into_response()
    }
}
