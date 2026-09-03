//! Demo role: unauthenticated, rate-limited trust submission and polling.
//!
//! The demo role never touches management routes: it holds only the public
//! upstream client. Request bodies are bounded (1 MiB layer) and never
//! logged.

use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use crate::{
    app::ShellState,
    config::{generate_idempotency_key, valid_idempotency_key, valid_operation_id},
    error::{map_client_error, problem_response},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmitBody {
    operation: serde_json::Value,
    idempotency_key: Option<String>,
}

pub async fn submit(State(state): State<ShellState>, headers: HeaderMap, body: Bytes) -> Response {
    let request_id = state.request_id();
    if !is_json(&headers) {
        return problem_response(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported-media-type",
            "content type must be application/json".to_owned(),
            &request_id,
        );
    }
    let parsed: Result<SubmitBody, _> = serde_json::from_slice(&body);
    let Ok(parsed) = parsed else {
        return problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "request body is not the declared shape".to_owned(),
            &request_id,
        );
    };
    let key = match parsed.idempotency_key {
        Some(key) => {
            if !valid_idempotency_key(&key) {
                return problem_response(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "idempotency-key-invalid",
                    "idempotency key is invalid".to_owned(),
                    &request_id,
                );
            }
            key
        }
        None => match generate_idempotency_key() {
            Some(key) => key,
            None => {
                return problem_response(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "dependency-unavailable",
                    "could not create an idempotency key".to_owned(),
                    &request_id,
                );
            }
        },
    };
    let client = state.public_client();
    let operation = parsed.operation;
    let header_key = key.clone();
    let result =
        tokio::task::spawn_blocking(move || client.submit(&operation, Some(key.as_str()))).await;
    match result {
        Ok(Ok(value)) => {
            // Body is the upstream JSON unchanged; the key travels in a header.
            let mut response = (StatusCode::OK, Json(value)).into_response();
            if let Ok(header_value) = header_key.parse() {
                response
                    .headers_mut()
                    .insert("idempotency-key", header_value);
            }
            response
        }
        Ok(Err(error)) => {
            let (status, code, detail) = map_client_error(error);
            problem_response(status, &code, detail, &request_id)
        }
        Err(_) => problem_response(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            &request_id,
        ),
    }
}

pub async fn poll(State(state): State<ShellState>, Path(operation_id): Path<String>) -> Response {
    let request_id = state.request_id();
    if !valid_operation_id(&operation_id) {
        return problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "operation_id must be 64 lowercase hexadecimal characters".to_owned(),
            &request_id,
        );
    }
    let client = state.public_client();
    let result = tokio::task::spawn_blocking(move || client.get(&operation_id)).await;
    match result {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => {
            let (status, code, detail) = map_client_error(error);
            problem_response(status, &code, detail, &request_id)
        }
        Err(_) => problem_response(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            &request_id,
        ),
    }
}

fn is_json(headers: &HeaderMap) -> bool {
    let Some(value) = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
    else {
        return false;
    };
    let media_type = value.split_once(';').map_or(value, |(m, _)| m).trim();
    media_type.eq_ignore_ascii_case("application/json")
}
