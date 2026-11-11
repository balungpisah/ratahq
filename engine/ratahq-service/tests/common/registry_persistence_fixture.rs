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
    OperationRecord, SealedServiceSnapshot, ServiceOperationWrite, ServiceStateStore,
    SnapshotRevision, StoreError, StoredServiceSnapshot, memory::InMemoryStore,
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
            identity_snapshot: [1u8; 32],
            history_cursor_secret: [4u8; 32],
            state_binding: [5u8; 32],
            registry_snapshot: [6u8; 32],
            evidence: service_api::EvidenceCustodyMaterial::default(),
            authority_integrity: Some([0xa1; 32]),
        },
        contextual_evidence: service_api::ContextualEvidenceCatalog::default(),
    }
}

/// A config whose registry key differs, standing in for an operator that configured the wrong key.
pub fn config_with_foreign_registry_key() -> ServiceConfig {
    let mut config = config();
    config.custody.registry_snapshot = [9u8; 32];
    config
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

    async fn put_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        *self.put_calls.lock().unwrap() += 1;
        let fault = *self.fault.lock().unwrap();
        let injected = || StoreError::Backend {
            reason: "injected write failure".to_owned(),
        };
        match fault {
            Fault::None => {
                self.inner
                    .put_service_snapshot(operator, snapshot, expected)
                    .await
            }
            Fault::CommitThenReportFailure => {
                self.inner
                    .put_service_snapshot(operator, snapshot, expected)
                    .await?;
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
            Fault::BlindObservationOnly => {
                self.inner
                    .put_service_snapshot(operator, snapshot, expected)
                    .await
            }
            Fault::FailTimes(remaining) => {
                if remaining == 0 {
                    self.inner
                        .put_service_snapshot(operator, snapshot, expected)
                        .await
                } else {
                    *self.fault.lock().unwrap() = Fault::FailTimes(remaining - 1);
                    Err(injected())
                }
            }
        }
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

    async fn put_service_snapshot_and_operation(
        &self,
        operator: &OperatorPrincipal,
        write: ServiceOperationWrite<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        self.inner
            .put_service_snapshot_and_operation(operator, write)
            .await
    }

    /// The service's one commit path (R8 phases 4 and 5). A commit without an operation (genesis and
    /// plain state commits) takes exactly the faults `put_service_snapshot` takes; one with an
    /// operation passes through, as `put_service_snapshot_and_operation` does.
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
}

impl ContributionLedgerStore for TestStore {
    async fn contribution_chain_head(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<ratahq_store::ContributionChainHead>, StoreError> {
        self.inner.contribution_chain_head(operator).await
    }
}

impl EvidenceV2Store for TestStore {}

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
