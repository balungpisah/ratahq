//! Consumer console role: approved workloads acting through caller-signed assertions.
//!
//! Each request carries a `private_key_jwt` assertion signed in the browser
//! from the consumer's own keypair. The shell shape-checks it, exchanges it
//! exactly once via `AssertionBearer`, and forwards a single call; assertion
//! and resulting token live in the request frame only — never logged, never
//! stored, never cached, never retried (a second exchange of one assertion
//! would strike the service's replay protection).

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use ratahq_consumer_client::PassportQuery;
use serde::Deserialize;
use serde_json::json;

use crate::{
    app::ShellState,
    demo::{capacity_problem, idempotency_key, parse_json, upstream_response},
    error::problem_response,
    extract::ShellBody,
    request_id::RequestId,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifyBody {
    client_id: String,
    client_assertion: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmitClaimBody {
    client_id: String,
    client_assertion: String,
    claim: serde_json::Value,
    expected_participation_epoch: u64,
    owner_presentation_grant_id: String,
    idempotency_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmitLifecycleBody {
    client_id: String,
    client_assertion: String,
    event: serde_json::Value,
    expected_participation_epoch: u64,
    idempotency_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectionBody {
    client_id: String,
    client_assertion: String,
    subject: String,
    owner_presentation_grant_id: String,
    purpose: String,
    recipient: String,
    period_starts_at_unix_seconds: u64,
    period_ends_at_unix_seconds: u64,
    /// Explicit cross-application source scopes as individual canonical application ids.
    #[serde(default)]
    sources: Vec<String>,
    after_claim_id: Option<String>,
    limit: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DisputeBody {
    client_id: String,
    client_assertion: String,
    claim_id: String,
}

/// Browser history queries are intentionally a closed, bounded shape. The BFF
/// forwards this typed filter to the service after exchanging the caller assertion
/// once; it never accepts a raw upstream URL or an arbitrary query string.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryBody {
    client_id: String,
    client_assertion: String,
    cursor: Option<String>,
    limit: Option<u16>,
    from_unix_seconds: Option<u64>,
    to_unix_seconds: Option<u64>,
    kind: Option<String>,
    state: Option<String>,
    query: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryDetailBody {
    client_id: String,
    client_assertion: String,
    event_id: String,
}

fn bounded_history_text(value: Option<&str>, max: usize) -> bool {
    value.is_none_or(|value| {
        !value.is_empty()
            && value.len() <= max
            && value.chars().all(|character| !character.is_control())
    })
}

fn valid_history_cursor(value: Option<&str>) -> bool {
    value.is_none_or(|value| {
        !value.is_empty()
            && value.len() <= 4096
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    })
}

fn valid_history_kind(value: Option<&str>) -> bool {
    value.is_none_or(|value| {
        matches!(
            value,
            "claim-submitted"
                | "lifecycle-changed"
                | "client-onboarded"
                | "client-rotated"
                | "client-disabled"
                | "registration-filed"
                | "registration-approved"
                | "registration-refused"
        )
    })
}

fn history_query(parsed: &HistoryBody) -> Result<serde_json::Value, &'static str> {
    if parsed
        .limit
        .is_some_and(|limit| !(1..=200).contains(&limit))
    {
        return Err("history limit must be from 1 through 200");
    }
    if parsed
        .from_unix_seconds
        .zip(parsed.to_unix_seconds)
        .is_some_and(|(from, to)| from > to)
    {
        return Err("history start must not be after history end");
    }
    if !valid_history_cursor(parsed.cursor.as_deref())
        || !bounded_history_text(parsed.kind.as_deref(), 128)
        || !bounded_history_text(parsed.state.as_deref(), 512)
        || !bounded_history_text(parsed.query.as_deref(), 512)
        || !valid_history_kind(parsed.kind.as_deref())
    {
        return Err("history filter is invalid or exceeds its limit");
    }
    let mut query = json!({
        "cursor": parsed.cursor,
        "from_unix_seconds": parsed.from_unix_seconds,
        "to_unix_seconds": parsed.to_unix_seconds,
        "kind": parsed.kind,
        "state": parsed.state,
        "query": parsed.query,
    });
    if let Some(limit) = parsed.limit {
        query["limit"] = json!(limit);
    }
    Ok(query)
}

/// Mirror the service boundary: alphanumeric ends, `[A-Za-z0-9._-]` inside,
/// at most 128 bytes. The service re-validates; this refuses browser mistakes
/// with 400 before anything travels.
fn valid_client_id(value: &str) -> bool {
    const MAX_CLIENT_ID_BYTES: usize = 128;
    let bytes = value.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= MAX_CLIENT_ID_BYTES
        && bytes.first().is_some_and(u8::is_ascii_alphanumeric)
        && bytes.last().is_some_and(u8::is_ascii_alphanumeric)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

/// Refusals are boxed: a `Response` is large and the success path must stay cheap.
fn auth(
    client_id: &str,
    assertion: &str,
    request_id: &RequestId,
) -> Result<(String, String), Box<Response>> {
    if !valid_client_id(client_id) {
        return Err(Box::new(problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "client id is invalid".to_owned(),
            request_id.as_str(),
        )));
    }
    if ratahq_consumer_client::validate_supplied_assertion(assertion).is_err() {
        return Err(Box::new(problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "client assertion is invalid".to_owned(),
            request_id.as_str(),
        )));
    }
    Ok((client_id.to_owned(), assertion.to_owned()))
}

fn demo_gated(state: &ShellState, request_id: &RequestId) -> Option<Response> {
    if state.demo_routes().is_enabled() {
        return None;
    }
    Some(problem_response(
        StatusCode::NOT_FOUND,
        "not-found",
        "demo routes are disabled".to_owned(),
        request_id.as_str(),
    ))
}

pub async fn config(State(state): State<ShellState>, request_id: RequestId) -> Response {
    if let Some(refused) = demo_gated(&state, &request_id) {
        return refused;
    }
    (
        StatusCode::OK,
        Json(serde_json::json!({"token_audience": state.token_audience()})),
    )
        .into_response()
}

/// Exchange for metadata only. Proves an approval landed without disclosing
/// anything token-shaped: the grant carries expiry and scope alone.
pub async fn verify(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    if let Some(refused) = demo_gated(&state, &request_id) {
        return refused;
    }
    let parsed = match parse_json::<VerifyBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let (client_id, assertion) =
        match auth(&parsed.client_id, &parsed.client_assertion, &request_id) {
            Ok(pair) => pair,
            Err(response) => return *response,
        };
    let Ok(permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        client
            .verify(&client_id, &assertion)
            .map(|grant| serde_json::json!({"expires_at": grant.expires_at, "scope": grant.scope}))
    })
    .await;
    upstream_response(result, None, &request_id)
}

pub async fn submit_claim(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    if let Some(refused) = demo_gated(&state, &request_id) {
        return refused;
    }
    let parsed = match parse_json::<SubmitClaimBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let (client_id, assertion) =
        match auth(&parsed.client_id, &parsed.client_assertion, &request_id) {
            Ok(pair) => pair,
            Err(response) => return *response,
        };
    let key = match idempotency_key(parsed.idempotency_key, &request_id) {
        Ok(key) => key,
        Err(response) => return *response,
    };
    let Ok(permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let header_key = key.clone();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        client.submit_typed_claim(
            &client_id,
            &assertion,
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
    if let Some(refused) = demo_gated(&state, &request_id) {
        return refused;
    }
    let parsed = match parse_json::<SubmitLifecycleBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let (client_id, assertion) =
        match auth(&parsed.client_id, &parsed.client_assertion, &request_id) {
            Ok(pair) => pair,
            Err(response) => return *response,
        };
    let key = match idempotency_key(parsed.idempotency_key, &request_id) {
        Ok(key) => key,
        Err(response) => return *response,
    };
    let Ok(permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let header_key = key.clone();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        client.submit_lifecycle_event(
            &client_id,
            &assertion,
            &parsed.event,
            parsed.expected_participation_epoch,
            Some(key.as_str()),
        )
    })
    .await;
    upstream_response(result, Some(header_key), &request_id)
}

pub async fn projection(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    if let Some(refused) = demo_gated(&state, &request_id) {
        return refused;
    }
    let parsed = match parse_json::<ProjectionBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let (client_id, assertion) =
        match auth(&parsed.client_id, &parsed.client_assertion, &request_id) {
            Ok(pair) => pair,
            Err(response) => return *response,
        };
    let Ok(permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let source_refs = parsed
            .sources
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        client.get_passport_projection(
            &client_id,
            &assertion,
            &PassportQuery {
                subject: &parsed.subject,
                owner_presentation_grant_id: &parsed.owner_presentation_grant_id,
                purpose: &parsed.purpose,
                recipient: &parsed.recipient,
                period_starts_at_unix_seconds: parsed.period_starts_at_unix_seconds,
                period_ends_at_unix_seconds: parsed.period_ends_at_unix_seconds,
                after_claim_id: parsed.after_claim_id.as_deref(),
                limit: parsed.limit,
                sources: &source_refs,
            },
        )
    })
    .await;
    upstream_response(result, None, &request_id)
}

pub async fn dispute_state(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    if let Some(refused) = demo_gated(&state, &request_id) {
        return refused;
    }
    let parsed = match parse_json::<DisputeBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let (client_id, assertion) =
        match auth(&parsed.client_id, &parsed.client_assertion, &request_id) {
            Ok(pair) => pair,
            Err(response) => return *response,
        };
    let Ok(permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        client.get_dispute_state(&client_id, &assertion, &parsed.claim_id)
    })
    .await;
    upstream_response(result, None, &request_id)
}

/// Read durable business history for the authenticated browser client. History
/// is a service read with the same assertion boundary as Passport; the caller's
/// assertion is never retried or put into the response.
pub async fn history(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    if let Some(refused) = demo_gated(&state, &request_id) {
        return refused;
    }
    let parsed = match parse_json::<HistoryBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let query = match history_query(&parsed) {
        Ok(query) => query,
        Err(detail) => {
            return problem_response(
                StatusCode::BAD_REQUEST,
                "malformed-request",
                detail.to_owned(),
                request_id.as_str(),
            );
        }
    };
    let (client_id, assertion) =
        match auth(&parsed.client_id, &parsed.client_assertion, &request_id) {
            Ok(pair) => pair,
            Err(response) => return *response,
        };
    let Ok(permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        client.get_consumer_history(&client_id, &assertion, &query)
    })
    .await;
    upstream_response(result, None, &request_id)
}

/// Read one durable history event after the backend re-authorizes it against
/// the caller's workload scope.
pub async fn history_detail(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    if let Some(refused) = demo_gated(&state, &request_id) {
        return refused;
    }
    let parsed = match parse_json::<HistoryDetailBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    if parsed.event_id.is_empty()
        || parsed.event_id.len() > 256
        || parsed.event_id.chars().any(char::is_control)
        || matches!(parsed.event_id.as_str(), "." | "..")
    {
        return problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "event_id is invalid".to_owned(),
            request_id.as_str(),
        );
    }
    let (client_id, assertion) =
        match auth(&parsed.client_id, &parsed.client_assertion, &request_id) {
            Ok(pair) => pair,
            Err(response) => return *response,
        };
    let Ok(permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let event_id = parsed.event_id;
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        client.get_consumer_history_detail(&client_id, &assertion, &event_id)
    })
    .await;
    upstream_response(result, None, &request_id)
}
