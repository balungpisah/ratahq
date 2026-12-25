//! `/subject/passkeys`: the passkeys of the RataHQ account.
//!
//! A ceremony is two calls: the start answers with the options for the browser and a ceremony
//! token, and the completion brings the token back with the device's answer. A started ceremony
//! is held in memory, belongs to one session, lives five minutes and is used once. The site
//! address comes from the operator's configuration only.

use ratahq_identity::{StepUpAction, domain::MembershipId};
use ratahq_passkey::{PasskeySite, PendingPasskey, PendingUse};
use ratahq_service::persistence::subject::PasskeyConfirmation;
use serde_json::Value;

use super::*;

/// The configured site address, for example `https://me.example`.
pub const SUBJECT_ORIGIN_ENV: &str = "RATAHQ_API_SUBJECT_ORIGIN";
const CEREMONY_TTL_SECONDS: u64 = 5 * 60;
const MAX_CEREMONIES: usize = 4096;

enum Pending {
    Add(PendingPasskey),
    /// With the account that a `link-account` confirmation names.
    Confirm(StepUpAction, Option<MembershipId>, PendingUse),
}

struct Ceremony {
    session_verifier: String,
    started_at: u64,
    pending: Pending,
}

/// The configured site and the started ceremonies.
pub struct Passkeys {
    site: PasskeySite,
    ceremonies: Mutex<HashMap<String, Ceremony>>,
}

impl std::fmt::Debug for Passkeys {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Passkeys").finish_non_exhaustive()
    }
}

impl Passkeys {
    pub fn new(origin: &str) -> Result<Self, &'static str> {
        Ok(Self {
            site: PasskeySite::new(origin).map_err(
                |_| "RATAHQ_API_SUBJECT_ORIGIN must be an https origin with a host name",
            )?,
            ceremonies: Mutex::new(HashMap::new()),
        })
    }

    /// From the environment; `None` when unset or empty, and then no passkey can be used.
    pub fn from_env() -> Result<Option<Self>, &'static str> {
        match std::env::var(SUBJECT_ORIGIN_ENV) {
            Err(std::env::VarError::NotPresent) => Ok(None),
            Err(std::env::VarError::NotUnicode(_)) => Err("RATAHQ_API_SUBJECT_ORIGIN is invalid"),
            Ok(origin) if origin.is_empty() => Ok(None),
            Ok(origin) => Self::new(&origin).map(Some),
        }
    }

    /// Hold a started ceremony in place of any earlier one of the same session.
    fn hold(&self, ceremony: Ceremony) -> Result<String, ApiError> {
        let token = random_token()?;
        let mut held = self
            .ceremonies
            .lock()
            .map_err(|_| ApiError::DependencyUnavailable)?;
        held.retain(|_, other| {
            ceremony.started_at.saturating_sub(other.started_at) < CEREMONY_TTL_SECONDS
                && other.session_verifier != ceremony.session_verifier
        });
        if held.len() >= MAX_CEREMONIES {
            return Err(ApiError::DependencyUnavailable);
        }
        held.insert(token.clone(), ceremony);
        Ok(token)
    }

    fn take(&self, token: &str, now: u64) -> Option<Ceremony> {
        let ceremony = self.ceremonies.lock().ok()?.remove(token)?;
        (now.saturating_sub(ceremony.started_at) < CEREMONY_TTL_SECONDS).then_some(ceremony)
    }
}

fn passkey_refused(detail: &str) -> ApiError {
    ApiError::TypedRefusal {
        status: StatusCode::UNPROCESSABLE_ENTITY,
        code: "passkey-refused",
        detail: detail.to_owned(),
    }
}

fn configured<S: Store>(state: &ConsumerAppState<S>) -> Result<Arc<Passkeys>, ApiError> {
    state
        .passkeys
        .clone()
        .ok_or_else(|| passkey_refused("passkeys are not set up on this service"))
}

fn started(token: String, options: Value) -> Response {
    json_no_store(serde_json::json!({ "ceremony": token, "options": options }))
}

fn receipt(
    result: impl serde::Serialize,
    successor: Option<ratahq_service::persistence::subject::IssuedSubjectSession>,
) -> Response {
    let mut response = json_no_store(serde_json::json!({ "result": result }));
    if let Some(issued) = successor {
        set_session_cookie(&mut response, &issued.handle);
    }
    response
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectPasskeyConfirmationStartRequest {
    pub action: String,
    /// The claim link whose account `link-account` links; for that action only.
    #[serde(default)]
    pub claim_token: Option<String>,
    /// The account that the action is about, by its membership handle, where it is not the one
    /// the session signed in to. `open-account` and `unlink-account` always name it.
    #[serde(default)]
    pub account: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectPasskeyConfirmationRequest {
    pub ceremony: String,
    pub credential: Value,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectPasskeyAddRequest {
    pub ceremony: String,
    pub name: String,
    pub credential: Value,
}

/// `GET /subject/passkeys`: the account's passkeys that still work.
pub(crate) async fn list<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let handle = cookie(&headers, SESSION_COOKIE).ok_or_else(refused)?;
    let (read, now) = state.read_for_authorized_now()?;
    let view = read
        .subject_passkeys(&handle, now)
        .await
        .map_err(map_protected_error)?;
    Ok(json_no_store(view))
}

/// `POST /subject/passkeys/confirmation/start`: start confirming one action with a passkey
/// of the account.
pub(crate) async fn start_confirmation<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    StrictJson(request): StrictJson<SubjectPasskeyConfirmationStartRequest>,
) -> Result<Response, ApiError> {
    let action =
        StepUpAction::from_token(&request.action).ok_or_else(|| ApiError::MalformedRequest {
            reason: "action is not one a passkey confirms".to_owned(),
        })?;
    if request.claim_token.is_some() != (action == StepUpAction::LinkAccount) {
        return Err(ApiError::MalformedRequest {
            reason: "claim_token belongs to link-account, and only to it".to_owned(),
        });
    }
    if request.claim_token.is_some() && request.account.is_some() {
        return Err(ApiError::MalformedRequest {
            reason: "the claim link names the account already".to_owned(),
        });
    }
    let passkeys = configured(&state)?;
    let (handle, csrf) = session_and_csrf(&headers)?;
    let link = request
        .claim_token
        .map(|token| presented_claim_link(&state, &token))
        .transpose()?
        .map(|link| link.membership_id);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let begun = service
                    .begin_passkey_confirmation(
                        &passkeys.site,
                        &handle,
                        &csrf,
                        action,
                        link.as_ref(),
                        request.account.as_deref(),
                        now,
                    )
                    .await
                    .map_err(map_protected_error)?;
                let token = passkeys.hold(Ceremony {
                    session_verifier: begun.session_verifier,
                    started_at: now,
                    pending: Pending::Confirm(action, begun.account, begun.pending),
                })?;
                Ok(started(token, begun.options))
            })
        })
        .await
}

/// `POST /subject/passkeys/confirmation`: complete it. The session is rotated and carries a
/// step-up for exactly that action.
pub(crate) async fn confirm<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    StrictJson(request): StrictJson<SubjectPasskeyConfirmationRequest>,
) -> Result<Response, ApiError> {
    let passkeys = configured(&state)?;
    let (handle, csrf) = session_and_csrf(&headers)?;
    let outcome = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let Some(Ceremony {
                    session_verifier,
                    pending: Pending::Confirm(action, account, pending),
                    ..
                }) = passkeys.take(&request.ceremony, now)
                else {
                    return Err(passkey_refused("this ceremony is over; start again"));
                };
                service
                    .complete_passkey_confirmation(
                        &passkeys.site,
                        &handle,
                        &csrf,
                        &session_verifier,
                        pending,
                        action,
                        account,
                        &request.credential,
                        now,
                    )
                    .await
                    .map(|outcome| (outcome, action))
                    .map_err(map_protected_error)
            })
        })
        .await?;
    match outcome {
        (PasskeyConfirmation::Confirmed(issued), action) => {
            let mut response = json_no_store(serde_json::json!({ "action": action.as_token() }));
            set_session_cookie(&mut response, &issued.handle);
            Ok(response)
        }
        (PasskeyConfirmation::CounterWentBack { application }, _) => {
            telemetry::log(
                telemetry::Level::Warn,
                "passkey-counter-went-back",
                &[("application", application.into())],
            );
            Err(passkey_refused(
                "the passkey answer was refused; start again",
            ))
        }
    }
}

/// `POST /subject/passkeys/start`: start adding a passkey (fresh `add-passkey` step-up).
pub(crate) async fn start_addition<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let passkeys = configured(&state)?;
    let (handle, csrf) = session_and_csrf(&headers)?;
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let begun = service
                    .begin_passkey_addition(&passkeys.site, &handle, &csrf, now)
                    .await
                    .map_err(map_protected_error)?;
                let token = passkeys.hold(Ceremony {
                    session_verifier: begun.session_verifier,
                    started_at: now,
                    pending: Pending::Add(begun.pending),
                })?;
                Ok(started(token, begun.options))
            })
        })
        .await
}

/// `POST /subject/passkeys`: complete an addition. The step-up is used up.
pub(crate) async fn add<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<SubjectPasskeyAddRequest>,
) -> Result<Response, ApiError> {
    let passkeys = configured(&state)?;
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let (view, successor) = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let started = match passkeys.take(&request.ceremony, now) {
                    Some(Ceremony {
                        session_verifier,
                        pending: Pending::Add(pending),
                        ..
                    }) => Some((pending, session_verifier)),
                    _ => None,
                };
                service
                    .complete_passkey_addition(
                        &passkeys.site,
                        &handle,
                        &csrf,
                        &key,
                        started,
                        &request.credential,
                        &request.name,
                        now,
                    )
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    Ok(receipt(view.result, successor))
}

/// `POST /subject/passkeys/{passkey}/removal`: ask for a passkey to be removed.
pub(crate) async fn request_removal<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    crate::extract::ApiPath(passkey): crate::extract::ApiPath<String>,
    headers: HeaderMap,
    idempotency_key: IdempotencyKey,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let (view, successor) = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .request_passkey_removal(&handle, &csrf, &key, &passkey, now)
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    Ok(receipt(view.result, successor))
}

/// `POST /subject/passkeys/{passkey}/removal/cancel`: cancel a removal that has not taken
/// effect.
pub(crate) async fn cancel_removal<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    crate::extract::ApiPath(passkey): crate::extract::ApiPath<String>,
    headers: HeaderMap,
    idempotency_key: IdempotencyKey,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let (view, successor) = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .cancel_passkey_removal(&handle, &csrf, &key, &passkey, now)
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    Ok(receipt(view.result, successor))
}
