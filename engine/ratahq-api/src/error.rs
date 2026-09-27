//! One error type for the whole shell, and its single mapping onto HTTP.
//!
//! The shell decides no outcome: every failure it reports was produced by the engine, by
//! the store, or by the transport itself (a body that is not the declared JSON, a path
//! segment that is not a canonical identifier, a missing or wrong operator token). The
//! refusal text from the engine and the store passes through **verbatim** — that vocabulary
//! is the product's honest answer, and paraphrasing it here would invent a second one.

use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use ratahq_engine::EngineError;
use ratahq_store::StoreError;
use serde::Serialize;
use thiserror::Error;

/// The JSON problem body every failure produces. `kind` and `error` retain the operator shell's
/// original compatibility fields; `type`, `title`, `status`, `code` and `detail` form the stable
/// RFC 9457-style consumer representation.
#[derive(Debug, Serialize)]
pub struct ProblemBody {
    #[serde(rename = "type")]
    pub problem_type: String,
    pub title: &'static str,
    pub status: u16,
    pub code: &'static str,
    pub detail: String,
    pub error: String,
    pub kind: &'static str,
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum ApiError {
    /// No `authorization: Bearer <token>` header, or one that does not match the operator
    /// token this process was started with.
    #[error("operator token missing or invalid")]
    Unauthorized,
    #[error("method not allowed for this route")]
    MethodNotAllowed,
    /// A consumer bearer token is absent or is not the one bounded opaque credential shape.
    /// Deliberately says nothing about whether a token, client, tenant or operation exists.
    #[error("access token missing or invalid")]
    InvalidAccessToken,
    /// The consumer endpoint accepts JSON and no content-sniffed alternative.
    #[error("content type must be application/json")]
    UnsupportedMediaType,
    /// Body size is checked before deserialization or domain work.
    #[error("request body exceeds the endpoint limit")]
    PayloadTooLarge,
    /// Stable service-owned refusal after transport decoding. The code is deliberately separate
    /// from the human detail so wording can become more precise without breaking clients.
    #[error("{detail}")]
    TypedRefusal {
        status: StatusCode,
        code: &'static str,
        detail: String,
    },
    /// Durable state could not be established. Backend detail is logged at the boundary and is
    /// never returned to the consumer.
    #[error("service dependency unavailable")]
    DependencyUnavailable,
    /// A durable write provably did not take effect and the service stayed healthy, so the
    /// identical request may be retried. Same public problem as [`Self::DependencyUnavailable`]
    /// (`503 dependency-unavailable`, same detail) plus a `Retry-After` header.
    #[error("service dependency unavailable")]
    DependencyRetryable,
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
            Self::MethodNotAllowed => (StatusCode::METHOD_NOT_ALLOWED, "method-not-allowed"),
            Self::InvalidAccessToken => (StatusCode::UNAUTHORIZED, "invalid-token"),
            Self::UnsupportedMediaType => {
                (StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported-media-type")
            }
            Self::PayloadTooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "payload-too-large"),
            Self::TypedRefusal { status, code, .. } => (*status, code),
            Self::DependencyUnavailable | Self::DependencyRetryable => {
                (StatusCode::SERVICE_UNAVAILABLE, "dependency-unavailable")
            }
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
            Self::Store(StoreError::IdempotencyConflict { .. }) => {
                (StatusCode::CONFLICT, "idempotency-conflict")
            }
            // Another writer advanced the row. The submitted content was fine and nothing was
            // written, so this is a conflict to resolve by re-reading, not a refusal of content
            // and not a backend fault.
            Self::Store(StoreError::RevisionConflict { .. }) => {
                (StatusCode::CONFLICT, "revision-conflict")
            }
            Self::Store(StoreError::Backend { .. } | StoreError::NotCommitted { .. }) => {
                (StatusCode::SERVICE_UNAVAILABLE, "backend-unavailable")
            }
            Self::Store(StoreError::Serialization { .. }) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "serialization")
            }
            // A journal hole is tampered or corrupted durable truth, never a transient
            // fault: fail closed without a retryable status. The counts it reports
            // carry no infrastructure detail, so the text passes through.
            Self::Store(StoreError::JournalNotGapless { .. }) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "journal-not-gapless")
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
        let retry_after = matches!(
            self,
            Self::DependencyRetryable | Self::Store(StoreError::NotCommitted { .. })
        );
        let error = if matches!(
            self,
            Self::Store(StoreError::Backend { .. } | StoreError::NotCommitted { .. })
        ) {
            crate::telemetry::log(
                crate::telemetry::Level::Error,
                "backend-failure",
                &[("detail", serde_json::Value::from(self.to_string()))],
            );
            "storage backend unavailable".to_owned()
        } else {
            self.to_string()
        };
        let title = status.canonical_reason().unwrap_or("Request refused");
        // The supported consumer middleware replaces this with the configured public issuer.
        // Keeping the adapter hostname-free prevents an invented deployment identifier escaping.
        let problem_type = "about:blank".to_owned();
        let mut response = (
            status,
            Json(ProblemBody {
                problem_type,
                title,
                status: status.as_u16(),
                code: kind,
                detail: error.clone(),
                error,
                kind,
            }),
        )
            .into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        if retry_after {
            response.headers_mut().insert(
                header::RETRY_AFTER,
                HeaderValue::from_static(RETRY_AFTER_SECONDS),
            );
        }
        response
    }
}

/// `Retry-After` delay, in whole seconds, for a write proven not to have taken effect. The
/// failure classes behind it (connection acquisition, a bounded session timeout, exhausted
/// serialization retries) are short-lived; clients retry the identical request, consumer
/// commands through the same idempotency key.
pub const RETRY_AFTER_SECONDS: &str = "1";
