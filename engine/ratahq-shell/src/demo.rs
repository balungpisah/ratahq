//! Demo role: unauthenticated, rate-limited contribution and Passport workbench routes.
//!
//! The demo role holds only the public workload client. Bodies and queries are
//! bounded, credentials never cross the BFF boundary, and blocking upstream
//! calls are admitted through the process-wide bounded permit pool.

use axum::{extract::State, http::HeaderMap, response::Response};
use ratahq_consumer_client::PassportQuery;
use serde::Deserialize;

use crate::{
    app::ShellState,
    extract::{ShellBody, ShellPath, ShellQuery},
    request_id::RequestId,
};

pub(crate) use crate::wire::{capacity_problem, idempotency_key, parse_json, upstream_response};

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
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.public_client();
    let result = client
        .submit_typed_claim(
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
    let client = state.public_client();
    let result = client
        .submit_lifecycle_event(
            &parsed.event,
            parsed.expected_participation_epoch,
            Some(key.as_str()),
        )
        .await;
    upstream_response(result, Some(key), &request_id)
}

pub async fn dispute_state(
    State(state): State<ShellState>,
    request_id: RequestId,
    ShellPath(claim_id): ShellPath<String>,
) -> Response {
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.public_client();
    let result = client.get_dispute_state(&claim_id).await;
    upstream_response(result, None, &request_id)
}

pub(crate) async fn passport_projection(
    State(state): State<ShellState>,
    request_id: RequestId,
    ShellPath(subject): ShellPath<String>,
    ShellQuery(query): ShellQuery<PassportQueryParams>,
) -> Response {
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity_problem(&request_id);
    };
    let client = state.public_client();
    let sources = query
        .sources
        .as_deref()
        .map(|value| value.split(',').collect::<Vec<_>>())
        .unwrap_or_default();
    let result = client
        .get_passport_projection(&PassportQuery {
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
        .await;
    upstream_response(result, None, &request_id)
}
