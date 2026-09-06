//! Operator-role bearer gate and handlers.
//!
//! The operator role exists only when `RATAHQ_SHELL_MANAGEMENT_BASE_URL` and
//! `RATAHQ_SHELL_OPERATOR_TOKEN_FILE` were both set at boot. The bearer
//! secret is compared in constant time; failures are 401 with the closed
//! `invalid-token` code. When management is unset, every operator route is
//! 404 `not-found` (the role does not exist).

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use crate::{
    app::ShellState,
    config::constant_time_eq,
    error::{map_client_error, problem_response},
    extract::{ShellBody, ShellPath},
    request_id::RequestId,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnboardBody {
    pub application_id: String,
    pub idempotency_key: String,
}

pub fn check_bearer(headers: &HeaderMap, expected: &[u8]) -> bool {
    let presented = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| {
            let (scheme, token) = value.split_once(' ')?;
            scheme.eq_ignore_ascii_case("Bearer").then_some(token)
        });
    presented.is_some_and(|token| constant_time_eq(token.as_bytes(), expected))
}

pub async fn status(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
) -> Response {
    let Some(expected) = state.operator_token() else {
        return problem_response(
            StatusCode::NOT_FOUND,
            "not-found",
            "operator role is not enabled".to_owned(),
            request_id.as_str(),
        );
    };
    if !check_bearer(&headers, expected) {
        return problem_response(
            StatusCode::UNAUTHORIZED,
            "invalid-token",
            "operator token missing or invalid".to_owned(),
            request_id.as_str(),
        );
    }
    let body = serde_json::json!({
        "base_url": state.base_url(),
        "token_audience": state.token_audience(),
        "client_id": state.client_id(),
        "key_id": state.key_id(),
        "management_enabled": state.management_enabled(),
        "version": env!("CARGO_PKG_VERSION"),
    });
    (StatusCode::OK, Json(body)).into_response()
}

pub async fn onboard(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let Some(expected) = state.operator_token() else {
        return problem_response(
            StatusCode::NOT_FOUND,
            "not-found",
            "operator role is not enabled".to_owned(),
            request_id.as_str(),
        );
    };
    if !check_bearer(&headers, expected) {
        return problem_response(
            StatusCode::UNAUTHORIZED,
            "invalid-token",
            "operator token missing or invalid".to_owned(),
            request_id.as_str(),
        );
    }
    let Some(mgmt) = state.management_client() else {
        return problem_response(
            StatusCode::NOT_FOUND,
            "not-found",
            "operator role is not enabled".to_owned(),
            request_id.as_str(),
        );
    };
    let parsed: Result<OnboardBody, _> = serde_json::from_slice(&body);
    let Ok(parsed) = parsed else {
        return problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "request body is not the declared shape".to_owned(),
            request_id.as_str(),
        );
    };
    if !crate::config::valid_idempotency_key(&parsed.idempotency_key) {
        return problem_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "idempotency-key-invalid",
            "idempotency key is invalid".to_owned(),
            request_id.as_str(),
        );
    }
    let Ok(permit) = state.try_upstream_permit() else {
        return problem_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "upstream request capacity is exhausted".to_owned(),
            request_id.as_str(),
        );
    };
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        mgmt.onboard(&parsed.application_id, Some(&parsed.idempotency_key))
    })
    .await;
    match result {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => {
            let (status, code, detail) = map_client_error(error);
            problem_response(status, &code, detail, request_id.as_str())
        }
        Err(_) => problem_response(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            request_id.as_str(),
        ),
    }
}

pub async fn operation(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath(operation_id): ShellPath<String>,
) -> Response {
    let Some(expected) = state.operator_token() else {
        return problem_response(
            StatusCode::NOT_FOUND,
            "not-found",
            "operator role is not enabled".to_owned(),
            request_id.as_str(),
        );
    };
    if !check_bearer(&headers, expected) {
        return problem_response(
            StatusCode::UNAUTHORIZED,
            "invalid-token",
            "operator token missing or invalid".to_owned(),
            request_id.as_str(),
        );
    }
    let Some(mgmt) = state.management_client() else {
        return problem_response(
            StatusCode::NOT_FOUND,
            "not-found",
            "operator role is not enabled".to_owned(),
            request_id.as_str(),
        );
    };
    if !crate::config::valid_operation_id(&operation_id) {
        return problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "operation_id must be 64 lowercase hexadecimal characters".to_owned(),
            request_id.as_str(),
        );
    }
    let Ok(permit) = state.try_upstream_permit() else {
        return problem_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "upstream request capacity is exhausted".to_owned(),
            request_id.as_str(),
        );
    };
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        mgmt.get_management_operation(&operation_id)
    })
    .await;
    match result {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => {
            let (status, code, detail) = map_client_error(error);
            problem_response(status, &code, detail, request_id.as_str())
        }
        Err(_) => problem_response(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            request_id.as_str(),
        ),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn headers_with(auth: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(axum::http::header::AUTHORIZATION, auth.parse().unwrap());
        headers
    }

    #[test]
    fn bearer_check_is_scheme_insensitive_token_sensitive() {
        let expected = b"operator-secret-token-value";
        assert!(check_bearer(
            &headers_with("Bearer operator-secret-token-value"),
            expected
        ));
        assert!(check_bearer(
            &headers_with("bearer operator-secret-token-value"),
            expected
        ));
        assert!(check_bearer(
            &headers_with("BEARER operator-secret-token-value"),
            expected
        ));
        assert!(!check_bearer(
            &headers_with("Bearer wrong-token-value-here"),
            expected
        ));
        assert!(!check_bearer(
            &headers_with("Token operator-secret-token-value"),
            expected
        ));
        assert!(!check_bearer(&HeaderMap::new(), expected));
    }
}
