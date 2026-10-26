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
use ratahq_identity::{LoginExpectation, SubjectSessionAnchor, SubjectSessionClass};
use ratahq_store::{Store, SubjectSessionRecord};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use super::{PersistedService, ReadAuthority};
use crate::{
    consumer::{
        InvitationIssuedResult, InvitationRedeemedResult, IssueInvitationCommand, OperationView,
        RedeemInvitationCommand, SubjectLoginRoute, subject_refused,
    },
    custody::SUBJECT_SESSION_KEY_VERSION,
    error::ServiceError,
    service::RataHqService,
};

/// Idle bound: a session unused this long is refused.
pub const SUBJECT_SESSION_IDLE_SECONDS: u64 = 15 * 60;
/// Absolute bound from issue.
pub const SUBJECT_SESSION_ABSOLUTE_SECONDS: u64 = 8 * 60 * 60;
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

    /// The registered endpoints of one active route, or the collapsed refusal.
    pub fn subject_login_route(
        &self,
        application: &str,
        route: &str,
    ) -> Result<SubjectLoginRoute, ServiceError> {
        self.ensure_not_poisoned()?;
        self.service.core.subject_login_route(application, route)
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
        // An unbound principal and a refused one are indistinguishable from here on.
        let capability = identity
            .subject_capability(verified, SubjectSessionClass::Ordinary, now)
            .map_err(|_| subject_refused())?;
        let anchor = identity
            .session_anchor(&capability)
            .map_err(|_| subject_refused())?;
        self.issue_session(anchor, now).await
    }

    async fn issue_session(
        &mut self,
        anchor: SubjectSessionAnchor,
        now: u64,
    ) -> Result<IssuedSubjectSession, ServiceError> {
        let raw = random_bytes()?;
        let custody = self.service.core.custody();
        let verifier = custody.subject_session_verifier(&raw);
        let csrf = URL_SAFE_NO_PAD.encode(custody.subject_session_csrf(&raw));
        let absolute_expires_at = now
            .checked_add(SUBJECT_SESSION_ABSOLUTE_SECONDS)
            .ok_or_else(subject_refused)?;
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

    /// Resolve one presented session handle at use. Unknown, revoked, idle- or
    /// absolute-expired, or no longer matching identity state: the collapsed refusal, and a
    /// state mismatch revokes the whole membership family. A live session is touched.
    pub async fn subject_session(
        &mut self,
        handle: &str,
        now: u64,
    ) -> Result<SubjectSessionView, ServiceError> {
        self.ensure_not_poisoned()?;
        let (raw, record) = self.live_record(handle, now).await?;
        let csrf = URL_SAFE_NO_PAD.encode(self.service.core.custody().subject_session_csrf(&raw));
        self.store
            .touch_subject_session(&self.operator, &record.verifier, now)
            .await
            .map_err(store_failure)?;
        let anchor: SubjectSessionAnchor =
            serde_json::from_slice(&record.anchor).map_err(|_| subject_refused())?;
        let handle = self
            .service
            .identity()
            .membership(&anchor.membership)
            .map(|membership| membership.handle.as_str().to_owned())
            .ok_or_else(subject_refused)?;
        Ok(SubjectSessionView {
            application: record.application_id,
            membership_handle: handle,
            class: record.class,
            issued_at_unix_seconds: record.issued_at_unix_seconds,
            idle_expires_at_unix_seconds: now.saturating_add(record.idle_timeout_seconds),
            absolute_expires_at_unix_seconds: record.absolute_expires_at_unix_seconds,
            csrf_token: csrf,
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
        let (raw, record) = self.live_record(handle, now).await?;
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

    async fn live_record(
        &mut self,
        handle: &str,
        now: u64,
    ) -> Result<([u8; HANDLE_BYTES], SubjectSessionRecord), ServiceError> {
        let raw = parse_handle(handle).ok_or_else(subject_refused)?;
        let verifier = self.service.core.custody().subject_session_verifier(&raw);
        let record = self
            .store
            .get_subject_session(&self.operator, &verifier)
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
            .and_then(|anchor| self.service.identity().capability_from_anchor(&anchor).ok());
        if current.is_none() {
            // Identity state moved under the session: the whole membership family goes.
            self.store
                .revoke_subject_session_family(&self.operator, &record.family, "epoch-changed", now)
                .await
                .map_err(store_failure)?;
            return Err(subject_refused());
        }
        Ok((raw, record))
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
