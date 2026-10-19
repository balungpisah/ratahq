//! Demo role: unauthenticated, rate-limited contribution and Passport workbench routes.
//!
//! The demo role holds only the public workload client. Bodies and queries are
//! bounded, credentials never cross the BFF boundary, and blocking upstream
//! calls are admitted through the process-wide bounded permit pool.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use ratahq_consumer_client::PassportQuery;
use serde::{Deserialize, de::DeserializeOwned};

use crate::{
    app::ShellState,
    config::{generate_idempotency_key, valid_idempotency_key},
    error::problem_response,
    extract::{ShellBody, ShellPath, ShellQuery},
    request_id::RequestId,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmitClaimBody {
    claim: serde_json::Value,
    expected_participation_epoch: u64,
    owner_presentation_grant_id: String,
    idempotency_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmitLifecycleBody {
    /// The complete upstream lifecycle request, including its `event` member.
    event: serde_json::Value,
    expected_participation_epoch: u64,
    idempotency_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PassportQueryParams {
    owner_presentation_grant_id: String,
    purpose: String,
    recipient: String,
    period_starts_at_unix_seconds: u64,
    period_ends_at_unix_seconds: u64,
    /// Explicit cross-application source scopes: one comma-separated `sources` parameter of
    /// canonical application ids. Split here so the SDK sees the individual entries.
    sources: Option<String>,
    after_claim_id: Option<String>,
    limit: Option<u16>,
}

pub async fn submit(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<SubmitClaimBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let key = match idempotency_key(parsed.idempotency_key, &request_id) {
        Ok(key) => key,
        Err(response) => return *response,
    };
    let Ok(permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.public_client();
    let header_key = key.clone();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        client.submit_typed_claim(
            &parsed.claim,
            parsed.expected_participation_epoch,
            &parsed.owner_presentation_grant_id,
            Some(key.as_str()),
        )
    })
    .await;
    upstream_response(result, Some(header_key), &request_id)
}

pub async fn submit_lifecycle_event(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<SubmitLifecycleBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let key = match idempotency_key(parsed.idempotency_key, &request_id) {
        Ok(key) => key,
        Err(response) => return *response,
    };
    let Ok(permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.public_client();
    let header_key = key.clone();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        client.submit_lifecycle_event(
            &parsed.event,
            parsed.expected_participation_epoch,
            Some(key.as_str()),
        )
    })
    .await;
    upstream_response(result, Some(header_key), &request_id)
}

pub async fn dispute_state(
    State(state): State<ShellState>,
    request_id: RequestId,
    ShellPath(claim_id): ShellPath<String>,
) -> Response {
    let Ok(permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.public_client();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        client.get_dispute_state(&claim_id)
    })
    .await;
    upstream_response(result, None, &request_id)
}

pub(crate) async fn passport_projection(
    State(state): State<ShellState>,
    request_id: RequestId,
    ShellPath(subject): ShellPath<String>,
    ShellQuery(query): ShellQuery<PassportQueryParams>,
) -> Response {
    let Ok(permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.public_client();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let sources = query
            .sources
            .as_deref()
            .map(|value| value.split(',').collect::<Vec<_>>())
            .unwrap_or_default();
        client.get_passport_projection(&PassportQuery {
            subject: &subject,
            owner_presentation_grant_id: &query.owner_presentation_grant_id,
            purpose: &query.purpose,
            recipient: &query.recipient,
            period_starts_at_unix_seconds: query.period_starts_at_unix_seconds,
            period_ends_at_unix_seconds: query.period_ends_at_unix_seconds,
            after_claim_id: query.after_claim_id.as_deref(),
            limit: query.limit,
            sources: sources.as_slice(),
        })
    })
    .await;
    upstream_response(result, None, &request_id)
}

/// Refusals are boxed: a `Response` is large and the success path must stay cheap.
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
    result: Result<
        Result<serde_json::Value, ratahq_consumer_client::Error>,
        tokio::task::JoinError,
    >,
    idempotency_key: Option<String>,
    request_id: &RequestId,
) -> Response {
    match result {
        Ok(Ok(value)) => {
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
        Ok(Err(error)) => crate::error::client_error_response(error, request_id.as_str()),
        Err(_) => problem_response(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            request_id.as_str(),
        ),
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
