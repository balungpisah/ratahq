use serde::{Deserialize, Serialize};

use super::{
    AffectedHistoryScope, ClaimSummaryBindings, ConsumerOperationResult, ContributionPeriod,
    ContributionPurpose, OperationHistoryDescriptor, OperationView,
    OwnerPresentedProjectionRequest, PreparedConsumerOperation, SUBMISSION_SCOPE,
    operation::{
        ConsumerOperationIntent, check_command, consumer_refusal, fingerprint,
        store_view_with_summary,
    },
    projection::validate_projection_request,
};
use crate::{
    error::ServiceError,
    owner_grants::{GRANT_ROWS, StoredGrantIdentityBinding, StoredOwnerPresentationGrant},
    service::{RataHqService, ReadCore},
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterOwnerPresentationGrantCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    /// The consent revision the caller last observed for this membership; the mutation is
    /// refused when consent moved on, so a stale create can never revive a withdrawn grant.
    pub expected_consent_revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentationGrantResult {
    pub operation_id: String,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    /// The consent revision after this mutation — the only value a subsequent mutation may
    /// offer as `expected_consent_revision` for the same membership.
    #[serde(default)]
    pub consent_revision: u64,
}

impl ConsumerOperationResult for OwnerPresentationGrantResult {
    const OPERATION_KIND: &'static str = "owner-presentation-grant";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::LifecycleChanged,
            target_id: Some(self.owner_presentation_grant_id.clone()),
            target_secondary_id: None,
            state: "committed",
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WithdrawOwnerPresentationGrantCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub expected_consent_revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentationGrantWithdrawResult {
    pub operation_id: String,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub consent_revision: u64,
}

impl ConsumerOperationResult for OwnerPresentationGrantWithdrawResult {
    const OPERATION_KIND: &'static str = "owner-presentation-grant-withdraw";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::LifecycleChanged,
            target_id: Some(self.owner_presentation_grant_id.clone()),
            target_secondary_id: None,
            state: "committed",
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SupersedeOwnerPresentationGrantCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    pub expected_consent_revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentationGrantSupersededResult {
    pub operation_id: String,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    pub consent_revision: u64,
}

impl ConsumerOperationResult for OwnerPresentationGrantSupersededResult {
    const OPERATION_KIND: &'static str = "owner-presentation-grant-supersede";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::LifecycleChanged,
            target_id: Some(self.owner_presentation_grant_id.clone()),
            target_secondary_id: None,
            state: "committed",
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NarrowOwnerPresentationGrantCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub period: ContributionPeriod,
    pub expected_consent_revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentationGrantNarrowedResult {
    pub operation_id: String,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    pub consent_revision: u64,
}

impl ConsumerOperationResult for OwnerPresentationGrantNarrowedResult {
    const OPERATION_KIND: &'static str = "owner-presentation-grant-narrow";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::LifecycleChanged,
            target_id: Some(self.owner_presentation_grant_id.clone()),
            target_secondary_id: None,
            state: "committed",
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

/// The public terms of one stored owner-presentation grant, without internal identity
/// coordinates — the epochs a grant binds are a fence, never an emitted field.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentationGrantTerms {
    pub grant_id: String,
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period_starts_at_unix_seconds: u64,
    pub period_ends_at_unix_seconds: u64,
    pub registered_at_unix_seconds: u64,
}

/// One membership's view of a grant id: the stored terms when a grant exists, and always
/// the membership's current consent revision — the value lifecycle mutations compare
/// and swap against.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentationGrantStatus {
    pub consent_revision: u64,
    pub grant: Option<OwnerPresentationGrantTerms>,
}

impl RataHqService {
    pub(crate) fn register_owner_presentation_grant(
        &mut self,
        prepared: PreparedConsumerOperation<RegisterOwnerPresentationGrantCommand>,
        now: u64,
    ) -> Result<OperationView<OwnerPresentationGrantResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let workload = &intent.workload;
        // The stored subject is the caller's admitted membership handle, resolved under the
        // same staged command as the insert: the grant authorizes that application's own
        // membership scope, not a free-text subject other applications could reinterpret.
        let admitted = self
            .core
            .admit_membership_subject(workload, &command.subject)?;
        let stored_subject = admitted.handle.as_str().to_owned();
        let consent_revision = self
            .owner_grants_mut()
            .insert_owner_presentation_grant(
                StoredOwnerPresentationGrant {
                    grant_id: command.owner_presentation_grant_id.clone(),
                    tenant_id: workload.tenant_id.clone(),
                    application_id: workload.application_id.clone(),
                    subject: stored_subject.clone(),
                    purpose: command.purpose,
                    recipient: command.recipient.clone(),
                    period_start: command.period.starts_at_unix_seconds,
                    period_end: command.period.ends_at_unix_seconds,
                    registered_at_unix_seconds: now,
                    identity: StoredGrantIdentityBinding {
                        membership_epoch: admitted.membership_epoch,
                        binding_epoch: admitted.binding_epoch,
                    },
                },
                command.expected_consent_revision,
            )
            .map_err(owner_grant_mutation_refusal)?;
        let result = OwnerPresentationGrantResult {
            operation_id: intent.operation_id.clone(),
            owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
            subject: stored_subject.clone(),
            purpose: command.purpose,
            recipient: command.recipient.clone(),
            period: command.period,
            consent_revision,
        };
        store_view_with_summary(
            self,
            intent,
            command.created_at_unix_seconds,
            now,
            result,
            Some(ClaimSummaryBindings {
                signal_type: "passport:owner-presentation-grant/v1".to_owned(),
                subject: stored_subject,
                owner_presentation_grant_id: command.owner_presentation_grant_id,
                purpose: command.purpose.as_str().to_owned(),
                recipient: command.recipient,
            }),
        )
    }

    pub(crate) fn withdraw_owner_presentation_grant(
        &mut self,
        prepared: PreparedConsumerOperation<WithdrawOwnerPresentationGrantCommand>,
        now: u64,
    ) -> Result<OperationView<OwnerPresentationGrantWithdrawResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let workload = &intent.workload;
        // Withdrawal is identity-free: it reaches suspended and terminal-bound grants, so
        // the stored subject — not admission — decides the membership scope. The consent
        // revision CAS still fences stale replays.
        let bindings = self
            .core
            .owner_grants()
            .inspect_owner_presentation_grant(
                &workload.tenant_id,
                &workload.application_id,
                &command.owner_presentation_grant_id,
                &command.subject,
            )
            .0
            .map(|grant| ClaimSummaryBindings {
                signal_type: "passport:owner-presentation-grant/v1".to_owned(),
                subject: command.subject.clone(),
                owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
                purpose: grant.purpose.as_str().to_owned(),
                recipient: grant.recipient.clone(),
            });
        let consent_revision = self
            .owner_grants_mut()
            .withdraw_owner_presentation_grant(
                &workload.tenant_id,
                &workload.application_id,
                &command.owner_presentation_grant_id,
                &command.subject,
                command.expected_consent_revision,
            )
            .map_err(owner_grant_mutation_refusal)?;
        let result = OwnerPresentationGrantWithdrawResult {
            operation_id: intent.operation_id.clone(),
            owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
            subject: command.subject.clone(),
            consent_revision,
        };
        store_view_with_summary(
            self,
            intent,
            command.created_at_unix_seconds,
            now,
            result,
            bindings,
        )
    }

    pub(crate) fn supersede_owner_presentation_grant(
        &mut self,
        prepared: PreparedConsumerOperation<SupersedeOwnerPresentationGrantCommand>,
        now: u64,
    ) -> Result<OperationView<OwnerPresentationGrantSupersededResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let workload = &intent.workload;
        // Supersession rebinds the grant to the caller's currently admitted membership
        // epochs: a grant written under an older fence takes the new terms and the new
        // identity binding together.
        let admitted = self
            .core
            .admit_membership_subject(workload, &command.subject)?;
        let stored_subject = admitted.handle.as_str().to_owned();
        let consent_revision = self
            .owner_grants_mut()
            .supersede_owner_presentation_grant(
                StoredOwnerPresentationGrant {
                    grant_id: command.owner_presentation_grant_id.clone(),
                    tenant_id: workload.tenant_id.clone(),
                    application_id: workload.application_id.clone(),
                    subject: stored_subject.clone(),
                    purpose: command.purpose,
                    recipient: command.recipient.clone(),
                    period_start: command.period.starts_at_unix_seconds,
                    period_end: command.period.ends_at_unix_seconds,
                    registered_at_unix_seconds: now,
                    identity: StoredGrantIdentityBinding {
                        membership_epoch: admitted.membership_epoch,
                        binding_epoch: admitted.binding_epoch,
                    },
                },
                command.expected_consent_revision,
            )
            .map_err(owner_grant_mutation_refusal)?;
        let result = OwnerPresentationGrantSupersededResult {
            operation_id: intent.operation_id.clone(),
            owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
            subject: stored_subject.clone(),
            purpose: command.purpose,
            recipient: command.recipient.clone(),
            period: command.period,
            consent_revision,
        };
        store_view_with_summary(
            self,
            intent,
            command.created_at_unix_seconds,
            now,
            result,
            Some(ClaimSummaryBindings {
                signal_type: "passport:owner-presentation-grant/v1".to_owned(),
                subject: stored_subject,
                owner_presentation_grant_id: command.owner_presentation_grant_id,
                purpose: command.purpose.as_str().to_owned(),
                recipient: command.recipient,
            }),
        )
    }

    pub(crate) fn narrow_owner_presentation_grant(
        &mut self,
        prepared: PreparedConsumerOperation<NarrowOwnerPresentationGrantCommand>,
        now: u64,
    ) -> Result<OperationView<OwnerPresentationGrantNarrowedResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let workload = &intent.workload;
        // Narrowing keeps the stored terms and identity binding; it can only shrink the
        // covered period, so admission is not re-required. The stored grant supplies the
        // purpose and recipient echoed in the result.
        let consent_revision = self
            .owner_grants_mut()
            .narrow_owner_presentation_grant(
                &workload.tenant_id,
                &workload.application_id,
                &command.owner_presentation_grant_id,
                &command.subject,
                (
                    command.period.starts_at_unix_seconds,
                    command.period.ends_at_unix_seconds,
                ),
                command.expected_consent_revision,
            )
            .map_err(owner_grant_mutation_refusal)?;
        let (stored, _) = self.core.owner_grants().inspect_owner_presentation_grant(
            &workload.tenant_id,
            &workload.application_id,
            &command.owner_presentation_grant_id,
            &command.subject,
        );
        let (purpose, recipient) = stored
            .map(|grant| (grant.purpose, grant.recipient.clone()))
            .ok_or_else(|| ServiceError::DurableStateUnreadable {
                detail: "a narrowed owner presentation grant is absent".to_owned(),
            })?;
        let result = OwnerPresentationGrantNarrowedResult {
            operation_id: intent.operation_id.clone(),
            owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
            subject: command.subject.clone(),
            purpose,
            recipient: recipient.clone(),
            period: command.period.clone(),
            consent_revision,
        };
        store_view_with_summary(
            self,
            intent,
            command.created_at_unix_seconds,
            now,
            result,
            Some(ClaimSummaryBindings {
                signal_type: "passport:owner-presentation-grant/v1".to_owned(),
                subject: command.subject,
                owner_presentation_grant_id: command.owner_presentation_grant_id,
                purpose: purpose.as_str().to_owned(),
                recipient,
            }),
        )
    }
}

impl ReadCore {
    pub(crate) fn prepare_owner_presentation_grant(
        &self,
        presented_token: &str,
        command: RegisterOwnerPresentationGrantCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<RegisterOwnerPresentationGrantCommand>, ServiceError>
    {
        check_command(&command.idempotency_key, &command)?;
        validate_projection_request(&OwnerPresentedProjectionRequest {
            subject: command.subject.clone(),
            sources: Vec::new(),
            owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
            purpose: command.purpose,
            recipient: command.recipient.clone(),
            period: command.period.clone(),
            after_claim_id: None,
            limit: None,
        })?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let fingerprint = fingerprint(&(
            &command.owner_presentation_grant_id,
            &command.subject,
            command.purpose,
            &command.recipient,
            &command.period,
            command.expected_consent_revision,
        ))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            OwnerPresentationGrantResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    pub(crate) fn prepare_owner_presentation_grant_withdraw(
        &self,
        presented_token: &str,
        command: WithdrawOwnerPresentationGrantCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<WithdrawOwnerPresentationGrantCommand>, ServiceError>
    {
        check_command(&command.idempotency_key, &command)?;
        validate_owner_grant_field(
            "owner_presentation_grant_id",
            &command.owner_presentation_grant_id,
        )?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let fingerprint = fingerprint(&(
            &command.owner_presentation_grant_id,
            &command.subject,
            command.expected_consent_revision,
        ))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            OwnerPresentationGrantWithdrawResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    pub(crate) fn prepare_owner_presentation_grant_supersede(
        &self,
        presented_token: &str,
        command: SupersedeOwnerPresentationGrantCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<SupersedeOwnerPresentationGrantCommand>, ServiceError>
    {
        check_command(&command.idempotency_key, &command)?;
        validate_projection_request(&OwnerPresentedProjectionRequest {
            subject: command.subject.clone(),
            sources: Vec::new(),
            owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
            purpose: command.purpose,
            recipient: command.recipient.clone(),
            period: command.period.clone(),
            after_claim_id: None,
            limit: None,
        })?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let fingerprint = fingerprint(&(
            &command.owner_presentation_grant_id,
            &command.subject,
            command.purpose,
            &command.recipient,
            &command.period,
            command.expected_consent_revision,
        ))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            OwnerPresentationGrantSupersededResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    pub(crate) fn prepare_owner_presentation_grant_narrow(
        &self,
        presented_token: &str,
        command: NarrowOwnerPresentationGrantCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<NarrowOwnerPresentationGrantCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        validate_owner_grant_field(
            "owner_presentation_grant_id",
            &command.owner_presentation_grant_id,
        )?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let fingerprint = fingerprint(&(
            &command.owner_presentation_grant_id,
            &command.subject,
            &command.period,
            command.expected_consent_revision,
        ))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            OwnerPresentationGrantNarrowedResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    /// One membership's view of a grant id: the stored terms when the grant exists, and
    /// always the membership's current consent revision — the value lifecycle mutations
    /// compare and swap against. The subject handle must admit for this workload, so the
    /// route can never be probed for another application's consent state.
    pub(crate) fn inspect_owner_presentation_grant(
        &self,
        presented_token: &str,
        owner_presentation_grant_id: &str,
        subject: &str,
        now: u64,
    ) -> Result<OwnerPresentationGrantStatus, ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let admitted = self.admit_membership_subject(&workload, subject)?;
        let (stored, consent_revision) = self.owner_grants().inspect_owner_presentation_grant(
            &workload.tenant_id,
            &workload.application_id,
            owner_presentation_grant_id,
            admitted.handle.as_str(),
        );
        Ok(OwnerPresentationGrantStatus {
            consent_revision,
            grant: stored.map(|grant| OwnerPresentationGrantTerms {
                grant_id: owner_presentation_grant_id.to_owned(),
                subject: admitted.handle.as_str().to_owned(),
                purpose: grant.purpose,
                recipient: grant.recipient.clone(),
                period_starts_at_unix_seconds: grant.period_start,
                period_ends_at_unix_seconds: grant.period_end,
                registered_at_unix_seconds: grant.registered_at_unix_seconds,
            }),
        })
    }

    /// List all live presentation grants held by one membership, along with its current
    /// consent revision, for the end subject's `/me` surface.
    pub(crate) fn list_membership_grants(
        &self,
        tenant_id: &str,
        application_id: &str,
        membership_handle: &str,
    ) -> Result<SubjectGrantsView, ServiceError> {
        let mut grants = Vec::new();
        self.owner_grants()
            .rows(|row| {
                if row.collection == GRANT_ROWS
                    && let Some(bytes) = row.value
                    && let Ok(stored) =
                        serde_json::from_slice::<StoredOwnerPresentationGrant>(&bytes)
                    && stored.tenant_id == tenant_id
                    && stored.application_id == application_id
                    && stored.subject == membership_handle
                {
                    grants.push(OwnerPresentationGrantTerms {
                        grant_id: stored.grant_id,
                        subject: stored.subject,
                        purpose: stored.purpose,
                        recipient: stored.recipient,
                        period_starts_at_unix_seconds: stored.period_start,
                        period_ends_at_unix_seconds: stored.period_end,
                        registered_at_unix_seconds: stored.registered_at_unix_seconds,
                    });
                }
            })
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            })?;
        let consent_revision = self.owner_grants().owner_grant_consent_revision(
            tenant_id,
            application_id,
            membership_handle,
        );
        Ok(SubjectGrantsView {
            consent_revision,
            grants,
        })
    }

    pub(crate) fn prepare_subject_register_grant(
        &self,
        membership_id: &ratahq_identity::domain::MembershipId,
        command: RegisterOwnerPresentationGrantCommand,
    ) -> Result<PreparedConsumerOperation<RegisterOwnerPresentationGrantCommand>, ServiceError>
    {
        let membership = self
            .identity()
            .membership(membership_id)
            .ok_or_else(super::subject_refused)?;
        check_command(&command.idempotency_key, &command)?;
        validate_projection_request(&OwnerPresentedProjectionRequest {
            subject: command.subject.clone(),
            sources: Vec::new(),
            owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
            purpose: command.purpose,
            recipient: command.recipient.clone(),
            period: command.period.clone(),
            after_claim_id: None,
            limit: None,
        })?;
        let workload = subject_grant_workload(membership, "subject-grant-register");
        let fingerprint = fingerprint(&(
            &command.owner_presentation_grant_id,
            &command.subject,
            command.purpose,
            &command.recipient,
            &command.period,
            command.expected_consent_revision,
        ))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            OwnerPresentationGrantResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    pub(crate) fn prepare_subject_narrow_grant(
        &self,
        membership_id: &ratahq_identity::domain::MembershipId,
        command: NarrowOwnerPresentationGrantCommand,
    ) -> Result<PreparedConsumerOperation<NarrowOwnerPresentationGrantCommand>, ServiceError> {
        let membership = self
            .identity()
            .membership(membership_id)
            .ok_or_else(super::subject_refused)?;
        check_command(&command.idempotency_key, &command)?;
        validate_owner_grant_field(
            "owner_presentation_grant_id",
            &command.owner_presentation_grant_id,
        )?;
        let workload = subject_grant_workload(membership, "subject-grant-narrow");
        let fingerprint = fingerprint(&(
            &command.owner_presentation_grant_id,
            &command.subject,
            &command.period,
            command.expected_consent_revision,
        ))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            OwnerPresentationGrantNarrowedResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    pub(crate) fn prepare_subject_withdraw_grant(
        &self,
        membership_id: &ratahq_identity::domain::MembershipId,
        command: WithdrawOwnerPresentationGrantCommand,
    ) -> Result<PreparedConsumerOperation<WithdrawOwnerPresentationGrantCommand>, ServiceError>
    {
        let membership = self
            .identity()
            .membership(membership_id)
            .ok_or_else(super::subject_refused)?;
        check_command(&command.idempotency_key, &command)?;
        validate_owner_grant_field(
            "owner_presentation_grant_id",
            &command.owner_presentation_grant_id,
        )?;
        let workload = subject_grant_workload(membership, "subject-grant-withdraw");
        let fingerprint = fingerprint(&(
            &command.owner_presentation_grant_id,
            &command.subject,
            command.expected_consent_revision,
        ))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            OwnerPresentationGrantWithdrawResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }
}

/// The subject's view of all live presentation grants on their current membership.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectGrantsView {
    pub consent_revision: u64,
    pub grants: Vec<OwnerPresentationGrantTerms>,
}

fn subject_grant_workload(
    membership: &ratahq_identity::MembershipRecord,
    purpose: &str,
) -> crate::client_auth::AuthorizedWorkload {
    crate::client_auth::AuthorizedWorkload {
        client_id: super::SUBJECT_ACTOR_CLIENT_ID.to_owned(),
        workload_id: super::SUBJECT_ACTOR_CLIENT_ID.to_owned(),
        application_id: membership.application.to_string(),
        tenant_id: membership.tenant.to_string(),
        environment: "subject".to_owned(),
        audience: "subject".to_owned(),
        purpose: purpose.to_owned(),
        scope: "subject".to_owned(),
    }
}

/// Map a grant-ledger failure onto the public refusal surface: capacity and stale
/// compare-and-swap get their own codes; every other refusal stays opaque.
fn owner_grant_mutation_refusal(error: crate::client_auth::ClientAuthError) -> ServiceError {
    match error {
        crate::client_auth::ClientAuthError::OwnerGrantCapacity => ServiceError::ConsumerRefused {
            code: "owner-presentation-capacity",
            detail: "the owner-presentation grant partition has no room for this grant".to_owned(),
        },
        crate::client_auth::ClientAuthError::OwnerGrantStale => ServiceError::ConsumerRefused {
            code: "owner-presentation-revision",
            detail: "the membership's consent revision no longer matches".to_owned(),
        },
        _ => ServiceError::ConsumerRefused {
            code: "owner-presentation-refused",
            detail: "owner presentation grant conflicts with an existing grant binding".to_owned(),
        },
    }
}

/// The grant-shape checks `validate_projection_request` gives read commands, for lifecycle
/// commands that carry no full request.
fn validate_owner_grant_field(_field: &'static str, value: &str) -> Result<(), ServiceError> {
    if value.is_empty() || value.len() > 512 || value.chars().any(char::is_control) {
        return consumer_refusal(
            "owner-presentation-refused",
            "the owner presentation grant id is malformed",
        );
    }
    Ok(())
}
