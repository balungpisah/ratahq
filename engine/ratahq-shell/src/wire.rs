//! Transport-independent shell wire helpers.
//!
//! These helpers own request-shape parsing, generated idempotency keys, bounded upstream
//! admission errors, and the normal BFF response mapping. Role handlers still own their gates,
//! body types, permit timing, and any response-header policy specific to their workflow.

use axum::{
    Json,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::de::DeserializeOwned;

use crate::{
    config::{generate_idempotency_key, valid_idempotency_key},
    error::problem_response,
    request_id::RequestId,
};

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
    serde_json::from_slice(body).map_err(|_| {
        Box::new(problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "request body is not the declared shape".to_owned(),
            request_id.as_str(),
        ))
    })
}

pub(crate) fn idempotency_key(
    value: Option<String>,
    request_id: &RequestId,
) -> Result<String, Box<Response>> {
    match value {
        Some(key) if valid_idempotency_key(&key) => Ok(key),
        Some(_) => Err(Box::new(problem_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "idempotency-key-invalid",
            "idempotency key is invalid".to_owned(),
            request_id.as_str(),
        ))),
        None => generate_idempotency_key().ok_or_else(|| {
            Box::new(problem_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "dependency-unavailable",
                "could not create an idempotency key".to_owned(),
                request_id.as_str(),
            ))
        }),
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

pub(crate) fn upstream_response(
    result: Result<serde_json::Value, ratahq_consumer_client::Error>,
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
