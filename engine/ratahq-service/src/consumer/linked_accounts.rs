//! The accounts of one person as their RataHQ sign-in sees them: the list, what an unlink ends,
//! the unlink itself, and leaving RataHQ with a decision for each linked account.
//!
//! An account is named by its membership handle. A session that has no such account gets the same
//! answer whether or not another person has one.

use std::collections::{BTreeMap, BTreeSet};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ratahq_engine::SubjectId;
use ratahq_identity::{
    IdentityError, IdentityRegister, LinkedAccountChoice, MembershipRecord, MembershipState,
    StepUpAction, SubjectCapability, SubjectSessionAnchor, UnlinkRefusal, domain::MembershipId,
    register::DepartureId,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{
    AffectedHistoryScope, ConsumerOperationResult, OperationHistoryDescriptor, OperationView,
    PreparedConsumerOperation, SubjectActionCommand, SubjectDepartureClosedResult,
    SubjectLeftResult, grants::OwnerPresentationGrantTerms, history::build_operation_history_event,
    operation::store_view, subject_action_refusal, subject_refused,
};
use crate::{
    error::ServiceError,
    service::{RataHqService, ReadCore},
};

/// The accounts a session may see. From a RataHQ sign-in they are all open accounts of the
/// person, from any other one only the account it signed in to.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectAccountsView {
    pub accounts: Vec<SubjectAccount>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectAccount {
    pub application: String,
    pub membership_handle: String,
    pub state: String,
    /// Whether this session signed in to it.
    pub current_session: bool,
    /// The person opens it from RataHQ only, because they linked it.
    pub linked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_since_unix_seconds: Option<u64>,
    /// Every permission on the account that a read can use. One whose period is over still lets
    /// the records of that period be read.
    pub permissions: Vec<OwnerPresentationGrantTerms>,
    /// The permissions on the person's other accounts that name this application. They end when
    /// the person leaves or unlinks this linked account.
    pub permissions_elsewhere: Vec<EndingPermission>,
}

/// One permission that ends with an account or its link, and the account it is on.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EndingPermission {
    pub application: String,
    pub membership_handle: String,
    pub permission: OwnerPresentationGrantTerms,
}

impl EndingPermission {
    fn on(account: &MembershipRecord, permission: OwnerPresentationGrantTerms) -> Self {
        Self {
            application: account.application.to_string(),
            membership_handle: account.handle.as_str().to_owned(),
            permission,
        }
    }
}

/// What unlinking one account does.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectUnlinkPreview {
    pub application: String,
    pub membership_handle: String,
    /// The application's own sign-in opens the account again. Without that the person comes back
    /// to it only through the application.
    pub application_sign_in_opens: bool,
    /// On this account, and on others that name this application.
    pub permissions_end: Vec<EndingPermission>,
    /// The unlink must repeat this value. It changes with everything above.
    pub consequence: String,
}

/// What becomes of one linked account when its person leaves RataHQ.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LinkedAccountDecision {
    pub membership_handle: String,
    pub decision: LinkedAccountChoice,
    /// For an unlink: [`SubjectUnlinkPreview::consequence`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consequence: Option<String>,
}

/// The decisions of one leave, checked and ready to be carried out.
pub(crate) type LinkedAccountChoices = BTreeMap<MembershipId, (LinkedAccountChoice, DepartureId)>;

/// The durable result of an unlink. It is in the history of RataHQ's own application, as the link
/// is; the product sees that its account is unclaimed.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectAccountUnlinkedResult {
    pub operation_id: String,
    pub application: String,
    pub membership_handle: String,
    pub state: String,
}

impl ConsumerOperationResult for SubjectAccountUnlinkedResult {
    const OPERATION_KIND: &'static str = "subject-account-unlink";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::LifecycleChanged,
            target_id: Some(self.membership_handle.clone()),
            target_secondary_id: None,
            state: "unclaimed",
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

/// No account of the session's person has that handle.
pub(crate) fn account_not_found() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "not-found",
        detail: "you have no such account".to_owned(),
    }
}

/// The accounts among `choices` that are left and not unlinked.
pub(crate) fn left_with(choices: &LinkedAccountChoices) -> Vec<MembershipId> {
    choices
        .iter()
        .filter(|(_, (choice, _))| *choice == LinkedAccountChoice::Leave)
        .map(|(id, _)| id.clone())
        .collect()
}

pub(crate) fn linked_accounts_undecided() -> ServiceError {
    undecided("decide first what happens to each linked account. Nothing was changed".to_owned())
}

fn undecided(detail: String) -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "subject-linked-accounts-undecided",
        detail,
    }
}

/// A decision names what is no longer there, or no longer as it was shown.
fn changed_since(account: &str) -> ServiceError {
    undecided(format!(
        "the account {account} changed since you decided about it; look at it again. Nothing was \
         changed"
    ))
}

fn unlink_refusal(refusal: UnlinkRefusal, application: &str) -> ServiceError {
    let why = match refusal {
        UnlinkRefusal::NotLinked => "you did not link it",
        UnlinkRefusal::Merged => {
            "RataHQ put it together with another one, and that still stands. You can leave the \
             account instead"
        }
        UnlinkRefusal::Held => {
            "a leave, a recovery, a return or a check of your account is still open"
        }
    };
    ServiceError::ConsumerRefused {
        code: "subject-unlink-refused",
        detail: format!(
            "your account at {application} cannot be unlinked now: {why}. Nothing was changed"
        ),
    }
}

/// As [`subject_action_refusal`], with the application of the account that is not unlinked.
fn refused_for(error: IdentityError, application: &str) -> ServiceError {
    match error {
        IdentityError::UnlinkRefused { refusal } => unlink_refusal(refusal, application),
        error => subject_action_refusal(error),
    }
}

/// The open account that `cap` may see and that has this handle.
pub(crate) fn account_named<'a>(
    identity: &'a IdentityRegister,
    cap: &SubjectCapability,
    handle: &str,
) -> Result<&'a MembershipRecord, ServiceError> {
    identity
        .subject_accounts(cap)
        .map_err(|_| subject_refused())?
        .into_iter()
        .find(|account| account.handle.as_str() == handle)
        .ok_or_else(account_not_found)
}

impl ReadCore {
    pub(crate) fn subject_accounts_view(
        &self,
        cap: &SubjectCapability,
    ) -> Result<SubjectAccountsView, ServiceError> {
        let identity = self.identity();
        let accounts = identity
            .listed_accounts(cap)
            .map_err(|_| subject_refused())?
            .into_iter()
            .map(|account| {
                let linked = identity.is_linked_account(account);
                SubjectAccount {
                    application: account.application.to_string(),
                    membership_handle: account.handle.as_str().to_owned(),
                    state: account.state.as_token().to_owned(),
                    current_session: cap.membership() == Some(&account.membership_id),
                    linked,
                    linked_since_unix_seconds: account
                        .claimed
                        .as_ref()
                        .filter(|_| linked)
                        .map(|claim| claim.claimed_at),
                    permissions: self.permissions_in_effect(account).collect(),
                    permissions_elsewhere: if linked {
                        self.permissions_elsewhere(account)
                    } else {
                        Vec::new()
                    },
                }
            })
            .collect();
        Ok(SubjectAccountsView { accounts })
    }

    /// The permissions on the person's other accounts that end with `account`.
    fn permissions_elsewhere(&self, account: &MembershipRecord) -> Vec<EndingPermission> {
        let identity = self.identity();
        self.accounts_naming(&account.subject, &account.membership_id)
            .iter()
            .filter_map(|id| identity.membership(id))
            .flat_map(|other| {
                self.permissions_in_effect(other)
                    .filter(|permission| permission.recipient == account.application.as_str())
                    .map(|permission| EndingPermission::on(other, permission))
            })
            .collect()
    }

    /// The permissions on `account` that a read would accept now.
    fn permissions_in_effect<'a>(
        &'a self,
        account: &'a MembershipRecord,
    ) -> impl Iterator<Item = OwnerPresentationGrantTerms> + 'a {
        self.owner_grants()
            .membership_grants(
                account.tenant.as_str(),
                account.application.as_str(),
                account.handle.as_str(),
            )
            .filter(|grant| {
                grant.identity.membership_epoch == account.membership_epoch
                    && grant.identity.binding_epoch == account.binding_epoch
            })
            .map(OwnerPresentationGrantTerms::of)
    }

    /// The other open accounts of `person` whose permissions for the application of `account` end
    /// with it. None while the person has another account there that they are not leaving.
    pub(crate) fn accounts_naming(
        &self,
        person: &SubjectId,
        account: &MembershipId,
    ) -> Vec<MembershipId> {
        let identity = self.identity();
        let Some(application) = identity.membership(account).map(|held| &held.application) else {
            return Vec::new();
        };
        let others: Vec<_> = identity
            .memberships_of_person(person)
            .filter(|held| &held.membership_id != account && !held.state.is_terminal())
            .collect();
        if others
            .iter()
            .any(|held| &held.application == application && held.state != MembershipState::Leaving)
        {
            return Vec::new();
        }
        others
            .into_iter()
            .map(|held| held.membership_id.clone())
            .collect()
    }

    /// What unlinking `account` would do now, or why it cannot be unlinked.
    pub(crate) fn unlink_preview(
        &self,
        cap: &SubjectCapability,
        account: &MembershipRecord,
    ) -> Result<SubjectUnlinkPreview, ServiceError> {
        let identity = self.identity();
        let application = account.application.to_string();
        identity
            .unlinkable_account(cap, &account.membership_id)
            .map_err(|error| refused_for(error, &application))?;
        let mut permissions_end: Vec<_> = self
            .permissions_in_effect(account)
            .map(|permission| EndingPermission::on(account, permission))
            .collect();
        permissions_end.extend(self.permissions_elsewhere(account));
        let mut preview = SubjectUnlinkPreview {
            application,
            membership_handle: account.handle.as_str().to_owned(),
            application_sign_in_opens: identity.sign_in_opens_again(account),
            permissions_end,
            consequence: String::new(),
        };
        // With the number of this link: a later one is another decision.
        let shown = serde_json::to_vec(&(&preview, account.link_turn())).map_err(|error| {
            ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            }
        })?;
        preview.consequence = URL_SAFE_NO_PAD.encode(Sha256::digest(shown));
        Ok(preview)
    }

    /// The decisions of a leave of RataHQ, checked against the accounts there are now. A refusal
    /// names the account that is missing or has changed.
    pub(crate) fn linked_account_choices(
        &self,
        cap: &SubjectCapability,
        decisions: &[LinkedAccountDecision],
    ) -> Result<LinkedAccountChoices, ServiceError> {
        let identity = self.identity();
        let open: BTreeMap<_, _> = identity
            .accounts_to_decide(cap.subject())
            .into_iter()
            .map(|account| (account.handle.as_str(), account))
            .collect();
        let mut named = BTreeSet::new();
        let mut choices = BTreeMap::new();
        for decision in decisions {
            let named_as = decision.membership_handle.as_bytes();
            if named_as.len() != 32
                || !named_as
                    .iter()
                    .all(|at| matches!(at, b'0'..=b'9' | b'a'..=b'f'))
            {
                return Err(ServiceError::ConsumerRefused {
                    code: "malformed-request",
                    detail: "a membership handle is 32 lower-case hexadecimal characters"
                        .to_owned(),
                });
            }
            let Some(account) = open.get(decision.membership_handle.as_str()) else {
                return Err(changed_since(&decision.membership_handle));
            };
            if !named.insert(decision.membership_handle.as_str()) {
                return Err(undecided(format!(
                    "the account {} is named twice. Nothing was changed",
                    decision.membership_handle
                )));
            }
            if decision.decision == LinkedAccountChoice::Unlink
                && decision.consequence.as_deref()
                    != Some(self.unlink_preview(cap, account)?.consequence.as_str())
            {
                return Err(changed_since(&format!("at {}", account.application)));
            }
            choices.insert(
                account.membership_id.clone(),
                (decision.decision, DepartureId::fresh()?),
            );
        }
        let missing: Vec<_> = open
            .values()
            .filter(|account| !named.contains(account.handle.as_str()))
            .map(|account| format!("{} ({})", account.application, account.handle.as_str()))
            .collect();
        if missing.is_empty() {
            Ok(choices)
        } else {
            Err(undecided(format!(
                "decide first what happens to your linked account at {}. Nothing was changed",
                missing.join(", ")
            )))
        }
    }
}

impl RataHqService {
    /// Unlink one account as its person confirmed it, with everything the preview says.
    pub(crate) fn subject_unlink_account_operation(
        &mut self,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        anchor: &SubjectSessionAnchor,
        account: &MembershipId,
        now: u64,
    ) -> Result<OperationView<SubjectAccountUnlinkedResult>, ServiceError> {
        let PreparedConsumerOperation { intent, .. } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let cap = self
            .identity()
            .stepped_up_capability_from_anchor(anchor, StepUpAction::UnlinkAccount, now)
            .map_err(subject_action_refusal)?;
        let unlinked = self
            .identity_register()
            .unlink_account(&cap, account, now)
            .map_err(subject_action_refusal)?;
        self.end_unlinked_permissions(account, cap.subject())?;
        let result = SubjectAccountUnlinkedResult {
            operation_id: intent.operation_id.clone(),
            application: unlinked.application.to_string(),
            membership_handle: unlinked.handle.as_str().to_owned(),
            state: "unclaimed".to_owned(),
        };
        store_view(self, intent, now, now, result)
    }

    /// Carry out the decisions together with the leave of RataHQ, or, where the person had left
    /// already, before the end of it.
    pub(crate) fn leave_with_choices(
        &mut self,
        cap: &SubjectCapability,
        choices: LinkedAccountChoices,
        now: u64,
    ) -> Result<(), ServiceError> {
        let unlinked: Vec<_> = choices
            .iter()
            .filter(|(_, (choice, _))| *choice == LinkedAccountChoice::Unlink)
            .map(|(id, _)| id.clone())
            .collect();
        let left = left_with(&choices);
        self.identity_register()
            .leave_ratahq(cap, choices, DepartureId::fresh()?, now)
            .map_err(subject_action_refusal)?;
        for account in &unlinked {
            self.end_unlinked_permissions(account, cap.subject())?;
        }
        for account in &left {
            self.note_subject_leave(account)?;
            self.end_permissions_elsewhere(account, cap.subject())?;
        }
        Ok(())
    }

    /// Tell each product, in its own history, that its account was left or that the leave ended.
    /// The caller has recorded the operation of the RataHQ account.
    pub(crate) fn note_linked_accounts(
        &mut self,
        accounts: &[MembershipId],
        kind: &'static str,
        now: u64,
    ) -> Result<(), ServiceError> {
        for account in accounts {
            let membership = self
                .identity()
                .membership(account)
                .ok_or_else(subject_refused)?;
            let leave = membership
                .departure_id()
                .ok_or_else(subject_refused)?
                .to_owned();
            let state = membership.state.as_token().to_owned();
            let prepared = self.core.prepare_subject_membership_action(
                account,
                kind,
                StepUpAction::Leave.as_token(),
                &leave,
                None,
            )?;
            let operation_id = prepared.intent.operation_id.clone();
            let (application, membership_handle) = (
                prepared.command.application.clone(),
                prepared.command.membership_handle.clone(),
            );
            let descriptor = if kind == SubjectLeftResult::OPERATION_KIND {
                SubjectLeftResult {
                    operation_id: operation_id.clone(),
                    application,
                    membership_handle,
                    state,
                }
                .history_descriptor()
            } else {
                SubjectDepartureClosedResult {
                    operation_id: operation_id.clone(),
                    application,
                    membership_handle,
                    state,
                }
                .history_descriptor()
            };
            let mut event = build_operation_history_event(
                self,
                &operation_id,
                &prepared.intent.key,
                descriptor,
                now,
                None,
            );
            event.operation_id = None;
            if let Some(history) = self.pending_history() {
                history.events.push(event);
            }
        }
        Ok(())
    }
}
