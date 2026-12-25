//! The passkeys of a person's RataHQ account: what the page sees, and the three commands that
//! change them. A passkey is named `passkey-<n>` by its number in the account; its credential id
//! and public key stay in the identity register.

use ratahq_identity::{
    BindingId, NEW_PASSKEY_WAIT_SECONDS, PasskeyRecord, PasskeyRefusal, PasskeySplitNotice,
    StepUpAction, SubjectCapability, SubjectSessionAnchor,
};
use ratahq_passkey::NewPasskey;
use serde::{Deserialize, Serialize};

use super::{
    AffectedHistoryScope, ConsumerOperationResult, OperationHistoryDescriptor, OperationView,
    PreparedConsumerOperation, SubjectActionCommand, operation::store_view, subject_action_refusal,
    subject_refused,
};
use crate::{error::ServiceError, service::RataHqService};

pub(crate) fn passkey_refused(detail: impl Into<String>) -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "passkey-refused",
        detail: detail.into(),
    }
}

pub(crate) fn passkey_refusal(refusal: PasskeyRefusal) -> ServiceError {
    match refusal {
        PasskeyRefusal::NotFound => ServiceError::ConsumerRefused {
            code: "not-found",
            detail: refusal.to_string(),
        },
        other => passkey_refused(other.to_string()),
    }
}

fn passkey_ref(ordinal: u64) -> String {
    format!("passkey-{ordinal}")
}

pub(crate) fn parse_passkey_ref(presented: &str) -> Result<u64, ServiceError> {
    presented
        .strip_prefix("passkey-")
        .and_then(|digits| digits.parse().ok())
        .filter(|ordinal| passkey_ref(*ordinal) == presented)
        .ok_or_else(|| passkey_refusal(PasskeyRefusal::NotFound))
}

/// One passkey as its owner sees it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectPasskeyView {
    pub passkey: String,
    pub name: String,
    pub added_at_unix_seconds: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used_at_unix_seconds: Option<u64>,
    /// Whether the person's passkey provider copies it between their devices.
    pub synced: bool,
    /// From when it may ask for a removal or cancel one.
    pub manages_from_unix_seconds: u64,
    /// When a requested removal was first requested.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removal_requested_at_unix_seconds: Option<u64>,
    /// When a requested removal takes effect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removal_effective_at_unix_seconds: Option<u64>,
    /// Present while a removal is pending: whether this sign-in has already requested it
    /// (`true` or `false` only; never names who asked).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removal_requested_by_this_sign_in: Option<bool>,
    /// True while this key's removal is held back because every other usable passkey is also being
    /// removed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removal_held_back: bool,
    /// Present after a split changed this key's state (`restored`, `removal-dropped`, or
    /// `removal-reinstated`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split_notice: Option<PasskeySplitNotice>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectPasskeysView {
    /// A fresh RataHQ sign-in may confirm one replacement after completed recovery.
    pub replacement_after_recovery: bool,
    pub passkeys: Vec<SubjectPasskeyView>,
}

impl SubjectPasskeysView {
    pub(crate) fn new(
        passkeys: Vec<(u64, &PasskeyRecord)>,
        replacement_after_recovery: bool,
        current_binding: Option<&BindingId>,
    ) -> Self {
        Self {
            replacement_after_recovery,
            passkeys: passkeys
                .into_iter()
                .map(|(ordinal, passkey)| SubjectPasskeyView {
                    passkey: passkey_ref(ordinal),
                    name: passkey.name.clone(),
                    added_at_unix_seconds: passkey.added_at,
                    last_used_at_unix_seconds: passkey.last_used_at,
                    synced: passkey.key.is_synced(),
                    manages_from_unix_seconds: passkey
                        .added_at
                        .saturating_add(NEW_PASSKEY_WAIT_SECONDS),
                    removal_requested_at_unix_seconds: passkey
                        .removal
                        .map(|removal| removal.requested_at),
                    removal_effective_at_unix_seconds: passkey
                        .removal
                        .map(|removal| removal.effective_at),
                    removal_requested_by_this_sign_in: passkey
                        .removal_requested_by(current_binding),
                    removal_held_back: passkey.removal_held_back,
                    split_notice: passkey.split_notice,
                })
                .collect(),
        }
    }
}

macro_rules! passkey_result {
    ($name:ident, $kind:literal, $history:ident, $state:literal) => {
        /// The durable, tenant-visible result of one passkey command: membership handle and
        /// passkey number only.
        #[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            pub operation_id: String,
            pub application: String,
            pub membership_handle: String,
            pub passkey: String,
            pub state: String,
            /// Only for a requested removal: since when the removal has been waiting.
            #[serde(default, skip_serializing_if = "Option::is_none")]
            pub removal_requested_at_unix_seconds: Option<u64>,
            /// Only for a requested removal.
            #[serde(default, skip_serializing_if = "Option::is_none")]
            pub removal_effective_at_unix_seconds: Option<u64>,
        }

        impl $name {
            pub(crate) const STATE: &'static str = $state;
        }

        impl ConsumerOperationResult for $name {
            const OPERATION_KIND: &'static str = $kind;

            fn history_descriptor(&self) -> OperationHistoryDescriptor {
                OperationHistoryDescriptor {
                    kind: ratahq_store::BusinessEventKind::$history,
                    target_id: Some(self.membership_handle.clone()),
                    target_secondary_id: None,
                    state: Self::STATE,
                    epoch: None,
                    affected_scope: AffectedHistoryScope::CallerWorkload,
                }
            }
        }
    };
}

passkey_result!(
    SubjectPasskeyAddedResult,
    "subject-passkey-add",
    SubjectPasskeyAdded,
    "added"
);
passkey_result!(
    SubjectPasskeyRemovalRequestedResult,
    "subject-passkey-removal-request",
    SubjectPasskeyRemovalRequested,
    "removal-requested"
);
passkey_result!(
    SubjectPasskeyRemovalCancelledResult,
    "subject-passkey-removal-cancel",
    SubjectPasskeyRemovalCancelled,
    "removal-cancelled"
);

impl RataHqService {
    fn passkey_capability(
        &mut self,
        anchor: &SubjectSessionAnchor,
        action: StepUpAction,
        now: u64,
    ) -> Result<SubjectCapability, ServiceError> {
        self.client_authority_mut().observe_service_time(now)?;
        self.identity()
            .stepped_up_capability_from_anchor(anchor, action, now)
            .map_err(subject_action_refusal)
    }

    fn passkey_membership(
        &self,
        anchor: &SubjectSessionAnchor,
    ) -> Result<(String, String), ServiceError> {
        self.identity()
            .membership(&anchor.membership)
            .map(|membership| {
                (
                    membership.application.to_string(),
                    membership.handle.as_str().to_owned(),
                )
            })
            .ok_or_else(subject_refused)
    }

    pub(crate) fn subject_add_passkey_operation(
        &mut self,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        anchor: &SubjectSessionAnchor,
        new: &NewPasskey,
        name: &str,
        now: u64,
    ) -> Result<OperationView<SubjectPasskeyAddedResult>, ServiceError> {
        let intent = prepared.intent;
        let cap = self.passkey_capability(anchor, StepUpAction::AddPasskey, now)?;
        let ordinal = self
            .identity_register()
            .add_passkey(&cap, new, name, now)
            .map_err(subject_action_refusal)?;
        let (application, membership_handle) = self.passkey_membership(anchor)?;
        let result = SubjectPasskeyAddedResult {
            operation_id: intent.operation_id.clone(),
            application,
            membership_handle,
            passkey: passkey_ref(ordinal),
            state: SubjectPasskeyAddedResult::STATE.to_owned(),
            removal_requested_at_unix_seconds: None,
            removal_effective_at_unix_seconds: None,
        };
        store_view(self, intent, now, now, result)
    }

    pub(crate) fn subject_request_passkey_removal_operation(
        &mut self,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        anchor: &SubjectSessionAnchor,
        ordinal: u64,
        now: u64,
    ) -> Result<OperationView<SubjectPasskeyRemovalRequestedResult>, ServiceError> {
        let intent = prepared.intent;
        let cap = self.passkey_capability(anchor, StepUpAction::RemovePasskey, now)?;
        let removal = self
            .identity_register()
            .request_passkey_removal(&cap, ordinal, now)
            .map_err(subject_action_refusal)?;
        let (application, membership_handle) = self.passkey_membership(anchor)?;
        let result = SubjectPasskeyRemovalRequestedResult {
            operation_id: intent.operation_id.clone(),
            application,
            membership_handle,
            passkey: passkey_ref(ordinal),
            state: SubjectPasskeyRemovalRequestedResult::STATE.to_owned(),
            removal_requested_at_unix_seconds: Some(removal.requested_at),
            removal_effective_at_unix_seconds: Some(removal.effective_at),
        };
        store_view(self, intent, now, now, result)
    }

    pub(crate) fn subject_cancel_passkey_removal_operation(
        &mut self,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        anchor: &SubjectSessionAnchor,
        ordinal: u64,
        now: u64,
    ) -> Result<OperationView<SubjectPasskeyRemovalCancelledResult>, ServiceError> {
        let intent = prepared.intent;
        let cap = self.passkey_capability(anchor, StepUpAction::CancelPasskeyRemoval, now)?;
        self.identity_register()
            .cancel_passkey_removal(&cap, ordinal, now)
            .map_err(subject_action_refusal)?;
        let (application, membership_handle) = self.passkey_membership(anchor)?;
        let result = SubjectPasskeyRemovalCancelledResult {
            operation_id: intent.operation_id.clone(),
            application,
            membership_handle,
            passkey: passkey_ref(ordinal),
            state: SubjectPasskeyRemovalCancelledResult::STATE.to_owned(),
            removal_requested_at_unix_seconds: None,
            removal_effective_at_unix_seconds: None,
        };
        store_view(self, intent, now, now, result)
    }
}
