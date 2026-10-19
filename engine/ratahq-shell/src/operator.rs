//! Operator-role bearer gate, browser sessions, and handlers.
//!
//! The operator role exists only when `RATAHQ_SHELL_MANAGEMENT_BASE_URL` and
//! `RATAHQ_SHELL_OPERATOR_TOKEN_FILE` were both set at boot. The bearer
//! secret is compared in constant time; failures are 401 with the closed
//! `invalid-token` code. When management is unset, every operator route is
//! 404 `not-found` (the role does not exist). Scripts present the bearer secret;
//! the browser console exchanges it once at `POST /operator/session` for an
//! `HttpOnly` session cookie and sends the per-session CSRF token on mutations.
//! A wrong CSRF token is 403 with the closed `access-denied` code.

use std::collections::BTreeSet;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ratahq_consumer_client::valid_consumer_identifier;
use serde::Deserialize;

use crate::{
    app::ShellState,
    client_ip::{ClientPeer, client_key},
    config::constant_time_eq,
    console::{
        ACTIVITY_CAPACITY, ManagementRecord, OPERATION_CAPACITY, extract_operation_id,
        extract_state,
    },
    error::{
        client_error_response, map_client_error_with_retry, problem_response,
        problem_response_with_retry,
    },
    extract::{ShellBody, ShellPath, ShellQuery},
    request_id::RequestId,
    session::{
        CSRF_HEADER, MutationAuth, clear_session_cookie, parse_session_cookie, set_session_cookie,
    },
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

const MAX_HISTORY_LIMIT: usize = 200;

/// Validate the operator history filter before forwarding it. Scope is supplied
/// exclusively by the authenticated management token; application/client and
/// tenant selectors are intentionally not accepted from the browser.
fn valid_history_query(uri: &Uri) -> Result<String, &'static str> {
    let raw = uri.query().unwrap_or_default();
    if raw.len() > MAX_QUERY_BYTES {
        return Err("query exceeds the configured limit");
    }
    let mut seen = BTreeSet::new();
    for (key, value) in url::form_urlencoded::parse(raw.as_bytes()) {
        if !seen.insert(key.to_string()) {
            return Err("history query parameters must not repeat");
        }
        match key.as_ref() {
            "cursor"
                if !value.is_empty()
                    && value.len() <= 4096
                    && value.bytes().all(|byte| {
                        byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
                    }) => {}
            "limit" => {
                let parsed = value
                    .parse::<usize>()
                    .map_err(|_| "history limit must be from 1 through 200")?;
                if !(1..=MAX_HISTORY_LIMIT).contains(&parsed) {
                    return Err("history limit must be from 1 through 200");
                }
            }
            "from" | "to" => {
                value
                    .parse::<u64>()
                    .map_err(|_| "history date must be an unsigned Unix timestamp")?;
            }
            "kind"
                if matches!(
                    value.as_ref(),
                    "claim-submitted"
                        | "lifecycle-changed"
                        | "client-onboarded"
                        | "client-rotated"
                        | "client-disabled"
                        | "registration-filed"
                        | "registration-approved"
                        | "registration-refused"
                ) => {}
            "state"
                if !value.is_empty()
                    && value.len() <= 512
                    && value.chars().all(|character| !character.is_control()) => {}
            "query"
                if !value.is_empty()
                    && value.len() <= 512
                    && value.chars().all(|character| !character.is_control()) => {}
            _ => return Err("history query is not the declared shape"),
        }
    }
    let pairs = url::form_urlencoded::parse(raw.as_bytes())
        .collect::<Vec<(std::borrow::Cow<'_, str>, std::borrow::Cow<'_, str>)>>();
    let from = pairs
        .iter()
        .find(|(key, _)| key == "from")
        .and_then(|(_, value)| value.parse::<u64>().ok());
    let to = pairs
        .iter()
        .find(|(key, _)| key == "to")
        .and_then(|(_, value)| value.parse::<u64>().ok());
    if from.zip(to).is_some_and(|(from, to)| from > to) {
        return Err("history start must not be after history end");
    }
    Ok(raw.to_owned())
}

fn valid_history_event_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && !matches!(value, "." | "..")
        && value.chars().all(|character| !character.is_control())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationListQuery {
    pub status: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DecisionBody {
    idempotency_key: String,
    reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoginBody {
    token: String,
}

/// Browser lifecycle submission. Epochs are compare-and-swap expectations the operator
/// takes from the previous result; `created_at_unix_seconds` is minted once per logical
/// submission by the page and kept across retries so a replay is byte-identical.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LifecycleSubmission {
    action: String,
    created_at_unix_seconds: u64,
    expected_client_epoch: u64,
    expected_key_epoch: u64,
    expected_grant_epoch: u64,
    key_id: Option<String>,
    verifying_key: Option<String>,
    idempotency_key: String,
}

/// Shape check only (43 unpadded base64url chars decoding to 32 bytes); the API
/// judges tail-bit canonicity and refuses the rest with a closed code.
fn valid_verifying_key(value: &str) -> bool {
    if value.len() != 43 {
        return false;
    }
    URL_SAFE_NO_PAD
        .decode(value)
        .is_ok_and(|bytes| bytes.len() == 32)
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

/// Shared 401 refusal for every gate.
fn invalid_token(request_id: &RequestId) -> Response {
    problem_response(
        StatusCode::UNAUTHORIZED,
        "invalid-token",
        "operator token missing or invalid".to_owned(),
        request_id.as_str(),
    )
}

/// The read gate: role absent is `404 not-found`; a missing or wrong bearer, or an
/// expired session cookie, is `401 invalid-token`. The refusal is boxed because a
/// `Response` is large.
fn gate(
    state: &ShellState,
    headers: &HeaderMap,
    request_id: &RequestId,
) -> Result<(), Box<Response>> {
    let Some(expected) = state.operator_token() else {
        return Err(Box::new(role_disabled(request_id)));
    };
    if check_bearer(headers, expected) {
        return Ok(());
    }
    let authed = parse_session_cookie(headers).is_some_and(|id| state.sessions().validate(&id));
    if !authed {
        return Err(Box::new(invalid_token(request_id)));
    }
    Ok(())
}

/// The mutation gate: bearer as above, else a live session cookie plus the matching
/// CSRF token. A dead or absent session is `401 invalid-token` (log in again);
/// a live session with a missing or wrong CSRF token is `403 access-denied`.
fn gate_mutation(
    state: &ShellState,
    headers: &HeaderMap,
    request_id: &RequestId,
) -> Result<(), Box<Response>> {
    let Some(expected) = state.operator_token() else {
        return Err(Box::new(role_disabled(request_id)));
    };
    if check_bearer(headers, expected) {
        return Ok(());
    }
    let Some(id) = parse_session_cookie(headers) else {
        return Err(Box::new(invalid_token(request_id)));
    };
    if !state.sessions().validate(&id) {
        return Err(Box::new(invalid_token(request_id)));
    }
    let csrf = headers
        .get(CSRF_HEADER)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    match state.sessions().authorize_mutation(&id, csrf) {
        MutationAuth::Allowed => Ok(()),
        MutationAuth::NoSession => Err(Box::new(invalid_token(request_id))),
        MutationAuth::BadCsrf => Err(Box::new(problem_response(
            StatusCode::FORBIDDEN,
            "access-denied",
            "CSRF token missing or invalid".to_owned(),
            request_id.as_str(),
        ))),
    }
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

/// Read committed business history through the typed management endpoint. The
/// authenticated management credential supplies tenant scope; browser filters
/// cannot broaden it.
pub async fn history(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    let query = match valid_history_query(&uri) {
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
    let Some(mgmt) = state.management_client() else {
        return role_disabled(&request_id);
    };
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
        mgmt.get_operator_history(&query)
    })
    .await;
    match result {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => client_error_response(error, request_id.as_str()),
        Err(_) => problem_response(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            request_id.as_str(),
        ),
    }
}

/// Read one committed business-history event through the typed detail endpoint.
/// It is intentionally separate from the generic operation lookup.
pub async fn history_detail(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath(event_id): ShellPath<String>,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    if !valid_history_event_id(&event_id) {
        return problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "event_id is invalid".to_owned(),
            request_id.as_str(),
        );
    }
    let Some(mgmt) = state.management_client() else {
        return role_disabled(&request_id);
    };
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
        mgmt.get_operator_history_detail(&event_id)
    })
    .await;
    match result {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => client_error_response(error, request_id.as_str()),
        Err(_) => problem_response(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            request_id.as_str(),
        ),
    }
}

/// Return authoritative live client inventory, including registration-approved
/// clients that have no in-process console operation.
pub async fn clients(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    let Some(mgmt) = state.management_client() else {
        return role_disabled(&request_id);
    };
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
        mgmt.get_operator_clients()
    })
    .await;
    match result {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => client_error_response(error, request_id.as_str()),
        Err(_) => problem_response(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            request_id.as_str(),
        ),
    }
}

pub async fn onboard(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    if let Err(refusal) = gate_mutation(&state, &headers, &request_id) {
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
    let refuse = |status: StatusCode, code: &str, detail: String, retry_after: Option<u64>| {
        console.record_onboard(
            &application_id,
            status.as_u16(),
            Some(code.to_owned()),
            request_id.as_str(),
            None,
            None,
        );
        problem_response_with_retry(status, code, detail, request_id.as_str(), retry_after)
    };
    let Ok(permit) = state.try_upstream_permit() else {
        return refuse(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "upstream request capacity is exhausted".to_owned(),
            None,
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
            let (status, code, detail, retry_after) = map_client_error_with_retry(error);
            refuse(status, &code, detail, retry_after)
        }
        Err(_) => refuse(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            None,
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
        Ok(Err(error)) => client_error_response(error, request_id.as_str()),
        Err(_) => problem_response(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            request_id.as_str(),
        ),
    }
}

/// Rotate a client's key or disable its authority through the management origin.
/// Same journaling and refusal discipline as onboarding; the idempotency key
/// rides the upstream header so a lost response retries safely.
pub async fn client_lifecycle(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath(client_id): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    if let Err(refusal) = gate_mutation(&state, &headers, &request_id) {
        return *refusal;
    }
    let Some(mgmt) = state.management_client() else {
        return role_disabled(&request_id);
    };
    if !valid_consumer_identifier(&client_id) {
        return problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "client_id is not canonical".to_owned(),
            request_id.as_str(),
        );
    }
    let parsed: Result<LifecycleSubmission, _> = serde_json::from_slice(&body);
    let Ok(parsed) = parsed else {
        return problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "request body is not the declared shape".to_owned(),
            request_id.as_str(),
        );
    };
    let malformed = |detail: &str| {
        problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            detail.to_owned(),
            request_id.as_str(),
        )
    };
    // The contract nests the action inside epoch expectations; the shell forwards the
    // exact contract shape after checking identifiers locally for a fast refusal.
    let inner = match parsed.action.as_str() {
        "rotate-key" => {
            let (Some(key_id), Some(verifying_key)) = (parsed.key_id, parsed.verifying_key) else {
                return malformed("rotate-key needs key_id and verifying_key");
            };
            if !valid_consumer_identifier(&key_id) {
                return malformed("key_id is not canonical");
            }
            if !valid_verifying_key(&verifying_key) {
                return malformed("verifying_key must be 43 unpadded base64url characters");
            }
            serde_json::json!({
                "action": "rotate-key",
                "key_id": key_id,
                "verifying_key": verifying_key,
            })
        }
        "disable-authority" => {
            if parsed.key_id.is_some() || parsed.verifying_key.is_some() {
                return malformed("disable-authority takes no key fields");
            }
            serde_json::json!({"action": "disable-authority"})
        }
        _ => return malformed("action must be rotate-key or disable-authority"),
    };
    let forward = serde_json::json!({
        "created_at_unix_seconds": parsed.created_at_unix_seconds,
        "expected_client_epoch": parsed.expected_client_epoch,
        "expected_key_epoch": parsed.expected_key_epoch,
        "expected_grant_epoch": parsed.expected_grant_epoch,
        "action": inner,
    });
    let key = parsed.idempotency_key;
    if !crate::config::valid_idempotency_key(&key) {
        return problem_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "idempotency-key-invalid",
            "idempotency key is invalid".to_owned(),
            request_id.as_str(),
        );
    }
    let console = state.console();
    let subject = client_id.clone();
    let refuse = |status: StatusCode, code: &str, detail: String, retry_after: Option<u64>| {
        console.record_management(ManagementRecord {
            action: "client-lifecycle",
            subject: &subject,
            request_id_param: None,
            status: status.as_u16(),
            code: Some(code.to_owned()),
            request_id: request_id.as_str(),
            operation_id: None,
            last_state: None,
        });
        problem_response_with_retry(status, code, detail, request_id.as_str(), retry_after)
    };
    let Ok(permit) = state.try_upstream_permit() else {
        return refuse(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "upstream request capacity is exhausted".to_owned(),
            None,
        );
    };
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        mgmt.manage_client_lifecycle(&client_id, &forward, Some(key.as_str()))
    })
    .await;
    match result {
        Ok(Ok(value)) => {
            console.record_management(ManagementRecord {
                action: "client-lifecycle",
                subject: &subject,
                request_id_param: None,
                status: StatusCode::OK.as_u16(),
                code: None,
                request_id: request_id.as_str(),
                operation_id: extract_operation_id(&value),
                last_state: extract_state(&value),
            });
            (StatusCode::OK, Json(value)).into_response()
        }
        Ok(Err(error)) => {
            let (status, code, detail, retry_after) = map_client_error_with_retry(error);
            refuse(status, &code, detail, retry_after)
        }
        Err(_) => refuse(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            None,
        ),
    }
}

/// Read one client-lifecycle operation through the management origin, updating
/// the journal entry a lookup resolves.
pub async fn lifecycle_operation(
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
        mgmt.get_client_lifecycle_operation(&lookup_id)
    })
    .await;
    match result {
        Ok(Ok(value)) => {
            state
                .console()
                .record_operation_check(&operation_id, extract_state(&value));
            (StatusCode::OK, Json(value)).into_response()
        }
        Ok(Err(error)) => client_error_response(error, request_id.as_str()),
        Err(_) => problem_response(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            request_id.as_str(),
        ),
    }
}

/// Read one application's claim through the tenant-bound management authority.
pub async fn dispute(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath((application_id, claim_id)): ShellPath<(String, String)>,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    let Some(mgmt) = state.management_client() else {
        return role_disabled(&request_id);
    };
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
        mgmt.get_management_dispute_state(&application_id, &claim_id)
    })
    .await;
    match result {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => client_error_response(error, request_id.as_str()),
        Err(_) => problem_response(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            request_id.as_str(),
        ),
    }
}

/// List registration requests in filing order, filtered by decision state.
pub async fn registration_requests(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellQuery(query): ShellQuery<RegistrationListQuery>,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    let Some(mgmt) = state.management_client() else {
        return role_disabled(&request_id);
    };
    let status = query.status.unwrap_or_else(|| "pending".to_owned());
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
        mgmt.list_registration_requests(&status)
    })
    .await;
    match result {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => client_error_response(error, request_id.as_str()),
        Err(_) => problem_response(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            request_id.as_str(),
        ),
    }
}

/// Read one registration request and its decision, if any.
pub async fn registration_request(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath(request_id_param): ShellPath<String>,
) -> Response {
    if let Err(refusal) = gate(&state, &headers, &request_id) {
        return *refusal;
    }
    let Some(mgmt) = state.management_client() else {
        return role_disabled(&request_id);
    };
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
        mgmt.get_registration_request(&request_id_param)
    })
    .await;
    match result {
        Ok(Ok(value)) => (StatusCode::OK, Json(value)).into_response(),
        Ok(Err(error)) => client_error_response(error, request_id.as_str()),
        Err(_) => problem_response(
            StatusCode::BAD_GATEWAY,
            "upstream-unavailable",
            "upstream is unavailable".to_owned(),
            request_id.as_str(),
        ),
    }
}

pub async fn approve_registration(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath(request_id_param): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    decide_registration(
        &state,
        &request_id,
        &headers,
        &request_id_param,
        true,
        &body,
    )
    .await
}

pub async fn refuse_registration(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath(request_id_param): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    decide_registration(
        &state,
        &request_id,
        &headers,
        &request_id_param,
        false,
        &body,
    )
    .await
}

async fn decide_registration(
    state: &ShellState,
    request_id: &RequestId,
    headers: &HeaderMap,
    request_id_param: &str,
    approve: bool,
    body: &[u8],
) -> Response {
    if let Err(refusal) = gate_mutation(state, headers, request_id) {
        return *refusal;
    }
    let Some(mgmt) = state.management_client() else {
        return role_disabled(request_id);
    };
    let parsed: Result<DecisionBody, _> = serde_json::from_slice(body);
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
    let action = if approve {
        "registration-approve"
    } else {
        "registration-refuse"
    };
    let console = state.console();
    let journal = |status: StatusCode, code: Option<String>, value: Option<&serde_json::Value>| {
        let subject = value
            .and_then(|value| value["result"]["application_id"].as_str())
            .unwrap_or(request_id_param);
        console.record_management(ManagementRecord {
            action,
            subject,
            request_id_param: Some(request_id_param),
            status: status.as_u16(),
            code,
            request_id: request_id.as_str(),
            operation_id: value.and_then(extract_operation_id),
            last_state: value
                .and_then(|value| value["result"]["decision"].as_str().map(str::to_owned)),
        });
    };
    let Ok(permit) = state.try_upstream_permit() else {
        journal(
            StatusCode::SERVICE_UNAVAILABLE,
            Some("dependency-unavailable".to_owned()),
            None,
        );
        return problem_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "upstream request capacity is exhausted".to_owned(),
            request_id.as_str(),
        );
    };
    let upstream = serde_json::json!({
        "created_at_unix_seconds": crate::console::now_unix_ms() / 1000,
        "reason": parsed.reason,
    });
    let request_id_owned = request_id_param.to_owned();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        mgmt.decide_registration_request(
            &request_id_owned,
            approve,
            &upstream,
            Some(&parsed.idempotency_key),
        )
    })
    .await;
    match result {
        Ok(Ok(value)) => {
            journal(StatusCode::OK, None, Some(&value));
            (StatusCode::OK, Json(value)).into_response()
        }
        Ok(Err(error)) => {
            let (status, code, detail, retry_after) = map_client_error_with_retry(error);
            journal(status, Some(code.clone()), None);
            problem_response_with_retry(status, &code, detail, request_id.as_str(), retry_after)
        }
        Err(_) => {
            journal(
                StatusCode::BAD_GATEWAY,
                Some("upstream-unavailable".to_owned()),
                None,
            );
            problem_response(
                StatusCode::BAD_GATEWAY,
                "upstream-unavailable",
                "upstream is unavailable".to_owned(),
                request_id.as_str(),
            )
        }
    }
}

/// Exchange the operator secret for a session cookie. Rate-limited per client
/// IP; a wrong secret is 401 like every other gate failure, and the secret
/// itself is never echoed.
pub async fn login(
    State(state): State<ShellState>,
    ClientPeer(peer): ClientPeer,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let Some(expected) = state.operator_token() else {
        return role_disabled(&request_id);
    };
    let allowed = peer.is_none_or(|addr| {
        let key = client_key(addr.ip(), &headers, state.trusted_proxies());
        state.login_allowed(key)
    });
    if !allowed {
        return problem_response(
            StatusCode::TOO_MANY_REQUESTS,
            "operation-capacity-exhausted",
            "login capacity is exhausted".to_owned(),
            request_id.as_str(),
        );
    }
    let parsed: Result<LoginBody, _> = serde_json::from_slice(&body);
    let Ok(parsed) = parsed else {
        return problem_response(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "request body is not the declared shape".to_owned(),
            request_id.as_str(),
        );
    };
    if !constant_time_eq(parsed.token.as_bytes(), expected) {
        return invalid_token(&request_id);
    }
    let Some((id, csrf)) = state.sessions().create() else {
        return problem_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "session store is unavailable".to_owned(),
            request_id.as_str(),
        );
    };
    let Some(cookie) = set_session_cookie(&id) else {
        state.sessions().destroy(&id);
        return problem_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "session store is unavailable".to_owned(),
            request_id.as_str(),
        );
    };
    let mut response = (
        StatusCode::OK,
        Json(serde_json::json!({"csrf_token": csrf})),
    )
        .into_response();
    response
        .headers_mut()
        .insert(axum::http::header::SET_COOKIE, cookie);
    response
}

/// Return the CSRF token for the presented session cookie, so a reloaded page
/// recovers mutation rights without re-login. 401 when the session is absent.
pub async fn get_session(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
) -> Response {
    if state.operator_token().is_none() {
        return role_disabled(&request_id);
    }
    let csrf = parse_session_cookie(&headers).and_then(|id| state.sessions().csrf_token(&id));
    let Some(csrf) = csrf else {
        // Same refusal as every gate, plus the SSO availability flag the gate
        // page needs to show or hide the sign-in button. Field-level clients
        // are unaffected; only this read carries the flag.
        let mut response = (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "type": "about:blank",
                "title": "Unauthorized",
                "status": 401,
                "code": "invalid-token",
                "detail": "operator token missing or invalid",
                "request_id": request_id.as_str(),
                "sso_available": state.oidc().is_some(),
            })),
        )
            .into_response();
        response.headers_mut().insert(
            axum::http::header::CONTENT_TYPE,
            axum::http::HeaderValue::from_static("application/problem+json"),
        );
        return response;
    };
    (
        StatusCode::OK,
        Json(serde_json::json!({"csrf_token": csrf})),
    )
        .into_response()
}

/// Idempotent logout: destroys the presented session if any and clears the
/// cookie. Deliberately ungated beyond the role check: a stale cookie must
/// still clear, and logging out is never a privilege.
pub async fn logout(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
) -> Response {
    if state.operator_token().is_none() {
        return role_disabled(&request_id);
    }
    if let Some(id) = parse_session_cookie(&headers) {
        state.sessions().destroy(&id);
    }
    let mut response = (
        StatusCode::OK,
        Json(serde_json::json!({"status": "logged-out"})),
    )
        .into_response();
    response
        .headers_mut()
        .insert(axum::http::header::SET_COOKIE, clear_session_cookie());
    response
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
