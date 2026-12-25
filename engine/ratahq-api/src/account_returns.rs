//! The adjudicators' routes for the return of an account to its person.
//!
//! The objection code leaves the service in one answer only: to the adjudicator who makes the
//! notice, after it is on record that they were shown it.

use axum::{
    Json,
    extract::State,
    response::{IntoResponse, Response},
};
use ratahq_store::Store;

use super::*;
use crate::dto::{ApproveReturnRequest, IdentityAdjudicationRequest, ProposeReturnRequest};

/// How often the notice of one return can be made: each time is an event for good.
pub(crate) const NOTICES_BURST_PER_RETURN: u32 = 10;
pub(crate) const NOTICES_PER_SECOND_PER_RETURN: f64 = 1.0 / 600.0;

pub(super) async fn candidate<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath(subject): ApiPath<String>,
) -> Result<Json<ratahq_service::IdentityReturnCandidateView>, ApiError> {
    let (read, now) = state.read_for_authorized_now()?;
    read.identity_return_candidate(token.expose_to_service(), &subject, now)
        .map(Json)
        .map_err(map_protected_error)
}

pub(super) async fn propose<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<ProposeReturnRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_command(idempotency_key.into_inner());
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                service
                    .propose_identity_return(token.expose_to_service(), command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

pub(super) async fn approve<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(proposal_id): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<ApproveReturnRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_decision_command(idempotency_key.into_inner(), proposal_id);
    decide_identity_proposal(&state, admission, token, command).await
}

pub(super) async fn view<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath(return_id): ApiPath<String>,
) -> Result<Json<ratahq_service::IdentityReturnView>, ApiError> {
    let (read, now) = state.read_for_authorized_now()?;
    read.identity_return(token.expose_to_service(), &return_id, now)
        .map(Json)
        .map_err(map_protected_error)
}

pub(super) async fn make_notice<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(return_id): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<IdentityAdjudicationRequest>,
) -> Result<Response, ApiError> {
    // Only an adjudicator, and only a return that exists, reaches the limit.
    {
        let (read, now) = state.read_for_authorized_now()?;
        read.identity_return(token.expose_to_service(), &return_id, now)
            .map_err(map_protected_error)?;
    }
    if !state.return_notices.allow(return_id.clone()) {
        return Err(ApiError::TypedRefusal {
            status: axum::http::StatusCode::TOO_MANY_REQUESTS,
            code: "identity-return-notice-limited",
            detail: "the notice of this return was made too often; wait ten minutes".to_owned(),
        });
    }
    let command = request.into_return_command(idempotency_key.into_inner(), return_id);
    let notice = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                service
                    .make_identity_return_notice(token.expose_to_service(), command, now)
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    let mut response = Json(notice).into_response();
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    Ok(response)
}

pub(super) async fn record_notice<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(return_id): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<IdentityAdjudicationRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_return_command(idempotency_key.into_inner(), return_id);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                service
                    .record_identity_return_notice(token.expose_to_service(), command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

pub(super) async fn stop<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(return_id): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<IdentityAdjudicationRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_return_command(idempotency_key.into_inner(), return_id);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                service
                    .stop_identity_return(token.expose_to_service(), command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}
