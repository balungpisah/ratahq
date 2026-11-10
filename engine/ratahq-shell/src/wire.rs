//! Transport-independent shell wire helpers.
//!
//! These helpers own request-shape parsing, generated idempotency keys, bounded upstream
//! admission, and the normal BFF response mapping. Role handlers still own their gates,
//! body types, journal entries, and any response-header policy specific to their workflow.

use std::future::Future;

use axum::{
    Json,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use ratahq_consumer_client::Error as ClientError;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{
    app::ShellState,
    error::{map_client_error_with_retry, problem_response, problem_response_with_retry},
    request_id::RequestId,
};

/// Parse a declared JSON body: the `Content-Type` must be `application/json` (415 otherwise)
/// and the body must be the declared shape (400 otherwise).
pub(crate) fn parse_json<T: DeserializeOwned>(
    headers: &HeaderMap,
    body: &[u8],
    request_id: &RequestId,
) -> Result<T, Box<Response>> {
    if !is_json(headers) {
        return Err(Box::new(problem_response(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported-media-type",
            "content type must be application/json".to_owned(),
            request_id.as_str(),
        )));
    }
    serde_json::from_slice(body).map_err(|_| Box::new(malformed_body(request_id)))
}

pub(crate) fn malformed_body(request_id: &RequestId) -> Response {
    problem_response(
        StatusCode::BAD_REQUEST,
        "malformed-request",
        "request body is not the declared shape".to_owned(),
        request_id.as_str(),
    )
}

/// The caller's idempotency key, checked against the contract grammar, or a fresh one.
pub(crate) fn idempotency_key(
    value: Option<String>,
    request_id: &RequestId,
) -> Result<String, Box<Response>> {
    match value {
        Some(key) => required_idempotency_key(key, request_id),
        None => ratahq_consumer_client::generate_idempotency_key().map_err(|_| {
            Box::new(problem_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "dependency-unavailable",
                "could not create an idempotency key".to_owned(),
                request_id.as_str(),
            ))
        }),
    }
}

/// An idempotency key the browser must supply, checked against the contract grammar.
pub(crate) fn required_idempotency_key(
    key: String,
    request_id: &RequestId,
) -> Result<String, Box<Response>> {
    if ratahq_contract::valid_idempotency_key(&key) {
        Ok(key)
    } else {
        Err(Box::new(problem_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "idempotency-key-invalid",
            "idempotency key is invalid".to_owned(),
            request_id.as_str(),
        )))
    }
}

pub(crate) fn capacity_problem(request_id: &RequestId) -> Response {
    problem_response(
        StatusCode::SERVICE_UNAVAILABLE,
        "dependency-unavailable",
        "upstream request capacity is exhausted".to_owned(),
        request_id.as_str(),
    )
}

/// The browser response for one upstream result; a success echoes the idempotency key the
/// write used.
pub(crate) fn upstream_response(
    result: Result<Value, ClientError>,
    idempotency_key: Option<String>,
    request_id: &RequestId,
) -> Response {
    match result {
        Ok(value) => {
            let mut response = (StatusCode::OK, Json(value)).into_response();
            if let Some(key) = idempotency_key
                && let Ok(header_value) = key.parse()
            {
                response
                    .headers_mut()
                    .insert("idempotency-key", header_value);
            }
            response
        }
        Err(error) => crate::error::client_error_response(error, request_id.as_str()),
    }
}

/// One journaled upstream call: take an upstream permit, make the call, map the outcome, and
/// tell `journal` the status, the closed code of a refusal, and the success body. A refused
/// permit is journaled as `503 dependency-unavailable`.
pub(crate) async fn write<F, Fut, J>(
    state: &ShellState,
    request_id: &RequestId,
    journal: J,
    call: F,
) -> Response
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<Value, ClientError>>,
    J: Fn(StatusCode, Option<&str>, Option<&Value>),
{
    let Ok(_permit) = state.try_upstream_permit() else {
        journal(
            StatusCode::SERVICE_UNAVAILABLE,
            Some("dependency-unavailable"),
            None,
        );
        return capacity_problem(request_id);
    };
    match call().await {
        Ok(value) => {
            journal(StatusCode::OK, None, Some(&value));
            (StatusCode::OK, Json(value)).into_response()
        }
        Err(error) => {
            let (status, code, detail, retry_after) = map_client_error_with_retry(error);
            journal(status, Some(&code), None);
            problem_response_with_retry(status, &code, detail, request_id.as_str(), retry_after)
        }
    }
}

/// One upstream call that leaves no journal entry.
pub(crate) async fn read<F, Fut>(state: &ShellState, request_id: &RequestId, call: F) -> Response
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<Value, ClientError>>,
{
    write(state, request_id, |_, _, _| {}, call).await
}

fn is_json(headers: &HeaderMap) -> bool {
    let Some(value) = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let media_type = value
        .split_once(';')
        .map_or(value, |(media, _)| media)
        .trim();
    media_type.eq_ignore_ascii_case("application/json")
}
