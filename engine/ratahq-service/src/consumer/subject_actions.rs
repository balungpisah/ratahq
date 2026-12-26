//! The person's own actions and self-view (`docs/plans/end-person-authentication.md` §4–§5
//! and "Self-view", P3).
//!
//! Leave, close-departure, link and unlink run as consumer operations of the synthetic
//! [`SUBJECT_ACTOR_CLIENT_ID`] workload of the membership's own application and tenant, so
//! each writes one tenant business-history event addressed by membership handle only. The
//! durable idempotency key is derived from the membership and the presented key, so two
//! people can never replay or conflict with each other's operations. The capability for every
//! action is re-derived inside the mutation from the session's anchor, with the step-up for
//! exactly that action checked fresh at `now`.
//!
//! The self-view reads only the session's own person's memberships and claims, and records
//! nothing: reads are not business events.

use std::collections::BTreeMap;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ratahq_identity::{
    IdentityError, LoginExpectation, MembershipRecord, MembershipState, STEP_UP_MAX_AGE_SECONDS,
    StepUpAction, SubjectSessionAnchor, domain::MembershipId,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{
    AffectedHistoryScope, ConsumerOperationResult, OperationHistoryDescriptor, OperationView,
    PreparedConsumerOperation, SUBJECT_ACTOR_CLIENT_ID,
    claims::{
        ContributionClaimState, ContributionClaimType, ContributionPurpose, contribution_scope_key,
        decode_contribution_claim,
    },
    operation::{ConsumerOperationIntent, check_command, fingerprint, store_view},
    subject_invitations::{parse_route_coordinates, subject_refused},
};
use crate::{
    client_auth::AuthorizedWorkload,
    error::ServiceError,
    service::{RataHqService, ReadCore},
};

/// Claims listed per membership in one self-view read.
pub const SELF_VIEW_CLAIM_LIMIT: u16 = 200;

pub(crate) fn step_up_required() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "subject-step-up-required",
        detail: "this action needs a fresh step-up for exactly this action".to_owned(),
    }
}

pub(crate) fn class_insufficient() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "subject-session-class-insufficient",
        detail: "this session class does not permit this action".to_owned(),
    }
}

/// The sign-in counts for its own membership only, and the action concerns the whole person.
fn other_accounts() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "subject-session-class-insufficient",
        detail: "this sign-in is for one of your accounts; sign in to RataHQ itself for what \
                 concerns all of them"
            .to_owned(),
    }
}

pub(crate) fn recovery_codes_required() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "subject-recovery-codes-required",
        detail: "save recovery codes for your RataHQ account first".to_owned(),
    }
}

fn account_already_held(application: &str) -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "subject-account-already-held",
        detail: format!(
            "you already have an account at {application}, and a person has one there; nothing \
             was changed"
        ),
    }
}

/// The person linked the account, so its application no longer speaks for their permission.
pub(crate) fn permission_needs_person() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "owner-presentation-needs-person",
        detail: "the account is linked: only its person can permit this, from RataHQ".to_owned(),
    }
}

pub(crate) fn confirmation_required() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "subject-confirmation-required",
        detail: "acknowledge the action's current consequence to proceed".to_owned(),
    }
}

pub(crate) fn binding_not_found() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "not-found",
        detail: "no such sign-in method in this session".to_owned(),
    }
}

/// Identity refusals of subject actions: a missing or stale step-up keeps its own code;
/// anything that means the session no longer matches identity state collapses into the
/// non-enumerating `invalid-token`.
pub(crate) fn subject_action_refusal(error: IdentityError) -> ServiceError {
    match error {
        IdentityError::SubjectStepUpRequired { .. } => step_up_required(),
        IdentityError::PasskeyRefused { refusal } => {
            super::subject_passkeys::passkey_refusal(refusal)
        }
        IdentityError::ConfirmsOneMembership { .. } => other_accounts(),
        IdentityError::LinkNeedsRecoveryCodes => recovery_codes_required(),
        IdentityError::AccountAlreadyHeld { application } => account_already_held(&application),
        IdentityError::LinkedAccountsUndecided => super::linked_accounts_undecided(),
        IdentityError::SubjectMismatch { .. }
        | IdentityError::SubjectCapabilityRefused { .. }
        | IdentityError::ReturnRefused { .. } => subject_refused(),
        other => ServiceError::Identity(other),
    }
}

/// One subject action's canonical command. It names the membership by handle and the target
/// by its per-session reference, never by an internal id.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectActionCommand {
    pub action: String,
    pub application: String,
    pub membership_handle: String,
    pub target: Option<String>,
}

macro_rules! subject_result {
    ($name:ident, $kind:literal, $history:ident) => {
        /// The durable, tenant-visible result of one subject action: membership handle only.
        #[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            pub operation_id: String,
            pub application: String,
            pub membership_handle: String,
            pub state: String,
        }

        impl ConsumerOperationResult for $name {
            const OPERATION_KIND: &'static str = $kind;

            fn history_descriptor(&self) -> OperationHistoryDescriptor {
                OperationHistoryDescriptor {
                    kind: ratahq_store::BusinessEventKind::$history,
                    target_id: Some(self.membership_handle.clone()),
                    target_secondary_id: None,
                    state: history_state(&self.state),
                    epoch: None,
                    affected_scope: AffectedHistoryScope::CallerWorkload,
                }
            }
        }
    };
}

subject_result!(
    CancellationResult,
    "subject-leave-cancelled",
    SubjectLeaveCancelled
);
subject_result!(SubjectLeftResult, "subject-leave", SubjectLeft);
subject_result!(
    SubjectDepartureClosedResult,
    "subject-close-departure",
    SubjectLeft
);
subject_result!(
    SubjectBindingLinkedResult,
    "subject-binding-link",
    SubjectBindingLinked
);
subject_result!(
    SubjectBindingUnlinkedResult,
    "subject-binding-unlink",
    SubjectBindingUnlinked
);
subject_result!(
    SubjectRecoveryCodesResult,
    "subject-recovery-codes-enroll",
    SubjectRecoveryCodesEnrolled
);
subject_result!(
    SubjectRecoveryBegunResult,
    "subject-recovery-begin",
    SubjectRecoveryBegun
);
subject_result!(
    SubjectRecoveryContestedResult,
    "subject-recovery-contest",
    SubjectRecoveryContested
);

subject_result!(
    SubjectReturnCompletedResult,
    "subject-return-complete",
    SubjectReturnCompleted
);

/// The receipt of what a returned person decided about a leave they found begun. It belongs to
/// their RataHQ account; the product hears of its own membership separately.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectOpenLeaveDecidedResult {
    pub operation_id: String,
    /// `finished` or `cancelled`.
    pub state: String,
    /// The state of the membership the leave was of, right after.
    pub membership_state: MembershipState,
    /// Of the RataHQ account.
    pub membership_handle: String,
}

impl ConsumerOperationResult for SubjectOpenLeaveDecidedResult {
    const OPERATION_KIND: &'static str = "subject-open-leave-decide";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::SubjectOpenLeaveDecided,
            target_id: Some(self.membership_handle.clone()),
            target_secondary_id: None,
            state: history_state(&self.state),
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

fn history_state(state: &str) -> &'static str {
    match state {
        "cancelled" => "cancelled",
        "leaving" => "leaving",
        "terminated" => "terminated",
        "linked" => "linked",
        "unlinked" => "unlinked",
        "enrolled" => "enrolled",
        "recovery-held" => "recovery-held",
        "contested" => "contested",
        "active" => "active",
        "restricted" => "restricted",
        "suspended" => "suspended",
        "finished" => "finished",
        _ => "recorded",
    }
}

/// The durable idempotency key of one subject action: scoped to the membership and action,
/// so no other person's key can replay or conflict with it.
fn subject_operation_key(
    membership: &ratahq_identity::domain::MembershipId,
    action: &str,
    presented: &str,
) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(
        format!("ratahq:subject-operation:v1:{membership}:{action}:{presented}").as_bytes(),
    ))
}

/// The scope coordinate of one membership's contribution claims.
pub(crate) fn self_view_scope_key(membership: &MembershipRecord) -> String {
    contribution_scope_key(
        membership.tenant.as_str(),
        membership.application.as_str(),
        membership.handle.as_str(),
    )
}

impl ReadCore {
    /// Prepare one subject action against the session's anchor. The presented idempotency
    /// key must be canonical; a derived key (link) is canonical by construction.
    pub(crate) fn prepare_subject_action(
        &self,
        anchor: &SubjectSessionAnchor,
        kind: &'static str,
        action: StepUpAction,
        idempotency_key: &str,
        target: Option<String>,
    ) -> Result<PreparedConsumerOperation<SubjectActionCommand>, ServiceError> {
        self.prepare_subject_membership_action(
            &anchor.membership,
            kind,
            action.as_token(),
            idempotency_key,
            target,
        )
    }

    /// Prepare one subject action of `membership` (by internal id; the command and history
    /// carry its handle only).
    pub(crate) fn prepare_subject_membership_action(
        &self,
        membership_id: &ratahq_identity::domain::MembershipId,
        kind: &'static str,
        purpose: &str,
        idempotency_key: &str,
        target: Option<String>,
    ) -> Result<PreparedConsumerOperation<SubjectActionCommand>, ServiceError> {
        let membership = self
            .identity()
            .membership(membership_id)
            .ok_or_else(subject_refused)?;
        let command = SubjectActionCommand {
            action: kind.to_owned(),
            application: membership.application.to_string(),
            membership_handle: membership.handle.as_str().to_owned(),
            target,
        };
        check_command(idempotency_key, &command)?;
        let workload = AuthorizedWorkload {
            client_id: SUBJECT_ACTOR_CLIENT_ID.to_owned(),
            workload_id: SUBJECT_ACTOR_CLIENT_ID.to_owned(),
            application_id: membership.application.to_string(),
            tenant_id: membership.tenant.to_string(),
            environment: "subject".to_owned(),
            audience: "subject".to_owned(),
            purpose: purpose.to_owned(),
            scope: "subject".to_owned(),
        };
        let key = subject_operation_key(membership_id, kind, idempotency_key);
        let intent = ConsumerOperationIntent::new(workload, kind, &key, fingerprint(&command)?);
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }
}

impl RataHqService {
    fn subject_result_parts(
        &self,
        account: &MembershipId,
    ) -> Result<(String, String, String), ServiceError> {
        let membership = self
            .identity()
            .membership(account)
            .ok_or_else(subject_refused)?;
        Ok((
            membership.application.to_string(),
            membership.handle.as_str().to_owned(),
            membership.state.as_token().to_owned(),
        ))
    }

    /// A repair publishes each correction under the original subject workload.
    /// A listed repair has no approval receipt, so its first correction stages one.
    pub(crate) fn record_leave_cancellations(
        &mut self,
        case: &ratahq_identity::domain::ResolutionCaseId,
        already_recorded: &ratahq_identity::CancelledLeaves,
        now: u64,
    ) -> Result<(), ServiceError> {
        let Some(merge) = self.identity().merge_record(case) else {
            return Ok(());
        };
        let mut cancelled = merge.cancelled_leaves.clone();
        for (leave, rows) in &mut cancelled {
            if let Some(recorded) = already_recorded.get(leave) {
                rows.retain(|id, _| !recorded.contains_key(id));
            }
        }
        self.publish_leave_cancellations(cancelled, now)
    }

    /// Tell the product of each cancelled leave it was told of.
    pub(crate) fn publish_leave_cancellations(
        &mut self,
        cancelled: ratahq_identity::CancelledLeaves,
        now: u64,
    ) -> Result<(), ServiceError> {
        let told = cancelled.into_iter().flat_map(|(leave, rows)| {
            rows.into_iter()
                .filter(|(_, notified)| *notified)
                .map(move |(id, _)| (leave.clone(), id))
        });
        for (leave, id) in told {
            let prepared = self.core.prepare_subject_membership_action(
                &id,
                CancellationResult::OPERATION_KIND,
                "leave",
                &leave,
                None,
            )?;
            let result = CancellationResult {
                operation_id: prepared.intent.operation_id.clone(),
                application: prepared.command.application,
                membership_handle: prepared.command.membership_handle,
                state: "cancelled".to_owned(),
            };
            if self.pending_history().is_none() {
                store_view(self, prepared.intent, now, now, result)?;
            } else {
                self.publish_beside(&prepared.intent, &result, now);
            }
        }
        Ok(())
    }

    /// Tell another workload of `result` too, in the history of the operation already staged.
    fn publish_beside(
        &mut self,
        intent: &ConsumerOperationIntent,
        result: &impl ConsumerOperationResult,
        now: u64,
    ) {
        let mut event = super::history::build_operation_history_event(
            self,
            &intent.operation_id,
            &intent.key,
            result.history_descriptor(),
            now,
            None,
        );
        event.operation_id = None;
        if let Some(history) = self.pending_history() {
            history.events.push(event);
        }
    }

    /// The receipt of a completed return, for the person's RataHQ account.
    pub(crate) fn record_completed_return(
        &mut self,
        completion: &ratahq_identity::ReturnCompletion,
        now: u64,
    ) -> Result<(), ServiceError> {
        let prepared = self.core.prepare_subject_membership_action(
            &completion.membership,
            SubjectReturnCompletedResult::OPERATION_KIND,
            "return",
            completion.return_id.as_str(),
            None,
        )?;
        let result = SubjectReturnCompletedResult {
            operation_id: prepared.intent.operation_id.clone(),
            application: prepared.command.application,
            membership_handle: prepared.command.membership_handle,
            state: completion.membership_state.as_token().to_owned(),
        };
        store_view(self, prepared.intent, now, now, result).map(|_| ())
    }

    /// Leave the session's membership with a fresh `Leave` step-up; returns the departure
    /// anchor that alone may close it.
    pub(crate) fn subject_leave_operation(
        &mut self,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        anchor: &SubjectSessionAnchor,
        choices: super::LinkedAccountChoices,
        now: u64,
    ) -> Result<(OperationView<SubjectLeftResult>, SubjectSessionAnchor), ServiceError> {
        let PreparedConsumerOperation { intent, .. } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let cap = self
            .identity()
            .stepped_up_capability_from_anchor(anchor, StepUpAction::Leave, now)
            .map_err(subject_action_refusal)?;
        let left = super::left_with(&choices);
        let departure = if choices.is_empty() {
            self.subject_leave_application_at(cap, now)?
        } else {
            self.leave_with_choices(&cap, choices, now)?;
            self.identity()
                .departure_capability(cap)
                .map_err(subject_action_refusal)?
        };
        self.note_subject_leave(&anchor.membership)?;
        let departure_anchor = self
            .identity()
            .session_anchor(&departure)
            .map_err(subject_action_refusal)?;
        let (application, membership_handle, state) =
            self.subject_result_parts(&anchor.membership)?;
        let result = SubjectLeftResult {
            operation_id: intent.operation_id.clone(),
            application,
            membership_handle,
            state,
        };
        let view = store_view(self, intent, now, now, result)?;
        self.note_linked_accounts(&left, SubjectLeftResult::OPERATION_KIND, now)?;
        Ok((view, departure_anchor))
    }

    /// Leave one linked account, which the `Leave` step-up names, from the RataHQ session.
    pub(crate) fn subject_leave_account_operation(
        &mut self,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        anchor: &SubjectSessionAnchor,
        account: &MembershipId,
        now: u64,
    ) -> Result<OperationView<SubjectLeftResult>, ServiceError> {
        let PreparedConsumerOperation { intent, .. } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let cap = self
            .identity()
            .stepped_up_capability_for_account(anchor, account, StepUpAction::Leave, now)
            .map_err(subject_action_refusal)?;
        // Another one's own sign-in can still open it, and it ends as if left from there.
        let linked_by = self
            .identity()
            .membership(account)
            .filter(|held| self.identity().is_linked_account(held))
            .map(|held| held.subject.clone());
        self.subject_leave_application_at(cap, now)?;
        self.note_subject_leave(account)?;
        if let Some(person) = linked_by {
            self.end_permissions_elsewhere(account, &person)?;
        }
        let (application, membership_handle, state) = self.subject_result_parts(account)?;
        let result = SubjectLeftResult {
            operation_id: intent.operation_id.clone(),
            application,
            membership_handle,
            state,
        };
        store_view(self, intent, now, now, result)
    }

    /// Finish or cancel a leave the returned person found begun. A finished one is the same
    /// closure for the product as one from a departure session.
    pub(crate) fn subject_decide_open_leave(
        &mut self,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        anchor: &SubjectSessionAnchor,
        membership: &ratahq_identity::domain::MembershipId,
        decision: ratahq_identity::LeaveDecision,
        now: u64,
    ) -> Result<OperationView<SubjectOpenLeaveDecidedResult>, ServiceError> {
        self.client_authority_mut().observe_service_time(now)?;
        let cap = self
            .identity()
            .stepped_up_capability_from_anchor(anchor, StepUpAction::Leave, now)
            .map_err(subject_action_refusal)?;
        let decided = self.decide_open_leave(&cap, membership, decision)?;
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        let result = SubjectOpenLeaveDecidedResult {
            operation_id: intent.operation_id.clone(),
            state: match decision {
                ratahq_identity::LeaveDecision::Finish => "finished",
                ratahq_identity::LeaveDecision::Cancel => "cancelled",
            }
            .to_owned(),
            membership_state: decided.state,
            membership_handle: command.membership_handle,
        };
        let operation = intent.operation_id.clone();
        let view = store_view(self, intent, now, now, result)?;
        if decision == ratahq_identity::LeaveDecision::Finish {
            let closed = self.core.prepare_subject_membership_action(
                membership,
                SubjectDepartureClosedResult::OPERATION_KIND,
                StepUpAction::Leave.as_token(),
                &operation,
                None,
            )?;
            let told = SubjectDepartureClosedResult {
                operation_id: closed.intent.operation_id.clone(),
                application: closed.command.application,
                membership_handle: closed.command.membership_handle,
                state: decided.state.as_token().to_owned(),
            };
            self.publish_beside(&closed.intent, &told, now);
        }
        self.publish_leave_cancellations(decided.cancelled, now)?;
        Ok(view)
    }

    /// Close the departure of `account` as `terminated`: the one the session left, or a linked
    /// one that its person left from RataHQ. `choices` are for linked accounts that a merge
    /// brought since the person left RataHQ.
    pub(crate) fn subject_close_departure_operation(
        &mut self,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        anchor: &SubjectSessionAnchor,
        account: &MembershipId,
        choices: super::LinkedAccountChoices,
        now: u64,
    ) -> Result<OperationView<SubjectDepartureClosedResult>, ServiceError> {
        let PreparedConsumerOperation { intent, .. } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let cap = self
            .identity()
            .stepped_up_capability_for_account(anchor, account, StepUpAction::Leave, now)
            .map_err(subject_action_refusal)?;
        if !choices.is_empty() {
            self.leave_with_choices(&cap, choices, now)?;
        }
        let from_ratahq = self
            .identity()
            .membership(account)
            .is_some_and(|held| self.identity().is_ratahq_account(held));
        let linked = if from_ratahq {
            self.identity().linked_departures(cap.subject())
        } else {
            Vec::new()
        };
        let state = self.subject_close_departure(&cap)?;
        let (application, membership_handle, _) = self.subject_result_parts(account)?;
        let result = SubjectDepartureClosedResult {
            operation_id: intent.operation_id.clone(),
            application,
            membership_handle,
            state,
        };
        let view = store_view(self, intent, now, now, result)?;
        self.note_linked_accounts(&linked, SubjectDepartureClosedResult::OPERATION_KIND, now)?;
        Ok(view)
    }

    /// Link the principal of a fresh `purpose=link` login into the session's membership. The
    /// session must carry a fresh `Link` step-up and the new login must have authenticated for
    /// its own transaction (`authenticated_since`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn subject_link_operation(
        &mut self,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        anchor: &SubjectSessionAnchor,
        route: &str,
        id_token: &str,
        nonce: &str,
        started_at: u64,
        now: u64,
    ) -> Result<OperationView<SubjectBindingLinkedResult>, ServiceError> {
        let PreparedConsumerOperation { intent, .. } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let cap = self
            .identity()
            .stepped_up_capability_from_anchor(anchor, StepUpAction::Link, now)
            .map_err(subject_action_refusal)?;
        let (application, route) = parse_route_coordinates(anchor.application.as_str(), route)?;
        let verified = self
            .identity()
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
        if !verified.authenticated_since(started_at, now) {
            return Err(subject_refused());
        }
        self.subject_link_binding(&cap, verified, now)
            .map_err(subject_action_refusal)?;
        let (application, membership_handle, _) = self.subject_result_parts(&anchor.membership)?;
        let result = SubjectBindingLinkedResult {
            operation_id: intent.operation_id.clone(),
            application,
            membership_handle,
            state: "linked".to_owned(),
        };
        store_view(self, intent, now, now, result)
    }

    /// Unlink one binding of the session's membership with a fresh `Unlink` step-up.
    pub(crate) fn subject_unlink_operation(
        &mut self,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        anchor: &SubjectSessionAnchor,
        binding: &ratahq_identity::domain::BindingId,
        now: u64,
    ) -> Result<OperationView<SubjectBindingUnlinkedResult>, ServiceError> {
        let PreparedConsumerOperation { intent, .. } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let cap = self
            .identity()
            .stepped_up_capability_from_anchor(anchor, StepUpAction::Unlink, now)
            .map_err(subject_action_refusal)?;
        self.subject_unlink_binding(&cap, binding)
            .map_err(subject_action_refusal)?;
        let (application, membership_handle, _) = self.subject_result_parts(&anchor.membership)?;
        let result = SubjectBindingUnlinkedResult {
            operation_id: intent.operation_id.clone(),
            application,
            membership_handle,
            state: "unlinked".to_owned(),
        };
        store_view(self, intent, now, now, result)
    }
}

impl RataHqService {
    /// Enrol (or replace) the session's membership's recovery codes (fresh `recovery-codes`
    /// step-up). Only keyed verifiers are kept; the caller shows the material once.
    pub(crate) fn subject_enroll_recovery_codes_operation(
        &mut self,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        anchor: &SubjectSessionAnchor,
        material: &ratahq_identity::recovery::RecoveryCodeMaterial,
        now: u64,
    ) -> Result<OperationView<SubjectRecoveryCodesResult>, ServiceError> {
        let PreparedConsumerOperation { intent, .. } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let cap = self
            .identity()
            .stepped_up_capability_from_anchor(anchor, StepUpAction::RecoveryCodes, now)
            .map_err(subject_action_refusal)?;
        self.subject_enroll_recovery_codes(&cap, material, now)
            .map_err(subject_action_refusal)?;
        let (application, membership_handle, _) = self.subject_result_parts(&anchor.membership)?;
        let result = SubjectRecoveryCodesResult {
            operation_id: intent.operation_id.clone(),
            application,
            membership_handle,
            state: "enrolled".to_owned(),
        };
        store_view(self, intent, now, now, result)
    }

    /// Begin recovery from a presented code: returns the receipt, the code-origin session
    /// anchor and the quarantine end. Every refusal collapses.
    pub(crate) fn subject_begin_recovery_operation(
        &mut self,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        code: &str,
        now: u64,
    ) -> Result<
        (
            OperationView<SubjectRecoveryBegunResult>,
            SubjectSessionAnchor,
            u64,
        ),
        ServiceError,
    > {
        let PreparedConsumerOperation { intent, .. } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let cap = self
            .subject_begin_recovery_with_code(code, now)
            .map_err(|_| subject_refused())?;
        let anchor = self
            .identity()
            .session_anchor(&cap)
            .map_err(|_| subject_refused())?;
        let quarantine_until = self
            .identity()
            .recovery_status(&cap)
            .map(|status| status.quarantine_until)
            .ok_or_else(subject_refused)?;
        let (application, membership_handle, _) = self.subject_result_parts(&anchor.membership)?;
        let result = SubjectRecoveryBegunResult {
            operation_id: intent.operation_id.clone(),
            application,
            membership_handle,
            state: "recovery-held".to_owned(),
        };
        let view = store_view(self, intent, now, now, result)?;
        Ok((view, anchor, quarantine_until))
    }

    /// Contest the person's pending recovery from a provider-login session.
    pub(crate) fn subject_contest_recovery_operation(
        &mut self,
        prepared: PreparedConsumerOperation<SubjectActionCommand>,
        anchor: &SubjectSessionAnchor,
        now: u64,
    ) -> Result<OperationView<SubjectRecoveryContestedResult>, ServiceError> {
        let PreparedConsumerOperation { intent, .. } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let cap = self
            .identity()
            .capability_from_anchor(anchor)
            .map_err(|_| subject_refused())?;
        self.subject_contest_recovery(&cap, now)
            .map_err(|_| crate::consumer::nothing_to_contest())?;
        let (application, membership_handle, _) = self.subject_result_parts(&anchor.membership)?;
        let result = SubjectRecoveryContestedResult {
            operation_id: intent.operation_id.clone(),
            application,
            membership_handle,
            state: "contested".to_owned(),
        };
        store_view(self, intent, now, now, result)
    }
}

/// No pending, uncontested recovery in its quarantine is there to contest.
pub(crate) fn nothing_to_contest() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "not-found",
        detail: "no pending recovery to contest".to_owned(),
    }
}

/// The person's own record at the application the session signed in through.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectRecordView {
    pub memberships: Vec<SubjectRecordMembership>,
}

/// One membership as its person sees it. A terminal membership has no live projection.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectRecordMembership {
    pub application: String,
    pub membership_handle: String,
    pub state: String,
    /// Whether this is the membership the current session signed in through.
    pub current_session: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub leave_cancelled: bool,
    pub projection: Option<SubjectRecordProjection>,
}

/// The membership's claims as the platform records them: the same lifecycle states, each with
/// the platform's `contest_path`. Confidential claims are shown to the person themself,
/// marked `confidential`; they stay hidden from other platforms.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectRecordProjection {
    pub claims: Vec<SubjectRecordClaim>,
    pub counts_by_type: BTreeMap<String, SubjectRecordCounts>,
    /// More claims exist than this page lists.
    pub truncated: bool,
    /// Opaque claim cursor to pass as `after_claim_id` to fetch the next page, when truncated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectRecordCounts {
    pub active: u32,
    pub disputed: u32,
}

/// One claim about the person. Deliberately without the envelope's actor, witnesses,
/// affected parties or assisting subjects: nothing here names another person.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectRecordClaim {
    pub claim_id: String,
    pub signal_type: String,
    pub category: ContributionClaimType,
    pub state: ContributionClaimState,
    pub finalized: bool,
    /// This claim, or one that it replaces, was disputed, whatever happened to it since.
    pub disputed: bool,
    pub purpose: ContributionPurpose,
    pub activity_at_unix_seconds: u64,
    pub claimed_at_unix_seconds: u64,
    pub contest_path: String,
    /// The claim is confidential: shown here to its person, hidden from other platforms.
    pub confidential: bool,
}

/// Decode one membership's scope read into a paginated self-view projection.
/// `Final` claims are counted as `active` consistently with passport projections (`S5`).
pub(crate) fn self_view_projection_page(
    rows: &[ratahq_store::StoredContributionRecord],
    page_limit: u16,
) -> Result<SubjectRecordProjection, ServiceError> {
    let limit = usize::from(page_limit);
    let mut claims = Vec::new();
    let mut counts_by_type: BTreeMap<String, SubjectRecordCounts> = BTreeMap::new();
    for row in rows.iter().take(limit) {
        let confidential = row
            .projection
            .as_ref()
            .is_some_and(|fields| fields.confidential);
        let stored = decode_contribution_claim(row)?;
        let claim = &stored.claim;
        let counts = counts_by_type.entry(claim.signal_type.clone()).or_default();
        match stored.state {
            ContributionClaimState::Active | ContributionClaimState::Final => {
                counts.active = counts.active.saturating_add(1);
            }
            ContributionClaimState::Disputed => {
                counts.disputed = counts.disputed.saturating_add(1);
            }
            _ => {}
        }
        claims.push(SubjectRecordClaim {
            claim_id: claim.claim_id.clone(),
            signal_type: claim.signal_type.clone(),
            category: claim.category,
            state: stored.state,
            finalized: stored.finalized,
            disputed: stored.disputed,
            purpose: claim.envelope.audience_purpose,
            activity_at_unix_seconds: claim.envelope.activity_at_unix_seconds,
            claimed_at_unix_seconds: claim.envelope.claimed_at_unix_seconds,
            contest_path: claim.envelope.contest_path.clone(),
            confidential,
        });
    }
    counts_by_type.retain(|_, counts| counts.active > 0 || counts.disputed > 0);
    let truncated = rows.len() > limit;
    let next_cursor = truncated
        .then(|| claims.last().map(|claim| claim.claim_id.clone()))
        .flatten();
    Ok(SubjectRecordProjection {
        claims,
        counts_by_type,
        truncated,
        next_cursor,
    })
}

impl ReadCore {
    /// Prepare a direct subject-initiated `Dispute` lifecycle event on a claim naming the
    /// session's membership, so the person can contest a claim on `/me` even if the platform's
    /// external `contest_path` is unresponsive.
    pub(crate) fn prepare_subject_claim_contest(
        &self,
        membership_id: &ratahq_identity::domain::MembershipId,
        idempotency_key: &str,
        claim_id: &str,
        reason: &str,
        participation_epoch: u64,
        now: u64,
    ) -> Result<PreparedConsumerOperation<super::SubmitLifecycleEventCommand>, ServiceError> {
        let membership = self
            .identity()
            .membership(membership_id)
            .ok_or_else(subject_refused)?;
        let scoped_key =
            subject_operation_key(membership_id, "subject-claim-contest", idempotency_key);
        let event_digest = hex::encode(Sha256::digest(
            format!("ratahq:subject-claim-dispute:v1:{membership_id}:{claim_id}:{idempotency_key}")
                .as_bytes(),
        ));
        let event_id = format!("subj-dispute-{}", &event_digest[..24]);
        let command = super::SubmitLifecycleEventCommand {
            idempotency_key: scoped_key.clone(),
            created_at_unix_seconds: now,
            expected_participation_epoch: participation_epoch,
            event: super::ContributionLifecycleEvent {
                event_id,
                target_claim_id: claim_id.to_owned(),
                kind: super::ContributionLifecycleKind::Dispute,
                reason: reason.to_owned(),
                actor: membership.handle.as_str().to_owned(),
                replacement_claim_id: None,
                occurred_at_unix_seconds: now,
            },
        };
        check_command(idempotency_key, &command)?;
        let workload = AuthorizedWorkload {
            client_id: SUBJECT_ACTOR_CLIENT_ID.to_owned(),
            workload_id: SUBJECT_ACTOR_CLIENT_ID.to_owned(),
            application_id: membership.application.to_string(),
            tenant_id: membership.tenant.to_string(),
            environment: "subject".to_owned(),
            audience: "subject".to_owned(),
            purpose: "subject-claim-contest".to_owned(),
            scope: "subject".to_owned(),
        };
        let intent = ConsumerOperationIntent::new(
            workload,
            super::LifecycleEventResult::OPERATION_KIND,
            &scoped_key,
            fingerprint(&(
                command.expected_participation_epoch,
                &command.event.target_claim_id,
                &command.event.kind,
                &command.event.reason,
            ))?,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }
}
