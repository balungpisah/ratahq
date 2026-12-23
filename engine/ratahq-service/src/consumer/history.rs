use serde::{Deserialize, Serialize};

use crate::service::RataHqService;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessHistoryRequest {
    pub cursor_position: Option<u64>,
    pub upper_revision: Option<u64>,
    pub limit: Option<u16>,
    pub kind: Option<ratahq_store::BusinessEventKind>,
    pub state: Option<String>,
    pub from_unix_seconds: Option<u64>,
    pub to_unix_seconds: Option<u64>,
    pub identifier: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessHistoryPageView {
    pub events: Vec<ratahq_store::BusinessHistoryEvent>,
    pub next_cursor_position: Option<u64>,
    pub upper_revision: u64,
    /// Effective server-side retention cutoff used for every row in this page. The API binds
    /// this value into its opaque cursor so a later page cannot silently change the logical
    /// retention boundary if physical cleanup is delayed.
    pub retention_before_unix_seconds: u64,
    /// The service-derived scope used for the page. API adapters use this only to bind an
    /// opaque cursor; it is never caller supplied and is already represented by each event.
    pub scope: ratahq_store::HistoryScope,
}

#[doc(hidden)]
pub struct OperationHistoryDescriptor {
    pub kind: ratahq_store::BusinessEventKind,
    pub target_id: Option<String>,
    pub target_secondary_id: Option<String>,
    pub state: &'static str,
    pub epoch: Option<u64>,
    pub affected_scope: AffectedHistoryScope,
}

#[doc(hidden)]
pub enum AffectedHistoryScope {
    CallerWorkload,
    RegistrationApplicant {
        application_id: String,
    },
    ApprovedWorkload {
        client_id: String,
        application_id: String,
        tenant_id: String,
    },
    RegisteredClient {
        client_id: String,
    },
    RegisteredApplication {
        application_id: String,
        tenant_id: String,
    },
}

#[doc(hidden)]
pub struct AdjudicationSummary {
    pub reason_class: String,
    pub adjudicator_client_id: String,
    /// On a dual-control decision: the proposer's client id and reason class.
    pub proposer: Option<(String, String)>,
}

pub(crate) struct ClaimSummaryBindings {
    pub signal_type: String,
    pub subject: String,
    pub owner_presentation_grant_id: String,
    pub purpose: String,
    pub recipient: String,
}

pub(super) fn build_operation_history_event(
    service: &RataHqService,
    operation_id: &str,
    key: &ratahq_store::OperationKey,
    descriptor: OperationHistoryDescriptor,
    recorded_at_unix_seconds: u64,
    claim_bindings: Option<ClaimSummaryBindings>,
) -> ratahq_store::BusinessHistoryEvent {
    // The authenticated workload remains the actor, while state-changing management actions
    // are visible to the workload they affected. Tenant history includes this workload event
    // through the store's tenant/workload scope relation. A filing has no approved client yet,
    // so it uses the deterministic workload coordinates that approval will create; this keeps
    // the filed event with the applicant's eventual client instead of a shared filing/demo
    // credential. Approved decisions use the newly approved client coordinates as well.
    let affected_scope = match descriptor.affected_scope {
        AffectedHistoryScope::CallerWorkload => None,
        AffectedHistoryScope::RegistrationApplicant { application_id } => Some(
            super::registration_history_scope(&application_id, &key.tenant_id),
        ),
        AffectedHistoryScope::ApprovedWorkload {
            client_id,
            application_id,
            tenant_id,
        } => Some(ratahq_store::HistoryScope::Workload {
            client_id,
            application_id,
            tenant_id,
        }),
        AffectedHistoryScope::RegisteredClient { client_id } => service
            .core
            .client_authority()
            .registration(&client_id)
            .map(|registration| ratahq_store::HistoryScope::Workload {
                client_id: registration.client_id.clone(),
                application_id: registration.application_id.clone(),
                tenant_id: registration.tenant_id.clone(),
            }),
        AffectedHistoryScope::RegisteredApplication {
            application_id,
            tenant_id,
        } => service
            .core
            .client_authority()
            .registered_clients()
            .find(|registration| {
                registration.application_id == application_id && registration.tenant_id == tenant_id
            })
            .map(|registration| ratahq_store::HistoryScope::Workload {
                client_id: registration.client_id.clone(),
                application_id,
                tenant_id,
            }),
    };
    let history_scope = affected_scope.unwrap_or_else(|| ratahq_store::HistoryScope::Workload {
        client_id: key.client_id.clone(),
        application_id: key.application_id.clone(),
        tenant_id: key.tenant_id.clone(),
    });
    let target_id = descriptor
        .target_id
        .unwrap_or_else(|| operation_id.to_owned());
    let state = descriptor.state.to_owned();
    let operation_kind = key.operation_kind.clone();
    ratahq_store::BusinessHistoryEvent {
        event_id: format!("history-{operation_id}"),
        schema_version: 1,
        scope: history_scope,
        actor_client_id: key.client_id.clone(),
        kind: descriptor.kind,
        target: ratahq_store::HistoryTarget {
            resource_type: operation_kind.clone(),
            resource_id: target_id,
            secondary_id: descriptor.target_secondary_id,
        },
        operation_id: Some(operation_id.to_owned()),
        recorded_at_unix_seconds,
        result_state: state.clone(),
        summary: ratahq_store::BusinessEventSummary {
            label: Some(operation_kind),
            state: Some(state),
            epoch: descriptor.epoch,
            signal_type: claim_bindings.as_ref().map(|b| b.signal_type.clone()),
            subject_count: None,
            idempotency_key: Some(key.idempotency_key.clone()),
            subject: claim_bindings.as_ref().map(|b| b.subject.clone()),
            owner_presentation_grant_id: claim_bindings
                .as_ref()
                .map(|b| b.owner_presentation_grant_id.clone()),
            purpose: claim_bindings.as_ref().map(|b| b.purpose.clone()),
            recipient: claim_bindings.as_ref().map(|b| b.recipient.clone()),
            reason_class: None,
            adjudicator_client_id: None,
            proposer_client_id: None,
            proposer_reason_class: None,
        },
        provenance: "atomic-operation".to_owned(),
        coverage_revision: 0,
        service_revision: 0,
        event_position: 0,
        history_mac: None,
    }
}

pub(crate) fn registration_history_scope(
    application_id: &str,
    tenant_id: &str,
) -> ratahq_store::HistoryScope {
    ratahq_store::HistoryScope::Workload {
        client_id: format!("client-{application_id}"),
        application_id: application_id.to_owned(),
        tenant_id: tenant_id.to_owned(),
    }
}
