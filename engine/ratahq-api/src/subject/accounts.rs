//! The accounts of the signed-in person: the list, and what they do to one linked account.

use super::*;
use crate::extract::ApiPath;

/// `GET /subject/accounts`: from a RataHQ sign-in all open accounts of the person, from any other
/// one only the account it signed in to.
pub(crate) async fn list<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let handle = cookie(&headers, SESSION_COOKIE).ok_or_else(refused)?;
    let (read, now) = state.read_for_authorized_now()?;
    let view = read
        .subject_accounts(&handle, now)
        .await
        .map_err(map_protected_error)?;
    Ok(json_no_store(view))
}

/// `GET /subject/accounts/{account}/unlink`: what unlinking the account would end.
pub(crate) async fn unlink_preview<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    ApiPath(account): ApiPath<String>,
) -> Result<Response, ApiError> {
    let handle = cookie(&headers, SESSION_COOKIE).ok_or_else(refused)?;
    let (read, now) = state.read_for_authorized_now()?;
    let view = read
        .subject_unlink_preview(&handle, &account, now)
        .await
        .map_err(map_protected_error)?;
    Ok(json_no_store(view))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectAccountUnlinkRequest {
    /// The `consequence` of the preview that the person saw.
    pub consequence: String,
}

/// `POST /subject/accounts/{account}/unlink`: unlink it (fresh `unlink-account` step-up that names
/// it, CSRF, `Idempotency-Key`). The session is rotated.
pub(crate) async fn unlink<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    ApiPath(account): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<SubjectAccountUnlinkRequest>,
) -> Result<Response, ApiError> {
    if request.consequence.len() > 64 {
        return Err(ApiError::MalformedRequest {
            reason: "consequence is bounded".to_owned(),
        });
    }
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let (view, successor) = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_unlink_account(
                        &handle,
                        &csrf,
                        &key,
                        &account,
                        &request.consequence,
                        now,
                    )
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    Ok(answered(view.result, successor.as_ref()))
}

/// `POST /subject/accounts/{account}/leave`: leave a linked account (fresh `leave` step-up that
/// names it, CSRF, `Idempotency-Key`). The session is rotated and goes on.
pub(crate) async fn leave<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    ApiPath(account): ApiPath<String>,
    idempotency_key: IdempotencyKey,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let (view, successor) = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_leave_account(&handle, &csrf, &key, &account, now)
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    Ok(answered(view.result, successor.as_ref()))
}

/// `POST /subject/accounts/{account}/close-departure`: finish that leave, confirmed the same way.
pub(crate) async fn close_departure<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    ApiPath(account): ApiPath<String>,
    idempotency_key: IdempotencyKey,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let (view, successor) = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_close_account_departure(&handle, &csrf, &key, &account, now)
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    Ok(answered(view.result, successor.as_ref()))
}

fn answered(
    result: impl serde::Serialize,
    successor: Option<&ratahq_service::persistence::subject::IssuedSubjectSession>,
) -> Response {
    let mut response = json_no_store(serde_json::json!({ "result": result }));
    if let Some(issued) = successor {
        set_session_cookie(&mut response, &issued.handle);
    }
    response
}
