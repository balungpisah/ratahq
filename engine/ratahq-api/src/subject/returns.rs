//! The person's side of the return of an account.
//!
//! These routes are public: whoever asks has no sign-in that works. So every refusal of them is
//! the same answer, whatever the reason and also where the service failed, and says nothing about
//! a person, a return or a code. No code is ever part of a URL.

use std::collections::HashMap;

use axum::{
    Json,
    extract::State,
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use ratahq_identity::LeaveDecision;
use ratahq_service::{persistence::subject::ReturnSignIn, return_codes::ReturnRequestCode};
use ratahq_store::Store;
use serde::Deserialize;

use super::{
    ApiError, ConsumerAppState, Purpose, SESSION_COOKIE, SubjectLoginRequest, SubjectLogins,
    Transaction, cookie, digest, json_no_store, map_protected_error, no_store, random_token,
    rate_limited, redirect_to_me_with, refused, session_and_csrf, set_cookie, set_session_cookie,
    start,
};
use crate::{
    extract::{ApiPath, IdempotencyKey, StrictJson},
    peer::PeerAddress,
    telemetry,
};

/// The browser that signed in for a request code, until it has read it.
pub const RETURN_REQUEST_COOKIE: &str = "__Host-ratahq-subject-return";
/// How long that browser can read its code again. The code itself is valid for longer.
pub const RETURN_REQUEST_SHOWN_SECONDS: u64 = 60 * 60;
/// Request codes held in memory at once.
pub const MAX_SHOWN_REQUEST_CODES: usize = 4096;
/// Objections by code from one address: a burst, then one a minute.
pub const OBJECTIONS_BURST_PER_PEER: u32 = 5;
pub const OBJECTIONS_PER_SECOND_PER_PEER: f64 = 1.0 / 60.0;
const MAX_OBJECTION_CODE_BYTES: usize = 256;

/// A request code that waits for its browser, by the digest of the browser's cookie.
pub(super) struct ShownRequestCode {
    code: ReturnRequestCode,
    until: u64,
}

pub(super) type ShownRequestCodes = HashMap<[u8; 32], ShownRequestCode>;

impl SubjectLogins {
    fn show_request_code(&self, code: ReturnRequestCode, now: u64) -> Result<String, ApiError> {
        let browser = random_token()?;
        let mut shown = self
            .request_codes
            .lock()
            .map_err(|_| ApiError::DependencyUnavailable)?;
        shown.retain(|_, held| now < held.until);
        if shown.len() >= MAX_SHOWN_REQUEST_CODES {
            return Err(ApiError::DependencyUnavailable);
        }
        let until = now.saturating_add(RETURN_REQUEST_SHOWN_SECONDS);
        shown.insert(digest(&browser), ShownRequestCode { code, until });
        Ok(browser)
    }

    fn shown_request_code(&self, browser: &str, now: u64) -> Option<String> {
        let shown = self.request_codes.lock().ok()?;
        shown
            .get(&digest(browser))
            .filter(|held| now < held.until)
            .map(|held| held.code.expose().to_owned())
    }
}

/// `POST /subject/returns/request`: sign in with the provider account that is to become the
/// person's new sign-in. It opens no account; it gives a code that names that provider account.
pub(crate) async fn begin_request<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    peer: Option<axum::Extension<PeerAddress>>,
    headers: HeaderMap,
    StrictJson(request): StrictJson<SubjectLoginRequest>,
) -> Result<Response, ApiError> {
    begin(&state, &headers, peer, request, Purpose::ReturnRequest).await
}

/// `POST /subject/returns/complete`: sign in with that provider account again, after the wait.
pub(crate) async fn begin_completion<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    peer: Option<axum::Extension<PeerAddress>>,
    headers: HeaderMap,
    StrictJson(request): StrictJson<SubjectLoginRequest>,
) -> Result<Response, ApiError> {
    begin(&state, &headers, peer, request, Purpose::ReturnCompletion).await
}

async fn begin<S: Store + 'static>(
    state: &ConsumerAppState<S>,
    headers: &HeaderMap,
    peer: Option<axum::Extension<PeerAddress>>,
    request: SubjectLoginRequest,
    purpose: Purpose,
) -> Result<Response, ApiError> {
    start(
        state,
        headers,
        peer.map(|axum::Extension(peer)| peer),
        request.application,
        request.route,
        purpose,
    )
    .await
    .map_err(|_| refused())
}

/// The provider's answer to a sign-in for a request code. Writes nothing and signs nobody in.
pub(super) fn finish_request<S: Store>(
    state: &ConsumerAppState<S>,
    transaction: &Transaction,
    id_token: &str,
) -> Result<Response, ApiError> {
    let (read, now) = state.read_for_authorized_now()?;
    let code = read
        .return_request_code(sign_in(transaction, id_token), now)
        .map_err(|_| refused())?;
    let browser = state.subject.show_request_code(code, now)?;
    let mut response = redirect_to_me_with("return", "code");
    if let Some(cookie) = set_cookie(
        RETURN_REQUEST_COOKIE,
        &browser,
        "Strict",
        RETURN_REQUEST_SHOWN_SECONDS,
    ) {
        response
            .headers_mut()
            .append(axum::http::header::SET_COOKIE, cookie);
    }
    Ok(response)
}

/// The provider's answer to the sign-in that completes a return.
pub(super) async fn finish_completion<S: Store + 'static>(
    state: &ConsumerAppState<S>,
    transaction: Transaction,
    id_token: String,
) -> Result<Response, ApiError> {
    let started_at = transaction.created_at;
    let session = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .complete_account_return(sign_in(&transaction, &id_token), started_at, now)
                    .await
                    .map_err(|_| refused())
            })
        })
        .await?;
    // Without a session the return is complete all the same: the person signs in as usual.
    let mut response = redirect_to_me_with("return", if session.is_some() { "ok" } else { "done" });
    if let Some(issued) = session {
        set_session_cookie(&mut response, &issued.handle);
    }
    Ok(response)
}

fn sign_in<'a>(transaction: &'a Transaction, id_token: &'a str) -> ReturnSignIn<'a> {
    ReturnSignIn {
        application: &transaction.application,
        route: &transaction.route,
        id_token,
        nonce: &transaction.nonce,
    }
}

/// `GET /subject/returns/request-code`: the code, for the browser that signed in for it.
pub(crate) async fn request_code<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let now = state.trusted_unix_now().map_err(|_| refused())?;
    let code = cookie(&headers, RETURN_REQUEST_COOKIE)
        .and_then(|browser| state.subject.shown_request_code(&browser, now))
        .ok_or_else(refused)?;
    Ok(json_no_store(serde_json::json!({ "request_code": code })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectReturnObjectionRequest {
    pub objection_code: String,
}

/// `POST /subject/returns/object`: stop the return whose objection code this is. It gives nobody
/// access. Limited per client address, and refused in one way only.
pub(crate) async fn object<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    peer: Option<axum::Extension<PeerAddress>>,
    headers: HeaderMap,
    StrictJson(request): StrictJson<SubjectReturnObjectionRequest>,
) -> Result<Response, ApiError> {
    let peer = state
        .subject
        .peer_key(peer.map(|axum::Extension(peer)| peer), &headers);
    if rate_limited(state.subject.objections.allow(peer)) {
        return Err(refused());
    }
    let stopped = if request.objection_code.len() > MAX_OBJECTION_CODE_BYTES {
        Err(refused())
    } else {
        state
            .run_mutation(move |service, now| {
                Box::pin(async move {
                    service
                        .object_to_return(&request.objection_code, now)
                        .await
                        .map_err(|_| refused())
                })
            })
            .await
    };
    if stopped.is_err() {
        telemetry::metrics().record_return_objection_refused();
        return Err(refused());
    }
    Ok(json_no_store(serde_json::json!({ "state": "stopped" })))
}

/// `GET /subject/open-leaves`: the leaves the returned person of this session decides about.
pub(crate) async fn open_leaves<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let handle = cookie(&headers, SESSION_COOKIE).ok_or_else(refused)?;
    let (read, now) = state.read_for_authorized_now()?;
    read.subject_open_leaves(&handle, now)
        .await
        .map(json_no_store)
        .map_err(map_protected_error)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectOpenLeaveDecisionRequest {
    pub decision: LeaveDecision,
}

/// `POST /subject/open-leaves/{membership_handle}/decision`: finish or cancel such a leave (fresh
/// `leave` step-up, CSRF, `Idempotency-Key`). The step-up is consumed: the session is rotated.
pub(crate) async fn decide_open_leave<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    ApiPath(membership_handle): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<SubjectOpenLeaveDecisionRequest>,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let (view, successor) = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_decide_open_leave(
                        &handle,
                        &csrf,
                        &key,
                        &membership_handle,
                        request.decision,
                        now,
                    )
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    let mut response = Json(serde_json::json!({ "result": view.result })).into_response();
    no_store(&mut response);
    if let Some(issued) = successor {
        set_session_cookie(&mut response, &issued.handle);
    }
    Ok(response)
}
