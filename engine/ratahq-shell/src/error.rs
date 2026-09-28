//! Problem+json mapping for the shell.
//!
//! Any `ratahq_consumer_client::Error` carrying an upstream problem `code`
//! from the closed consumer table passes through with the table's canonical
//! status and that code. Everything else fails closed to
//! `upstream-unavailable` 502. No new codes are invented for upstream
//! failures, and no request bodies, tokens, or assertions are echoed.

use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

/// Mirror of `ratahq_api::consumer::CONSUMER_PROBLEM_CODES`. A drift test
/// (`tests/problem_codes_drift.rs`-equivalent unit test in this crate's test
/// target via dev-dependency on `ratahq-api`) asserts equality; the prod
/// binary stays free of the whole `ratahq-api` dependency tree.
pub const CONSUMER_PROBLEM_CODES: &[(&str, u16)] = &[
    ("malformed-request", 400),
    ("invalid-client", 401),
    ("invalid-token", 401),
    ("access-denied", 403),
    ("access_token_scope_insufficient", 403),
    ("workload_authority_revoked", 403),
    ("not-found", 404),
    ("operation-not-found", 404),
    ("claim-not-found", 404),
    ("registration-request-not-found", 404),
    ("history-event-not-found", 404),
    ("method-not-allowed", 405),
    ("idempotency-conflict", 409),
    ("idempotency-window-stale", 409),
    ("client_registration_conflict", 409),
    ("workload_authority_stale", 409),
    ("client-lifecycle-stale", 409),
    ("authority-stale", 409),
    ("participation-epoch-mismatch", 409),
    ("claim-conflict", 409),
    ("lifecycle-event-conflict", 409),
    ("registration-request-pending", 409),
    ("application-already-registered", 409),
    ("registration-decision-conflict", 409),
    ("permit-stale", 409),
    ("payload-too-large", 413),
    ("unsupported-media-type", 415),
    ("application-onboarding-closed", 422),
    ("client-lifecycle-epoch-exhausted", 422),
    ("request-refused", 422),
    ("application-onboarding-not-approved", 422),
    ("client-lifecycle-self-refused", 422),
    ("application-context-invalid", 422),
    ("application-context-mismatch", 422),
    ("application-not-active", 422),
    ("input-bound-exceeded", 422),
    ("idempotency-key-invalid", 422),
    ("typed-claim-invalid", 422),
    ("lifecycle-transition-invalid", 422),
    ("owner-presentation-refused", 422),
    ("projection-count-exhausted", 422),
    ("registration-request-invalid", 422),
    ("registration-decision-invalid", 422),
    ("history-query-invalid", 422),
    ("first-party-roster-entry-absent", 422),
    ("engine-duplicate-subject", 422),
    ("engine-empty-subject-set", 422),
    ("admission-no-admissible-evidence", 422),
    ("admission-policy-absent", 422),
    ("admission-authority-threshold-unmet", 422),
    ("engine-empty-anchor-set", 422),
    ("engine-unknown-anchor-subject", 422),
    ("engine-duplicate-anchor-designation", 422),
    ("engine-non-positive-anchor-weight", 422),
    ("engine-unknown-observation-endpoint", 422),
    ("engine-self-observation", 422),
    ("engine-unobserved-count", 422),
    ("engine-conflicting-duplicate-observation", 422),
    ("assertion-replay-capacity-exhausted", 429),
    ("access-token-capacity-exhausted", 429),
    ("registration-status-capacity-exhausted", 429),
    ("registration-queue-exhausted", 429),
    ("registration-status-invalid", 422),
    ("registration-status-not-found", 404),
    ("registration-capacity-exhausted", 503),
    ("dependency-unavailable", 503),
    ("serialization", 500),
];

/// Canonical status for a closed-vocabulary code.
pub fn canonical_status(code: &str) -> Option<StatusCode> {
    CONSUMER_PROBLEM_CODES
        .iter()
        .find_map(|(candidate, status)| (*candidate == code).then_some(*status))
        .and_then(|status| StatusCode::from_u16(status).ok())
}

#[derive(Debug, Serialize)]
struct ProblemBody {
    #[serde(rename = "type")]
    problem_type: &'static str,
    title: &'static str,
    status: u16,
    code: String,
    detail: String,
    request_id: String,
}

/// A shell-level failure with an explicit closed-vocabulary code.
pub struct ShellProblem {
    pub status: StatusCode,
    pub code: &'static str,
    pub detail: String,
}

impl ShellProblem {
    pub fn new(status: StatusCode, code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            status,
            code,
            detail: detail.into(),
        }
    }

    pub fn malformed(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "malformed-request", detail)
    }

    pub fn into_response_with_id(self, request_id: &str) -> Response {
        problem_response(self.status, self.code, self.detail, request_id)
    }
}

/// Map a consumer-client error onto a closed-vocabulary problem. Known
/// upstream codes pass through with the table's canonical status (not the
/// upstream status, so a weird upstream still fails closed to our table).
/// Anything without a known code becomes 502 `upstream-unavailable`.
pub fn map_client_error(error: ratahq_consumer_client::Error) -> (StatusCode, String, String) {
    match error {
        ratahq_consumer_client::Error::Http { code, detail, .. } => {
            if let Some(code) = code.as_deref()
                && let Some(status) = canonical_status(code)
            {
                let detail = detail.unwrap_or_else(|| "upstream refused the request".to_owned());
                return (status, code.to_owned(), truncate(detail));
            }
            (
                StatusCode::BAD_GATEWAY,
                "upstream-unavailable".to_owned(),
                "upstream is unavailable".to_owned(),
            )
        }
        ratahq_consumer_client::Error::InvalidOperationId => (
            StatusCode::BAD_REQUEST,
            "malformed-request".to_owned(),
            "operation_id must be 64 lowercase hexadecimal characters".to_owned(),
        ),
        ratahq_consumer_client::Error::InvalidContributionIdentifier => (
            StatusCode::BAD_REQUEST,
            "malformed-request".to_owned(),
            "claim or subject identifier is invalid".to_owned(),
        ),
        ratahq_consumer_client::Error::InvalidExpectedParticipationEpoch
        | ratahq_consumer_client::Error::InvalidProjectionBinding => (
            StatusCode::BAD_REQUEST,
            "malformed-request".to_owned(),
            "contribution binding is invalid".to_owned(),
        ),
        ratahq_consumer_client::Error::InvalidIdempotencyKey => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "idempotency-key-invalid".to_owned(),
            "idempotency key is invalid".to_owned(),
        ),
        ratahq_consumer_client::Error::InvalidPassportLimit => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "owner-presentation-refused".to_owned(),
            "passport page limit must be from 1 through 200".to_owned(),
        ),
        ratahq_consumer_client::Error::InvalidApplicationId => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "application-context-invalid".to_owned(),
            "application id is invalid".to_owned(),
        ),
        ratahq_consumer_client::Error::InvalidRegistrationStatus => (
            StatusCode::BAD_REQUEST,
            "malformed-request".to_owned(),
            "status must be pending, approved, refused or all".to_owned(),
        ),
        // Local credential/origin misconfiguration cannot happen per-request
        // after a successful boot; transport and clock faults mean the
        // upstream could not be reached or its reply could not be trusted.
        _ => (
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable".to_owned(),
            "upstream is unavailable".to_owned(),
        ),
    }
}

/// Convert a typed-client failure into the shell problem envelope while retaining an upstream
/// numeric `Retry-After` when the response was retryable. The ordinary problem mapping still
/// supplies a safe closed-code default when the upstream omitted the header.
pub fn client_error_response(error: ratahq_consumer_client::Error, request_id: &str) -> Response {
    let (status, code, detail, retry_after) = map_client_error_with_retry(error);
    problem_response_with_retry(status, &code, detail, request_id, retry_after)
}

/// Preserve typed-client retry metadata for handlers that must also journal the mapped status
/// and code before returning the problem response.
pub fn map_client_error_with_retry(
    error: ratahq_consumer_client::Error,
) -> (StatusCode, String, String, Option<u64>) {
    let retry_after = match &error {
        ratahq_consumer_client::Error::Http { retry_after, .. } => *retry_after,
        _ => None,
    };
    let (status, code, detail) = map_client_error(error);
    (status, code, detail, retry_after)
}

pub fn problem_response_with_retry(
    status: StatusCode,
    code: &str,
    detail: String,
    request_id: &str,
    retry_after: Option<u64>,
) -> Response {
    let mut response = problem_response(status, code, detail, request_id);
    if status == StatusCode::TOO_MANY_REQUESTS
        && let Some(retry_after) = retry_after
        && let Ok(value) = HeaderValue::from_str(&retry_after.to_string())
    {
        response.headers_mut().insert(header::RETRY_AFTER, value);
    }
    response
}

fn truncate(detail: String) -> String {
    if detail.chars().count() > 512 {
        detail.chars().take(512).collect()
    } else {
        detail
    }
}

pub fn problem_response(
    status: StatusCode,
    code: &str,
    detail: String,
    request_id: &str,
) -> Response {
    let title = status.canonical_reason().unwrap_or("Request refused");
    let body = ProblemBody {
        problem_type: "about:blank",
        title,
        status: status.as_u16(),
        code: code.to_owned(),
        detail,
        request_id: request_id.to_owned(),
    };
    let mut response = (status, Json(body)).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    // Preserve a useful retry contract even though the typed client exposes
    // upstream problem bodies rather than transport headers. Filing capacity
    // follows the public queue's one-per-ten-minute budget; applicant status
    // capacity follows its 30-second polling bucket.
    if status == StatusCode::TOO_MANY_REQUESTS {
        let retry_after = match code {
            "registration-queue-exhausted" => "600",
            "registration-status-capacity-exhausted" => "30",
            _ => "1",
        };
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from_static(retry_after));
    }
    response
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use ratahq_consumer_client::Error as ClientError;
    use reqwest::StatusCode as ReqwestStatus;

    #[test]
    fn known_upstream_code_uses_table_status_not_upstream_status() {
        // Upstream claims 200 with a known code: we still emit the table status.
        let error = ClientError::Http {
            status: ReqwestStatus::OK,
            code: Some("operation-not-found".to_owned()),
            detail: Some("gone".to_owned()),
            retry_after: None,
        };
        let (status, code, detail) = map_client_error(error);
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(code, "operation-not-found");
        assert_eq!(detail, "gone");
    }

    #[test]
    fn unknown_upstream_code_collapses_to_upstream_unavailable() {
        let error = ClientError::Http {
            status: ReqwestStatus::IM_A_TEAPOT,
            code: Some("future-unreviewed-code".to_owned()),
            detail: Some("must not become public".to_owned()),
            retry_after: None,
        };
        let (status, code, detail) = map_client_error(error);
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        assert_eq!(code, "upstream-unavailable");
        assert!(!detail.contains("must not become public"));
    }

    #[test]
    fn missing_code_collapses_to_upstream_unavailable() {
        let error = ClientError::Http {
            status: ReqwestStatus::SERVICE_UNAVAILABLE,
            code: None,
            detail: None,
            retry_after: None,
        };
        let (status, code, _) = map_client_error(error);
        assert_eq!(
            (status, code.as_str()),
            (StatusCode::BAD_GATEWAY, "upstream-unavailable")
        );
    }

    #[test]
    fn rate_limit_problems_carry_retry_after() {
        let filing = problem_response(
            StatusCode::TOO_MANY_REQUESTS,
            "registration-queue-exhausted",
            "queue is full".to_owned(),
            "rqh-test-request",
        );
        assert_eq!(filing.headers()[header::RETRY_AFTER], "600");

        let short = problem_response(
            StatusCode::TOO_MANY_REQUESTS,
            "status-capacity-exhausted",
            "status checks are limited".to_owned(),
            "rqh-test-request",
        );
        assert_eq!(short.headers()[header::RETRY_AFTER], "1");

        let upstream_status = problem_response(
            StatusCode::TOO_MANY_REQUESTS,
            "registration-status-capacity-exhausted",
            "status service is limited".to_owned(),
            "rqh-test-request",
        );
        assert_eq!(upstream_status.headers()[header::RETRY_AFTER], "30");

        let (status, code, _) = map_client_error(ClientError::Http {
            status: ReqwestStatus::TOO_MANY_REQUESTS,
            code: Some("registration-status-capacity-exhausted".to_owned()),
            detail: Some("status service is limited".to_owned()),
            retry_after: None,
        });
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(code, "registration-status-capacity-exhausted");
    }

    #[test]
    fn local_input_errors_map_to_closed_codes() {
        let (status, code, _) = map_client_error(ClientError::InvalidOperationId);
        assert_eq!(
            (status, code.as_str()),
            (StatusCode::BAD_REQUEST, "malformed-request")
        );
        let (status, code, _) = map_client_error(ClientError::InvalidIdempotencyKey);
        assert_eq!(
            (status, code.as_str()),
            (StatusCode::UNPROCESSABLE_ENTITY, "idempotency-key-invalid")
        );
        let (status, code, _) = map_client_error(ClientError::InvalidPassportLimit);
        assert_eq!(
            (status, code.as_str()),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                "owner-presentation-refused"
            )
        );
        assert!(canonical_status("idempotency-key-invalid").is_some());
        assert!(canonical_status("application-context-invalid").is_some());
    }

    #[test]
    fn transport_faults_are_502_without_new_codes() {
        for error in [
            ClientError::Transport,
            ClientError::ResponseJson,
            ClientError::Clock,
        ] {
            let (status, code, _) = map_client_error(error);
            assert_eq!(status, StatusCode::BAD_GATEWAY);
            assert_eq!(code, "upstream-unavailable");
        }
    }

    #[tokio::test]
    async fn remediation_sec_13_problem_json_echoes_only_the_supplied_id() {
        let response = problem_response(
            StatusCode::NOT_FOUND,
            "not-found",
            "route not found".to_owned(),
            "rqh-00000000000000ab",
        );
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
        let bytes = axum::body::to_bytes(response.into_body(), 16 * 1024)
            .await
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["request_id"], "rqh-00000000000000ab");
        assert_eq!(body["code"], "not-found");
    }
}
