//! Shared fixture for the registry persistence boundary.
//!
//! Used twice: by the `registry_persistence` integration test (which exercises only the
//! public surface) and by the in-crate `registry_persistence_tests` module (which exercises
//! the crate-private consumer seams). `service_api` names the `ratahq-service` crate from
//! either side of that boundary.

#![allow(clippy::unwrap_used)]

#[path = "mod.rs"]
mod common;

use std::sync::{Arc, Mutex};

use super::service_api;
pub use super::service_api::{
    DurableGenesisReceipt, LocalGenesisApproval, PersistedService, ServiceConfig, ServiceError,
    custody::CustodyMaterial,
    service::{InstanceId, RataHqService},
};
pub use common::quota_with;
pub use ratahq_engine::OperatorPrincipal;
pub use ratahq_identity::domain::HandleDerivationKey;
pub use ratahq_store::{
    AtomicServiceOperationOutcome, ContributionLedgerStore, EvidenceV2Store, OperationKey,
    OperationRecord, SealedServiceSnapshot, ServiceStateStore, SnapshotRevision, StoreError,
    StoredServiceSnapshot, memory::InMemoryStore,
};
pub use ratahq_tenancy::{
    GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan,
    domain::{
        ApplicationId, ApplicationLifecycleState, AssuranceTierId, AttemptId, ConsequenceClass,
        CredentialReference, Environment, IntegrationCapabilityId, OperatorReference,
        PolicyVersion, RegistryRole, ResidencyProfileId, TenantId, TenantKind, TransitionReason,
        UnixSeconds as TenancySeconds,
    },
    lifecycle::RecordedApprovals,
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        QuotaProfile, TenantRecord, TenantRecordWire,
    },
    registry::TransitionApplication,
};

pub const OPERATOR: &str = "operator-principal";
pub const TENANT: &str = "tenant-durable";
pub const APPLICATION: &str = "app-durable";
pub const CREDENTIAL: &str = "cred-durable";

pub fn config() -> ServiceConfig {
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        instance_id: InstanceId::new("instance-durable-v1").unwrap(),
        local_genesis_approval: Some(
            LocalGenesisApproval::new(
                AttemptId::new("attempt-genesis-durable").unwrap(),
                &genesis_plan(),
            )
            .unwrap(),
        ),
        handle_key: HandleDerivationKey::new("operator-handle-key").unwrap(),
        custody: CustodyMaterial {
            history_cursor_secret: [4u8; 32],
            state_binding: [5u8; 32],
            evidence: service_api::EvidenceCustodyMaterial::default(),
            authority_integrity: Some([0xa1; 32]),
            provider_client_secrets: Vec::new(),
        },
        contextual_evidence: service_api::ContextualEvidenceCatalog::default(),
    }
}

pub fn display() -> DisplayMetadata {
    DisplayMetadata::new(DisplayMetadataWire {
        display_name: "Durable subject".to_owned(),
        description: String::new(),
    })
    .unwrap()
}

pub fn quota() -> QuotaProfile {
    quota_with("standard", 100)
}

pub fn tenant_record() -> TenantRecord {
    tenant_record_for(TENANT)
}

/// A tenant record under a caller-named tenant, for attacks and expectations that must not
/// collide with the seeded [`TENANT`].
pub fn tenant_record_for(tenant: &str) -> TenantRecord {
    TenantRecord::new(TenantRecordWire {
        tenant: TenantId::new(tenant).unwrap(),
        kind: TenantKind::Ordinary,
        display: display(),
        accountable_operator: OperatorReference::new("operator-north").unwrap(),
        created_at: TenancySeconds(1_000),
    })
    .unwrap()
}

pub fn application_record() -> ApplicationRecord {
    ApplicationRecord::new(ApplicationRecordWire {
        application: ApplicationId::new(APPLICATION).unwrap(),
        owning_tenant: TenantId::new(TENANT).unwrap(),
        environment: Environment::Production,
        display: display(),
        verified_operator: OperatorReference::new("operator-north").unwrap(),
        accountable_contacts: Default::default(),
        declared_endpoints: Default::default(),
        declared_capabilities: std::collections::BTreeSet::from([IntegrationCapabilityId::new(
            "submit-claim",
        )
        .unwrap()]),
        consequence_ceiling: ConsequenceClass::Ordinary,
        quota_profile: quota(),
        residency_profile: ResidencyProfileId::new("eu").unwrap(),
        assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: Default::default(),
        predecessor: None,
    })
    .unwrap()
}

pub fn genesis_plan() -> GenesisRegistryPlan {
    let credential = CredentialReference::new(CREDENTIAL).unwrap();
    let mut wire: ApplicationRecordWire = application_record().into();
    wire.credential_references = std::collections::BTreeSet::from([credential.clone()]);
    GenesisRegistryPlan::new(
        GenesisDeploymentId::new("deployment-durable").unwrap(),
        GenesisIdentity::new("genesis-durable").unwrap(),
        tenant_record(),
        ApplicationRecord::new(wire).unwrap(),
        credential,
        None,
        TenancySeconds(10_000),
    )
    .unwrap()
}

pub async fn genesis_service(store_service: &mut PersistedService<TestStore>) {
    genesis_result(store_service).await.unwrap();
}

pub async fn genesis_result(
    store_service: &mut PersistedService<TestStore>,
) -> Result<DurableGenesisReceipt, ServiceError> {
    store_service
        .genesis(
            genesis_plan(),
            AttemptId::new("attempt-genesis-durable").unwrap(),
            TenancySeconds(2_000),
        )
        .await
}

// ---------------------------------------------------------------------------
// A store that fails its registry write on command.
// ---------------------------------------------------------------------------

/// How the store misbehaves.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Fault {
    #[default]
    None,
    /// Writes the bytes, then reports failure. This is a commit that was acknowledged badly —
    /// a timeout, a dropped connection after COMMIT — and it is the case a bare error cannot
    /// distinguish from a real failure.
    CommitThenReportFailure,
    /// Reports failure and stores nothing. A real failure.
    FailWithoutCommitting,
    /// Stores nothing and reports the failure as one the adapter proves happened before its
    /// commit was sent (pool acquisition, BEGIN, a statement inside the transaction).
    NotCommitted,
    /// The adapter found an authority row absent or different from the expected witness.
    AuthorityRecordRefused,
    /// First attempt fails with an unknown commit outcome (stores nothing); every later attempt
    /// reports a proven pre-commit failure. Models a COMMIT whose reply was lost, followed by
    /// a retry that times out on the first attempt's still-held lock.
    FailThenNotCommitted,
    /// Reports failure and stores nothing, and the read-back fails too, so nothing can be
    /// determined about whether it landed.
    FailAndBlindObservation,
    /// Fails the given number of times, then behaves.
    FailTimes(usize),
    /// Writes normally, but the read-back always fails. Used to show that a fenced write is
    /// reported as a conflict without needing an observation at all.
    BlindObservationOnly,
}

/// One shared store, so a "restart" is a new service over the SAME durable state rather than a
/// fresh empty one. `Arc` is what makes it shared; `InMemoryStore` is not `Clone`, and cloning it
/// would copy the state and quietly make every restart test vacuous.
#[derive(Clone, Default)]
pub struct TestStore {
    inner: Arc<InMemoryStore>,
    fault: Arc<Mutex<Fault>>,
    put_calls: Arc<Mutex<usize>>,
    presented: Arc<Mutex<Option<ratahq_store::AuthoritySnapshot>>>,
    presented_pages: Arc<Mutex<common::PresentedPages>>,
}

impl TestStore {
    pub fn set_fault(&self, fault: Fault) {
        *self.fault.lock().unwrap() = fault;
    }

    pub fn start_failing(&self) {
        self.set_fault(Fault::FailWithoutCommitting);
    }

    pub fn put_calls(&self) -> usize {
        *self.put_calls.lock().unwrap()
    }

    /// The operator's complete durable authority view: head, entity rows and token rows.
    pub async fn authority_view(
        &self,
        operator: &OperatorPrincipal,
    ) -> ratahq_store::AuthoritySnapshot {
        match self
            .inner
            .authority_snapshot(
                operator,
                ratahq_store::AuthoritySnapshotLimits {
                    max_entity_rows: u64::MAX,
                    max_token_rows: u64::MAX,
                },
            )
            .await
            .unwrap()
        {
            ratahq_store::AuthoritySnapshotRead::Complete(view) => view,
            other => panic!("unbounded authority read: {other:?}"),
        }
    }

    /// Present `view` as the durable head and authority rows to every later read, as an
    /// adversary who rewrote those tables between processes would; `None` restores the truth.
    /// Writes still reach the real store.
    pub fn present(&self, view: Option<ratahq_store::AuthoritySnapshot>) {
        *self.presented.lock().unwrap() = view;
    }
}

impl ServiceStateStore for TestStore {
    async fn business_history_detail(
        &self,
        operator: &OperatorPrincipal,
        scope: &ratahq_store::HistoryScope,
        event_id: &str,
        retention_before_unix_seconds: u64,
    ) -> Result<Option<ratahq_store::BusinessHistoryEvent>, StoreError> {
        self.inner
            .business_history_detail(operator, scope, event_id, retention_before_unix_seconds)
            .await
    }

    async fn get_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredServiceSnapshot>, StoreError> {
        let fault = *self.fault.lock().unwrap();
        if fault == Fault::FailAndBlindObservation || fault == Fault::BlindObservationOnly {
            return Err(StoreError::Backend {
                reason: "injected read failure".to_owned(),
            });
        }
        if let Some(view) = self.presented.lock().unwrap().as_ref() {
            return Ok(view.head.clone());
        }
        self.inner.get_service_snapshot(operator).await
    }

    /// The service's one commit path. A commit without an operation (genesis and plain state
    /// commits) takes the injected fault; one with an operation passes through.
    async fn commit_authority(
        &self,
        operator: &OperatorPrincipal,
        commit: ratahq_store::AuthorityCommit<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        if commit.operation.is_some() {
            return self.inner.commit_authority(operator, commit).await;
        }
        *self.put_calls.lock().unwrap() += 1;
        let fault = *self.fault.lock().unwrap();
        let injected = || StoreError::Backend {
            reason: "injected write failure".to_owned(),
        };
        match fault {
            Fault::None | Fault::BlindObservationOnly => {
                self.inner.commit_authority(operator, commit).await
            }
            Fault::CommitThenReportFailure => {
                self.inner.commit_authority(operator, commit).await?;
                Err(injected())
            }
            Fault::FailWithoutCommitting | Fault::FailAndBlindObservation => Err(injected()),
            Fault::NotCommitted => Err(StoreError::NotCommitted {
                reason: "injected pre-commit failure".to_owned(),
            }),
            Fault::AuthorityRecordRefused => Err(StoreError::RecordRefused {
                reason: "injected authority row mismatch".to_owned(),
            }),
            Fault::FailThenNotCommitted => {
                *self.fault.lock().unwrap() = Fault::NotCommitted;
                Err(injected())
            }
            Fault::FailTimes(remaining) => {
                if remaining == 0 {
                    self.inner.commit_authority(operator, commit).await
                } else {
                    *self.fault.lock().unwrap() = Fault::FailTimes(remaining - 1);
                    Err(injected())
                }
            }
        }
    }

    async fn authority_start_probe(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<ratahq_store::AuthorityStartProbe, StoreError> {
        self.inner.authority_start_probe(operator).await
    }
    async fn authority_snapshot(
        &self,
        operator: &OperatorPrincipal,
        limits: ratahq_store::AuthoritySnapshotLimits,
    ) -> Result<ratahq_store::AuthoritySnapshotRead, StoreError> {
        if let Some(view) = self.presented.lock().unwrap().as_ref() {
            return Ok(if view.entities.len() as u64 > limits.max_entity_rows {
                ratahq_store::AuthoritySnapshotRead::EntityRowsExceedLimit
            } else if view.tokens.len() as u64 > limits.max_token_rows {
                ratahq_store::AuthoritySnapshotRead::TokenRowsExceedLimit
            } else {
                ratahq_store::AuthoritySnapshotRead::Complete(view.clone())
            });
        }
        self.inner.authority_snapshot(operator, limits).await
    }

    async fn authority_entities_page(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&ratahq_store::EntityKey>,
        limit: usize,
    ) -> Result<ratahq_store::AuthorityEntityPage, StoreError> {
        if let Some(view) = self.presented.lock().unwrap().as_ref() {
            return Ok(self
                .presented_pages
                .lock()
                .unwrap()
                .entities(view, after.is_none(), limit));
        }
        self.inner
            .authority_entities_page(operator, after, limit)
            .await
    }

    async fn authority_tokens_page(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&str>,
        limit: usize,
    ) -> Result<ratahq_store::AuthorityTokenPage, StoreError> {
        if let Some(view) = self.presented.lock().unwrap().as_ref() {
            return Ok(self
                .presented_pages
                .lock()
                .unwrap()
                .tokens(view, after.is_none(), limit));
        }
        self.inner
            .authority_tokens_page(operator, after, limit)
            .await
    }

    async fn get_operation(
        &self,
        operator: &OperatorPrincipal,
        key: &OperationKey,
    ) -> Result<Option<OperationRecord>, StoreError> {
        self.inner.get_operation(operator, key).await
    }

    async fn get_operation_by_id(
        &self,
        operator: &OperatorPrincipal,
        operation_id: &str,
    ) -> Result<Option<OperationRecord>, StoreError> {
        self.inner.get_operation_by_id(operator, operation_id).await
    }

    async fn business_history(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        query: &ratahq_store::BusinessHistoryQuery,
    ) -> Result<ratahq_store::BusinessHistoryPage, ratahq_store::StoreError> {
        self.inner.business_history(operator, query).await
    }

    async fn get_registration_archive(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        request_id: &str,
    ) -> Result<Option<ratahq_store::RegistrationArchiveRecord>, ratahq_store::StoreError> {
        self.inner
            .get_registration_archive(operator, request_id)
            .await
    }

    async fn registration_archives(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        application_id: &str,
        key_id: &str,
        verifying_key: &[u8; 32],
    ) -> Result<Vec<ratahq_store::RegistrationArchiveRecord>, ratahq_store::StoreError> {
        self.inner
            .registration_archives(operator, application_id, key_id, verifying_key)
            .await
    }

    async fn put_status_challenge(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        challenge: &ratahq_store::StatusChallengeRecord,
    ) -> Result<(), ratahq_store::StoreError> {
        self.inner.put_status_challenge(operator, challenge).await
    }

    async fn consume_status_challenge(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        challenge_id: &str,
        now_unix_seconds: u64,
    ) -> Result<Option<ratahq_store::StatusChallengeRecord>, ratahq_store::StoreError> {
        self.inner
            .consume_status_challenge(operator, challenge_id, now_unix_seconds)
            .await
    }

    async fn get_status_challenge(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        challenge_id: &str,
    ) -> Result<Option<ratahq_store::StatusChallengeRecord>, ratahq_store::StoreError> {
        self.inner
            .get_status_challenge(operator, challenge_id)
            .await
    }

    async fn put_subject_session(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        session: &ratahq_store::SubjectSessionRecord,
    ) -> Result<(), ratahq_store::StoreError> {
        self.inner.put_subject_session(operator, session).await
    }

    async fn get_subject_session(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        verifier: &str,
    ) -> Result<Option<ratahq_store::SubjectSessionRecord>, ratahq_store::StoreError> {
        self.inner.get_subject_session(operator, verifier).await
    }

    async fn touch_subject_session(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        verifier: &str,
        last_used_at_unix_seconds: u64,
    ) -> Result<bool, ratahq_store::StoreError> {
        self.inner
            .touch_subject_session(operator, verifier, last_used_at_unix_seconds)
            .await
    }

    async fn revoke_subject_session(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        verifier: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> Result<bool, ratahq_store::StoreError> {
        self.inner
            .revoke_subject_session(operator, verifier, reason, now_unix_seconds)
            .await
    }

    async fn revoke_subject_session_family(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        family: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> Result<u64, ratahq_store::StoreError> {
        self.inner
            .revoke_subject_session_family(operator, family, reason, now_unix_seconds)
            .await
    }

    async fn purge_subject_sessions(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        before_unix_seconds: u64,
    ) -> Result<u64, ratahq_store::StoreError> {
        self.inner
            .purge_subject_sessions(operator, before_unix_seconds)
            .await
    }
}

impl ContributionLedgerStore for TestStore {
    async fn contribution_chain_head(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<ratahq_store::ContributionChainHead>, StoreError> {
        self.inner.contribution_chain_head(operator).await
    }

    async fn list_contribution_records(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
    ) -> Result<Vec<ratahq_store::StoredContributionRecord>, ratahq_store::StoreError> {
        self.inner.list_contribution_records(operator).await
    }

    async fn latest_contribution_record(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        kind: ratahq_store::ContributionRecordKind,
        record_key: &str,
    ) -> Result<Option<ratahq_store::StoredContributionRecord>, ratahq_store::StoreError> {
        self.inner
            .latest_contribution_record(operator, kind, record_key)
            .await
    }

    async fn first_contribution_record_in_scope(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        kind: ratahq_store::ContributionRecordKind,
        scope_key: &str,
    ) -> Result<Option<ratahq_store::StoredContributionRecord>, ratahq_store::StoreError> {
        self.inner
            .first_contribution_record_in_scope(operator, kind, scope_key)
            .await
    }

    async fn contribution_scope_claims(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        scope_key: &str,
        after: Option<ratahq_store::ContributionScopePosition>,
        limit: u16,
    ) -> Result<Vec<ratahq_store::StoredContributionRecord>, ratahq_store::StoreError> {
        self.inner
            .contribution_scope_claims(operator, scope_key, after, limit)
            .await
    }

    async fn contribution_projection(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        query: &ratahq_store::ContributionProjectionQuery,
    ) -> Result<ratahq_store::ContributionProjectionPage, ratahq_store::StoreError> {
        self.inner.contribution_projection(operator, query).await
    }
}

impl EvidenceV2Store for TestStore {
    async fn put_evidence_record(
        &self,
        envelope: &ratahq_store::EvidenceRecordEnvelope,
    ) -> Result<ratahq_store::EvidencePutOutcome, ratahq_store::StoreError> {
        self.inner.put_evidence_record(envelope).await
    }

    async fn get_evidence_record(
        &self,
        tenant_id: &str,
        record_kind: &str,
        record_id: &str,
    ) -> Result<Option<ratahq_store::StoredEvidenceRecord>, ratahq_store::StoreError> {
        self.inner
            .get_evidence_record(tenant_id, record_kind, record_id)
            .await
    }

    async fn list_evidence_records(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<ratahq_store::StoredEvidenceRecord>, ratahq_store::StoreError> {
        self.inner.list_evidence_records(tenant_id).await
    }

    async fn list_evidence_record_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<ratahq_store::StoredEvidenceRecordCoordinate>, ratahq_store::StoreError> {
        self.inner.list_evidence_record_coordinates(tenant_id).await
    }

    async fn put_evidence_transition(
        &self,
        envelope: &ratahq_store::EvidenceTransitionEnvelope,
    ) -> Result<ratahq_store::EvidencePutOutcome, ratahq_store::StoreError> {
        self.inner.put_evidence_transition(envelope).await
    }

    async fn get_evidence_transition(
        &self,
        tenant_id: &str,
        transition_id: &str,
    ) -> Result<Option<ratahq_store::StoredEvidenceTransition>, ratahq_store::StoreError> {
        self.inner
            .get_evidence_transition(tenant_id, transition_id)
            .await
    }

    async fn list_evidence_transitions(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<ratahq_store::StoredEvidenceTransition>, ratahq_store::StoreError> {
        self.inner.list_evidence_transitions(tenant_id).await
    }

    async fn list_evidence_transition_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<ratahq_store::StoredEvidenceTransitionCoordinate>, ratahq_store::StoreError>
    {
        self.inner
            .list_evidence_transition_coordinates(tenant_id)
            .await
    }

    async fn erase_evidence_record(
        &self,
        request: &ratahq_store::EvidenceErasureRequest,
    ) -> Result<(), ratahq_store::StoreError> {
        self.inner.erase_evidence_record(request).await
    }

    async fn get_evidence_delivery(
        &self,
        delivery: &ratahq_store::EvidenceDeliveryKey,
    ) -> Result<Option<String>, ratahq_store::StoreError> {
        self.inner.get_evidence_delivery(delivery).await
    }

    async fn list_evidence_deliveries(
        &self,
        tenant_id: &str,
    ) -> Result<
        std::collections::BTreeMap<ratahq_store::EvidenceDeliveryKey, String>,
        ratahq_store::StoreError,
    > {
        self.inner.list_evidence_deliveries(tenant_id).await
    }

    async fn put_continuity_roster(
        &self,
        tenant_id: &str,
        roster: &ratahq_store::SealedContinuityRoster,
        expected: Option<ratahq_store::SnapshotRevision>,
    ) -> Result<ratahq_store::SnapshotRevision, ratahq_store::StoreError> {
        self.inner
            .put_continuity_roster(tenant_id, roster, expected)
            .await
    }

    async fn get_continuity_roster(
        &self,
        tenant_id: &str,
    ) -> Result<Option<ratahq_store::StoredContinuityRoster>, ratahq_store::StoreError> {
        self.inner.get_continuity_roster(tenant_id).await
    }

    async fn tenant_journal(
        &self,
        tenant_id: &str,
        after_tenant_sequence: u64,
        limit: usize,
    ) -> Result<Vec<ratahq_store::TenantJournalRecord>, ratahq_store::StoreError> {
        self.inner
            .tenant_journal(tenant_id, after_tenant_sequence, limit)
            .await
    }

    async fn tenant_journal_high_water(
        &self,
        tenant_id: &str,
    ) -> Result<u64, ratahq_store::StoreError> {
        self.inner.tenant_journal_high_water(tenant_id).await
    }

    async fn tenant_journal_head(&self, tenant_id: &str) -> Result<u64, ratahq_store::StoreError> {
        self.inner.tenant_journal_head(tenant_id).await
    }
}

pub fn second_tenant_record() -> TenantRecord {
    TenantRecord::new(TenantRecordWire {
        tenant: TenantId::new("tenant-durable-two").unwrap(),
        kind: TenantKind::Ordinary,
        display: display(),
        accountable_operator: OperatorReference::new("operator-north").unwrap(),
        created_at: TenancySeconds(1_000),
    })
    .unwrap()
}
