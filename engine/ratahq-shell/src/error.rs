//! Problem+json mapping for the shell.
//!
//! Any `ratahq_consumer_client::Error` carrying an upstream problem `code`
//! from the closed consumer table passes through with the table's canonical
//! status and that code. A local input refusal maps to its closed 4xx code;
//! everything else fails closed to `dependency-unavailable` 503. No new codes are
//! invented, and no request bodies, tokens, or assertions are echoed.

use std::time::Duration;

use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use ratahq_consumer_client::Error as ClientError;
use serde::Serialize;

/// Canonical status for a closed-vocabulary code.
pub fn canonical_status(code: &str) -> Option<StatusCode> {
    ratahq_contract::problem::canonical_status(code)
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

/// Map a consumer-client error onto a closed-vocabulary problem. Known
/// upstream codes pass through with the table's canonical status (not the
/// upstream status, so a weird upstream still fails closed to our table).
/// A refusal of the caller's own input is the 4xx it deserves; everything the
/// caller cannot fix is 503 `dependency-unavailable`. The match is exhaustive: a
/// new client error variant must be classified here.
pub fn map_client_error(error: ClientError) -> (StatusCode, String, String) {
    let input =
        |status: StatusCode, code: &str, detail: &str| (status, code.to_owned(), detail.to_owned());
    let malformed = |detail: &str| input(StatusCode::BAD_REQUEST, "malformed-request", detail);
    match error {
        ClientError::Http { code, detail, .. } => {
            if let Some(code) = code.as_deref()
                && let Some(status) = canonical_status(code)
            {
                let detail = detail.unwrap_or_else(|| "upstream refused the request".to_owned());
                return (status, code.to_owned(), truncate(detail));
            }
            upstream_unavailable()
        }
        ClientError::InvalidOperationId => {
            malformed("operation_id must be 64 lowercase hexadecimal characters")
        }
        ClientError::InvalidContributionIdentifier => {
            malformed("claim or subject identifier is invalid")
        }
        ClientError::InvalidMembershipAccountRef => {
            malformed("membership account reference is invalid")
        }
        ClientError::InvalidMembershipHandle => {
            malformed("membership handle must be 32 lowercase hexadecimal characters")
        }
        ClientError::InvalidExpectedParticipationEpoch | ClientError::InvalidProjectionBinding => {
            malformed("contribution binding is invalid")
        }
        ClientError::InvalidClientId => malformed("client id is invalid"),
        ClientError::InvalidCredential => malformed("client id or client assertion is invalid"),
        ClientError::InvalidIdentityCoordinate => {
            malformed("identity subject, case, proposal kind or decision is invalid")
        }
        ClientError::InvalidRegistrationStatus => {
            malformed("status must be pending, approved, refused or all")
        }
        ClientError::InvalidRegistrationStatusRequest => {
            malformed("registration status request is invalid")
        }
        ClientError::InvalidHistoryQuery
        | ClientError::InvalidHistoryCursor
        | ClientError::InvalidPassportSources => malformed("read query is invalid"),
        ClientError::InvalidPreparedOnboarding | ClientError::PreparedOnboardingMismatch => {
            malformed("onboarding request does not match its application id or idempotency key")
        }
        // The client's message names the offending member path, never a value.
        ClientError::InvalidEvidence(detail) => (
            StatusCode::BAD_REQUEST,
            "malformed-request".to_owned(),
            truncate(detail),
        ),
        ClientError::InvalidIdempotencyKey => input(
            StatusCode::UNPROCESSABLE_ENTITY,
            "idempotency-key-invalid",
            "idempotency key is invalid",
        ),
        ClientError::InvalidPassportLimit => input(
            StatusCode::UNPROCESSABLE_ENTITY,
            "owner-presentation-refused",
            "passport page limit must be from 1 through 200",
        ),
        ClientError::InvalidApplicationId => input(
            StatusCode::UNPROCESSABLE_ENTITY,
            "application-context-invalid",
            "application id is invalid",
        ),
        // Origins, audience, edge root and the process credential are validated at boot, and
        // no request path touches local files; the rest means the upstream could not be
        // reached or its reply could not be trusted.
        ClientError::InvalidOrigin
        | ClientError::InvalidTokenAudience
        | ClientError::InvalidEdgeRoot
        | ClientError::PreparedOnboardingIo(_)
        | ClientError::AlreadyExists
        | ClientError::CredentialPermissions { .. }
        | ClientError::Io(_)
        | ClientError::LocalFileTooLarge { .. }
        | ClientError::Clock
        | ClientError::Random
        | ClientError::Transport
        | ClientError::RefreshDeadline
        | ClientError::ResponseJson
        | ClientError::ResponseTooLarge => upstream_unavailable(),
    }
}

fn upstream_unavailable() -> (StatusCode, String, String) {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        "dependency-unavailable".to_owned(),
        "upstream is unavailable".to_owned(),
    )
}

/// Convert a typed-client failure into the shell problem envelope, keeping an upstream numeric
/// `Retry-After` on a 429 or 503.
pub fn client_error_response(error: ClientError, request_id: &str) -> Response {
    let (status, code, detail, retry_after) = map_client_error_with_retry(error);
    problem_response_with_retry(status, &code, detail, request_id, retry_after)
}

/// Preserve typed-client retry metadata for handlers that must also journal the mapped status
/// and code before returning the problem response.
pub fn map_client_error_with_retry(
    error: ClientError,
) -> (StatusCode, String, String, Option<u64>) {
    let retry_after = match &error {
        ClientError::Http { retry_after, .. } => *retry_after,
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
    if matches!(
        status,
        StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE
    ) && let Some(retry_after) = retry_after
        && let Ok(value) = HeaderValue::from_str(&retry_after.to_string())
    {
        response.headers_mut().insert(header::RETRY_AFTER, value);
    }
    response
}

/// A shell rate-limit refusal: 429 whose `Retry-After` and detail name the real wait, in whole
/// seconds rounded up, at least one.
pub fn rate_limited(code: &str, detail: &str, wait: Duration, request_id: &str) -> Response {
    let seconds = wait
        .as_secs()
        .saturating_add(u64::from(wait.subsec_nanos() > 0))
        .max(1);
    let unit = if seconds == 1 { "second" } else { "seconds" };
    problem_response_with_retry(
        StatusCode::TOO_MANY_REQUESTS,
        code,
        format!("{detail}; retry after {seconds} {unit}"),
        request_id,
        Some(seconds),
    )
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
    response
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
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
    fn retry_after_survives_on_429_and_503_only() {
        for (code, kept) in [
            ("registration-status-capacity-exhausted", true),
            ("dependency-unavailable", true),
            ("operation-not-found", false),
        ] {
            let error = ClientError::Http {
                status: ReqwestStatus::SERVICE_UNAVAILABLE,
                code: Some(code.to_owned()),
                detail: None,
                retry_after: Some(7),
            };
            let response = client_error_response(error, "rqh-test");
            assert_eq!(
                response.headers().get(header::RETRY_AFTER).is_some(),
                kept,
                "{code}"
            );
        }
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
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(code, "dependency-unavailable");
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
            (StatusCode::SERVICE_UNAVAILABLE, "dependency-unavailable")
        );
    }

    #[test]
    fn retry_after_comes_only_from_a_real_delay() {
        let upstream = client_error_response(
            ClientError::Http {
                status: ReqwestStatus::TOO_MANY_REQUESTS,
                code: Some("registration-status-capacity-exhausted".to_owned()),
                detail: Some("status service is limited".to_owned()),
                retry_after: Some(17),
            },
            "rqh-test-request",
        );
        assert_eq!(upstream.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(upstream.headers()[header::RETRY_AFTER], "17");
        let without = client_error_response(
            ClientError::Http {
                status: ReqwestStatus::TOO_MANY_REQUESTS,
                code: Some("registration-queue-exhausted".to_owned()),
                detail: None,
                retry_after: None,
            },
            "rqh-test-request",
        );
        assert_eq!(without.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(without.headers().get(header::RETRY_AFTER).is_none());
        for (wait, seconds) in [
            (Duration::ZERO, "1"),
            (Duration::from_millis(1), "1"),
            (Duration::from_secs(1), "1"),
            (Duration::from_millis(1_001), "2"),
            (Duration::from_secs(600), "600"),
        ] {
            let limited = rate_limited("registration-queue-exhausted", "busy", wait, "rqh-test");
            assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
            assert_eq!(limited.headers()[header::RETRY_AFTER], seconds, "{wait:?}");
        }
    }

    /// Every client error variant, constructed. The `match` has no wildcard, so a new variant
    /// does not compile until it is classified here too; the mapping itself is exhaustive.
    #[test]
    fn every_client_error_variant_has_a_deliberate_status_class() {
        let io = || std::io::Error::other("io");
        let variants = vec![
            ClientError::InvalidCredential,
            ClientError::InvalidOperationId,
            ClientError::InvalidContributionIdentifier,
            ClientError::InvalidMembershipAccountRef,
            ClientError::InvalidMembershipHandle,
            ClientError::InvalidExpectedParticipationEpoch,
            ClientError::InvalidProjectionBinding,
            ClientError::InvalidClientId,
            ClientError::InvalidPassportLimit,
            ClientError::InvalidPassportSources,
            ClientError::InvalidRegistrationStatus,
            ClientError::InvalidHistoryQuery,
            ClientError::InvalidHistoryCursor,
            ClientError::InvalidRegistrationStatusRequest,
            ClientError::InvalidApplicationId,
            ClientError::InvalidIdentityCoordinate,
            ClientError::InvalidIdempotencyKey,
            ClientError::InvalidPreparedOnboarding,
            ClientError::PreparedOnboardingIo(io()),
            ClientError::PreparedOnboardingMismatch,
            ClientError::AlreadyExists,
            ClientError::CredentialPermissions { mode: 0o644 },
            ClientError::Io(io()),
            ClientError::InvalidOrigin,
            ClientError::InvalidTokenAudience,
            ClientError::Clock,
            ClientError::Random,
            ClientError::Transport,
            ClientError::RefreshDeadline,
            ClientError::InvalidEdgeRoot,
            ClientError::Http {
                status: ReqwestStatus::BAD_REQUEST,
                code: None,
                detail: None,
                retry_after: None,
            },
            ClientError::ResponseJson,
            ClientError::ResponseTooLarge,
            ClientError::LocalFileTooLarge { limit: 1 },
            ClientError::InvalidEvidence("`content.envelope` must be an object".to_owned()),
        ];
        for error in variants {
            let caller_input = match &error {
                ClientError::InvalidCredential
                | ClientError::InvalidOperationId
                | ClientError::InvalidContributionIdentifier
                | ClientError::InvalidMembershipAccountRef
                | ClientError::InvalidMembershipHandle
                | ClientError::InvalidExpectedParticipationEpoch
                | ClientError::InvalidProjectionBinding
                | ClientError::InvalidClientId
                | ClientError::InvalidPassportLimit
                | ClientError::InvalidPassportSources
                | ClientError::InvalidRegistrationStatus
                | ClientError::InvalidHistoryQuery
                | ClientError::InvalidHistoryCursor
                | ClientError::InvalidRegistrationStatusRequest
                | ClientError::InvalidApplicationId
                | ClientError::InvalidIdentityCoordinate
                | ClientError::InvalidIdempotencyKey
                | ClientError::InvalidPreparedOnboarding
                | ClientError::PreparedOnboardingMismatch
                | ClientError::InvalidEvidence(_) => true,
                ClientError::PreparedOnboardingIo(_)
                | ClientError::AlreadyExists
                | ClientError::CredentialPermissions { .. }
                | ClientError::Io(_)
                | ClientError::InvalidOrigin
                | ClientError::InvalidTokenAudience
                | ClientError::Clock
                | ClientError::Random
                | ClientError::Transport
                | ClientError::RefreshDeadline
                | ClientError::InvalidEdgeRoot
                | ClientError::Http { .. }
                | ClientError::ResponseJson
                | ClientError::ResponseTooLarge
                | ClientError::LocalFileTooLarge { .. } => false,
            };
            let label = format!("{error:?}");
            let (status, code, _) = map_client_error(error);
            if caller_input {
                assert!(status.is_client_error(), "{label}: {status}");
                assert_eq!(
                    canonical_status(&code),
                    Some(status),
                    "{label}: {code} is not a registered code at its canonical status"
                );
            } else {
                assert_eq!(
                    (status, code.as_str()),
                    (StatusCode::SERVICE_UNAVAILABLE, "dependency-unavailable"),
                    "{label}"
                );
            }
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
