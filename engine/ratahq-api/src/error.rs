//! One error type for the HTTP adapter, and its single mapping onto HTTP.
//!
//! The adapter decides no outcome: every failure it reports was produced by the owning service
//! or by the transport itself (a body that is not the declared JSON, an unsupported media type, a
//! missing or invalid bearer token). Service refusals arrive already mapped to their registered
//! public code and bounded detail.

use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use thiserror::Error;

/// The internal RFC 9457-style problem body every failure produces. The consumer middleware
/// replaces the internal `about:blank` type with the governed public type and adds `request_id`.
#[derive(Debug, Serialize)]
pub struct ProblemBody {
    #[serde(rename = "type")]
    pub problem_type: String,
    pub title: &'static str,
    pub status: u16,
    pub code: &'static str,
    pub detail: String,
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum ApiError {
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
    /// The requested resource or route does not exist.
    #[error("{resource} not found")]
    NotFound { resource: String },
    /// The request body or query string is not the declared shape. This includes a value
    /// that fails an engine identifier's own deserialization guard: that refusal happens
    /// while decoding the transport payload, before any domain call exists.
    #[error("malformed request: {reason}")]
    MalformedRequest { reason: String },
}

impl ApiError {
    /// The status this failure maps to, and the machine-readable problem code reported with it.
    pub fn status_and_code(&self) -> (StatusCode, &'static str) {
        match self {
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
            Self::MalformedRequest { .. } => (StatusCode::BAD_REQUEST, "malformed-request"),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = self.status_and_code();
        let retry_after = matches!(
            self,
            Self::DependencyRetryable
                | Self::TypedRefusal {
                    code: "registration-capacity-exhausted",
                    ..
                }
        );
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
                code,
                detail: self.to_string(),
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::BTreeSet;

    use axum::body::to_bytes;

    use super::*;

    #[tokio::test]
    async fn problem_response_contains_only_canonical_fields() {
        let response = ApiError::MalformedRequest {
            reason: "invalid input".to_owned(),
        }
        .into_response();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/problem+json"
        );
        let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let keys = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();
        assert_eq!(
            keys,
            BTreeSet::from(["type", "title", "status", "code", "detail"])
        );
        assert_eq!(value["type"], "about:blank");
        assert_eq!(value["status"], 400);
        assert_eq!(value["code"], "malformed-request");
    }
}
