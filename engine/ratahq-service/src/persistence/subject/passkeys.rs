//! Passkeys of the RataHQ account over a live session: listing, confirming one action with a
//! passkey, and adding or removing one.
//!
//! A started ceremony is the caller's to hold in memory: it belongs to one session, serves one
//! action and is given back here once. Only a session signed in to RataHQ itself has passkeys.

use ratahq_passkey::{PasskeySite, PendingPasskey, PendingUse, StoredPasskey, UseOutcome};
use serde_json::Value;

use super::*;
use crate::consumer::{
    PreparedConsumerOperation, SubjectActionCommand, SubjectPasskeyAddedResult,
    SubjectPasskeyRemovalCancelledResult, SubjectPasskeyRemovalRequestedResult,
    SubjectPasskeysView, parse_passkey_ref, passkey_refused,
};

/// A receipt and the session that follows it, whose step-up is used up. An exact replay has no
/// new session.
type Changed<Result> = (OperationView<Result>, Option<IssuedSubjectSession>);

/// A started confirmation. `options` go to the browser; the rest stays with the caller.
#[derive(Debug)]
pub struct StartedConfirmation {
    pub options: Value,
    pub pending: PendingUse,
    pub session_verifier: String,
}

/// A started addition.
#[derive(Debug)]
pub struct StartedAddition {
    pub options: Value,
    pub pending: PendingPasskey,
    pub session_verifier: String,
}

/// How a confirmation ended.
#[derive(Debug)]
pub enum PasskeyConfirmation {
    /// The rotated session, which carries the step-up.
    Confirmed(IssuedSubjectSession),
    /// The device's use counter went back: the use was refused and recorded.
    CounterWentBack { application: String },
}

fn answer_refused() -> ServiceError {
    passkey_refused("the passkey answer was refused; start again")
}

impl<S: Store> ReadAuthority<S> {
    /// The passkeys of the session's own person that still work.
    pub async fn subject_passkeys(
        &self,
        handle: &str,
        now: u64,
    ) -> Result<SubjectPasskeysView, ServiceError> {
        self.ensure_not_poisoned()?;
        let live = self.live_session(handle, None, now).await?;
        let identity = self.core.identity();
        let cap = identity
            .capability_from_anchor(&live.anchor)
            .map_err(|_| subject_refused())?;
        if !identity.is_ratahq_core_session(&cap) {
            return Err(class_insufficient());
        }
        identity
            .subject_passkeys(&cap, now)
            .map(SubjectPasskeysView::new)
            .map_err(subject_action_refusal)
    }
}

impl<S: Store> PersistedService<S> {
    /// The live session, which must be signed in to RataHQ itself.
    async fn passkey_session(
        &mut self,
        handle: &str,
        csrf_token: &str,
        now: u64,
    ) -> Result<LiveSession, ServiceError> {
        self.ensure_command_ready()?;
        let live = self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await?;
        let identity = self.service.identity();
        let cap = identity
            .capability_from_anchor(&live.anchor)
            .map_err(|_| subject_refused())?;
        if identity.is_ratahq_core_session(&cap) {
            Ok(live)
        } else {
            Err(class_insufficient())
        }
    }

    pub(super) fn check_sign_in_confirms(
        &self,
        live: &LiveSession,
        action: StepUpAction,
        now: u64,
    ) -> Result<(), ServiceError> {
        let identity = self.service.identity();
        identity
            .capability_from_anchor(&live.anchor)
            .and_then(|cap| identity.check_sign_in_confirms(&cap, action, now))
            .map_err(|error| match error {
                ratahq_identity::IdentityError::SubjectMismatch { .. } => class_insufficient(),
                other => subject_action_refusal(other),
            })
    }

    fn passkeys_for(
        &self,
        live: &LiveSession,
        action: StepUpAction,
        now: u64,
    ) -> Result<Vec<StoredPasskey>, ServiceError> {
        let identity = self.service.identity();
        identity
            .capability_from_anchor(&live.anchor)
            .and_then(|cap| identity.passkeys_for(&cap, action, now))
            .map_err(subject_action_refusal)
    }

    /// Start confirming `action` with one of the person's passkeys.
    pub async fn begin_passkey_confirmation(
        &mut self,
        site: &PasskeySite,
        handle: &str,
        csrf_token: &str,
        action: StepUpAction,
        now: u64,
    ) -> Result<StartedConfirmation, ServiceError> {
        let live = self.passkey_session(handle, csrf_token, now).await?;
        let (options, pending) = site
            .start_use(&self.passkeys_for(&live, action, now)?)
            .map_err(|_| answer_refused())?;
        Ok(StartedConfirmation {
            options,
            pending,
            session_verifier: live.record.verifier,
        })
    }

    /// Complete a confirmation started by this same session. The session is rotated, as after a
    /// provider step-up, and its successor carries the step-up for exactly `action`.
    #[allow(clippy::too_many_arguments)]
    pub async fn complete_passkey_confirmation(
        &mut self,
        site: &PasskeySite,
        handle: &str,
        csrf_token: &str,
        session_verifier: &str,
        pending: PendingUse,
        action: StepUpAction,
        answer: &Value,
        now: u64,
    ) -> Result<PasskeyConfirmation, ServiceError> {
        let live = self.passkey_session(handle, csrf_token, now).await?;
        if live.record.verifier != session_verifier {
            return Err(answer_refused());
        }
        let current = self.passkeys_for(&live, action, now)?;
        let anchor = live.anchor.clone();
        let used = match site
            .finish_use(pending, answer, &current)
            .map_err(|_| answer_refused())?
        {
            UseOutcome::Verified(used) => used,
            UseOutcome::CounterWentBack { credential_id } => {
                self.run(move |service| {
                    let cap = service
                        .identity()
                        .capability_from_anchor(&anchor)
                        .map_err(subject_action_refusal)?;
                    service
                        .passkey_register()
                        .record_passkey_counter_refusal(&cap, &credential_id)
                        .map_err(subject_action_refusal)
                })
                .await?;
                return Ok(PasskeyConfirmation::CounterWentBack {
                    application: live.record.application_id,
                });
            }
        };
        let rotated = self
            .run(move |service| {
                let cap = service
                    .identity()
                    .capability_from_anchor(&anchor)
                    .map_err(subject_action_refusal)?;
                let stepped = service
                    .passkey_register()
                    .step_up_with_passkey(cap, &used, action, now)
                    .map_err(subject_action_refusal)?;
                service
                    .identity()
                    .session_anchor(&stepped)
                    .map_err(subject_action_refusal)
            })
            .await?;
        self.store
            .revoke_subject_session(
                &self.operator,
                &live.record.verifier,
                "rotated-at-step-up",
                now,
            )
            .await
            .map_err(store_failure)?;
        self.issue_session(
            rotated,
            now,
            Some(live.record.absolute_expires_at_unix_seconds),
        )
        .await
        .map(PasskeyConfirmation::Confirmed)
    }

    /// Start adding a passkey: the session carries a fresh `add-passkey` step-up.
    pub async fn begin_passkey_addition(
        &mut self,
        site: &PasskeySite,
        handle: &str,
        csrf_token: &str,
        now: u64,
    ) -> Result<StartedAddition, ServiceError> {
        let live = self.passkey_session(handle, csrf_token, now).await?;
        let identity = self.service.identity();
        let addition = identity
            .stepped_up_capability_from_anchor(&live.anchor, StepUpAction::AddPasskey, now)
            .and_then(|cap| identity.passkey_addition(&cap, now))
            .map_err(subject_action_refusal)?;
        let user_handle = match addition.user_handle {
            Some(user_handle) => user_handle,
            None => {
                let mut user_handle = [0; 16];
                user_handle.copy_from_slice(&random_bytes()?[..16]);
                user_handle
            }
        };
        let (options, pending) = site
            .start_adding(user_handle, "RataHQ account", &addition.existing)
            .map_err(|_| answer_refused())?;
        Ok(StartedAddition {
            options,
            pending,
            session_verifier: live.record.verifier,
        })
    }

    /// Complete an addition. `started` is what [`Self::begin_passkey_addition`] gave this
    /// session; it is absent when the caller no longer holds it, and then only an exact replay
    /// of the recorded command answers.
    #[allow(clippy::too_many_arguments)]
    pub async fn complete_passkey_addition(
        &mut self,
        site: &PasskeySite,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        started: Option<(PendingPasskey, String)>,
        answer: &Value,
        name: &str,
        now: u64,
    ) -> Result<Changed<SubjectPasskeyAddedResult>, ServiceError> {
        let live = self.passkey_session(handle, csrf_token, now).await?;
        let target = hex::encode(Sha256::digest(
            serde_json::to_vec(&(name, answer)).map_err(|_| answer_refused())?,
        ));
        let prepared = self.service.core.prepare_subject_action(
            &live.anchor,
            SubjectPasskeyAddedResult::OPERATION_KIND,
            StepUpAction::AddPasskey,
            idempotency_key,
            Some(target),
        )?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok((original, None));
        }
        let (pending, _) = started
            .filter(|(_, session)| *session == live.record.verifier)
            .ok_or_else(answer_refused)?;
        let new = site
            .finish_adding(pending, answer)
            .map_err(|_| answer_refused())?;
        let name = name.to_owned();
        self.change_passkey(live, prepared, now, move |service, prepared, anchor| {
            service.subject_add_passkey_operation(prepared, anchor, &new, &name, now)
        })
        .await
    }

    /// Ask for a passkey to be removed: a fresh `remove-passkey` step-up made with a passkey.
    pub async fn request_passkey_removal(
        &mut self,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        passkey: &str,
        now: u64,
    ) -> Result<Changed<SubjectPasskeyRemovalRequestedResult>, ServiceError> {
        let live = self.passkey_session(handle, csrf_token, now).await?;
        let ordinal = parse_passkey_ref(passkey)?;
        let prepared = self.service.core.prepare_subject_action(
            &live.anchor,
            SubjectPasskeyRemovalRequestedResult::OPERATION_KIND,
            StepUpAction::RemovePasskey,
            idempotency_key,
            Some(passkey.to_owned()),
        )?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok((original, None));
        }
        self.change_passkey(live, prepared, now, move |service, prepared, anchor| {
            service.subject_request_passkey_removal_operation(prepared, anchor, ordinal, now)
        })
        .await
    }

    /// Cancel a removal that has not taken effect: a fresh `cancel-passkey-removal` step-up.
    pub async fn cancel_passkey_removal(
        &mut self,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        passkey: &str,
        now: u64,
    ) -> Result<Changed<SubjectPasskeyRemovalCancelledResult>, ServiceError> {
        let live = self.passkey_session(handle, csrf_token, now).await?;
        let ordinal = parse_passkey_ref(passkey)?;
        let prepared = self.service.core.prepare_subject_action(
            &live.anchor,
            SubjectPasskeyRemovalCancelledResult::OPERATION_KIND,
            StepUpAction::CancelPasskeyRemoval,
            idempotency_key,
            Some(passkey.to_owned()),
        )?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok((original, None));
        }
        self.change_passkey(live, prepared, now, move |service, prepared, anchor| {
            service.subject_cancel_passkey_removal_operation(prepared, anchor, ordinal, now)
        })
        .await
    }

    /// Commit one passkey command with the session's step-up, which serves once: the session
    /// holding it ends before the command commits, and a successor without it follows. The
    /// command is rehearsed first (nothing it stages is kept), so a refused one leaves the
    /// session and its step-up as they were.
    async fn change_passkey<Result_: ConsumerOperationResult>(
        &mut self,
        live: LiveSession,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        now: u64,
        command: impl Fn(
            &mut RataHqService,
            PreparedConsumerOperation<SubjectActionCommand>,
            &SubjectSessionAnchor,
        ) -> Result<OperationView<Result_>, ServiceError>,
    ) -> Result<Changed<Result_>, ServiceError> {
        let anchor = live.anchor.clone();
        let rehearsal = prepared.clone();
        let (_, _, pending) = self
            .service
            .stage_command(|service| command(service, rehearsal, &anchor))?;
        if let Some(pending) = &pending {
            self.reject_existing_history_identity(pending).await?;
        }
        self.store
            .revoke_subject_session(
                &self.operator,
                &live.record.verifier,
                "step-up-consumed",
                now,
            )
            .await
            .map_err(store_failure)?;
        let receipt = self
            .run(move |service| command(service, prepared, &anchor))
            .await?;
        let successor = self
            .consume_step_up(&live.record, &live.anchor, now)
            .await?;
        Ok((receipt, successor))
    }
}
