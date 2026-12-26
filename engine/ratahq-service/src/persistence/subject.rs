//! Durable end-person sessions (`docs/plans/end-person-authentication.md` §3, P2).
//!
//! A session is an opaque 256-bit handle carried in a `__Host-` cookie. Only its HMAC
//! verifier (custody key, [`crate::custody::SUBJECT_SESSION_KEY_VERSION`]) reaches the store,
//! with the identity register's tamper-evident [`ratahq_identity::SubjectSessionAnchor`]. Every
//! use checks revocation, idle and absolute expiry, then re-derives the capability from the
//! anchor against current identity state: any person, membership or binding epoch change, an
//! unlink or a compromise revokes the whole membership family. Every refusal is the collapsed
//! `invalid-token`.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ratahq_identity::{
    LoginExpectation, STEP_UP_MAX_AGE_SECONDS, StepUpAction, SubjectSessionAnchor,
    SubjectSessionClass, domain::BindingKey,
};
use ratahq_store::{ContributionScopePosition, Store, SubjectSessionRecord};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use super::{PersistedService, ReadAuthority};
use crate::{
    consumer::{
        ConsumerOperationResult, ContributionPeriod, ContributionPurpose, InvitationIssuedResult,
        InvitationRedeemedResult, IssueInvitationCommand, LifecycleEventResult, LifecycleEventRows,
        LinkedAccountChoices, LinkedAccountDecision, NarrowOwnerPresentationGrantCommand,
        OperationView, OwnerPresentationGrantNarrowedResult, OwnerPresentationGrantResult,
        OwnerPresentationGrantWithdrawResult, Permits, PreparedClaimLink, RedeemInvitationCommand,
        RegisterOwnerPresentationGrantCommand, SELF_VIEW_CLAIM_LIMIT, SubjectBindingLinkedResult,
        SubjectBindingUnlinkedResult, SubjectClaimAcceptedResult, SubjectClaimPreview,
        SubjectDepartureClosedResult, SubjectGrantsView, SubjectLeftResult, SubjectLoginRoute,
        SubjectRecordMembership, SubjectRecordView, SubjectRecoveryBegunResult,
        SubjectRecoveryCodesResult, SubjectRecoveryContestedResult,
        WithdrawOwnerPresentationGrantCommand, binding_not_found, class_insufficient,
        confirmation_required, contribution_scope_key, parse_contribution_key,
        self_view_projection_page, self_view_scope_key, subject_action_refusal, subject_refused,
    },
    custody::SUBJECT_SESSION_KEY_VERSION,
    error::ServiceError,
    service::RataHqService,
};

mod accounts;
mod passkeys;
mod returns;
pub use passkeys::{PasskeyConfirmation, StartedAddition, StartedConfirmation};
pub use returns::ReturnSignIn;

/// Idle bound: a session unused this long is refused.
pub const SUBJECT_SESSION_IDLE_SECONDS: u64 = 15 * 60;
/// Absolute bound from issue.
pub const SUBJECT_SESSION_ABSOLUTE_SECONDS: u64 = 8 * 60 * 60;
/// Absolute bound of a recovery-code session (plan §3: recovery class 30 min).
pub const SUBJECT_RECOVERY_SESSION_SECONDS: u64 = 30 * 60;
const HANDLE_BYTES: usize = 32;

/// A freshly issued session: the raw handle for the cookie and its CSRF token. Neither is
/// stored; both are shown to the browser once per issue.
#[derive(Clone, Eq, PartialEq)]
pub struct IssuedSubjectSession {
    pub handle: String,
    pub csrf_token: String,
    pub absolute_expires_at: u64,
}

impl std::fmt::Debug for IssuedSubjectSession {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("IssuedSubjectSession")
            .field("absolute_expires_at", &self.absolute_expires_at)
            .finish_non_exhaustive()
    }
}

/// What the subject sees about its own session. Membership handle only; no canonical id.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectSessionView {
    pub application: String,
    pub membership_handle: String,
    pub class: String,
    pub issued_at_unix_seconds: u64,
    pub idle_expires_at_unix_seconds: u64,
    pub absolute_expires_at_unix_seconds: u64,
    pub csrf_token: String,
    /// The action of the session's last step-up while it is still usable (plan §7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_up_action: Option<String>,
    /// The linked account that step-up is for, by its handle, where it is not the session's own.
    /// Only a RataHQ session has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_up_account: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_up_expires_at_unix_seconds: Option<u64>,
    /// The session began from a recovery code, not a provider sign-in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recovery_code_session: bool,
    /// The person's begun recovery, shown at every use (plan §6: in-band notice).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<SubjectRecoveryView>,
    /// The open return of the person's account, shown at every use: whoever still signs in can
    /// stop it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_return: Option<SubjectReturnView>,
    /// The account came back by a completed return, and its person has made no recovery codes
    /// since.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub account_returned: bool,
}

/// An open return as its person's sessions see it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectReturnView {
    /// `notice-due`, `waiting`, `ready` or `expired`.
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait_until_unix_seconds: Option<u64>,
}

/// A leave that its returned person found begun and has not decided about.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectOpenLeave {
    pub application: String,
    pub membership_handle: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectOpenLeavesView {
    pub leaves: Vec<SubjectOpenLeave>,
}

/// A begun recovery as its person's sessions see it.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectRecoveryView {
    pub quarantine_until_unix_seconds: u64,
    pub contested: bool,
}

/// A begun recovery: its receipt, the code-origin session and the quarantine end.
#[derive(Debug)]
pub struct SubjectRecoveryStart {
    pub receipt: OperationView<SubjectRecoveryBegunResult>,
    pub session: IssuedSubjectSession,
    pub quarantine_until: u64,
}

/// A session-bound sign-in (step-up or link) admitted to start: the session it continues, by
/// verifier only, and that session's application.
#[derive(Clone, Eq, PartialEq)]
pub struct SubjectFlowStart {
    pub session_verifier: String,
    pub application: String,
}

impl std::fmt::Debug for SubjectFlowStart {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SubjectFlowStart")
            .field("application", &self.application)
            .finish_non_exhaustive()
    }
}

/// How long after its leave a revoked session may replay that leave to resume the departure
/// session whose response was lost: one step-up window, shorter than the idle bound and the
/// operation replay horizon, so a client retry fits and an old cookie does not.
pub const SUBJECT_LEAVE_RESUME_SECONDS: u64 = ratahq_identity::STEP_UP_MAX_AGE_SECONDS;

/// The outcome of a completed link sign-in.
#[derive(Debug, Eq, PartialEq)]
pub enum SubjectLinkOutcome {
    /// Linked. The step-up was consumed: the session was rotated into `session`, which carries
    /// none (`None` only for an exact replay of an already-completed link).
    Linked {
        session: Option<IssuedSubjectSession>,
    },
    /// The new principal is already bound somewhere. Nothing changed and nothing about where
    /// it is bound is revealed.
    AlreadyBound,
}

/// One sign-in method of the session's membership, by per-session reference.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectBindingView {
    pub binding_ref: String,
    pub issuer: String,
    pub current_session: bool,
    /// The person removed it before. The service was restored from an older backup in which
    /// nothing else opens the account, so it works again until there is another one.
    pub removed_before_restore: bool,
    /// What unlinking it would do now: `removes-last-sign-in`, `ends-this-session` or
    /// `removes-one-sign-in`. Another one counts only while a login can come through it. An unlink
    /// must acknowledge exactly this value.
    pub unlink_consequence: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectBindingsView {
    pub bindings: Vec<SubjectBindingView>,
}

/// A session presented at use, revalidated: its raw handle, row and anchor.
struct LiveSession {
    raw: [u8; HANDLE_BYTES],
    record: SubjectSessionRecord,
    anchor: SubjectSessionAnchor,
}

/// The leave operation's binding to the exact session that made it: a digest of that session's
/// verifier, part of the leave command and so of its durable fingerprint. Only the same session
/// can replay (and so resume) that leave; a sibling session of the membership presenting the
/// same key no longer matches.
fn leave_session_binding(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(
        format!("ratahq:subject-leave-session:v1:{verifier}").as_bytes(),
    ))
}

/// What the decisions of one leave are, as a part of its command: the same key with others is a
/// conflict and no replay.
fn decisions_target(decisions: &[LinkedAccountDecision]) -> Result<Option<String>, ServiceError> {
    if decisions.is_empty() {
        return Ok(None);
    }
    let decided = serde_json::to_vec(decisions).map_err(|_| subject_refused())?;
    Ok(Some(URL_SAFE_NO_PAD.encode(Sha256::digest(decided))))
}

fn leave_target(
    verifier: &str,
    decisions: &[LinkedAccountDecision],
) -> Result<String, ServiceError> {
    let binding = leave_session_binding(verifier);
    Ok(match decisions_target(decisions)? {
        Some(decided) => format!("{binding}.{decided}"),
        None => binding,
    })
}

fn unlink_consequence(another_works: bool, current: bool) -> &'static str {
    if !another_works {
        "removes-last-sign-in"
    } else if current {
        "ends-this-session"
    } else {
        "removes-one-sign-in"
    }
}

/// A step-up refusal keeps its own code; any other identity refusal at a session-bound flow
/// collapses.
fn step_up_refusal(error: ratahq_identity::IdentityError) -> ServiceError {
    match error {
        ratahq_identity::IdentityError::SubjectStepUpRequired { .. } => {
            crate::consumer::step_up_required()
        }
        _ => subject_refused(),
    }
}

fn parse_handle(handle: &str) -> Option<[u8; HANDLE_BYTES]> {
    if handle.len() != 43 {
        return None;
    }
    URL_SAFE_NO_PAD.decode(handle).ok()?.try_into().ok()
}

fn random_bytes() -> Result<[u8; HANDLE_BYTES], ServiceError> {
    let mut bytes = [0_u8; HANDLE_BYTES];
    getrandom::fill(&mut bytes).map_err(|_| ServiceError::StartRefused {
        detail: "the operating-system CSPRNG is unavailable".to_owned(),
    })?;
    Ok(bytes)
}

fn store_failure(error: ratahq_store::StoreError) -> ServiceError {
    ServiceError::DurableStateUnreadable {
        detail: error.to_string(),
    }
}

impl<S: Store> ReadAuthority<S> {
    /// The registered endpoints of one active route, read from the last published authority
    /// without the writer lock, or the collapsed refusal.
    pub fn subject_login_route(
        &self,
        application: &str,
        route: &str,
    ) -> Result<SubjectLoginRoute, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core.subject_login_route(application, route)
    }

    /// Like [`Self::subject_login_route`], for the return of an account: only a RataHQ-level
    /// route.
    pub fn return_login_route(
        &self,
        application: &str,
        route: &str,
    ) -> Result<SubjectLoginRoute, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core.return_login_route(application, route)
    }

    /// Every active route whose keys the service refreshes from the provider.
    pub fn provider_key_refresh_targets(
        &self,
        now: u64,
    ) -> Result<Vec<crate::consumer::ProviderKeyRefreshTarget>, ServiceError> {
        self.ensure_not_poisoned()?;
        Ok(self.core.provider_key_refresh_targets(now))
    }

    /// The route to refresh, when that could let this ID token sign its person in.
    pub fn login_key_refresh(
        &self,
        application: &str,
        route: &str,
        id_token: &str,
        now: u64,
    ) -> Option<crate::consumer::ProviderKeyRefreshTarget> {
        self.ensure_not_poisoned().ok()?;
        self.core
            .login_key_refresh(application, route, id_token, now)
    }

    /// An opaque per-membership key for rate-limiting recovery attempts with this code,
    /// derived from the membership whose set holds the code's lookup (the secret is not
    /// checked). `None` for a code no set holds. Never shown to the caller.
    pub fn recovery_attempt_key(&self, code: &str) -> Option<String> {
        self.ensure_not_poisoned().ok()?;
        self.core
            .identity()
            .recovery_code_membership(code)
            .map(|membership| {
                hex::encode(Sha256::digest(
                    format!("ratahq:recovery-attempt-key:v1:{membership}").as_bytes(),
                ))
            })
    }

    /// Check whether a presented cookie handle names an unrevoked session row in the store
    /// without taking the global writer lock. Used on pre-auth login starts so random cookies
    /// cannot force writer-mutex acquisition.
    pub async fn has_active_subject_session(&self, handle: &str) -> Result<bool, ServiceError> {
        self.ensure_not_poisoned()?;
        let Some(raw) = parse_handle(handle) else {
            return Ok(false);
        };
        let verifier = self.core.custody().subject_session_verifier(&raw);
        let record = self
            .store
            .get_subject_session(&self.operator, &verifier)
            .await
            .map_err(store_failure)?;
        Ok(record.is_some_and(|record| {
            record.verifier_key_version == SUBJECT_SESSION_KEY_VERSION
                && record.revoked_at_unix_seconds.is_none()
        }))
    }

    async fn live_record(
        &self,
        handle: &str,
        now: u64,
    ) -> Result<([u8; HANDLE_BYTES], SubjectSessionRecord), ServiceError> {
        let raw = parse_handle(handle).ok_or_else(subject_refused)?;
        let verifier = self.core.custody().subject_session_verifier(&raw);
        let record = self.live_record_by_verifier(&verifier, now).await?;
        Ok((raw, record))
    }

    /// The live row a verifier names, revalidated exactly as at cookie use. Session-bound
    /// callbacks (step-up, link) find their session this way: the provider's cross-site
    /// redirect back carries no `SameSite=Strict` cookie.
    async fn live_record_by_verifier(
        &self,
        verifier: &str,
        now: u64,
    ) -> Result<SubjectSessionRecord, ServiceError> {
        let record = self
            .store
            .get_subject_session(&self.operator, verifier)
            .await
            .map_err(store_failure)?
            .filter(|record| record.verifier_key_version == SUBJECT_SESSION_KEY_VERSION)
            .ok_or_else(subject_refused)?;
        if record.revoked_at_unix_seconds.is_some()
            || now >= record.absolute_expires_at_unix_seconds
            || now.saturating_sub(record.last_used_at_unix_seconds) > record.idle_timeout_seconds
        {
            return Err(subject_refused());
        }
        let current = serde_json::from_slice::<SubjectSessionAnchor>(&record.anchor)
            .ok()
            .and_then(|anchor| self.core.identity().capability_from_anchor(&anchor).ok());
        if current.is_none() {
            // Identity state moved under the session: the whole membership family goes.
            self.store
                .revoke_subject_session_family(&self.operator, &record.family, "epoch-changed", now)
                .await
                .map_err(store_failure)?;
            return Err(subject_refused());
        }
        Ok(record)
    }

    /// A presented session at use, with its CSRF token checked when the request changes state.
    async fn live_session(
        &self,
        handle: &str,
        csrf_token: Option<&str>,
        now: u64,
    ) -> Result<LiveSession, ServiceError> {
        let (raw, record) = self.live_record(handle, now).await?;
        if let Some(presented) = csrf_token {
            let expected = URL_SAFE_NO_PAD.encode(self.core.custody().subject_session_csrf(&raw));
            if !bool::from(expected.as_bytes().ct_eq(presented.as_bytes())) {
                return Err(subject_refused());
            }
        }
        let anchor = serde_json::from_slice(&record.anchor).map_err(|_| subject_refused())?;
        Ok(LiveSession {
            raw,
            record,
            anchor,
        })
    }

    fn binding_views(
        &self,
        live: &LiveSession,
    ) -> Result<Vec<(ratahq_identity::domain::BindingId, SubjectBindingView)>, ServiceError> {
        let identity = self.core.identity();
        let cap = identity
            .capability_from_anchor(&live.anchor)
            .map_err(|_| subject_refused())?;
        let bindings = identity
            .subject_bindings(&cap)
            .map_err(|_| subject_refused())?;
        let custody = self.core.custody();
        Ok(bindings
            .into_iter()
            .map(|binding| {
                let current = live.anchor.binding.as_ref() == Some(&binding.binding_id);
                let issuer = match &binding.key {
                    BindingKey::ExternalPrincipal(principal) => {
                        principal.canonical_issuer().as_str().to_owned()
                    }
                    BindingKey::ApplicationAccount(_) => String::new(),
                };
                (
                    binding.binding_id.clone(),
                    SubjectBindingView {
                        binding_ref: URL_SAFE_NO_PAD.encode(
                            custody.subject_binding_ref(&live.raw, binding.binding_id.as_str()),
                        ),
                        issuer,
                        current_session: current,
                        removed_before_restore: identity.removed_and_open(binding),
                        unlink_consequence: unlink_consequence(
                            identity.leaves_a_sign_in(binding),
                            current,
                        )
                        .to_owned(),
                    },
                )
            })
            .collect())
    }

    /// Resolve one presented session handle at use without taking the global writer lock.
    /// Unknown, revoked, idle- or absolute-expired, or no longer matching identity state: the
    /// collapsed refusal, and a state mismatch revokes the whole membership family. A live
    /// session is touched.
    pub async fn subject_session(
        &self,
        handle: &str,
        now: u64,
    ) -> Result<SubjectSessionView, ServiceError> {
        self.ensure_not_poisoned()?;
        let (raw, record) = self.live_record(handle, now).await?;
        let csrf = URL_SAFE_NO_PAD.encode(self.core.custody().subject_session_csrf(&raw));
        self.store
            .touch_subject_session(&self.operator, &record.verifier, now)
            .await
            .map_err(store_failure)?;
        let anchor: SubjectSessionAnchor =
            serde_json::from_slice(&record.anchor).map_err(|_| subject_refused())?;
        let handle = self
            .core
            .identity()
            .membership(&anchor.membership)
            .map(|membership| membership.handle.as_str().to_owned())
            .ok_or_else(subject_refused)?;
        let identity = self.core.identity();
        let cap = identity.capability_from_anchor(&anchor).ok();
        let step_up = anchor.step_up.filter(|step_up| {
            cap.as_ref()
                .is_some_and(|cap| identity.step_up_counts(cap, *step_up, now))
        });
        Ok(SubjectSessionView {
            application: record.application_id,
            membership_handle: handle,
            class: record.class,
            issued_at_unix_seconds: record.issued_at_unix_seconds,
            idle_expires_at_unix_seconds: now.saturating_add(record.idle_timeout_seconds),
            absolute_expires_at_unix_seconds: record.absolute_expires_at_unix_seconds,
            csrf_token: csrf,
            step_up_action: step_up.map(|step_up| step_up.action.as_token().to_owned()),
            step_up_account: cap
                .as_ref()
                .zip(step_up)
                .and_then(|(cap, step_up)| identity.account_confirmed(cap, &step_up))
                .map(|account| account.handle.as_str().to_owned()),
            step_up_expires_at_unix_seconds: step_up.map(|step_up| {
                step_up
                    .authenticated_at
                    .saturating_add(STEP_UP_MAX_AGE_SECONDS)
            }),
            recovery_code_session: anchor.recovery_code,
            account_return: cap.as_ref().and_then(|_| {
                let status = identity.return_status(&anchor.subject, now)?;
                (status.state != ratahq_identity::ReturnState::Stopped).then(|| SubjectReturnView {
                    state: status.state.as_token().to_owned(),
                    wait_until_unix_seconds: status.wait_until,
                })
            }),
            account_returned: cap.as_ref().is_some_and(|cap| {
                cap.class() == SubjectSessionClass::Ordinary
                    && identity.returned_without_codes(&anchor.subject)
            }),
            recovery: cap
                .and_then(|cap| identity.recovery_status(&cap))
                .map(|status| SubjectRecoveryView {
                    quarantine_until_unix_seconds: status.quarantine_until,
                    contested: status.contested,
                }),
        })
    }

    /// The sign-in methods of the session's membership (ordinary session only), served from
    /// published read authority without taking the global writer lock.
    pub async fn subject_bindings(
        &self,
        handle: &str,
        now: u64,
    ) -> Result<SubjectBindingsView, ServiceError> {
        self.ensure_not_poisoned()?;
        let live = self.live_session(handle, None, now).await?;
        if live.anchor.class != SubjectSessionClass::Ordinary {
            return Err(class_insufficient());
        }
        Ok(SubjectBindingsView {
            bindings: self
                .binding_views(&live)?
                .into_iter()
                .map(|(_, view)| view)
                .collect(),
        })
    }

    /// The leaves the returned person of this session has to decide about. Empty for any session
    /// that cannot decide.
    pub async fn subject_open_leaves(
        &self,
        handle: &str,
        now: u64,
    ) -> Result<SubjectOpenLeavesView, ServiceError> {
        self.ensure_not_poisoned()?;
        let live = self.live_session(handle, None, now).await?;
        let identity = self.core.identity();
        let cap = identity
            .capability_from_anchor(&live.anchor)
            .map_err(|_| subject_refused())?;
        Ok(SubjectOpenLeavesView {
            leaves: identity
                .leaves_to_decide(&cap)
                .into_iter()
                .map(|membership| SubjectOpenLeave {
                    application: membership.application.to_string(),
                    membership_handle: membership.handle.as_str().to_owned(),
                })
                .collect(),
        })
    }

    /// A page of the person's own record (ordinary or rights session; read-only, no step-up),
    /// newest first by `(activity_at DESC, sequence DESC)`, from published read authority.
    pub async fn subject_record_page(
        &self,
        handle: &str,
        account: Option<&str>,
        after_claim_id: Option<&str>,
        limit: Option<u16>,
        now: u64,
    ) -> Result<SubjectRecordView, ServiceError> {
        self.ensure_not_poisoned()?;
        let page_limit = match limit {
            Some(0) => {
                return Err(ServiceError::ConsumerRefused {
                    code: "malformed-request",
                    detail: "limit must be between 1 and 200".to_owned(),
                });
            }
            Some(value) if value > SELF_VIEW_CLAIM_LIMIT => {
                return Err(ServiceError::ConsumerRefused {
                    code: "malformed-request",
                    detail: format!("limit must be at most {SELF_VIEW_CLAIM_LIMIT}"),
                });
            }
            Some(value) => value,
            None => SELF_VIEW_CLAIM_LIMIT,
        };
        if let Some(cursor) = after_claim_id
            && (cursor.is_empty() || cursor.len() > 128 || cursor.chars().any(char::is_control))
        {
            return Err(ServiceError::ConsumerRefused {
                code: "malformed-request",
                detail: "after_claim_id cursor is malformed".to_owned(),
            });
        }
        let live = self.live_session(handle, None, now).await?;
        let account = self.account_of(&live, account)?;
        account.require_open()?;
        // Another account than the one the session signed in to opens after a fresh check that
        // names it.
        if account.membership != live.anchor.membership {
            self.core
                .identity()
                .stepped_up_capability_for_account(
                    &live.anchor,
                    &account.membership,
                    StepUpAction::OpenAccount,
                    now,
                )
                .map_err(step_up_refusal)?;
        }
        self.store
            .touch_subject_session(&self.operator, &live.record.verifier, now)
            .await
            .map_err(store_failure)?;
        let identity = self.core.identity();
        let cap = identity
            .capability_from_anchor(&live.anchor)
            .map_err(|_| subject_refused())?;
        // One account at a time: the one the session signed in to, or the one it named.
        let held: Vec<_> = identity
            .subject_memberships(&cap)
            .map_err(|_| subject_refused())?
            .into_iter()
            .filter(|membership| membership.membership_id == account.membership)
            .map(|membership| {
                (
                    membership.application.to_string(),
                    membership.handle.as_str().to_owned(),
                    membership.state.as_token().to_owned(),
                    membership.membership_id == live.anchor.membership,
                    membership.leave_cancelled,
                    (!membership.state.is_terminal()).then(|| self_view_scope_key(membership)),
                )
            })
            .collect();
        let mut memberships = Vec::with_capacity(held.len());
        for (application, membership_handle, state, current_session, leave_cancelled, scope) in held
        {
            let projection = match scope {
                Some(scope) => {
                    let after = match after_claim_id {
                        None => None,
                        Some(cursor) => Some(self.record_cursor(&scope, cursor).await?),
                    };
                    let rows = self
                        .store
                        .contribution_scope_claims(&self.operator, &scope, after, page_limit)
                        .await
                        .map_err(store_failure)?;
                    Some(self_view_projection_page(&rows, page_limit)?)
                }
                None => None,
            };
            memberships.push(SubjectRecordMembership {
                application,
                membership_handle,
                state,
                current_session,
                leave_cancelled,
                projection,
            });
        }
        Ok(SubjectRecordView { memberships })
    }

    /// The place in one membership's record that `cursor` (a claim id of that record) names.
    /// A claim of any other record is refused exactly like one that does not exist.
    async fn record_cursor(
        &self,
        scope: &str,
        cursor: &str,
    ) -> Result<ContributionScopePosition, ServiceError> {
        let refused = || ServiceError::ConsumerRefused {
            code: "malformed-request",
            detail: "after_claim_id does not name a claim of this record".to_owned(),
        };
        let (tenant, application, _) = parse_contribution_key(scope).ok_or_else(refused)?;
        self.store
            .latest_contribution_record(
                &self.operator,
                ratahq_store::ContributionRecordKind::Claim,
                &contribution_scope_key(tenant, application, cursor),
            )
            .await
            .map_err(store_failure)?
            .filter(|row| row.scope_key == scope)
            .map(|row| ContributionScopePosition::of(&row))
            .ok_or_else(refused)
    }

    /// List all live presentation grants held by the session's current membership (ordinary or
    /// rights-recovery session; read-only).
    pub async fn subject_grants(
        &self,
        handle: &str,
        account: Option<&str>,
        now: u64,
    ) -> Result<SubjectGrantsView, ServiceError> {
        self.ensure_not_poisoned()?;
        let live = self.live_session(handle, None, now).await?;
        let account = self.account_of(&live, account)?;
        account.require_open()?;
        let membership = self
            .core
            .identity()
            .membership(&account.membership)
            .ok_or_else(subject_refused)?;
        Ok(self.core.list_membership_grants(
            membership.tenant.as_str(),
            membership.application.as_str(),
            membership.handle.as_str(),
        ))
    }

    /// What accepting a claim link for `target` would do, for the signed-in person who holds it.
    /// Changes nothing. A membership that can no longer be claimed refuses like an unknown link.
    pub async fn subject_claim_preview(
        &self,
        handle: &str,
        csrf_token: &str,
        target: &ratahq_identity::domain::MembershipId,
        now: u64,
    ) -> Result<SubjectClaimPreview, ServiceError> {
        self.ensure_not_poisoned()?;
        let live = self.live_session(handle, Some(csrf_token), now).await?;
        let identity = self.core.identity();
        let cap = require_claimant(identity, &live)?;
        let membership = linkable_account(identity, &cap, target)?;
        Ok(SubjectClaimPreview {
            application: membership.application.to_string(),
            recovery_codes_saved: identity.has_saved_recovery_codes(cap.subject()),
        })
    }

    /// Authorize a workload to initiate a short-lived claim link for one `Unclaimed`,
    /// `Active` membership in its own application.
    pub fn prepare_membership_claim_link(
        &self,
        presented_token: &str,
        handle: &str,
        now: u64,
    ) -> Result<PreparedClaimLink, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core
            .prepare_membership_claim_link(presented_token, handle, now)
    }
}

/// The account `target`, if the person could link it now, whatever they still have to confirm or
/// save for it. One that can no longer be linked refuses like an unknown link.
fn linkable_account<'a>(
    identity: &'a ratahq_identity::IdentityRegister,
    cap: &ratahq_identity::SubjectCapability,
    target: &ratahq_identity::domain::MembershipId,
) -> Result<&'a ratahq_identity::MembershipRecord, ServiceError> {
    let account = identity
        .membership(target)
        .filter(|account| {
            account.state == ratahq_identity::MembershipState::Active
                && identity.membership_claim_state(target)
                    == Some(ratahq_identity::domain::MembershipClaimState::Unclaimed)
        })
        .ok_or_else(subject_refused)?;
    identity
        .check_no_account_there(cap.subject(), account)
        .map_err(subject_action_refusal)?;
    // Somebody else linked it, which an older copy of the database does not have.
    identity
        .check_linked_by(cap, account)
        .map_err(subject_action_refusal)?;
    Ok(account)
}

/// Only an ordinary session signed in to RataHQ itself links an account.
fn require_claimant(
    identity: &ratahq_identity::IdentityRegister,
    live: &LiveSession,
) -> Result<ratahq_identity::SubjectCapability, ServiceError> {
    if live.anchor.class != SubjectSessionClass::Ordinary {
        return Err(class_insufficient());
    }
    let cap = identity
        .capability_from_anchor(&live.anchor)
        .map_err(|_| subject_refused())?;
    if !identity.is_ratahq_core_session(&cap) {
        return Err(class_insufficient());
    }
    Ok(cap)
}

impl<S: Store> PersistedService<S> {
    /// Revoke a presented session when a new sign-in starts. The start request is same-site
    /// (a `fetch` from the subject origin), so the `SameSite=Strict` session cookie is
    /// present here, unlike on the provider's cross-site redirect back: this is where an
    /// existing — possibly planted — session ends before a new one can begin.
    pub async fn revoke_subject_session_at_login(
        &mut self,
        handle: &str,
        now: u64,
    ) -> Result<(), ServiceError> {
        self.ensure_not_poisoned()?;
        self.revoke_handle(handle, "replaced-at-login", now).await
    }

    /// Issue the first-binding invitation of one membership of the caller workload's own
    /// application (owner decision 1). Returns the operation view and, on a fresh issue only,
    /// the one-time secret: the durable operation row never holds it, so an exact replay
    /// returns the view without a secret and the application must issue again under a new key.
    pub async fn issue_membership_invitation(
        &mut self,
        presented_token: &str,
        command: IssueInvitationCommand,
        now: u64,
    ) -> Result<(OperationView<InvitationIssuedResult>, Option<String>), ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self
            .service
            .core
            .prepare_issue_invitation(presented_token, command, now)?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok((original, None));
        }
        let secret = ratahq_identity::InvitationSecret::from_csprng_bytes(random_bytes()?);
        let shown = secret.expose_once();
        let view = self
            .run(move |service| service.issue_membership_invitation(prepared, secret, now))
            .await?;
        Ok((view, Some(shown)))
    }

    /// Complete a login: verify the ID token of a finished code exchange against the route,
    /// resolve it to exactly one subject through its active binding, and issue a fresh durable
    /// session. `previous_handle` is the session cookie the browser presented, if any; it is
    /// revoked (fixation: a login never continues an existing session).
    pub async fn complete_subject_login(
        &mut self,
        application: &str,
        route: &str,
        id_token: &str,
        nonce: &str,
        previous_handle: Option<&str>,
        now: u64,
    ) -> Result<IssuedSubjectSession, ServiceError> {
        self.ensure_not_poisoned()?;
        if let Some(previous) = previous_handle {
            self.revoke_handle(previous, "replaced-at-login", now)
                .await?;
        }
        let (application_id, route_id) =
            crate::consumer::subject_invitations_coordinates(application, route)?;
        let identity = self.service.identity();
        let verified = identity
            .verify_provider_login(
                &application_id,
                &route_id,
                id_token,
                &LoginExpectation {
                    nonce,
                    now_unix_seconds: now,
                    max_age_seconds: None,
                },
            )
            .map_err(|_| subject_refused())?;
        // An unbound principal and a refused one are indistinguishable from here on. The
        // login earns an ordinary session, or the read-only rights class (plan §5).
        let capability = identity
            .login_session_capability(verified, now)
            .map_err(|_| subject_refused())?;
        let anchor = identity
            .session_anchor(&capability)
            .map_err(|_| subject_refused())?;
        self.issue_session(anchor, now, None).await
    }

    /// Issue a fresh session for `anchor`. A rotation (`absolute_cap`) never extends the
    /// absolute lifetime of the session it replaces.
    async fn issue_session(
        &mut self,
        anchor: SubjectSessionAnchor,
        now: u64,
        absolute_cap: Option<u64>,
    ) -> Result<IssuedSubjectSession, ServiceError> {
        let raw = random_bytes()?;
        let custody = self.service.core.custody();
        let verifier = custody.subject_session_verifier(&raw);
        let csrf = URL_SAFE_NO_PAD.encode(custody.subject_session_csrf(&raw));
        let fresh_absolute = now
            .checked_add(SUBJECT_SESSION_ABSOLUTE_SECONDS)
            .ok_or_else(subject_refused)?;
        let absolute_expires_at =
            absolute_cap.map_or(fresh_absolute, |cap| cap.min(fresh_absolute));
        if absolute_expires_at <= now {
            return Err(subject_refused());
        }
        let record = SubjectSessionRecord {
            operator_principal: self.operator.to_string(),
            verifier,
            verifier_key_version: SUBJECT_SESSION_KEY_VERSION,
            family: anchor.membership.to_string(),
            application_id: anchor.application.to_string(),
            class: anchor.class.as_token().to_owned(),
            anchor: serde_json::to_vec(&anchor).map_err(|_| subject_refused())?,
            issued_at_unix_seconds: now,
            last_used_at_unix_seconds: now,
            idle_timeout_seconds: SUBJECT_SESSION_IDLE_SECONDS,
            absolute_expires_at_unix_seconds: absolute_expires_at,
            revoked_at_unix_seconds: None,
            revocation_reason: None,
        };
        // Bounded cleanup of expired rows before each issue.
        self.store
            .purge_subject_sessions(&self.operator, now)
            .await
            .map_err(store_failure)?;
        self.store
            .put_subject_session(&self.operator, &record)
            .await
            .map_err(store_failure)?;
        Ok(IssuedSubjectSession {
            handle: URL_SAFE_NO_PAD.encode(raw),
            csrf_token: csrf,
            absolute_expires_at,
        })
    }

    /// Log out: the CSRF token must be the one bound to this session.
    pub async fn logout_subject_session(
        &mut self,
        handle: &str,
        csrf_token: &str,
        now: u64,
    ) -> Result<(), ServiceError> {
        self.ensure_not_poisoned()?;
        let (raw, record) = self.read_authority().live_record(handle, now).await?;
        let expected =
            URL_SAFE_NO_PAD.encode(self.service.core.custody().subject_session_csrf(&raw));
        if !bool::from(expected.as_bytes().ct_eq(csrf_token.as_bytes())) {
            return Err(subject_refused());
        }
        self.store
            .revoke_subject_session(&self.operator, &record.verifier, "logout", now)
            .await
            .map_err(store_failure)?;
        Ok(())
    }

    /// Revoke a presented handle if it names a live session. Unknown handles are ignored.
    async fn revoke_handle(
        &mut self,
        handle: &str,
        reason: &str,
        now: u64,
    ) -> Result<(), ServiceError> {
        let Some(raw) = parse_handle(handle) else {
            return Ok(());
        };
        let verifier = self.service.core.custody().subject_session_verifier(&raw);
        self.store
            .revoke_subject_session(&self.operator, &verifier, reason, now)
            .await
            .map_err(store_failure)?;
        Ok(())
    }

    /// Commit one command with the session's step-up, which serves once: the session holding it
    /// ends before the command commits, and a successor without it follows. The command is
    /// rehearsed first (nothing it stages is kept), so a refused one leaves the session and its
    /// step-up as they were. There is no successor when the command ended the session's own
    /// relation. Nor when storing it failed: the committed command is still answered.
    async fn run_with_step_up<Outcome>(
        &mut self,
        record: &SubjectSessionRecord,
        anchor: &SubjectSessionAnchor,
        now: u64,
        command: impl Fn(&mut RataHqService) -> Result<Outcome, ServiceError>,
    ) -> Result<(Outcome, Option<IssuedSubjectSession>), ServiceError> {
        let (_, _, pending) = self.service.stage_command(&command)?;
        if let Some(pending) = &pending {
            self.reject_existing_history_identity(pending).await?;
        }
        self.store
            .revoke_subject_session(&self.operator, &record.verifier, "step-up-consumed", now)
            .await
            .map_err(store_failure)?;
        let outcome = self.run(command).await?;
        let identity = self.service.identity();
        let successor = identity
            .capability_from_anchor(anchor)
            .and_then(|current| identity.session_anchor(&current));
        let issued = match successor {
            Ok(successor) => self
                .issue_session(
                    successor,
                    now,
                    Some(record.absolute_expires_at_unix_seconds),
                )
                .await
                .ok(),
            Err(_) => None,
        };
        Ok((outcome, issued))
    }

    /// Resolve every session family of the anchor's person before the identity mutation that
    /// changes its person epoch. A provider-login anchor is intentionally stale after contest,
    /// so enumerating from it after the command would silently fall back to one membership and
    /// leave sibling-family rows unreclaimed.
    fn person_session_families(
        &self,
        anchor: &SubjectSessionAnchor,
    ) -> Result<Vec<String>, ServiceError> {
        let identity = self.service.identity();
        let capability = identity
            .capability_from_anchor(anchor)
            .map_err(|_| subject_refused())?;
        let held = identity
            .subject_memberships(&capability)
            .map_err(|_| subject_refused())?;
        Ok(held
            .into_iter()
            .map(|membership| membership.membership_id.to_string())
            .collect())
    }

    /// Revoke every session of every membership of one person. `families` must be captured
    /// before an identity command advances that person's epoch.
    async fn revoke_person_sessions(
        &mut self,
        families: &[String],
        reason: &str,
        now: u64,
    ) -> Result<(), ServiceError> {
        for family in families {
            self.store
                .revoke_subject_session_family(&self.operator, family, reason, now)
                .await
                .map_err(store_failure)?;
        }
        Ok(())
    }

    /// Enrol (or replace) the recovery codes of the session's membership: ordinary session,
    /// fresh `recovery-codes` step-up (consumed: the session is rotated), CSRF and
    /// `Idempotency-Key`. Returns the receipt, the codes — shown this once and never stored or
    /// replayed — and the rotated session.
    pub async fn enroll_subject_recovery_codes(
        &mut self,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        now: u64,
    ) -> Result<
        (
            OperationView<SubjectRecoveryCodesResult>,
            Option<Vec<String>>,
            Option<IssuedSubjectSession>,
        ),
        ServiceError,
    > {
        self.ensure_command_ready()?;
        let live = self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await?;
        if live.anchor.class != SubjectSessionClass::Ordinary {
            return Err(class_insufficient());
        }
        let prepared = self.service.core.prepare_subject_action(
            &live.anchor,
            SubjectRecoveryCodesResult::OPERATION_KIND,
            StepUpAction::RecoveryCodes,
            idempotency_key,
            None,
        )?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok((original, None, None));
        }
        self.service
            .identity()
            .stepped_up_capability_from_anchor(&live.anchor, StepUpAction::RecoveryCodes, now)
            .map_err(subject_action_refusal)?;
        let mut codes = Vec::with_capacity(ratahq_identity::recovery::RECOVERY_CODES_PER_SET);
        for _ in 0..ratahq_identity::recovery::RECOVERY_CODES_PER_SET {
            codes.push(random_bytes()?);
        }
        let material = ratahq_identity::recovery::RecoveryCodeMaterial::from_csprng_bytes(codes)
            .ok_or_else(|| ServiceError::StartRefused {
                detail: "recovery-code material could not be formed".to_owned(),
            })?;
        let shown = material.expose_once();
        let (receipt, successor) = self
            .run_with_step_up(&live.record, &live.anchor, now, |service| {
                service.subject_enroll_recovery_codes_operation(
                    prepared.clone(),
                    &live.anchor,
                    &material,
                    now,
                )
            })
            .await?;
        Ok((receipt, Some(shown), successor))
    }

    /// Begin recovery with a recovery code (public; no provider account needed). The code
    /// must belong to `application`. Every refusal is the collapsed `invalid-token`. On
    /// success every session of the person is revoked and a recovery-code session (rights
    /// class, 30 min) is issued; `presented` (a session the browser held) is revoked too.
    pub async fn begin_subject_recovery(
        &mut self,
        application: &str,
        code: &str,
        presented: Option<&str>,
        now: u64,
    ) -> Result<SubjectRecoveryStart, ServiceError> {
        self.ensure_command_ready()?;
        let membership = self
            .service
            .identity()
            .recovery_code_membership(code)
            .filter(|membership| {
                self.service
                    .identity()
                    .membership(membership)
                    .is_some_and(|held| held.application.as_str() == application)
            })
            .cloned()
            .ok_or_else(subject_refused)?;
        // Validate the code and its application before revoking an existing browser session.
        // This endpoint is public; a malformed or mistyped attempt must not be able to log a
        // person out merely because the browser happened to send its session cookie.
        if let Some(previous) = presented {
            self.revoke_handle(previous, "replaced-at-recovery", now)
                .await?;
        }
        let key = URL_SAFE_NO_PAD.encode(Sha256::digest(
            format!("ratahq:subject-recovery-begin:v1:{code}").as_bytes(),
        ));
        let prepared = self.service.core.prepare_subject_membership_action(
            &membership,
            SubjectRecoveryBegunResult::OPERATION_KIND,
            "recovery",
            &key,
            None,
        )?;
        // A code is single use: a replay finds its set consumed and begins nothing again.
        if self
            .existing_consumer_operation::<_, SubjectRecoveryBegunResult>(&prepared, now)
            .await?
            .is_some()
        {
            return Err(subject_refused());
        }
        let code = code.to_owned();
        let (receipt, anchor, quarantine_until) = self
            .run(move |service| service.subject_begin_recovery_operation(prepared, &code, now))
            .await
            .map_err(|error| match error {
                ServiceError::ConsumerRefused { .. } | ServiceError::Identity(_) => {
                    subject_refused()
                }
                // The attempt may have been committed: never call the code wrong then.
                other => other,
            })?;
        let families = self.person_session_families(&anchor)?;
        self.revoke_person_sessions(&families, "recovery-begun", now)
            .await?;
        let session = self
            .issue_session(
                anchor,
                now,
                Some(now.saturating_add(SUBJECT_RECOVERY_SESSION_SECONDS)),
            )
            .await?;
        Ok(SubjectRecoveryStart {
            receipt,
            session,
            quarantine_until,
        })
    }

    /// Contest the person's pending recovery (CSRF, `Idempotency-Key`) from a session of a
    /// provider sign-in — never the recovery-code session. The recovery can never complete
    /// and every session of the person ends.
    pub async fn subject_contest_recovery(
        &mut self,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        now: u64,
    ) -> Result<OperationView<SubjectRecoveryContestedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let live = self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await?;
        if live.anchor.recovery_code
            || !matches!(
                live.anchor.class,
                SubjectSessionClass::Ordinary | SubjectSessionClass::RightsRecovery
            )
        {
            return Err(class_insufficient());
        }
        // Capture all sibling membership families while this provider-login anchor is still
        // current. Contest advances the person epoch, which necessarily makes `live.anchor`
        // stale before the session rows are revoked.
        let families = self.person_session_families(&live.anchor)?;
        let prepared = self.service.core.prepare_subject_membership_action(
            &live.anchor.membership,
            SubjectRecoveryContestedResult::OPERATION_KIND,
            "recovery-contest",
            idempotency_key,
            None,
        )?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok(original);
        }
        let anchor = live.anchor.clone();
        let receipt = self
            .run(move |service| service.subject_contest_recovery_operation(prepared, &anchor, now))
            .await?;
        // It may have stopped a return.
        self.list_closed_access(&live.anchor.subject).await?;
        self.revoke_person_sessions(&families, "recovery-contested", now)
            .await?;
        Ok(receipt)
    }

    /// Resume the departure session of a leave whose response was lost: the presented session
    /// was revoked by exactly that leave (reason `left`, within
    /// [`SUBJECT_LEAVE_RESUME_SECONDS`], before its absolute expiry), its CSRF token matches,
    /// and its leave operation replays under the same `Idempotency-Key`. Every other session
    /// of the membership (an earlier departure session included) is revoked first, so at most
    /// one departure session is live. `None` when any condition fails.
    async fn resume_lost_leave(
        &mut self,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        decisions: &[LinkedAccountDecision],
        now: u64,
    ) -> Result<
        Option<(
            OperationView<SubjectLeftResult>,
            Option<IssuedSubjectSession>,
        )>,
        ServiceError,
    > {
        let Some(raw) = parse_handle(handle) else {
            return Ok(None);
        };
        let custody = self.service.core.custody();
        let verifier = custody.subject_session_verifier(&raw);
        let expected = URL_SAFE_NO_PAD.encode(custody.subject_session_csrf(&raw));
        let Some(record) = self
            .store
            .get_subject_session(&self.operator, &verifier)
            .await
            .map_err(store_failure)?
        else {
            return Ok(None);
        };
        let left_recently = record.revocation_reason.as_deref() == Some("left")
            && record
                .revoked_at_unix_seconds
                .is_some_and(|at| now.saturating_sub(at) <= SUBJECT_LEAVE_RESUME_SECONDS)
            && now < record.absolute_expires_at_unix_seconds
            && record.verifier_key_version == SUBJECT_SESSION_KEY_VERSION;
        if !left_recently || !bool::from(expected.as_bytes().ct_eq(csrf_token.as_bytes())) {
            return Ok(None);
        }
        let Ok(anchor) = serde_json::from_slice::<SubjectSessionAnchor>(&record.anchor) else {
            return Ok(None);
        };
        let Ok(prepared) = self.service.core.prepare_subject_action(
            &anchor,
            SubjectLeftResult::OPERATION_KIND,
            StepUpAction::Leave,
            idempotency_key,
            Some(leave_target(&record.verifier, decisions)?),
        ) else {
            return Ok(None);
        };
        // The recorded leave must be this very session's: a sibling's verifier changes the
        // fingerprint, which is a conflict here, never a resume.
        let Ok(Some(original)) = self.existing_consumer_operation(&prepared, now).await else {
            return Ok(None);
        };
        let Ok(departure) = self.service.identity().resume_departure(&anchor) else {
            return Ok(None);
        };
        self.store
            .revoke_subject_session_family(&self.operator, &record.family, "left", now)
            .await
            .map_err(store_failure)?;
        let issued = self
            .issue_session(
                departure,
                now,
                Some(record.absolute_expires_at_unix_seconds),
            )
            .await?;
        Ok(Some((original, Some(issued))))
    }

    /// Admit a step-up sign-in for `action` from the presented session (CSRF-checked). An
    /// ordinary session steps up for any action; a departure session only for its close
    /// (`Leave`); the rights class never.
    pub async fn begin_subject_step_up(
        &mut self,
        handle: &str,
        csrf_token: &str,
        action: StepUpAction,
        now: u64,
    ) -> Result<SubjectFlowStart, ServiceError> {
        self.ensure_not_poisoned()?;
        let live = self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await?;
        match (live.anchor.class, action) {
            (SubjectSessionClass::Ordinary, _)
            | (SubjectSessionClass::Departure, StepUpAction::Leave) => {}
            _ => return Err(class_insufficient()),
        }
        self.check_sign_in_confirms(&live, action, now)?;
        Ok(SubjectFlowStart {
            session_verifier: live.record.verifier,
            application: live.record.application_id,
        })
    }

    /// Complete a step-up: the transaction's session must still be live, the ID token must
    /// carry a fresh `auth_time` for this transaction, and the login must be the session's own
    /// person's account. The session is rotated: the old row is revoked and a new one, carrying
    /// the step-up and never outliving the old absolute expiry, is issued.
    #[allow(clippy::too_many_arguments)]
    pub async fn complete_subject_step_up(
        &mut self,
        session_verifier: &str,
        route: &str,
        id_token: &str,
        nonce: &str,
        action: StepUpAction,
        started_at: u64,
        now: u64,
    ) -> Result<IssuedSubjectSession, ServiceError> {
        self.ensure_not_poisoned()?;
        let record = self
            .read_authority()
            .live_record_by_verifier(session_verifier, now)
            .await?;
        let anchor: SubjectSessionAnchor =
            serde_json::from_slice(&record.anchor).map_err(|_| subject_refused())?;
        let (application, route) =
            crate::consumer::subject_invitations_coordinates(&record.application_id, route)?;
        let identity = self.service.identity();
        let verified = identity
            .verify_provider_login(
                &application,
                &route,
                id_token,
                &LoginExpectation {
                    nonce,
                    now_unix_seconds: now,
                    max_age_seconds: Some(STEP_UP_MAX_AGE_SECONDS),
                },
            )
            .map_err(|_| subject_refused())?;
        let current = identity
            .capability_from_anchor(&anchor)
            .map_err(|_| subject_refused())?;
        let stepped = identity
            .step_up(current, verified, action, started_at, now)
            .map_err(|_| subject_refused())?;
        let rotated = identity
            .session_anchor(&stepped)
            .map_err(|_| subject_refused())?;
        self.store
            .revoke_subject_session(&self.operator, &record.verifier, "rotated-at-step-up", now)
            .await
            .map_err(store_failure)?;
        self.issue_session(rotated, now, Some(record.absolute_expires_at_unix_seconds))
            .await
    }

    /// Admit a link sign-in from the presented ordinary session, which must already carry a
    /// fresh `Link` step-up (the first of the two transactions, plan §4).
    pub async fn begin_subject_link(
        &mut self,
        handle: &str,
        csrf_token: &str,
        now: u64,
    ) -> Result<SubjectFlowStart, ServiceError> {
        self.ensure_not_poisoned()?;
        let live = self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await?;
        if live.anchor.class != SubjectSessionClass::Ordinary {
            return Err(class_insufficient());
        }
        self.service
            .identity()
            .stepped_up_capability_from_anchor(&live.anchor, StepUpAction::Link, now)
            .map_err(step_up_refusal)?;
        Ok(SubjectFlowStart {
            session_verifier: live.record.verifier,
            application: live.record.application_id,
        })
    }

    /// Complete a link: the second transaction's fresh login of the new principal is linked
    /// into the session's membership, journaled as `subject-binding-linked` by handle. A
    /// principal already bound anywhere is [`SubjectLinkOutcome::AlreadyBound`] with nothing
    /// changed. `transaction_state` makes the operation idempotent per transaction.
    #[allow(clippy::too_many_arguments)]
    pub async fn complete_subject_link(
        &mut self,
        session_verifier: &str,
        route: &str,
        id_token: &str,
        nonce: &str,
        transaction_state: &str,
        started_at: u64,
        now: u64,
    ) -> Result<SubjectLinkOutcome, ServiceError> {
        self.ensure_command_ready()?;
        let record = self
            .read_authority()
            .live_record_by_verifier(session_verifier, now)
            .await?;
        let anchor: SubjectSessionAnchor =
            serde_json::from_slice(&record.anchor).map_err(|_| subject_refused())?;
        if anchor.class != SubjectSessionClass::Ordinary {
            return Err(subject_refused());
        }
        let (application, route_id) =
            crate::consumer::subject_invitations_coordinates(&record.application_id, route)?;
        let identity = self.service.identity();
        let cap = identity
            .stepped_up_capability_from_anchor(&anchor, StepUpAction::Link, now)
            .map_err(|_| subject_refused())?;
        let verified = identity
            .verify_provider_login(
                &application,
                &route_id,
                id_token,
                &LoginExpectation {
                    nonce,
                    now_unix_seconds: now,
                    max_age_seconds: Some(STEP_UP_MAX_AGE_SECONDS),
                },
            )
            .map_err(|_| subject_refused())?;
        if !verified.authenticated_since(started_at, now) {
            return Err(subject_refused());
        }
        if identity.provider_principal_bound(&verified) {
            return Ok(SubjectLinkOutcome::AlreadyBound);
        }
        // Refused here, while the session still stands: below it ends before the link commits.
        if !identity.sign_in_route_links(&cap, Some(verified.sign_in_route())) {
            return Err(subject_refused());
        }
        let key = URL_SAFE_NO_PAD.encode(Sha256::digest(
            format!("ratahq:subject-link:v1:{transaction_state}").as_bytes(),
        ));
        let prepared = self.service.core.prepare_subject_action(
            &anchor,
            SubjectBindingLinkedResult::OPERATION_KIND,
            StepUpAction::Link,
            &key,
            None,
        )?;
        if self
            .existing_consumer_operation::<_, SubjectBindingLinkedResult>(&prepared, now)
            .await?
            .is_some()
        {
            return Ok(SubjectLinkOutcome::Linked { session: None });
        }
        let (_, session) = self
            .run_with_step_up(&record, &anchor, now, |service| {
                service.subject_link_operation(
                    prepared.clone(),
                    &anchor,
                    route,
                    id_token,
                    nonce,
                    started_at,
                    now,
                )
            })
            .await?;
        Ok(SubjectLinkOutcome::Linked { session })
    }

    /// Leave the session's membership (ordinary session, fresh `Leave` step-up, CSRF). Leave
    /// fences every session of the membership; the caller's session is replaced by a
    /// departure-class session that alone may close the departure. An exact replay returns the
    /// original receipt and no new session.
    ///
    /// Leaving RataHQ itself carries a decision for every linked account, all in one commit;
    /// one that is missing or out of date refuses the leave and names the account.
    pub async fn subject_leave(
        &mut self,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        decisions: &[LinkedAccountDecision],
        now: u64,
    ) -> Result<
        (
            OperationView<SubjectLeftResult>,
            Option<IssuedSubjectSession>,
        ),
        ServiceError,
    > {
        self.ensure_command_ready()?;
        let live = match self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await
        {
            Ok(live) => live,
            Err(refusal) => {
                // A lost leave response: the leave revoked this very session.
                return match self
                    .resume_lost_leave(handle, csrf_token, idempotency_key, decisions, now)
                    .await?
                {
                    Some(resumed) => Ok(resumed),
                    None => Err(refusal),
                };
            }
        };
        if live.anchor.class != SubjectSessionClass::Ordinary {
            return Err(class_insufficient());
        }
        let prepared = self.service.core.prepare_subject_action(
            &live.anchor,
            SubjectLeftResult::OPERATION_KIND,
            StepUpAction::Leave,
            idempotency_key,
            Some(leave_target(&live.record.verifier, decisions)?),
        )?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok((original, None));
        }
        let cap = self
            .service
            .identity()
            .stepped_up_capability_from_anchor(&live.anchor, StepUpAction::Leave, now)
            .map_err(subject_action_refusal)?;
        let choices = self.linked_choices(&cap, decisions)?;
        let decided: Vec<_> = choices.keys().cloned().collect();
        let anchor = live.anchor.clone();
        let (view, departure) = self
            .run(move |service| service.subject_leave_operation(prepared, &anchor, choices, now))
            .await?;
        self.list_departure(&live.anchor.membership).await?;
        self.list_decided(&decided).await?;
        self.store
            .revoke_subject_session_family(&self.operator, &live.record.family, "left", now)
            .await
            .map_err(store_failure)?;
        let issued = self
            .issue_session(
                departure,
                now,
                Some(live.record.absolute_expires_at_unix_seconds),
            )
            .await?;
        Ok((view, Some(issued)))
    }

    /// Close the departure of the session's membership as `terminated` (departure session,
    /// fresh `Leave` step-up, CSRF). Every session of the membership is revoked. The leaves of
    /// linked accounts that were begun with the one of RataHQ end with it; `decisions` are for a
    /// linked account that a merge brought since.
    pub async fn subject_close_departure(
        &mut self,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        decisions: &[LinkedAccountDecision],
        now: u64,
    ) -> Result<OperationView<SubjectDepartureClosedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let live = self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await?;
        if live.anchor.class != SubjectSessionClass::Departure {
            return Err(class_insufficient());
        }
        let prepared = self.service.core.prepare_subject_action(
            &live.anchor,
            SubjectDepartureClosedResult::OPERATION_KIND,
            StepUpAction::Leave,
            idempotency_key,
            decisions_target(decisions)?,
        )?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok(original);
        }
        let cap = self
            .service
            .identity()
            .stepped_up_capability_from_anchor(&live.anchor, StepUpAction::Leave, now)
            .map_err(subject_action_refusal)?;
        let choices = self.linked_choices(&cap, decisions)?;
        let mut linked = self.service.identity().linked_departures(cap.subject());
        linked.extend(choices.keys().cloned());
        let anchor = live.anchor.clone();
        let view = self
            .run(move |service| {
                let own = anchor.membership.clone();
                service.subject_close_departure_operation(prepared, &anchor, &own, choices, now)
            })
            .await?;
        self.list_departure(&live.anchor.membership).await?;
        self.list_decided(&linked).await?;
        self.store
            .revoke_subject_session_family(
                &self.operator,
                &live.record.family,
                "departure-closed",
                now,
            )
            .await
            .map_err(store_failure)?;
        Ok(view)
    }

    /// Unlink one sign-in method of the session's membership (ordinary session, fresh
    /// `Unlink` step-up, CSRF). `acknowledged_consequence` must equal the binding's current
    /// [`SubjectBindingView::unlink_consequence`]; a change since it was shown refuses
    /// (`subject-confirmation-required`). Returns whether the caller's own session ended.
    pub async fn subject_unlink(
        &mut self,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        binding_ref: &str,
        acknowledged_consequence: &str,
        now: u64,
    ) -> Result<
        (
            OperationView<SubjectBindingUnlinkedResult>,
            bool,
            Option<IssuedSubjectSession>,
        ),
        ServiceError,
    > {
        self.ensure_command_ready()?;
        let live = self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await?;
        if live.anchor.class != SubjectSessionClass::Ordinary {
            return Err(class_insufficient());
        }
        let prepared = self.service.core.prepare_subject_action(
            &live.anchor,
            SubjectBindingUnlinkedResult::OPERATION_KIND,
            StepUpAction::Unlink,
            idempotency_key,
            Some(binding_ref.to_owned()),
        )?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok((original, false, None));
        }
        self.service
            .identity()
            .stepped_up_capability_from_anchor(&live.anchor, StepUpAction::Unlink, now)
            .map_err(subject_action_refusal)?;
        let (binding, view) = self
            .read_authority()
            .binding_views(&live)?
            .into_iter()
            .find(|(_, view)| bool::from(view.binding_ref.as_bytes().ct_eq(binding_ref.as_bytes())))
            .ok_or_else(binding_not_found)?;
        if view.unlink_consequence != acknowledged_consequence {
            return Err(confirmation_required());
        }
        let ended = live.anchor.binding.as_ref() == Some(&binding);
        let (receipt, successor) = self
            .run_with_step_up(&live.record, &live.anchor, now, |service| {
                service.subject_unlink_operation(prepared.clone(), &live.anchor, &binding, now)
            })
            .await?;
        Ok((receipt, ended, successor))
    }

    /// Subject-controlled presentation grant creation on `/me` (ordinary session, fresh
    /// `create-grant` step-up, CSRF, `Idempotency-Key`). Consumes the step-up and rotates the session.
    #[allow(clippy::too_many_arguments)]
    pub async fn subject_register_grant(
        &mut self,
        handle: &str,
        account: Option<&str>,
        csrf_token: &str,
        idempotency_key: &str,
        owner_presentation_grant_id: String,
        purpose: ContributionPurpose,
        recipient: String,
        period: ContributionPeriod,
        expected_consent_revision: u64,
        now: u64,
    ) -> Result<
        (
            OperationView<OwnerPresentationGrantResult>,
            Option<IssuedSubjectSession>,
        ),
        ServiceError,
    > {
        self.ensure_command_ready()?;
        let live = self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await?;
        let account = self.read_authority().account_of(&live, account)?;
        account.require_ordinary()?;
        let membership = self
            .service
            .identity()
            .membership(&account.membership)
            .ok_or_else(subject_refused)?;
        let scoped_key = URL_SAFE_NO_PAD.encode(Sha256::digest(
            format!(
                "ratahq:subject-grant-register:v1:{}:{idempotency_key}",
                account.membership
            )
            .as_bytes(),
        ));
        let command = RegisterOwnerPresentationGrantCommand {
            idempotency_key: scoped_key,
            created_at_unix_seconds: now,
            owner_presentation_grant_id,
            subject: membership.handle.as_str().to_owned(),
            purpose,
            recipient,
            period,
            expected_consent_revision,
        };
        let prepared = self
            .service
            .core
            .prepare_subject_register_grant(&account.membership, command)?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok((original, None));
        }
        self.service
            .identity()
            .stepped_up_capability_for_account(
                &live.anchor,
                &account.membership,
                StepUpAction::CreateGrant,
                now,
            )
            .map_err(step_up_refusal)?;
        self.run_with_step_up(&live.record, &live.anchor, now, |service| {
            service.register_owner_presentation_grant(prepared.clone(), Permits::Person, now)
        })
        .await
    }

    /// Narrow an existing presentation grant on the session's current membership.
    #[allow(clippy::too_many_arguments)]
    pub async fn subject_narrow_grant(
        &mut self,
        handle: &str,
        account: Option<&str>,
        csrf_token: &str,
        idempotency_key: &str,
        owner_presentation_grant_id: String,
        period: ContributionPeriod,
        expected_consent_revision: u64,
        now: u64,
    ) -> Result<OperationView<OwnerPresentationGrantNarrowedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let live = self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await?;
        let account = self.read_authority().account_of(&live, account)?;
        account.require_ordinary()?;
        let membership = self
            .service
            .identity()
            .membership(&account.membership)
            .ok_or_else(subject_refused)?;
        let scoped_key = URL_SAFE_NO_PAD.encode(Sha256::digest(
            format!(
                "ratahq:subject-grant-narrow:v1:{}:{idempotency_key}",
                account.membership
            )
            .as_bytes(),
        ));
        let command = NarrowOwnerPresentationGrantCommand {
            idempotency_key: scoped_key,
            created_at_unix_seconds: now,
            owner_presentation_grant_id,
            subject: membership.handle.as_str().to_owned(),
            period,
            expected_consent_revision,
        };
        let prepared = self
            .service
            .core
            .prepare_subject_narrow_grant(&account.membership, command)?;
        self.run_consumer_operation(
            prepared,
            now,
            RataHqService::narrow_owner_presentation_grant,
        )
        .await
    }

    /// Withdraw an existing presentation grant on the session's current membership (ordinary
    /// or rights-recovery session).
    #[allow(clippy::too_many_arguments)]
    pub async fn subject_withdraw_grant(
        &mut self,
        handle: &str,
        account: Option<&str>,
        csrf_token: &str,
        idempotency_key: &str,
        owner_presentation_grant_id: String,
        expected_consent_revision: u64,
        now: u64,
    ) -> Result<OperationView<OwnerPresentationGrantWithdrawResult>, ServiceError> {
        self.ensure_command_ready()?;
        let live = self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await?;
        let account = self.read_authority().account_of(&live, account)?;
        account.require_open()?;
        let membership = self
            .service
            .identity()
            .membership(&account.membership)
            .ok_or_else(subject_refused)?;
        let scoped_key = URL_SAFE_NO_PAD.encode(Sha256::digest(
            format!(
                "ratahq:subject-grant-withdraw:v1:{}:{idempotency_key}",
                account.membership
            )
            .as_bytes(),
        ));
        let command = WithdrawOwnerPresentationGrantCommand {
            idempotency_key: scoped_key,
            created_at_unix_seconds: now,
            owner_presentation_grant_id,
            subject: membership.handle.as_str().to_owned(),
            expected_consent_revision,
        };
        let prepared = self
            .service
            .core
            .prepare_subject_withdraw_grant(&account.membership, command)?;
        self.run_consumer_operation(
            prepared,
            now,
            RataHqService::withdraw_owner_presentation_grant,
        )
        .await
    }

    /// Record a `Dispute` lifecycle event directly on a claim naming the session's account,
    /// even if the platform's external `contest_path` is unresponsive.
    #[allow(clippy::too_many_arguments)]
    pub async fn subject_contest_claim(
        &mut self,
        handle: &str,
        account: Option<&str>,
        csrf_token: &str,
        idempotency_key: &str,
        claim_id: &str,
        reason: &str,
        now: u64,
    ) -> Result<OperationView<LifecycleEventResult>, ServiceError> {
        self.ensure_command_ready()?;
        let live = self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await?;
        let account = self.read_authority().account_of(&live, account)?;
        account.require_open()?;
        let membership = self
            .service
            .identity()
            .membership(&account.membership)
            .cloned()
            .ok_or_else(subject_refused)?;
        let claim_key = contribution_scope_key(
            membership.tenant.as_str(),
            membership.application.as_str(),
            claim_id,
        );
        let claim_row = self
            .store
            .latest_contribution_record(
                &self.operator,
                ratahq_store::ContributionRecordKind::Claim,
                &claim_key,
            )
            .await
            .map_err(store_failure)?;
        let expected_scope = self_view_scope_key(&membership);
        let claim_row = claim_row
            .filter(|row| row.scope_key == expected_scope)
            .ok_or_else(|| ServiceError::ConsumerRefused {
                code: "claim-not-found",
                detail: "target claim does not belong to this membership".to_owned(),
            })?;
        #[derive(Deserialize)]
        struct StoredClaimEpoch {
            participation_epoch: u64,
        }
        let stored_epoch: StoredClaimEpoch = serde_json::from_slice(&claim_row.record_bytes)
            .map_err(|_| ServiceError::DurableStateUnreadable {
                detail: "stored contribution claim could not be decoded".to_owned(),
            })?;
        let prepared = self.service.core.prepare_subject_claim_contest(
            &account.membership,
            idempotency_key,
            claim_id,
            reason,
            stored_epoch.participation_epoch,
            now,
        )?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok(original);
        }
        let event_key = contribution_scope_key(
            membership.tenant.as_str(),
            membership.application.as_str(),
            &prepared.command().event.event_id,
        );
        let event_row = self
            .store
            .latest_contribution_record(
                &self.operator,
                ratahq_store::ContributionRecordKind::Event,
                &event_key,
            )
            .await
            .map_err(store_failure)?;
        let rows = LifecycleEventRows {
            claim_key,
            event_key,
            claim: Some(claim_row),
            event: event_row,
            replacement_claim: None,
            by_person: true,
        };
        self.run(move |service| service.submit_contribution_lifecycle_event(prepared, rows, now))
            .await
    }

    /// Execute the person-consented half of the two-sided claim ceremony: accept a verified
    /// workload-initiated claim link from a RataHQ-core OIDC session, re-parenting
    /// `target_membership_id` onto the signed-in human's canonical `SubjectId` without
    /// changing its `membership_handle`. It needs a `link` step-up made with a passkey (consumed:
    /// the session is rotated) and saved recovery codes. The application's own sign-in for that
    /// membership ends with it.
    pub async fn subject_accept_claim(
        &mut self,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        target_membership_id: ratahq_identity::domain::MembershipId,
        ceremony_id: String,
        now: u64,
    ) -> Result<
        (
            OperationView<SubjectClaimAcceptedResult>,
            Option<IssuedSubjectSession>,
        ),
        ServiceError,
    > {
        self.ensure_command_ready()?;
        let live = self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await?;
        require_claimant(self.service.identity(), &live)?;
        let prepared = self.service.core.prepare_subject_membership_action(
            &live.anchor.membership,
            SubjectClaimAcceptedResult::OPERATION_KIND,
            "subject-claim-accept",
            idempotency_key,
            Some(ceremony_id.clone()),
        )?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok((original, None));
        }
        let identity = self.service.identity();
        identity
            .stepped_up_capability_from_anchor(&live.anchor, StepUpAction::LinkAccount, now)
            .and_then(|cap| identity.check_ready_to_link(&cap, &target_membership_id, now))
            .map_err(subject_action_refusal)?;
        let answer = self
            .run_with_step_up(&live.record, &live.anchor, now, |service| {
                service.subject_accept_claim_operation(
                    prepared.clone(),
                    &live.anchor,
                    &target_membership_id,
                    &ceremony_id,
                    now,
                )
            })
            .await?;
        self.list_link(&target_membership_id).await?;
        Ok(answer)
    }

    /// Redeem a first-binding invitation with the ID token of a completed code exchange
    /// (owner decision 1). Journalled with a tenant history event carrying the membership
    /// handle only.
    pub async fn redeem_subject_invitation(
        &mut self,
        command: RedeemInvitationCommand,
        now: u64,
    ) -> Result<OperationView<InvitationRedeemedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_redeem_invitation(command)?;
        self.run_consumer_operation(prepared, now, RataHqService::redeem_subject_invitation)
            .await
    }
}
