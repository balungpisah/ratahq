//! The person's side of an account's return.
//!
//! Every refusal of the public commands is the collapsed `invalid-token`. Why a completion is
//! refused is shown to the adjudicators only.

use ratahq_identity::{
    LeaveDecision, LoginExpectation, STEP_UP_MAX_AGE_SECONDS, StepUpAction, SubjectSessionAnchor,
    SubjectSessionClass, VerifiedProviderLogin,
};
use ratahq_store::Store;

use super::{IssuedSubjectSession, PersistedService};
use crate::persistence::ReadAuthority;
use crate::{
    consumer::{
        ConsumerOperationResult, OperationView, SubjectOpenLeaveDecidedResult, class_insufficient,
        subject_action_refusal, subject_invitations_coordinates, subject_refused,
    },
    error::ServiceError,
    persistence::returns::refused_to_the_person,
    return_codes::{RETURN_REQUEST_SECONDS, ReturnRequestCode},
};

/// The provider sign-in of a finished code exchange at a RataHQ-level route.
#[derive(Clone, Copy)]
pub struct ReturnSignIn<'a> {
    pub application: &'a str,
    pub route: &'a str,
    pub id_token: &'a str,
    pub nonce: &'a str,
}

impl std::fmt::Debug for ReturnSignIn<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ReturnSignIn")
            .field("application", &self.application)
            .field("route", &self.route)
            .finish_non_exhaustive()
    }
}

impl<S: Store> ReadAuthority<S> {
    fn verify_return_sign_in(
        &self,
        sign_in: ReturnSignIn<'_>,
        max_age_seconds: Option<u64>,
        now: u64,
    ) -> Result<VerifiedProviderLogin, ServiceError> {
        let (application, route) =
            subject_invitations_coordinates(sign_in.application, sign_in.route)?;
        self.core
            .identity()
            .verify_provider_login(
                &application,
                &route,
                sign_in.id_token,
                &LoginExpectation {
                    nonce: sign_in.nonce,
                    now_unix_seconds: now,
                    max_age_seconds,
                },
            )
            .map_err(|_| subject_refused())
    }

    /// The code that names the provider account of this sign-in, for the person to give to each
    /// of the two adjudicators. Writes nothing and gives no session. Refused where the account
    /// already belongs to somebody here.
    pub fn return_request_code(
        &self,
        sign_in: ReturnSignIn<'_>,
        now: u64,
    ) -> Result<ReturnRequestCode, ServiceError> {
        self.ensure_not_poisoned()?;
        let verified = self.verify_return_sign_in(sign_in, None, now)?;
        let identity = self.core.identity();
        if identity.provider_principal_bound(&verified) {
            return Err(subject_refused());
        }
        let commitment = identity
            .return_commitment(&verified, now)
            .map_err(|_| subject_refused())?;
        let expires_at = now
            .checked_add(RETURN_REQUEST_SECONDS)
            .ok_or_else(subject_refused)?;
        Ok(self
            .core
            .custody()
            .return_codes()
            .request_code(&commitment, expires_at))
    }
}

impl<S: Store> PersistedService<S> {
    /// Complete the return that waits for exactly this provider account, by a sign-in that
    /// authenticated afresh for it (`started_at`). The new session carries a confirmation for
    /// recovery codes, so the page can offer them at once.
    ///
    /// There is no session where it could not be stored: the return is complete, and the person
    /// signs in as usual.
    pub async fn complete_account_return(
        &mut self,
        sign_in: ReturnSignIn<'_>,
        started_at: u64,
        now: u64,
    ) -> Result<Option<IssuedSubjectSession>, ServiceError> {
        self.ensure_command_ready()?;
        let verified = self.read_authority().verify_return_sign_in(
            sign_in,
            Some(STEP_UP_MAX_AGE_SECONDS),
            now,
        )?;
        if !verified.authenticated_since(started_at, now) {
            return Err(subject_refused());
        }
        let subject = self
            .run(move |service| service.complete_account_return(verified, now))
            .await
            .map_err(refused_to_the_person)?;
        self.list_closed_access(&subject).await?;
        let Ok(anchor) = self.returned_session_anchor(sign_in, started_at, now) else {
            return Ok(None);
        };
        let Ok(families) = self.person_session_families(&anchor) else {
            return Ok(None);
        };
        if self
            .revoke_person_sessions(&families, "return-completed", now)
            .await
            .is_err()
        {
            return Ok(None);
        }
        Ok(self.issue_session(anchor, now, None).await.ok())
    }

    /// The session of the sign-in that just completed a return. Where a hold stays on the
    /// account it only reads, and carries no confirmation.
    fn returned_session_anchor(
        &self,
        sign_in: ReturnSignIn<'_>,
        started_at: u64,
        now: u64,
    ) -> Result<SubjectSessionAnchor, ServiceError> {
        let verify = || {
            self.read_authority()
                .verify_return_sign_in(sign_in, Some(STEP_UP_MAX_AGE_SECONDS), now)
        };
        let identity = self.service.identity();
        let mut capability = identity
            .login_session_capability(verify()?, now)
            .map_err(|_| subject_refused())?;
        if capability.class() == SubjectSessionClass::Ordinary {
            capability = identity
                .step_up(
                    capability,
                    verify()?,
                    StepUpAction::RecoveryCodes,
                    started_at,
                    now,
                )
                .map_err(|_| subject_refused())?;
        }
        identity
            .session_anchor(&capability)
            .map_err(|_| subject_refused())
    }

    /// Finish or cancel a leave that the returned person found begun and not finished, from a
    /// RataHQ-level session with a fresh `Leave` step-up (CSRF, `Idempotency-Key`). A repeated
    /// request gets the first answer.
    #[allow(clippy::too_many_arguments)]
    pub async fn subject_decide_open_leave(
        &mut self,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        membership_handle: &str,
        decision: LeaveDecision,
        now: u64,
    ) -> Result<
        (
            OperationView<SubjectOpenLeaveDecidedResult>,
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
        let identity = self.service.identity();
        let capability = identity
            .capability_from_anchor(&live.anchor)
            .map_err(|_| subject_refused())?;
        let membership = identity
            .subject_memberships(&capability)
            .map_err(|_| subject_refused())?
            .into_iter()
            .find(|held| held.handle.as_str() == membership_handle)
            .map(|held| held.membership_id.clone())
            .ok_or_else(subject_refused)?;
        let prepared = self.service.core.prepare_subject_action(
            &live.anchor,
            SubjectOpenLeaveDecidedResult::OPERATION_KIND,
            StepUpAction::Leave,
            idempotency_key,
            Some(format!("{membership_handle}:{decision:?}")),
        )?;
        if let Some(view) = self
            .existing_consumer_operation::<_, SubjectOpenLeaveDecidedResult>(&prepared, now)
            .await?
        {
            return Ok((view, None));
        }
        self.service
            .identity()
            .stepped_up_capability_from_anchor(&live.anchor, StepUpAction::Leave, now)
            .map_err(subject_action_refusal)?;
        let (view, successor) = self
            .run_with_step_up(&live.record, &live.anchor, now, |service| {
                service.subject_decide_open_leave(
                    prepared.clone(),
                    &live.anchor,
                    &membership,
                    decision,
                    now,
                )
            })
            .await?;
        match decision {
            LeaveDecision::Finish => self.list_departure(&membership).await?,
            LeaveDecision::Cancel => self.list_closed_access(&live.anchor.subject).await?,
        }
        Ok((view, successor))
    }
}
