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
//!
//! The gates are extractors ([`ReadAccess`], [`WriteAccess`]) placed before any path, query or
//! body extractor, so the role and authentication are decided before any input is parsed.

use std::sync::Arc;

use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{HeaderMap, StatusCode, Uri, request::Parts},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    app::{OperatorRole, ShellState},
    client_ip::{ClientPeer, client_key},
    config::constant_time_eq,
    console::{
        ACTIVITY_CAPACITY, ManagementRecord, OPERATION_CAPACITY, extract_operation_id,
        extract_state,
    },
    error::{problem_response, rate_limited},
    extract::{ShellBody, ShellPath, ShellQuery},
    request_id::RequestId,
    session::{
        CSRF_HEADER, MutationAuth, clear_session_cookie, parse_session_cookie, set_session_cookie,
    },
    wire::{parse_json, read, required_idempotency_key, write},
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

/// Suspend or reactivate one application; the creation time is kept across retries as above.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplicationLifecycleSubmission {
    action: String,
    created_at_unix_seconds: u64,
    idempotency_key: String,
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
pub(crate) fn gate(
    state: &ShellState,
    headers: &HeaderMap,
    request_id: &RequestId,
) -> Result<Arc<OperatorRole>, Box<Response>> {
    let Some(role) = state.operator() else {
        return Err(Box::new(role_disabled(request_id)));
    };
    if check_bearer(headers, role.token()) {
        return Ok(Arc::clone(role));
    }
    let authed = parse_session_cookie(headers).is_some_and(|id| state.sessions().validate(&id));
    if !authed {
        return Err(Box::new(invalid_token(request_id)));
    }
    Ok(Arc::clone(role))
}

/// The mutation gate: bearer as above, else a live session cookie plus the matching
/// CSRF token. A dead or absent session is `401 invalid-token` (log in again);
/// a live session with a missing or wrong CSRF token is `403 access-denied`.
pub(crate) fn gate_mutation(
    state: &ShellState,
    headers: &HeaderMap,
    request_id: &RequestId,
) -> Result<Arc<OperatorRole>, Box<Response>> {
    let Some(role) = state.operator() else {
        return Err(Box::new(role_disabled(request_id)));
    };
    if check_bearer(headers, role.token()) {
        return Ok(Arc::clone(role));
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
        MutationAuth::Allowed => Ok(Arc::clone(role)),
        MutationAuth::NoSession => Err(Box::new(invalid_token(request_id))),
        MutationAuth::BadCsrf => Err(Box::new(problem_response(
            StatusCode::FORBIDDEN,
            "access-denied",
            "CSRF token missing or invalid".to_owned(),
            request_id.as_str(),
        ))),
    }
}

/// The operator role after the read gate.
pub struct ReadAccess(pub(crate) Arc<OperatorRole>);

/// The operator role after the mutation gate.
pub struct WriteAccess(pub(crate) Arc<OperatorRole>);

impl FromRequestParts<ShellState> for ReadAccess {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &ShellState,
    ) -> Result<Self, Self::Rejection> {
        let request_id = RequestId::from_extensions(&parts.extensions);
        gate(state, &parts.headers, &request_id)
            .map(Self)
            .map_err(|refusal| *refusal)
    }
}

impl FromRequestParts<ShellState> for WriteAccess {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &ShellState,
    ) -> Result<Self, Self::Rejection> {
        let request_id = RequestId::from_extensions(&parts.extensions);
        gate_mutation(state, &parts.headers, &request_id)
            .map(Self)
            .map_err(|refusal| *refusal)
    }
}

fn malformed(request_id: &RequestId, detail: &str) -> Response {
    problem_response(
        StatusCode::BAD_REQUEST,
        "malformed-request",
        detail.to_owned(),
        request_id.as_str(),
    )
}

pub async fn status(State(state): State<ShellState>, ReadAccess(_): ReadAccess) -> Response {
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

pub async fn readiness(State(state): State<ShellState>, ReadAccess(role): ReadAccess) -> Response {
    let sample = state.sample(&role).await;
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
            Value::Null,
        ),
        Err(error) => (Value::Null, serde_json::json!(error)),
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

pub async fn alerts(State(state): State<ShellState>, ReadAccess(role): ReadAccess) -> Response {
    let sample = state.sample(&role).await;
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
    ReadAccess(_): ReadAccess,
    uri: Uri,
) -> Response {
    if uri
        .query()
        .is_some_and(|query| query.len() > MAX_QUERY_BYTES)
    {
        return malformed(&request_id, "query exceeds the configured limit");
    }
    let Ok(axum::extract::Query(query)) = axum::extract::Query::<ActivityQuery>::try_from_uri(&uri)
    else {
        return malformed(&request_id, "query is not the declared shape");
    };
    let limit = query.limit.unwrap_or(DEFAULT_ACTIVITY_LIMIT);
    if !(1..=ACTIVITY_CAPACITY).contains(&limit) {
        return malformed(&request_id, "limit must be from 1 through 500");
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

pub async fn operations(State(state): State<ShellState>, ReadAccess(_): ReadAccess) -> Response {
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
    ReadAccess(role): ReadAccess,
    uri: Uri,
) -> Response {
    let query =
        match ratahq_contract::validate_management_history_query(uri.query().unwrap_or_default()) {
            Ok(query) => query,
            Err(error) => return malformed(&request_id, history_query_detail(error)),
        };
    read(&state, &request_id, || {
        role.management().get_operator_history(&query)
    })
    .await
}

fn history_query_detail(error: ratahq_contract::HistoryQueryError) -> &'static str {
    use ratahq_contract::HistoryQueryError;
    match error {
        HistoryQueryError::QueryTooLong => "query exceeds the configured limit",
        HistoryQueryError::DuplicateParameter => "history query parameters must not repeat",
        HistoryQueryError::InvalidLimit => "history limit must be from 1 through 200",
        HistoryQueryError::InvalidTimestamp => "history date must be an unsigned Unix timestamp",
        HistoryQueryError::InvalidRange => "history start must not be after history end",
        HistoryQueryError::InvalidQuery | HistoryQueryError::InvalidCursor => {
            "history query is not the declared shape"
        }
    }
}

/// Read one committed business-history event through the typed detail endpoint.
/// It is intentionally separate from the generic operation lookup.
pub async fn history_detail(
    State(state): State<ShellState>,
    request_id: RequestId,
    ReadAccess(role): ReadAccess,
    ShellPath(event_id): ShellPath<String>,
) -> Response {
    if !ratahq_contract::valid_history_event_id(&event_id) {
        return malformed(&request_id, "event_id is invalid");
    }
    read(&state, &request_id, || {
        role.management().get_operator_history_detail(&event_id)
    })
    .await
}

/// Return authoritative live client inventory, including registration-approved
/// clients that have no in-process console operation.
pub async fn clients(
    State(state): State<ShellState>,
    request_id: RequestId,
    ReadAccess(role): ReadAccess,
) -> Response {
    read(&state, &request_id, || {
        role.management().get_operator_clients()
    })
    .await
}

pub async fn onboard(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    WriteAccess(role): WriteAccess,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<OnboardBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    let key = match required_idempotency_key(parsed.idempotency_key, &request_id) {
        Ok(key) => key,
        Err(refusal) => return *refusal,
    };
    let console = state.console();
    let application_id = parsed.application_id;
    write(
        &state,
        &request_id,
        |status, code, value| {
            console.record_onboard(
                &application_id,
                status.as_u16(),
                code.map(str::to_owned),
                request_id.as_str(),
                value.and_then(extract_operation_id),
                value.and_then(extract_state),
            );
        },
        || role.management().onboard(&application_id, Some(&key)),
    )
    .await
}

/// Read one management operation, updating the journal entry the lookup resolves.
pub async fn operation(
    State(state): State<ShellState>,
    request_id: RequestId,
    ReadAccess(role): ReadAccess,
    ShellPath(operation_id): ShellPath<String>,
) -> Response {
    if !ratahq_contract::valid_operation_id(&operation_id) {
        return malformed(
            &request_id,
            "operation_id must be 64 lowercase hexadecimal characters",
        );
    }
    write(
        &state,
        &request_id,
        |_, _, value| record_operation_check(&state, &operation_id, value),
        || role.management().get_management_operation(&operation_id),
    )
    .await
}

fn record_operation_check(state: &ShellState, operation_id: &str, value: Option<&Value>) {
    if let Some(value) = value {
        state
            .console()
            .record_operation_check(operation_id, extract_state(value));
    }
}

/// Rotate a client's key, disable its authority or renew its access through the management origin.
/// Same journaling and refusal discipline as onboarding; the idempotency key
/// rides the upstream header so a lost response retries safely.
pub async fn client_lifecycle(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    WriteAccess(role): WriteAccess,
    ShellPath(client_id): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    // Checked here, not only by the client: a refused client id must not reach the journal,
    // which records the operator-typed id as the entry's subject.
    if !ratahq_contract::valid_consumer_identifier(&client_id) {
        return malformed(&request_id, "client_id is not canonical");
    }
    let parsed = match parse_json::<LifecycleSubmission>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    // The contract nests the action inside epoch expectations; the shell forwards the
    // exact contract shape after checking the key fields locally for a fast refusal.
    let inner = match parsed.action.as_str() {
        "rotate-key" => {
            let (Some(key_id), Some(verifying_key)) = (parsed.key_id, parsed.verifying_key) else {
                return malformed(&request_id, "rotate-key needs key_id and verifying_key");
            };
            if !ratahq_contract::valid_consumer_identifier(&key_id) {
                return malformed(&request_id, "key_id is not canonical");
            }
            if !ratahq_contract::valid_verifying_key(&verifying_key) {
                return malformed(
                    &request_id,
                    "verifying_key must be 43 unpadded base64url characters",
                );
            }
            serde_json::json!({
                "action": "rotate-key",
                "key_id": key_id,
                "verifying_key": verifying_key,
            })
        }
        "disable-authority" => {
            if parsed.key_id.is_some() || parsed.verifying_key.is_some() {
                return malformed(&request_id, "disable-authority takes no key fields");
            }
            serde_json::json!({"action": "disable-authority"})
        }
        "renew-access" => {
            if parsed.key_id.is_some() || parsed.verifying_key.is_some() {
                return malformed(&request_id, "renew-access takes no key fields");
            }
            serde_json::json!({"action": "renew-access"})
        }
        _ => {
            return malformed(
                &request_id,
                "action must be rotate-key, disable-authority or renew-access",
            );
        }
    };
    let forward = serde_json::json!({
        "created_at_unix_seconds": parsed.created_at_unix_seconds,
        "expected_client_epoch": parsed.expected_client_epoch,
        "expected_key_epoch": parsed.expected_key_epoch,
        "expected_grant_epoch": parsed.expected_grant_epoch,
        "action": inner,
    });
    let key = match required_idempotency_key(parsed.idempotency_key, &request_id) {
        Ok(key) => key,
        Err(refusal) => return *refusal,
    };
    let console = state.console();
    write(
        &state,
        &request_id,
        |status, code, value| {
            console.record_management(ManagementRecord {
                action: "client-lifecycle",
                subject: &client_id,
                request_id_param: None,
                status: status.as_u16(),
                code: code.map(str::to_owned),
                request_id: request_id.as_str(),
                operation_id: value.and_then(extract_operation_id),
                last_state: value.and_then(extract_state),
            });
        },
        || {
            role.management()
                .manage_client_lifecycle(&client_id, &forward, Some(key.as_str()))
        },
    )
    .await
}

/// Suspend or reactivate one application, journaled like the client lifecycle.
pub async fn application_lifecycle(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    WriteAccess(role): WriteAccess,
    ShellPath(application_id): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    if !ratahq_contract::valid_consumer_identifier(&application_id) {
        return malformed(&request_id, "application_id is not canonical");
    }
    let parsed = match parse_json::<ApplicationLifecycleSubmission>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    if !matches!(parsed.action.as_str(), "suspend" | "reactivate") {
        return malformed(&request_id, "action must be suspend or reactivate");
    }
    let forward = serde_json::json!({
        "created_at_unix_seconds": parsed.created_at_unix_seconds,
        "action": parsed.action,
    });
    let key = match required_idempotency_key(parsed.idempotency_key, &request_id) {
        Ok(key) => key,
        Err(refusal) => return *refusal,
    };
    let console = state.console();
    write(
        &state,
        &request_id,
        |status, code, value| {
            console.record_management(ManagementRecord {
                action: "application-lifecycle",
                subject: &application_id,
                request_id_param: None,
                status: status.as_u16(),
                code: code.map(str::to_owned),
                request_id: request_id.as_str(),
                operation_id: value.and_then(extract_operation_id),
                last_state: value.and_then(extract_state),
            });
        },
        || {
            role.management().manage_application_lifecycle(
                &application_id,
                &forward,
                Some(key.as_str()),
            )
        },
    )
    .await
}

/// Read one client-lifecycle operation, updating the journal entry the lookup resolves.
pub async fn lifecycle_operation(
    State(state): State<ShellState>,
    request_id: RequestId,
    ReadAccess(role): ReadAccess,
    ShellPath(operation_id): ShellPath<String>,
) -> Response {
    if !ratahq_contract::valid_operation_id(&operation_id) {
        return malformed(
            &request_id,
            "operation_id must be 64 lowercase hexadecimal characters",
        );
    }
    write(
        &state,
        &request_id,
        |_, _, value| record_operation_check(&state, &operation_id, value),
        || {
            role.management()
                .get_client_lifecycle_operation(&operation_id)
        },
    )
    .await
}

/// Read one application's claim through the tenant-bound management authority.
pub async fn dispute(
    State(state): State<ShellState>,
    request_id: RequestId,
    ReadAccess(role): ReadAccess,
    ShellPath((application_id, claim_id)): ShellPath<(String, String)>,
) -> Response {
    read(&state, &request_id, || {
        role.management()
            .get_management_dispute_state(&application_id, &claim_id)
    })
    .await
}

/// List registration requests in filing order, filtered by decision state.
pub async fn registration_requests(
    State(state): State<ShellState>,
    request_id: RequestId,
    ReadAccess(role): ReadAccess,
    ShellQuery(query): ShellQuery<RegistrationListQuery>,
) -> Response {
    let status = query.status.unwrap_or_else(|| "pending".to_owned());
    read(&state, &request_id, || {
        role.management().list_registration_requests(&status)
    })
    .await
}

/// Read one registration request and its decision, if any.
pub async fn registration_request(
    State(state): State<ShellState>,
    request_id: RequestId,
    ReadAccess(role): ReadAccess,
    ShellPath(request_id_param): ShellPath<String>,
) -> Response {
    read(&state, &request_id, || {
        role.management()
            .get_registration_request(&request_id_param)
    })
    .await
}

pub async fn approve_registration(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    WriteAccess(role): WriteAccess,
    ShellPath(request_id_param): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    decide_registration(
        &state,
        &request_id,
        &headers,
        &role,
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
    WriteAccess(role): WriteAccess,
    ShellPath(request_id_param): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    decide_registration(
        &state,
        &request_id,
        &headers,
        &role,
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
    role: &OperatorRole,
    request_id_param: &str,
    approve: bool,
    body: &[u8],
) -> Response {
    let parsed = match parse_json::<DecisionBody>(headers, body, request_id) {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    let key = match required_idempotency_key(parsed.idempotency_key, request_id) {
        Ok(key) => key,
        Err(refusal) => return *refusal,
    };
    let action = if approve {
        "registration-approve"
    } else {
        "registration-refuse"
    };
    let console = state.console();
    let mut upstream = serde_json::json!({
        "created_at_unix_seconds": crate::console::now_unix_ms() / 1000,
    });
    // The contract has no null reason: an approval without one leaves the field out.
    if let Some(reason) = parsed.reason {
        upstream["reason"] = reason.into();
    }
    write(
        state,
        request_id,
        |status, code, value| {
            let subject = value
                .and_then(|value| value["result"]["application_id"].as_str())
                .unwrap_or(request_id_param);
            console.record_management(ManagementRecord {
                action,
                subject,
                request_id_param: Some(request_id_param),
                status: status.as_u16(),
                code: code.map(str::to_owned),
                request_id: request_id.as_str(),
                operation_id: value.and_then(extract_operation_id),
                last_state: value
                    .and_then(|value| value["result"]["decision"].as_str().map(str::to_owned)),
            });
        },
        || {
            role.management().decide_registration_request(
                request_id_param,
                approve,
                &upstream,
                Some(&key),
            )
        },
    )
    .await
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
    let Some(role) = state.operator() else {
        return role_disabled(&request_id);
    };
    let allowed = peer.map_or(Ok(()), |addr| {
        let key = client_key(addr.ip(), &headers, state.trusted_proxies());
        state.login_check(key)
    });
    if let Err(wait) = allowed {
        return rate_limited(
            "access-token-capacity-exhausted",
            "login capacity is exhausted",
            wait,
            request_id.as_str(),
        );
    }
    let parsed = match parse_json::<LoginBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    if !constant_time_eq(parsed.token.as_bytes(), role.token()) {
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
    if state.operator().is_none() {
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
    if state.operator().is_none() {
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrustAdvisorSimulateBody {
    parameters: Option<ratahq_engine::trust::parameters::TrustParameterSet>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrustAdvisorShadowDiffBody {
    request: ratahq_engine::trust::advisor::TrustRequest,
    proposal: ratahq_engine::trust::advisor::TrustParameterProposal,
}

fn advisor_outcome_response<T: serde::Serialize>(
    outcome: Result<Result<T, ratahq_engine::error::TrustError>, tokio::task::JoinError>,
    request_id: &RequestId,
) -> Response {
    match outcome {
        Ok(Ok(report)) => (StatusCode::OK, Json(report)).into_response(),
        Ok(Err(error)) => malformed(request_id, &error.to_string()),
        Err(_) => problem_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "trust advisor worker unavailable".to_owned(),
            request_id.as_str(),
        ),
    }
}

/// Run the 6-scenario deterministic adversarial & fairness suite against optional
/// `TrustParameterSet` parameters (defaulting to `ratahq-trust-defaults/1`).
pub async fn trust_advisor_simulate(
    request_id: RequestId,
    headers: HeaderMap,
    WriteAccess(_): WriteAccess,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<TrustAdvisorSimulateBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    let param_set = parsed
        .parameters
        .unwrap_or_else(ratahq_engine::trust::parameters::default_trust_parameter_set);
    let outcome = tokio::task::spawn_blocking(move || {
        let params = param_set.validate()?;
        ratahq_engine::trust::simulate::run_adversarial_suite(&params)
    })
    .await;
    advisor_outcome_response(outcome, &request_id)
}

/// Compute a PII-free `AreaHealthSnapshot` (`ratahq-trust-health/1`) for an area `TrustRequest`.
pub async fn trust_advisor_health(
    request_id: RequestId,
    headers: HeaderMap,
    WriteAccess(_): WriteAccess,
    ShellBody(body): ShellBody,
) -> Response {
    let request = match parse_json::<ratahq_engine::trust::advisor::TrustRequest>(
        &headers,
        &body,
        &request_id,
    ) {
        Ok(request) => request,
        Err(refusal) => return *refusal,
    };
    let outcome = tokio::task::spawn_blocking(move || {
        ratahq_engine::trust::advisor::analyze_area_health(&request)
    })
    .await;
    advisor_outcome_response(outcome, &request_id)
}

/// Evaluate a candidate `TrustParameterProposal` (`ratahq-trust-proposal/1`) against an area
/// `TrustRequest`, returning a deterministic `ShadowDiffReport` (`ratahq-trust-shadow-diff/1`).
/// `governance_gate.auto_apply_permitted` is always `false`.
pub async fn trust_advisor_shadow_diff(
    request_id: RequestId,
    headers: HeaderMap,
    WriteAccess(_): WriteAccess,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<TrustAdvisorShadowDiffBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    let outcome = tokio::task::spawn_blocking(move || {
        ratahq_engine::trust::advisor::evaluate_parameter_proposal(
            &parsed.request,
            &parsed.proposal,
        )
    })
    .await;
    advisor_outcome_response(outcome, &request_id)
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
