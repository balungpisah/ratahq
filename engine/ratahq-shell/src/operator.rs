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
    http::{HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use crate::{
    app::ShellState,
    config::constant_time_eq,
    console::{ACTIVITY_CAPACITY, OPERATION_CAPACITY, extract_operation_id, extract_state},
    error::{map_client_error, problem_response},
    extract::{ShellBody, ShellPath},
    request_id::RequestId,
};

const DEFAULT_ACTIVITY_LIMIT: usize = 100;
const MAX_QUERY_BYTES: usize = 8 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnboardBody {
    pub application_id: String,
    pub idempotency_key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ActivityQuery {
    after: Option<u64>,
    limit: Option<usize>,
}

pub fn check_bearer(headers: &HeaderMap, expected: &[u8]) -> bool {
    // Exactly one Authorization header, as the API extractor requires: a duplicate
    // means the request is ambiguous about which credential it presents.
    let mut values = headers.get_all(axum::http::header::AUTHORIZATION).iter();
    let presented = values.next().and_then(|value| {
        if values.next().is_some() {
            return None;
        }
        value.to_str().ok().and_then(|value| {
            let (scheme, token) = value.split_once(' ')?;
            scheme.eq_ignore_ascii_case("Bearer").then_some(token)
        })
    });
    presented.is_some_and(|token| constant_time_eq(token.as_bytes(), expected))
}

fn role_disabled(request_id: &RequestId) -> Response {
    problem_response(
        StatusCode::NOT_FOUND,
        "not-found",
        "operator role is not enabled".to_owned(),
        request_id.as_str(),
    )
}

/// The one operator gate: role absent is `404 not-found`; a missing or wrong bearer is
/// `401 invalid-token`. The refusal is boxed because a `Response` is large.
fn gate(
    state: &ShellState,
    headers: &HeaderMap,
    request_id: &RequestId,
) -> Result<(), Box<Response>> {
    let Some(expected) = state.operator_token() else {
        return Err(Box::new(role_disabled(request_id)));
    };
    if !check_bearer(headers, expected) {
        return Err(Box::new(problem_response(
            StatusCode::UNAUTHORIZED,
            "invalid-token",
            "operator token missing or invalid".to_owned(),
            request_id.as_str(),
        )));
    }
    Ok(())
}

pub async fn status(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    let console = state.console();
    let body = serde_json::json!({
        "base_url": state.base_url(),
        "token_audience": state.token_audience(),
        "client_id": state.client_id(),
        "key_id": state.key_id(),
        "management_enabled": state.management_enabled(),
        "version": env!("CARGO_PKG_VERSION"),
        "started_at_unix_seconds": console.started_at_unix_seconds(),
        "uptime_seconds": console.uptime_seconds(),
    });
    (StatusCode::OK, Json(body)).into_response()
}

pub async fn readiness(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    let Some(sample) = state.sample().await else {
        return role_disabled(&request_id);
    };
    let (process, process_error) = match &sample.process {
        Ok(metrics) => (
            serde_json::json!({
                "version": metrics.version,
                "started_at_unix_seconds": metrics.started_at_unix_seconds,
                "components": metrics.components,
                "clock_drift_seconds": metrics.clock_drift_seconds,
                "clock_steps": {
                    "backward": metrics.clock_steps_backward.unwrap_or(0),
                    "forward": metrics.clock_steps_forward.unwrap_or(0),
                },
            }),
            serde_json::Value::Null,
        ),
        Err(error) => (serde_json::Value::Null, serde_json::json!(error)),
    };
    let console = state.console();
    let body = serde_json::json!({
        "observed_at_unix_ms": sample.observed_at_unix_ms,
        "shell": {
            "state": "live",
            "version": env!("CARGO_PKG_VERSION"),
            "started_at_unix_seconds": console.started_at_unix_seconds(),
        },
        "probes": sample.probes,
        "process": process,
        "process_error": process_error,
    });
    (StatusCode::OK, Json(body)).into_response()
}

pub async fn traffic(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    let Some(sample) = state.sample().await else {
        return role_disabled(&request_id);
    };
    let body = match &sample.process {
        Ok(metrics) => serde_json::json!({
            "observed_at_unix_ms": sample.observed_at_unix_ms,
            "available": true,
            "error": null,
            "requests": metrics.requests,
            "problems": metrics.problems,
            "latency": metrics.latency,
        }),
        Err(error) => serde_json::json!({
            "observed_at_unix_ms": sample.observed_at_unix_ms,
            "available": false,
            "error": error,
            "requests": [],
            "problems": [],
            "latency": [],
        }),
    };
    (StatusCode::OK, Json(body)).into_response()
}

pub async fn alerts(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    let Some(sample) = state.sample().await else {
        return role_disabled(&request_id);
    };
    let body = serde_json::json!({
        "observed_at_unix_ms": sample.observed_at_unix_ms,
        "source": "shell-derived",
        "alerts": sample.alerts,
    });
    (StatusCode::OK, Json(body)).into_response()
}

/// The query is parsed after the gate so an unauthenticated caller learns nothing about it.
pub async fn activity(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    let malformed = |detail: &str| {
        problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            detail.to_owned(),
            request_id.as_str(),
        )
    };
    if uri
        .query()
        .is_some_and(|query| query.len() > MAX_QUERY_BYTES)
    {
        return malformed("query exceeds the configured limit");
    }
    let Ok(axum::extract::Query(query)) = axum::extract::Query::<ActivityQuery>::try_from_uri(&uri)
    else {
        return malformed("query is not the declared shape");
    };
    let limit = query.limit.unwrap_or(DEFAULT_ACTIVITY_LIMIT);
    if !(1..=ACTIVITY_CAPACITY).contains(&limit) {
        return malformed("limit must be from 1 through 500");
    }
    let console = state.console();
    let (events, latest_seq) = console.activity_page(query.after.unwrap_or(0), limit);
    let body = serde_json::json!({
        "events": events,
        "latest_seq": latest_seq,
        "capacity": ACTIVITY_CAPACITY,
        "since_unix_ms": console.started_at_unix_ms(),
    });
    (StatusCode::OK, Json(body)).into_response()
}

pub async fn operations(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    let body = serde_json::json!({
        "operations": state.console().operations(),
        "capacity": OPERATION_CAPACITY,
    });
    (StatusCode::OK, Json(body)).into_response()
}

pub async fn onboard(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    let Some(mgmt) = state.management_client() else {
        return role_disabled(&request_id);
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
    let console = state.console();
    let application_id = parsed.application_id.clone();
    let refuse = |status: StatusCode, code: &str, detail: String| {
        console.record_onboard(
            &application_id,
            status.as_u16(),
            Some(code.to_owned()),
            request_id.as_str(),
            None,
            None,
        );
        problem_response(status, code, detail, request_id.as_str())
    };
    let Ok(permit) = state.try_upstream_permit() else {
        return refuse(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "upstream request capacity is exhausted".to_owned(),
        );
    };
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        mgmt.onboard(&parsed.application_id, Some(&parsed.idempotency_key))
    })
    .await;
    match result {
        Ok(Ok(value)) => {
            console.record_onboard(
                &application_id,
                StatusCode::OK.as_u16(),
                None,
                request_id.as_str(),
                extract_operation_id(&value),
                extract_state(&value),
            );
            (StatusCode::OK, Json(value)).into_response()
        }
        Ok(Err(error)) => {
            let (status, code, detail) = map_client_error(error);
            refuse(status, &code, detail)
        }
        Err(_) => refuse(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
        ),
    }
}

pub async fn operation(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath(operation_id): ShellPath<String>,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    let Some(mgmt) = state.management_client() else {
        return role_disabled(&request_id);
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
    let lookup_id = operation_id.clone();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        mgmt.get_management_operation(&lookup_id)
    })
    .await;
    match result {
        Ok(Ok(value)) => {
            state
                .console()
                .record_operation_check(&operation_id, extract_state(&value));
            (StatusCode::OK, Json(value)).into_response()
        }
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

    #[test]
    fn bearer_check_refuses_duplicate_authorization_headers() {
        let expected = b"operator-secret-token-value";
        for second in [
            "Bearer operator-secret-token-value",
            "Bearer wrong-token-value-here",
        ] {
            let mut headers = headers_with("Bearer operator-secret-token-value");
            headers.append(axum::http::header::AUTHORIZATION, second.parse().unwrap());
            assert!(!check_bearer(&headers, expected), "second: {second}");
        }
    }
}
