//! Self-service registration: the public filing forward.
//!
//! The browser generates its credential locally (vendored noble-ed25519), downloads the
//! secret half as a file, and submits only public material. The forward stamps server time,
//! files through the demo workload credential, and refuses anything outside the declared
//! shape — a `seed` field anywhere in the body is a 400, never a forward.

use std::io::Read;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ratahq_consumer_client::valid_consumer_identifier;
use serde::Deserialize;
use serde_json::Value;

use crate::{
    app::ShellState,
    config::{generate_idempotency_key, valid_idempotency_key},
    console::now_unix_ms,
    error::{client_error_response, problem_response},
    extract::ShellBody,
    request_id::RequestId,
};

/// Join rate limit: burst 3, one filing per ten minutes per client IP. Signups are rare and
/// human; the queue behind this route is bounded and operator-decided, so the brake stays
/// strict. State and key extraction live with the demo limiter in `app`.
pub const JOIN_BURST: u32 = 3;
pub const JOIN_REFILL_PER_SECOND: f64 = 1.0 / 600.0;
/// Status checks have a separate, less restrictive bucket so a pending applicant
/// can refresh while the filing limiter remains a one-shot brake.
pub const STATUS_BURST: u32 = 8;
pub const STATUS_REFILL_PER_SECOND: f64 = 1.0 / 30.0;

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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusChallengeBody {
    application_id: String,
    key_id: String,
    verifying_key: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusProofBody {
    challenge_id: String,
    proof: String,
}

const MAX_STATUS_RESPONSE_BYTES: u64 = 256 * 1024;

/// The applicant-status API is intentionally unauthenticated at the transport
/// layer. Keep this tiny client in the shell so the configured demo credential
/// cannot accidentally become an authorization path for status checks.
fn status_request(
    client: &reqwest::blocking::Client,
    base_url: &str,
    endpoint: &str,
    body: &Value,
) -> Result<Value, ratahq_consumer_client::Error> {
    let origin = ratahq_consumer_client::validate_origin(base_url)?;
    let url = origin
        .join(endpoint)
        .map_err(|_| ratahq_consumer_client::Error::InvalidOrigin)?;
    let response = client
        .post(url)
        .json(body)
        .send()
        .map_err(|_| ratahq_consumer_client::Error::Transport)?;
    let status = response.status();
    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    if response
        .content_length()
        .is_some_and(|length| length > MAX_STATUS_RESPONSE_BYTES)
    {
        return Err(ratahq_consumer_client::Error::ResponseTooLarge);
    }
    let mut bytes = Vec::new();
    response
        .take(MAX_STATUS_RESPONSE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ratahq_consumer_client::Error::Transport)?;
    if bytes.len() as u64 > MAX_STATUS_RESPONSE_BYTES {
        return Err(ratahq_consumer_client::Error::ResponseTooLarge);
    }
    if status.is_success() {
        return serde_json::from_slice(&bytes)
            .map_err(|_| ratahq_consumer_client::Error::ResponseJson);
    }
    let problem: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    let clean = |field: &str| {
        problem.get(field).and_then(Value::as_str).map(|value| {
            value
                .chars()
                .filter(|character| !character.is_control())
                .take(512)
                .collect()
        })
    };
    Err(ratahq_consumer_client::Error::Http {
        status,
        code: clean("code"),
        detail: clean("detail"),
        retry_after,
    })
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
            let mut response = client_error_response(error, request_id.as_str());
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

/// Issue an applicant-status challenge. This endpoint is intentionally separate
/// from filing: the configured demo workload credential is never used as an
/// authorization grant, and the service returns the same shape for unknown and
/// known applicants.
pub async fn status_challenge(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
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
    let parsed = match crate::demo::parse_json::<StatusChallengeBody>(&headers, &body, &request_id)
    {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let valid_verifying_key = parsed.verifying_key.len() == 43
        && URL_SAFE_NO_PAD
            .decode(&parsed.verifying_key)
            .is_ok_and(|bytes| bytes.len() == 32);
    if !valid_consumer_identifier(&parsed.application_id)
        || !valid_consumer_identifier(&parsed.key_id)
        || !valid_verifying_key
    {
        return problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "application_id and key_id must be canonical identifiers and verifying_key must be 32-byte base64url".to_owned(),
            request_id.as_str(),
        );
    }
    let request = serde_json::json!({
        "application_id": parsed.application_id,
        "key_id": parsed.key_id,
        "verifying_key": parsed.verifying_key,
    });
    let (status_client, base_url) = state.status_probe();
    let Ok(permit) = state.try_upstream_permit() else {
        return crate::demo::capacity_problem(&request_id);
    };
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        status_request(
            &status_client,
            &base_url,
            "api/v1/registration-status/challenge",
            &request,
        )
    })
    .await;
    crate::demo::upstream_response(result, None, &request_id)
}

/// Consume one applicant-status challenge and return only the typed public
/// registration status. A proof is never written to the shell console or logs.
pub async fn status(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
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
    let parsed = match crate::demo::parse_json::<StatusProofBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    if parsed.challenge_id.is_empty()
        || parsed.challenge_id.len() > 256
        || parsed.challenge_id.chars().any(char::is_control)
        || parsed.proof.is_empty()
        || parsed.proof.len() > 16 * 1024
        || parsed.proof.chars().any(char::is_control)
    {
        return problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "status challenge or proof is invalid".to_owned(),
            request_id.as_str(),
        );
    }
    let request = serde_json::json!({
        "challenge_id": parsed.challenge_id,
        "proof": parsed.proof,
    });
    let (status_client, base_url) = state.status_probe();
    let Ok(permit) = state.try_upstream_permit() else {
        return crate::demo::capacity_problem(&request_id);
    };
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        status_request(
            &status_client,
            &base_url,
            "api/v1/registration-status",
            &request,
        )
    })
    .await;
    crate::demo::upstream_response(result, None, &request_id)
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
