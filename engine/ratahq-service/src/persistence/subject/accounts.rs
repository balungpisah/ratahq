//! One session and the accounts of its person: the list, which account a request is about, and
//! unlinking one.

use ratahq_identity::{MembershipState, SubjectCapability, domain::MembershipId};

use super::*;
use crate::consumer::{
    SubjectAccountUnlinkedResult, SubjectAccountsView, SubjectUnlinkPreview, account_named,
};

/// The account a request is about, and what the session may do there.
pub(super) struct ActingOn {
    pub(super) membership: MembershipId,
    class: SubjectSessionClass,
}

impl ActingOn {
    pub(super) fn require_ordinary(&self) -> Result<(), ServiceError> {
        if self.class == SubjectSessionClass::Ordinary {
            Ok(())
        } else {
            Err(class_insufficient())
        }
    }

    /// An ordinary or a rights session.
    pub(super) fn require_open(&self) -> Result<(), ServiceError> {
        if matches!(
            self.class,
            SubjectSessionClass::Ordinary | SubjectSessionClass::RightsRecovery
        ) {
            Ok(())
        } else {
            Err(class_insufficient())
        }
    }
}

impl<S: Store> ReadAuthority<S> {
    /// The accounts the session may see.
    pub async fn subject_accounts(
        &self,
        handle: &str,
        now: u64,
    ) -> Result<SubjectAccountsView, ServiceError> {
        self.ensure_not_poisoned()?;
        let live = self.live_session(handle, None, now).await?;
        self.core.subject_accounts_view(&self.capability(&live)?)
    }

    /// What unlinking `account` would end, before the person confirms it. Changes nothing.
    pub async fn subject_unlink_preview(
        &self,
        handle: &str,
        account: &str,
        now: u64,
    ) -> Result<SubjectUnlinkPreview, ServiceError> {
        self.ensure_not_poisoned()?;
        let live = self.live_session(handle, None, now).await?;
        let cap = require_claimant(self.core.identity(), &live)?;
        self.core
            .unlink_preview(&cap, account_named(self.core.identity(), &cap, account)?)
    }

    fn capability(&self, live: &LiveSession) -> Result<SubjectCapability, ServiceError> {
        self.core
            .identity()
            .capability_from_anchor(&live.anchor)
            .map_err(|_| subject_refused())
    }

    /// The account with the handle `named`, or without one the account the session signed in to.
    pub(super) fn account_of(
        &self,
        live: &LiveSession,
        named: Option<&str>,
    ) -> Result<ActingOn, ServiceError> {
        let own = ActingOn {
            membership: live.anchor.membership.clone(),
            class: live.anchor.class,
        };
        let Some(named) = named else {
            return Ok(own);
        };
        let identity = self.core.identity();
        let account = account_named(identity, &self.capability(live)?, named)?;
        if account.membership_id == own.membership {
            return Ok(own);
        }
        Ok(ActingOn {
            membership: account.membership_id.clone(),
            // As a sign-in at that account would have it.
            class: match account.state {
                MembershipState::Leaving => SubjectSessionClass::Departure,
                MembershipState::Suspended => SubjectSessionClass::RightsRecovery,
                _ => SubjectSessionClass::Ordinary,
            },
        })
    }

    /// The account that a passkey confirmation of `action` names, if it is another one than the
    /// session's own.
    pub(super) fn account_to_confirm(
        &self,
        live: &LiveSession,
        action: StepUpAction,
        named: Option<&str>,
    ) -> Result<Option<MembershipId>, ServiceError> {
        let malformed = |detail: &str| {
            Err(ServiceError::ConsumerRefused {
                code: "malformed-request",
                detail: detail.to_owned(),
            })
        };
        let about_one = matches!(
            action,
            StepUpAction::UnlinkAccount | StepUpAction::OpenAccount
        );
        let Some(named) = named else {
            return if about_one {
                malformed("this action names the account it is about")
            } else {
                Ok(None)
            };
        };
        if !about_one && !matches!(action, StepUpAction::Leave | StepUpAction::CreateGrant) {
            return malformed("this action is not about one account");
        }
        let cap = self.capability(live)?;
        let account = account_named(self.core.identity(), &cap, named)?;
        if action == StepUpAction::UnlinkAccount {
            self.core.unlink_preview(&cap, account)?;
        }
        Ok(
            (account.membership_id != live.anchor.membership)
                .then(|| account.membership_id.clone()),
        )
    }
}

impl<S: Store> PersistedService<S> {
    /// The checked decisions for a leave of RataHQ. An account elsewhere has none to make.
    pub(super) fn linked_choices(
        &self,
        cap: &SubjectCapability,
        decisions: &[LinkedAccountDecision],
    ) -> Result<LinkedAccountChoices, ServiceError> {
        let identity = self.service.identity();
        let from_ratahq = cap
            .membership()
            .and_then(|own| identity.membership(own))
            .is_some_and(|own| identity.is_ratahq_account(own));
        if from_ratahq {
            self.service.core.linked_account_choices(cap, decisions)
        } else if decisions.is_empty() {
            Ok(LinkedAccountChoices::new())
        } else {
            Err(class_insufficient())
        }
    }

    /// List what became of linked accounts: whichever of a leave and an unlink each one has.
    pub(super) async fn list_decided(&self, accounts: &[MembershipId]) -> Result<(), ServiceError> {
        for account in accounts {
            let unlinked = self
                .service
                .identity()
                .membership(account)
                .is_some_and(ratahq_identity::MembershipRecord::unlinked_by_person);
            if unlinked {
                self.list_link(account).await?;
            } else {
                self.list_departure(account).await?;
            }
        }
        Ok(())
    }

    /// Leave one linked account from the RataHQ session (fresh `Leave` step-up made with a
    /// passkey that names it, CSRF). The session goes on, without the step-up.
    pub async fn subject_leave_account(
        &mut self,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        account: &str,
        now: u64,
    ) -> Result<
        (
            OperationView<SubjectLeftResult>,
            Option<IssuedSubjectSession>,
        ),
        ServiceError,
    > {
        let live = self.command_session(handle, csrf_token, now).await?;
        if let Some(original) = self.receipt(&live, account, idempotency_key, now).await? {
            return Ok((original, None));
        }
        let account = self.linked_account(&live, account)?;
        let prepared = self.service.core.prepare_subject_membership_action(
            &account.membership,
            SubjectLeftResult::OPERATION_KIND,
            StepUpAction::Leave.as_token(),
            idempotency_key,
            None,
        )?;
        account.require_ordinary()?;
        self.require_confirmed(&live, &account.membership, StepUpAction::Leave, now)?;
        let answer = self
            .run_with_step_up(&live.record, &live.anchor, now, |service| {
                service.subject_leave_account_operation(
                    prepared.clone(),
                    &live.anchor,
                    &account.membership,
                    now,
                )
            })
            .await?;
        self.list_departure(&account.membership).await?;
        Ok(answer)
    }

    /// Finish the leave of one linked account from the RataHQ session, confirmed as the leave.
    pub async fn subject_close_account_departure(
        &mut self,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        account: &str,
        now: u64,
    ) -> Result<
        (
            OperationView<SubjectDepartureClosedResult>,
            Option<IssuedSubjectSession>,
        ),
        ServiceError,
    > {
        let live = self.command_session(handle, csrf_token, now).await?;
        if let Some(original) = self.receipt(&live, account, idempotency_key, now).await? {
            return Ok((original, None));
        }
        let account = self.linked_account(&live, account)?;
        if account.class != SubjectSessionClass::Departure {
            return Err(class_insufficient());
        }
        let prepared = self.service.core.prepare_subject_membership_action(
            &account.membership,
            SubjectDepartureClosedResult::OPERATION_KIND,
            StepUpAction::Leave.as_token(),
            idempotency_key,
            None,
        )?;
        self.require_confirmed(&live, &account.membership, StepUpAction::Leave, now)?;
        let answer = self
            .run_with_step_up(&live.record, &live.anchor, now, |service| {
                service.subject_close_departure_operation(
                    prepared.clone(),
                    &live.anchor,
                    &account.membership,
                    LinkedAccountChoices::new(),
                    now,
                )
            })
            .await?;
        self.list_departure(&account.membership).await?;
        Ok(answer)
    }

    /// Unlink one account (RataHQ session, fresh `unlink-account` step-up made with a passkey
    /// that names it, CSRF). `consequence` is the one of [`SubjectUnlinkPreview`]; if anything in
    /// the preview changed since, the unlink is refused.
    pub async fn subject_unlink_account(
        &mut self,
        handle: &str,
        csrf_token: &str,
        idempotency_key: &str,
        account: &str,
        consequence: &str,
        now: u64,
    ) -> Result<
        (
            OperationView<SubjectAccountUnlinkedResult>,
            Option<IssuedSubjectSession>,
        ),
        ServiceError,
    > {
        self.ensure_command_ready()?;
        let live = self
            .read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await?;
        let cap = require_claimant(self.service.identity(), &live)?;
        // In the history of RataHQ's own application, as the link.
        let prepared = self.service.core.prepare_subject_membership_action(
            &live.anchor.membership,
            SubjectAccountUnlinkedResult::OPERATION_KIND,
            StepUpAction::UnlinkAccount.as_token(),
            idempotency_key,
            Some(format!("{account}.{consequence}")),
        )?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok((original, None));
        }
        let target = account_named(self.service.identity(), &cap, account)?;
        let preview = self.service.core.unlink_preview(&cap, target)?;
        let target = target.membership_id.clone();
        self.require_confirmed(&live, &target, StepUpAction::UnlinkAccount, now)?;
        if preview.consequence != consequence {
            return Err(confirmation_required());
        }
        let answer = self
            .run_with_step_up(&live.record, &live.anchor, now, |service| {
                service.subject_unlink_account_operation(
                    prepared.clone(),
                    &live.anchor,
                    &target,
                    now,
                )
            })
            .await?;
        self.list_link(&target).await?;
        Ok(answer)
    }

    async fn command_session(
        &mut self,
        handle: &str,
        csrf_token: &str,
        now: u64,
    ) -> Result<LiveSession, ServiceError> {
        self.ensure_command_ready()?;
        self.read_authority()
            .live_session(handle, Some(csrf_token), now)
            .await
    }

    /// The first answer to a request that comes again. The leave it was about may be over by now,
    /// so this finds closed accounts of the person too.
    async fn receipt<R: ConsumerOperationResult>(
        &mut self,
        live: &LiveSession,
        account: &str,
        idempotency_key: &str,
        now: u64,
    ) -> Result<Option<OperationView<R>>, ServiceError> {
        let cap = self.read_authority().capability(live)?;
        let identity = self.service.identity();
        if !identity.is_ratahq_core_session(&cap) {
            return Ok(None);
        }
        let Some(account) = identity
            .memberships_of_person(cap.subject())
            .find(|held| held.handle.as_str() == account)
            .map(|held| held.membership_id.clone())
            .filter(|id| id != &live.anchor.membership)
        else {
            return Ok(None);
        };
        let prepared = self.service.core.prepare_subject_membership_action(
            &account,
            R::OPERATION_KIND,
            StepUpAction::Leave.as_token(),
            idempotency_key,
            None,
        )?;
        self.existing_consumer_operation(&prepared, now).await
    }

    /// The other account of the session's person that a request names.
    fn linked_account(&self, live: &LiveSession, account: &str) -> Result<ActingOn, ServiceError> {
        let account = self.read_authority().account_of(live, Some(account))?;
        if account.membership == live.anchor.membership {
            return Err(class_insufficient());
        }
        Ok(account)
    }

    fn require_confirmed(
        &self,
        live: &LiveSession,
        account: &MembershipId,
        action: StepUpAction,
        now: u64,
    ) -> Result<(), ServiceError> {
        self.service
            .identity()
            .stepped_up_capability_for_account(&live.anchor, account, action, now)
            .map(drop)
            .map_err(subject_action_refusal)
    }
}
