//! Workload-owned member enrolment and membership reads.
//!
//! A workload may declare an application-local account before the person signs in to
//! RataHQ.  The declaration is deliberately unclaimed: the application route is not a
//! human claim and cannot authorize cross-application use.  The identity register owns
//! the actual person and membership; this module only authenticates, fingerprints and
//! stages the operation receipt around that command.

use getrandom::fill;
use ratahq_identity::{
    ApplicationId, ApplicationUserId, EnrolmentOrigin, MembershipHandle,
    SubjectId, TenantId,
    domain::{ActorRef, ParticipationEpochId},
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
            state: "unclaimed",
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

fn workload_membership(
    identity: &ratahq_identity::IdentityRegister,
    workload: &AuthorizedWorkload,
    handle: &str,
) -> Result<&ratahq_identity::MembershipRecord, ServiceError> {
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

impl ReadCore {
    pub(crate) fn prepare_enrol_member(
        &self,
        presented_token: &str,
        command: EnrolMemberCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<EnrolMemberCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let account = ApplicationUserId::new(command.account_ref.clone()).map_err(|error| {
            ServiceError::ConsumerRefused {
                code: "malformed-request",
                detail: format!("account_ref is invalid: {error}"),
            }
        })?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let application =
            ApplicationId::new(workload.application_id.clone()).map_err(ServiceError::Identity)?;
        if self
            .identity
            .account_membership(&application, &account)
            .is_some()
        {
            // Existing accounts are handled by the command, but this read proves the
            // account is valid before any staging and keeps foreign application state out
            // of the operation fingerprint.
        }
        let intent = ConsumerOperationIntent::new(
            workload,
            EnrolledMemberResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint(&command)?,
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
        Ok(MembershipView {
            membership_handle: membership.handle.as_str().to_owned(),
            // A declaration remains unclaimed in this wave even if an application-route
            // login or invitation binding exists. Claiming is the RataHQ-level ceremony.
            state: "unclaimed".to_owned(),
            lifecycle: membership.state.as_token().to_owned(),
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
        let tenant =
            TenantId::new(intent.workload.tenant_id.clone()).map_err(ServiceError::Identity)?;
        let account = ApplicationUserId::new(command.account_ref.clone()).map_err(|error| {
            ServiceError::ConsumerRefused {
                code: "malformed-request",
                detail: format!("account_ref is invalid: {error}"),
            }
        })?;
        if let Some(membership) = self.identity().account_membership(&application, &account) {
            let result = EnrolledMemberResult {
                membership_handle: membership.handle.as_str().to_owned(),
                state: "unclaimed".to_owned(),
                created: false,
            };
            return store_view(self, intent, command.created_at_unix_seconds, now, result);
        }
        let actor =
            ActorRef::new(intent.workload.client_id.clone()).map_err(ServiceError::Identity)?;
        let capability =
            self.bootstrap
                .grant_enrolment(tenant, application, actor, EnrolmentOrigin::Workload);
        let mut subject_bytes = [0_u8; 16];
        let subject = SubjectId::new(format!("enr-{}", random_hex(&mut subject_bytes)?))
            .map_err(ServiceError::Identity)?;
        let mut epoch_bytes = [0_u8; 16];
        let epoch = ParticipationEpochId::new(format!("epoch-{}", random_hex(&mut epoch_bytes)?))
            .map_err(ServiceError::Identity)?;
        let record = self.touch_identity().enrol_application_account(
            &capability,
            account,
            subject,
            epoch,
        )?;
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
        let result = EnrolledMemberResult {
            membership_handle: membership.handle.as_str().to_owned(),
            state: "unclaimed".to_owned(),
            created: true,
        };
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }
}
