//! Workload-owned member enrolment and membership reads.
//!
//! A workload may declare an application-local account before the person signs in to
//! RataHQ.  The declaration is deliberately unclaimed: the application route is not a
//! human claim and cannot authorize cross-application use.  The identity register owns
//! the actual person and membership; this module only authenticates, fingerprints and
//! stages the operation receipt around that command.

use getrandom::fill;
use ratahq_engine::SubjectId;
use ratahq_identity::{
    ApplicationId, ApplicationUserId, MembershipHandle, domain::ParticipationEpochId,
};
use serde::{Deserialize, Serialize};

use super::{
    AffectedHistoryScope, ConsumerOperationResult, OperationHistoryDescriptor,
    PreparedConsumerOperation, SUBMISSION_SCOPE,
    operation::{
        ConsumerOperationIntent, check_command, consumer_refusal, fingerprint, store_view,
    },
};
use crate::{
    client_auth::AuthorizedWorkload,
    error::ServiceError,
    service::{RataHqService, ReadCore},
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EnrolMemberCommand {
    pub idempotency_key: String,
    pub account_ref: String,
    pub created_at_unix_seconds: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EnrolledMemberResult {
    pub membership_handle: String,
    pub state: String,
    pub created: bool,
}

impl ConsumerOperationResult for EnrolledMemberResult {
    const OPERATION_KIND: &'static str = "identity-membership-enrol";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::MembershipEnrolled,
            target_id: Some(self.membership_handle.clone()),
            target_secondary_id: None,
            state: if self.created { "created" } else { "existing" },
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MembershipView {
    pub membership_handle: String,
    pub state: String,
    pub lifecycle: String,
}

fn random_hex(bytes: &mut [u8]) -> Result<String, ServiceError> {
    fill(bytes).map_err(|error| ServiceError::PersistenceFailed {
        detail: format!("operating-system randomness unavailable for member enrolment: {error}"),
    })?;
    Ok(hex::encode(bytes))
}

fn workload_membership<'a>(
    identity: &'a ratahq_identity::IdentityRegister,
    workload: &AuthorizedWorkload,
    handle: &str,
) -> Result<&'a ratahq_identity::MembershipRecord, ServiceError> {
    if super::is_workload_platform_handle(workload, handle) {
        return consumer_refusal(
            "membership-not-admitted",
            "the membership is not admitted for this workload",
        );
    }
    let parsed =
        serde_json::from_value::<MembershipHandle>(serde_json::Value::String(handle.to_owned()))
            .map_err(|_| ServiceError::ConsumerRefused {
                code: "membership-not-admitted",
                detail: "the membership is not admitted for this workload".to_owned(),
            })?;
    let application =
        ApplicationId::new(workload.application_id.clone()).map_err(ServiceError::Identity)?;
    identity
        .membership_by_handle(&application, &parsed)
        .filter(|membership| membership.tenant.as_str() == workload.tenant_id)
        .ok_or_else(|| ServiceError::ConsumerRefused {
            code: "membership-not-admitted",
            detail: "the membership is not admitted for this workload".to_owned(),
        })
}

/// Validated coordinates of an `Unclaimed`, `Active` membership in the caller workload's own
/// application and tenant, ready for issuing a short-lived claim link.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedClaimLink {
    pub tenant_id: String,
    pub application_id: String,
    pub membership_id: ratahq_identity::domain::MembershipId,
    pub membership_handle: String,
}

/// What a person sees about a claim link before they accept it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectClaimPreview {
    /// The application whose account the link is for. Its own sign-in ends for this person when
    /// they accept.
    pub application: String,
    /// Whether the person has the saved recovery codes that accepting needs.
    pub recovery_codes_saved: bool,
}

/// The durable result of a subject accepting a workload-initiated claim link.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectClaimAcceptedResult {
    pub operation_id: String,
    pub application: String,
    pub membership_handle: String,
    pub state: String,
    pub ceremony_id: String,
}

impl ConsumerOperationResult for SubjectClaimAcceptedResult {
    const OPERATION_KIND: &'static str = "subject-claim-accept";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::LifecycleChanged,
            target_id: Some(self.membership_handle.clone()),
            target_secondary_id: Some(self.ceremony_id.clone()),
            state: "claimed",
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

impl ReadCore {
    pub(crate) fn prepare_enrol_member(
        &self,
        presented_token: &str,
        command: EnrolMemberCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<EnrolMemberCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        ApplicationUserId::new(command.account_ref.clone()).map_err(|error| {
            ServiceError::ConsumerRefused {
                code: "malformed-request",
                detail: format!("account_ref is invalid: {error}"),
            }
        })?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let intent = ConsumerOperationIntent::new(
            workload,
            EnrolledMemberResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint(&command.account_ref)?,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    pub(crate) fn membership_view(
        &self,
        presented_token: &str,
        handle: &str,
        now: u64,
    ) -> Result<MembershipView, ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let membership = workload_membership(self.identity(), &workload, handle)?;
        let claim_state = self
            .identity()
            .membership_claim_state(&membership.membership_id)
            .unwrap_or(ratahq_identity::domain::MembershipClaimState::Unclaimed);
        Ok(MembershipView {
            membership_handle: membership.handle.as_str().to_owned(),
            state: claim_state.as_token().to_owned(),
            lifecycle: membership.state.as_token().to_owned(),
        })
    }

    /// Authorize a workload to initiate a claim link for one `Unclaimed`, `Active`
    /// membership in its own application. Refuses already-claimed, operator-declared,
    /// non-active, foreign, or unknown handles.
    pub(crate) fn prepare_membership_claim_link(
        &self,
        presented_token: &str,
        handle: &str,
        now: u64,
    ) -> Result<PreparedClaimLink, ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let membership = workload_membership(self.identity(), &workload, handle)?;
        if membership.state != ratahq_identity::MembershipState::Active {
            return consumer_refusal(
                "membership-not-admitted",
                "only an active unclaimed membership can issue a claim link",
            );
        }
        let claim_state = self
            .identity()
            .membership_claim_state(&membership.membership_id);
        if claim_state != Some(ratahq_identity::domain::MembershipClaimState::Unclaimed) {
            return consumer_refusal(
                "membership-not-admitted",
                "only an unclaimed membership can issue a claim link",
            );
        }
        Ok(PreparedClaimLink {
            tenant_id: workload.tenant_id,
            application_id: workload.application_id,
            membership_id: membership.membership_id.clone(),
            membership_handle: membership.handle.as_str().to_owned(),
        })
    }
}

impl RataHqService {
    pub(crate) fn enrol_member(
        &mut self,
        prepared: PreparedConsumerOperation<EnrolMemberCommand>,
        now: u64,
    ) -> Result<crate::consumer::OperationView<EnrolledMemberResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let application = ApplicationId::new(intent.workload.application_id.clone())
            .map_err(ServiceError::Identity)?;
        let account = ApplicationUserId::new(command.account_ref.clone()).map_err(|error| {
            ServiceError::ConsumerRefused {
                code: "malformed-request",
                detail: format!("account_ref is invalid: {error}"),
            }
        })?;
        if let Some(membership) = self.identity().account_membership(&application, &account) {
            let claim_state = self
                .identity()
                .membership_claim_state(&membership.membership_id)
                .unwrap_or(ratahq_identity::domain::MembershipClaimState::Unclaimed);
            let result = EnrolledMemberResult {
                membership_handle: membership.handle.as_str().to_owned(),
                state: claim_state.as_token().to_owned(),
                created: false,
            };
            return store_view(self, intent, command.created_at_unix_seconds, now, result);
        }
        let mut subject_bytes = [0_u8; 16];
        let subject =
            SubjectId::new(format!("enr-{}", random_hex(&mut subject_bytes)?)).map_err(|_| {
                ServiceError::PersistenceFailed {
                    detail: "the generated enrolment subject is invalid".to_owned(),
                }
            })?;
        let mut epoch_bytes = [0_u8; 16];
        let epoch = ParticipationEpochId::new(format!("epoch-{}", random_hex(&mut epoch_bytes)?))
            .map_err(ServiceError::Identity)?;
        let record = self.enrol_declared_account(&intent.workload, account, subject, epoch)?;
        let membership_id = record
            .membership
            .ok_or_else(|| ServiceError::PersistenceFailed {
                detail: "enrolment ceremony returned no membership".to_owned(),
            })?;
        let membership = self.identity().membership(&membership_id).ok_or_else(|| {
            ServiceError::PersistenceFailed {
                detail: "enrolment ceremony membership disappeared".to_owned(),
            }
        })?;
        let claim_state = self
            .identity()
            .membership_claim_state(&membership.membership_id)
            .unwrap_or(ratahq_identity::domain::MembershipClaimState::Unclaimed);
        let result = EnrolledMemberResult {
            membership_handle: membership.handle.as_str().to_owned(),
            state: claim_state.as_token().to_owned(),
            created: true,
        };
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }

    /// Execute the person-consented half of the two-sided claim ceremony inside a durable
    /// operation, re-parenting `target_membership_id` onto the signed-in human's canonical
    /// subject without changing its membership handle. The application's own sign-in there ends in
    /// the same operation.
    pub(crate) fn subject_accept_claim_operation(
        &mut self,
        prepared: PreparedConsumerOperation<super::SubjectActionCommand>,
        anchor: &ratahq_identity::SubjectSessionAnchor,
        target_membership_id: &ratahq_identity::domain::MembershipId,
        ceremony_id: &str,
        now: u64,
    ) -> Result<crate::consumer::OperationView<SubjectClaimAcceptedResult>, ServiceError> {
        let PreparedConsumerOperation { intent, .. } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let cap = self
            .identity()
            .stepped_up_capability_from_anchor(
                anchor,
                ratahq_identity::StepUpAction::LinkAccount,
                now,
            )
            .map_err(super::subject_action_refusal)?;
        let claimed = self
            .subject_claim_membership(&cap, target_membership_id, ceremony_id, now)
            .map_err(super::subject_action_refusal)?;
        let result = SubjectClaimAcceptedResult {
            operation_id: intent.operation_id.clone(),
            application: claimed.application.to_string(),
            membership_handle: claimed.handle.as_str().to_owned(),
            state: ratahq_identity::domain::MembershipClaimState::Claimed {
                claimed_at: now,
                ceremony_id: ceremony_id.to_owned(),
            }
            .as_token()
            .to_owned(),
            ceremony_id: ceremony_id.to_owned(),
        };
        store_view(self, intent, now, now, result)
    }
}
