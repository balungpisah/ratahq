//! Consumer console role: approved workloads acting through caller-signed assertions.
//!
//! Each request carries a `private_key_jwt` assertion signed in the browser
//! from the consumer's own keypair. The shell exchanges it exactly once via
//! `AssertionBearer` (which shape-checks it first) and forwards a single call; assertion
//! and resulting token live in the request frame only — never logged, never
//! stored, never cached, never retried (a second exchange of one assertion
//! would strike the service's replay protection).

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use ratahq_consumer_client::{HistoryFilter, PassportQuery};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    app::ShellState,
    extract::ShellBody,
    request_id::RequestId,
    wire::{capacity_problem, idempotency_key, malformed_body, parse_json, upstream_response},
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryDetailBody {
    client_id: String,
    client_assertion: String,
    event_id: String,
}

pub async fn config(State(state): State<ShellState>) -> Response {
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
    let parsed = match parse_json::<VerifyBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let result = client
        .verify(&parsed.client_id, &parsed.client_assertion)
        .await
        .map(|grant| serde_json::json!({"expires_at": grant.expires_at, "scope": grant.scope}));
    upstream_response(result, None, &request_id)
}

pub async fn submit_claim(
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
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let result = client
        .submit_typed_claim(
            &parsed.client_id,
            &parsed.client_assertion,
            &parsed.claim,
            parsed.expected_participation_epoch,
            &parsed.owner_presentation_grant_id,
            Some(key.as_str()),
        )
        .await;
    upstream_response(result, Some(key), &request_id)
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
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let result = client
        .submit_lifecycle_event(
            &parsed.client_id,
            &parsed.client_assertion,
            &parsed.event,
            parsed.expected_participation_epoch,
            Some(key.as_str()),
        )
        .await;
    upstream_response(result, Some(key), &request_id)
}

pub async fn projection(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<ProjectionBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let source_refs = parsed
        .sources
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let result = client
        .get_passport_projection(
            &parsed.client_id,
            &parsed.client_assertion,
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
        .await;
    upstream_response(result, None, &request_id)
}

pub async fn dispute_state(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<DisputeBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let result = client
        .get_dispute_state(
            &parsed.client_id,
            &parsed.client_assertion,
            &parsed.claim_id,
        )
        .await;
    upstream_response(result, None, &request_id)
}

/// Read durable business history for the authenticated browser client. The body is the
/// caller's `client_id` and `client_assertion` beside the contract's history filter fields;
/// only the filter is forwarded, and the assertion is never retried or put into the response.
pub async fn history(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let mut envelope =
        match parse_json::<serde_json::Map<String, Value>>(&headers, &body, &request_id) {
            Ok(envelope) => envelope,
            Err(response) => return *response,
        };
    let (Some(Value::String(client_id)), Some(Value::String(client_assertion))) = (
        envelope.remove("client_id"),
        envelope.remove("client_assertion"),
    ) else {
        return malformed_body(&request_id);
    };
    let Ok(filter) = serde_json::from_value::<HistoryFilter>(Value::Object(envelope)) else {
        return malformed_body(&request_id);
    };
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let result = client
        .get_consumer_history(&client_id, &client_assertion, &filter)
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
    let parsed = match parse_json::<HistoryDetailBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let result = client
        .get_consumer_history_detail(
            &parsed.client_id,
            &parsed.client_assertion,
            &parsed.event_id,
        )
        .await;
    upstream_response(result, None, &request_id)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EnrolMemberBody {
    client_id: String,
    client_assertion: String,
    account_ref: String,
    idempotency_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InspectMemberBody {
    client_id: String,
    client_assertion: String,
    membership_handle: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignedEvidenceBody {
    client_id: String,
    client_assertion: String,
    signed: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantMutationBody {
    client_id: String,
    client_assertion: String,
    owner_presentation_grant_id: String,
    body: Value,
    idempotency_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InspectGrantBody {
    client_id: String,
    client_assertion: String,
    owner_presentation_grant_id: String,
    subject: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TrustOpinionBody {
    client_id: String,
    client_assertion: String,
    request: Value,
}

pub async fn enrol_member(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<EnrolMemberBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let key = match idempotency_key(parsed.idempotency_key, &request_id) {
        Ok(key) => key,
        Err(response) => return *response,
    };
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let result = state
        .assertion_client()
        .enrol_member(
            &parsed.client_id,
            &parsed.client_assertion,
            &parsed.account_ref,
            Some(key.as_str()),
        )
        .await;
    upstream_response(result, Some(key), &request_id)
}

pub async fn get_membership(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<InspectMemberBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let result = state
        .assertion_client()
        .get_membership(
            &parsed.client_id,
            &parsed.client_assertion,
            &parsed.membership_handle,
        )
        .await;
    upstream_response(result, None, &request_id)
}

pub async fn platform_handle(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<VerifyBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let result = state
        .assertion_client()
        .get_platform_handle(&parsed.client_id, &parsed.client_assertion)
        .await;
    upstream_response(result, None, &request_id)
}

pub async fn submit_evidence_record(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<SignedEvidenceBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let signed = match ratahq_consumer_client::SignedEvidence::from_signed_record(&parsed.signed) {
        Ok(signed) => signed,
        Err(error) => return crate::error::client_error_response(error, request_id.as_str()),
    };
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let key = signed.idempotency_key().to_owned();
    let result = state
        .assertion_client()
        .submit_evidence_record(&parsed.client_id, &parsed.client_assertion, &signed)
        .await;
    upstream_response(result, Some(key), &request_id)
}

pub async fn submit_evidence_transition(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<SignedEvidenceBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let signed =
        match ratahq_consumer_client::SignedEvidence::from_signed_transition(&parsed.signed) {
            Ok(signed) => signed,
            Err(error) => return crate::error::client_error_response(error, request_id.as_str()),
        };
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let key = signed.idempotency_key().to_owned();
    let result = state
        .assertion_client()
        .submit_evidence_transition(&parsed.client_id, &parsed.client_assertion, &signed)
        .await;
    upstream_response(result, Some(key), &request_id)
}

pub async fn register_grant(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    grant_mutation(state, request_id, headers, body, GrantAction::Register).await
}

pub async fn inspect_grant(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<InspectGrantBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let result = state
        .assertion_client()
        .inspect_owner_presentation_grant(
            &parsed.client_id,
            &parsed.client_assertion,
            &parsed.owner_presentation_grant_id,
            &parsed.subject,
        )
        .await;
    upstream_response(result, None, &request_id)
}

pub async fn withdraw_grant(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    grant_mutation(state, request_id, headers, body, GrantAction::Withdraw).await
}

pub async fn supersede_grant(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    grant_mutation(state, request_id, headers, body, GrantAction::Supersede).await
}

pub async fn narrow_grant(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    grant_mutation(state, request_id, headers, body, GrantAction::Narrow).await
}

#[derive(Clone, Copy)]
enum GrantAction {
    Register,
    Withdraw,
    Supersede,
    Narrow,
}

async fn grant_mutation(
    state: ShellState,
    request_id: RequestId,
    headers: HeaderMap,
    body: axum::body::Bytes,
    action: GrantAction,
) -> Response {
    let parsed = match parse_json::<GrantMutationBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let key = match idempotency_key(parsed.idempotency_key, &request_id) {
        Ok(key) => key,
        Err(response) => return *response,
    };
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.assertion_client();
    let result = match action {
        GrantAction::Register => {
            client
                .register_owner_presentation_grant(
                    &parsed.client_id,
                    &parsed.client_assertion,
                    &parsed.body,
                    &parsed.owner_presentation_grant_id,
                    Some(key.as_str()),
                )
                .await
        }
        GrantAction::Withdraw => {
            client
                .withdraw_owner_presentation_grant(
                    &parsed.client_id,
                    &parsed.client_assertion,
                    &parsed.body,
                    &parsed.owner_presentation_grant_id,
                    Some(key.as_str()),
                )
                .await
        }
        GrantAction::Supersede => {
            client
                .supersede_owner_presentation_grant(
                    &parsed.client_id,
                    &parsed.client_assertion,
                    &parsed.body,
                    &parsed.owner_presentation_grant_id,
                    Some(key.as_str()),
                )
                .await
        }
        GrantAction::Narrow => {
            client
                .narrow_owner_presentation_grant(
                    &parsed.client_id,
                    &parsed.client_assertion,
                    &parsed.body,
                    &parsed.owner_presentation_grant_id,
                    Some(key.as_str()),
                )
                .await
        }
    };
    upstream_response(result, Some(key), &request_id)
}

pub async fn trust_opinion(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellBody(body): ShellBody,
) -> Response {
    let parsed = match parse_json::<TrustOpinionBody>(&headers, &body, &request_id) {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let result = state
        .assertion_client()
        .get_trust_opinion(&parsed.client_id, &parsed.client_assertion, &parsed.request)
        .await;
    upstream_response(result, None, &request_id)
}
