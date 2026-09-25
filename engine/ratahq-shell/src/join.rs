//! Self-service registration: the public filing forward.
//!
//! The browser generates its credential locally (vendored noble-ed25519), downloads the
//! secret half as a file, and submits only public material. The forward stamps server time,
//! files through the demo workload credential, and refuses anything outside the declared
//! shape — a `seed` field anywhere in the body is a 400, never a forward.

use axum::{
    Json,
    extract::State,
    http::{HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use crate::{
    app::ShellState,
    config::{generate_idempotency_key, valid_idempotency_key},
    console::now_unix_ms,
    error::{map_client_error, problem_response},
    extract::ShellBody,
    request_id::RequestId,
};

/// Join rate limit: burst 3, one filing per ten minutes per client IP. Signups are rare and
/// human; the queue behind this route is bounded and operator-decided, so the brake stays
/// strict. State and key extraction live with the demo limiter in `app`.
pub const JOIN_BURST: u32 = 3;
pub const JOIN_REFILL_PER_SECOND: f64 = 1.0 / 600.0;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FilingBody {
    idempotency_key: Option<String>,
    application_id: String,
    key_id: String,
    verifying_key: String,
    contact: String,
    subjects: Vec<String>,
}

/// File one registration request through the demo workload credential.
pub async fn file(
    State(state): State<ShellState>,
    request_id: RequestId,
    ShellBody(body): ShellBody,
) -> Response {
    if !state.demo_routes().is_enabled() {
        return problem_response(
            StatusCode::NOT_FOUND,
            "not-found",
            "demo routes are disabled".to_owned(),
            request_id.as_str(),
        );
    }
    let parsed: Result<FilingBody, _> = serde_json::from_slice(&body);
    let Ok(parsed) = parsed else {
        return problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "request body is not the declared shape".to_owned(),
            request_id.as_str(),
        );
    };
    let key = match idempotency_key(parsed.idempotency_key, &request_id) {
        Ok(key) => key,
        Err(response) => return *response,
    };
    // The shell stamps server time: the applicant clock is untrusted input, and the filing
    // receipt times it would carry are not authoritative (the service records its own
    // filing time on the request row).
    let upstream = serde_json::json!({
        "created_at_unix_seconds": now_unix_ms() / 1000,
        "application_id": parsed.application_id,
        "key_id": parsed.key_id,
        "verifying_key": parsed.verifying_key,
        "contact": parsed.contact,
        "subjects": parsed.subjects,
    });
    let Ok(permit) = state.try_upstream_permit() else {
        return problem_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "upstream request capacity is exhausted".to_owned(),
            request_id.as_str(),
        );
    };
    let public = state.public_client();
    let upstream_key = key.clone();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        public.file_registration_request(&upstream, Some(&upstream_key))
    })
    .await;
    match result {
        Ok(Ok(value)) => {
            let mut response = (StatusCode::OK, Json(value)).into_response();
            insert_idempotency_echo(&mut response, &key);
            response
        }
        Ok(Err(error)) => {
            let (status, code, detail) = map_client_error(error);
            let mut response = problem_response(status, &code, detail, request_id.as_str());
            insert_idempotency_echo(&mut response, &key);
            response
        }
        Err(_) => problem_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "upstream request was interrupted".to_owned(),
            request_id.as_str(),
        ),
    }
}

fn idempotency_key(value: Option<String>, request_id: &RequestId) -> Result<String, Box<Response>> {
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

fn insert_idempotency_echo(response: &mut Response, key: &str) {
    if let Ok(value) = HeaderValue::from_str(key) {
        response.headers_mut().append("idempotency-key", value);
    }
}
