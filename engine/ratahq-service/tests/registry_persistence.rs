//! The durable boundary: does a registry actually survive a restart, and what happens when the
//! write fails?
//!
//! These tests restart the service for real — a fresh `PersistedService` over the same store —
//! rather than asserting on a seal/restore round trip in memory. A round trip proves the bytes
//! are reversible; only a restart proves the loop is wired.

#![allow(clippy::unwrap_used)]

mod common;

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use common::quota_with;

use ratahq_authn::{
    AssuranceCatalog, AssuranceProfile, AssuranceProfileId, FactorClass, ProviderNamespaceId,
    ProviderRouteRegistry, StepUpBoundary,
};
use ratahq_engine::{
    ExecutionArtifact, FirstPartyControlRoster, MechanismManifest, ObservationSnapshot,
    OperatorPrincipal,
};
use ratahq_identity::domain::HandleDerivationKey;
use ratahq_service::{
    LocalGenesisApproval, PersistedService, ServiceConfig, ServiceError,
    custody::CustodyMaterial,
    service::{InstanceId, RataHqService},
};
use ratahq_store::{
    AtomicServiceOperationOutcome, JournalRecord, OperationKey, OperationRecord,
    SealedServiceSnapshot, SnapshotRevision, Store, StoreError, StoredServiceSnapshot,
    memory::InMemoryStore,
};
use ratahq_tenancy::{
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

const OPERATOR: &str = "operator-principal";
const TENANT: &str = "tenant-durable";
const APPLICATION: &str = "app-durable";
const CREDENTIAL: &str = "cred-durable";

fn config() -> ServiceConfig {
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        instance_id: InstanceId::new("instance-durable-v1").unwrap(),
        control_scope: (
            ratahq_authz::TenantId::new("tenant-control").unwrap(),
            ratahq_authz::ApplicationId::new("app-control").unwrap(),
        ),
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
            authn_snapshot: [2u8; 32],
            authz_snapshot: [3u8; 32],
            session_signing: [4u8; 32],
            directory_snapshot: [5u8; 32],
            registry_snapshot: [6u8; 32],
            session_signing_key_id: "service-session-key.v1".to_owned(),
        },
        assurance_catalog: catalog(),
        max_authentication_fact_age_seconds: 300,
        provider_routes: ProviderRouteRegistry::default(),
    }
}

/// A config whose registry key differs, standing in for an operator that configured the wrong key.
fn config_with_foreign_registry_key() -> ServiceConfig {
    let mut config = config();
    config.custody.registry_snapshot = [9u8; 32];
    config
}

fn catalog() -> AssuranceCatalog {
    let profile = AssuranceProfileId::new("assurance.passkey-verified.v1").unwrap();
    let passkey = AssuranceProfile {
        profile: profile.clone(),
        factor_class: FactorClass::Passkey,
        permitted_provider_namespaces: std::collections::BTreeSet::from([
            ProviderNamespaceId::new("namespace.first-party").unwrap(),
        ]),
        requires_user_verification: true,
        absolute_session_lifetime_seconds: 3_600,
        idle_session_lifetime_seconds: 900,
        rank: 30,
        step_up_boundaries: std::collections::BTreeSet::from([StepUpBoundary::Export]),
    };
    AssuranceCatalog::new(BTreeMap::from([(profile.clone(), passkey)]), profile).unwrap()
}

fn display() -> DisplayMetadata {
    DisplayMetadata::new(DisplayMetadataWire {
        display_name: "Durable subject".to_owned(),
        description: String::new(),
    })
    .unwrap()
}

fn quota() -> QuotaProfile {
    quota_with("standard", 100)
}

fn tenant_record() -> TenantRecord {
    tenant_record_for(TENANT)
}

/// A tenant record under a caller-named tenant, for attacks and expectations that must not
/// collide with the seeded [`TENANT`].
fn tenant_record_for(tenant: &str) -> TenantRecord {
    TenantRecord::new(TenantRecordWire {
        tenant: TenantId::new(tenant).unwrap(),
        kind: TenantKind::Ordinary,
        display: display(),
        accountable_operator: OperatorReference::new("operator-north").unwrap(),
        created_at: TenancySeconds(1_000),
    })
    .unwrap()
}

fn application_record() -> ApplicationRecord {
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

fn genesis_plan() -> GenesisRegistryPlan {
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

async fn genesis_service(store_service: &mut PersistedService<TestStore>) {
    genesis_result(store_service).await.unwrap();
}

async fn genesis_result(
    store_service: &mut PersistedService<TestStore>,
) -> Result<ratahq_service::DurableGenesisReceipt, ServiceError> {
    store_service
        .genesis(
            genesis_plan(),
            AttemptId::new("attempt-genesis-durable").unwrap(),
            TenancySeconds(2_000),
        )
        .await
}

fn tombstone(
    service: &mut RataHqService,
    maintenance: &ratahq_service::service::MaintenanceToken,
) -> Result<(), ServiceError> {
    for (to, at) in [
        (ApplicationLifecycleState::Decommissioning, 3_000),
        (ApplicationLifecycleState::Tombstoned, 3_001),
    ] {
        service
            .registry_administration(maintenance)?
            .transition(TransitionApplication {
                application: ApplicationId::new(APPLICATION).unwrap(),
                to,
                reason: TransitionReason::new("routine").unwrap(),
                approvals: RecordedApprovals::none(),
                actor_role: RegistryRole::TenantApplicationAdministrator,
                now: TenancySeconds(at),
                reactivation_credential: None,
                reactivation_rotation_window: None,
            })?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// A store that fails its registry write on command.
// ---------------------------------------------------------------------------

/// One shared store, so a "restart" is a new service over the SAME durable state rather than a
/// fresh empty one. `Arc` is what makes it shared; `InMemoryStore` is not `Clone`, and cloning it
/// would copy the state and quietly make every restart test vacuous.
/// How the store misbehaves.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Fault {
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
    /// First attempt fails with an unknown commit outcome (stores nothing); every later attempt
    /// reports a proven pre-commit failure. Models a COMMIT whose reply was lost, followed by a
    /// retry that times out on the first attempt's still-held lock.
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

#[derive(Clone, Default)]
struct TestStore {
    inner: Arc<InMemoryStore>,
    fault: Arc<Mutex<Fault>>,
    put_calls: Arc<Mutex<usize>>,
}

impl TestStore {
    fn set_fault(&self, fault: Fault) {
        *self.fault.lock().unwrap() = fault;
    }

    fn start_failing(&self) {
        self.set_fault(Fault::FailWithoutCommitting);
    }

    fn put_calls(&self) -> usize {
        *self.put_calls.lock().unwrap()
    }
}

impl Store for TestStore {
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
        self.inner.get_service_snapshot(operator).await
    }

    async fn put_service_snapshot_and_operation(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: SnapshotRevision,
        operation: &OperationRecord,
        prune_before_unix_seconds: u64,
        records: &[ratahq_store::ContributionRecordWrite],
        expected_record_count: u64,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        self.inner
            .put_service_snapshot_and_operation(
                operator,
                snapshot,
                expected,
                operation,
                prune_before_unix_seconds,
                records,
                expected_record_count,
            )
            .await
    }
    async fn list_contribution_records(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Vec<ratahq_store::StoredContributionRecord>, StoreError> {
        self.inner.list_contribution_records(operator).await
    }
    async fn contribution_chain_head(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<ratahq_store::ContributionChainHead>, StoreError> {
        self.inner.contribution_chain_head(operator).await
    }
    async fn latest_contribution_record(
        &self,
        operator: &OperatorPrincipal,
        kind: ratahq_store::ContributionRecordKind,
        record_key: &str,
    ) -> Result<Option<ratahq_store::StoredContributionRecord>, StoreError> {
        self.inner
            .latest_contribution_record(operator, kind, record_key)
            .await
    }
    async fn first_contribution_record_in_scope(
        &self,
        operator: &OperatorPrincipal,
        kind: ratahq_store::ContributionRecordKind,
        scope_key: &str,
    ) -> Result<Option<ratahq_store::StoredContributionRecord>, StoreError> {
        self.inner
            .first_contribution_record_in_scope(operator, kind, scope_key)
            .await
    }
    async fn contribution_projection(
        &self,
        operator: &OperatorPrincipal,
        query: &ratahq_store::ContributionProjectionQuery,
    ) -> Result<ratahq_store::ContributionProjectionPage, StoreError> {
        self.inner.contribution_projection(operator, query).await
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

    async fn put_roster(&self, roster: &FirstPartyControlRoster) -> Result<(), StoreError> {
        self.inner.put_roster(roster).await
    }
    async fn get_roster(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<FirstPartyControlRoster>, StoreError> {
        self.inner.get_roster(operator).await
    }
    async fn put_snapshot(&self, snapshot: &ObservationSnapshot) -> Result<(), StoreError> {
        self.inner.put_snapshot(snapshot).await
    }
    async fn get_snapshot(
        &self,
        consumer_id: &str,
        snapshot_epoch: &str,
    ) -> Result<Option<ObservationSnapshot>, StoreError> {
        self.inner.get_snapshot(consumer_id, snapshot_epoch).await
    }
    async fn put_manifest(&self, manifest: &MechanismManifest) -> Result<(), StoreError> {
        self.inner.put_manifest(manifest).await
    }
    async fn get_manifest(
        &self,
        mechanism_sha256: &str,
    ) -> Result<Option<MechanismManifest>, StoreError> {
        self.inner.get_manifest(mechanism_sha256).await
    }
    async fn put_artifact(&self, artifact: &ExecutionArtifact) -> Result<String, StoreError> {
        self.inner.put_artifact(artifact).await
    }
    async fn get_artifact(
        &self,
        artifact_sha256: &str,
    ) -> Result<Option<ExecutionArtifact>, StoreError> {
        self.inner.get_artifact(artifact_sha256).await
    }
    async fn journal(
        &self,
        after_sequence: u64,
        limit: usize,
    ) -> Result<Vec<JournalRecord>, StoreError> {
        self.inner.journal(after_sequence, limit).await
    }

    async fn journal_high_water(&self) -> Result<u64, StoreError> {
        self.inner.journal_high_water().await
    }
}

// ---------------------------------------------------------------------------

#[tokio::test]
async fn a_registered_application_and_its_owning_tenant_survive_a_restart() {
    let store = TestStore::default();

    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
    }

    // A genuinely new service over the same store.
    let restarted = PersistedService::start(config(), store).await.unwrap();
    let record = restarted
        .service()
        .registry()
        .application(&ApplicationId::new(APPLICATION).unwrap())
        .unwrap();
    assert_eq!(record.owning_tenant().as_str(), TENANT);
    assert_eq!(restarted.service().registry().tenant_count(), 1);
}

/// The guarantee the registry contract calls release-blocking, across a process boundary.
#[tokio::test]
async fn a_tombstoned_identifier_is_still_reserved_after_a_restart() {
    let store = TestStore::default();

    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
        let (_same_instance, maintenance) = RataHqService::start(config()).unwrap();
        service
            .commit(|service| tombstone(service, &maintenance))
            .await
            .unwrap();
    }

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert!(
        restarted
            .service()
            .registry()
            .is_reserved(&ApplicationId::new(APPLICATION).unwrap()),
        "a tombstone must outlive the process that created it"
    );
    assert!(
        restarted
            .service()
            .registry()
            .application(&ApplicationId::new(APPLICATION).unwrap())
            .is_none(),
        "the record is gone; only the reservation remains"
    );
    // That the reservation still REFUSES a re-registration is proved on a restored registry in
    // `ratahq-tenancy`: attempting it here would need either post-handoff maintenance or a
    // session, which does not survive a restart.
}

#[tokio::test]
async fn a_first_run_against_an_empty_store_starts_with_an_empty_registry() {
    let service = PersistedService::start(config(), TestStore::default())
        .await
        .unwrap();
    assert_eq!(service.service().registry().application_count(), 0);
    assert!(!service.is_poisoned());
}

#[tokio::test]
async fn a_failed_durable_write_poisons_the_service_rather_than_serving_divergent_state() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    store.start_failing();
    let error = genesis_result(&mut service).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::PersistenceFailed { .. }),
        "{error:?}"
    );
    assert!(service.is_poisoned());

    // The candidate stayed detached even though the instance must stop.
    assert_eq!(service.service().registry().tenant_count(), 0);

    let next = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(matches!(next, ServiceError::Poisoned), "{next:?}");
}

/// An adapter-proven pre-commit failure needs no readback and no in-process retry: nothing can
/// have landed, so it is refused as retryable after one attempt and does not poison.
#[tokio::test]
async fn a_write_the_store_proves_never_committed_is_retryable_after_one_attempt() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis_service(&mut service).await;
    let calls_before = store.put_calls();

    store.set_fault(Fault::NotCommitted);
    let error = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::PersistenceRetryable { .. }),
        "{error:?}"
    );
    assert_eq!(store.put_calls(), calls_before + 1, "no in-process retry");
    assert!(!service.is_poisoned());
    assert_eq!(service.revision(), Some(SnapshotRevision(1)));
    assert_eq!(service.service().registry().tenant_count(), 1);

    store.set_fault(Fault::None);
    service.commit(|_| Ok(())).await.unwrap();
    assert_eq!(service.revision(), Some(SnapshotRevision(2)));
}

/// A readback that saw the write absent does not settle an attempt whose COMMIT may have been
/// sent: that commit can still land later. So a proven pre-commit failure on a LATER attempt is
/// not proof for the whole write; it stays ambiguous and poisons rather than reporting
/// retryable while durable truth may move under the checkpoint.
#[tokio::test]
async fn a_pre_commit_failure_after_an_unknown_commit_outcome_still_poisons() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis_service(&mut service).await;

    store.set_fault(Fault::FailThenNotCommitted);
    let error = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::PersistenceUnobservable { .. }),
        "{error:?}"
    );
    assert!(service.is_poisoned());
    assert_eq!(service.revision(), Some(SnapshotRevision(1)));
}

/// The contract's other half: when the write fails ambiguously AND the store cannot be read
/// back, this instance cannot tell whether the change landed. It poisons, refuses every later
/// command, and never installs the candidate; only a restart settles durable truth.
#[tokio::test]
async fn a_truly_ambiguous_commit_still_poisons_the_service() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis_service(&mut service).await;

    store.set_fault(Fault::FailAndBlindObservation);
    let error = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::PersistenceUnobservable { .. }),
        "{error:?}"
    );
    assert!(service.is_poisoned());
    assert_eq!(
        service.health().status(),
        ratahq_service::PersistenceStatus::Poisoned
    );
    assert_eq!(service.revision(), Some(SnapshotRevision(1)));

    // Recovery of the store does not un-poison the instance.
    store.set_fault(Fault::None);
    let next = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(matches!(next, ServiceError::Poisoned), "{next:?}");
}

#[tokio::test]
async fn a_poisoned_services_lost_work_is_gone_after_the_restart_that_clears_it() {
    let store = TestStore::default();
    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        store.start_failing();
        genesis_result(&mut service).await.unwrap_err();
        assert_eq!(service.service().registry().tenant_count(), 0);
    }

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert!(!restarted.is_poisoned());
    assert_eq!(
        restarted.service().registry().tenant_count(),
        0,
        "the write never landed, so the restart must not resurrect it"
    );
}

#[tokio::test]
async fn a_command_that_refuses_writes_nothing_and_does_not_poison() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    let error = service.commit(|_| Ok(())).await.unwrap_err();
    assert!(matches!(error, ServiceError::GenesisRequired), "{error:?}");
    assert!(!service.is_poisoned());
    assert!(
        store
            .get_service_snapshot(&OperatorPrincipal::new(OPERATOR).unwrap())
            .await
            .unwrap()
            .is_none(),
        "a refused command must leave no durable trace"
    );
}

/// Starting empty because durable state looked wrong would free every tombstoned identifier for
/// reuse. It refuses instead.
#[tokio::test]
async fn durable_state_that_does_not_verify_refuses_at_start_rather_than_starting_empty() {
    let store = TestStore::default();
    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
    }

    let error = PersistedService::start(config_with_foreign_registry_key(), store.clone())
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            ServiceError::Tenancy(ratahq_tenancy::TenancyError::SnapshotSignatureInvalid { .. })
        ),
        "{error:?}"
    );

    // And a tampered snapshot, which is the same refusal from the other direction.
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let mut stored = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    let mut sealed =
        ratahq_service::service::SealedServiceState::from_bytes(&stored.snapshot.snapshot_bytes)
            .unwrap();
    sealed.registry.snapshot[10] ^= 0x01;
    sealed.revision = SnapshotRevision(stored.revision.0 + 1);
    stored.snapshot.snapshot_bytes = sealed.to_bytes().unwrap();
    store
        .put_service_snapshot(&operator, &stored.snapshot, Some(stored.revision))
        .await
        .unwrap();

    let error = PersistedService::start(config(), store).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::DirectorySignatureInvalid { .. }),
        "{error:?}"
    );
}

// ---------------------------------------------------------------------------
// A reported write failure is not proof the write failed.
// ---------------------------------------------------------------------------

/// The sharp edge in production: the backend commits, then the acknowledgement is lost.
///
/// Trusting the error would refuse a command that is durably applied, and poison a healthy
/// service. Reading the store back settles it.
#[tokio::test]
async fn a_write_that_commits_and_then_reports_failure_is_recognised_as_success() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    store.set_fault(Fault::CommitThenReportFailure);
    genesis_service(&mut service).await;

    assert!(
        !service.is_poisoned(),
        "a committed change must not poison the service"
    );

    // And it really is durable: a restart finds it.
    store.set_fault(Fault::None);
    drop(service);
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.service().registry().tenant_count(), 1);
}

#[tokio::test]
async fn a_transient_write_failure_is_retried_rather_than_poisoning() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    store.set_fault(Fault::FailTimes(1));
    genesis_service(&mut service).await;

    assert!(!service.is_poisoned());
    assert!(
        store.put_calls() >= 2,
        "the first attempt failed, so a second must have been made"
    );
}

/// When observation says the change is absent, the refusal is allowed to claim that.
#[tokio::test]
async fn a_confirmed_absent_change_refuses_with_the_variant_that_proves_absence() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    store.set_fault(Fault::FailWithoutCommitting);
    let error = genesis_result(&mut service).await.unwrap_err();

    assert!(
        matches!(error, ServiceError::PersistenceFailed { .. }),
        "{error:?}"
    );
    assert!(service.is_poisoned());
    assert_eq!(
        store.put_calls(),
        ratahq_service::persistence::MAX_WRITE_ATTEMPTS,
        "every attempt must be spent before giving up"
    );
}

/// When the store cannot be read back, the refusal must NOT claim the change is absent.
#[tokio::test]
async fn an_unobservable_store_refuses_with_a_variant_that_claims_nothing() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    store.set_fault(Fault::FailAndBlindObservation);
    let error = genesis_result(&mut service).await.unwrap_err();

    assert!(
        matches!(error, ServiceError::PersistenceUnobservable { .. }),
        "a refusal that cannot prove absence must say so: {error:?}"
    );
    assert!(service.is_poisoned());
}

// ---------------------------------------------------------------------------
// The fence. `&mut self` serializes commits within ONE service value; it says nothing about a
// second service against the same operator row.
// ---------------------------------------------------------------------------

/// Two services submitting the exact same genesis treat the durable bytes as idempotent.
#[tokio::test]
async fn an_overlapping_exact_genesis_observes_the_same_durable_publication() {
    let store = TestStore::default();

    let mut first = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    // Both started from the same durable state — the overlapping-restart shape.
    let mut second = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    genesis_service(&mut first).await;
    assert_eq!(first.revision(), Some(ratahq_store::SnapshotRevision(1)));

    let receipt = genesis_result(&mut second).await.unwrap();
    assert_eq!(receipt.publication_revision(), SnapshotRevision(1));
    assert!(!second.is_poisoned());
    assert_eq!(second.service().registry().application_count(), 1);

    // The first writer's state is intact and still at its own revision.
    let durable = store
        .get_service_snapshot(&OperatorPrincipal::new(OPERATOR).unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(durable.revision, ratahq_store::SnapshotRevision(1));

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        restarted.service().registry().application_count(),
        1,
        "the fenced writer must not have removed the first writer's application"
    );
}

#[tokio::test]
async fn a_fenced_write_is_not_retried_because_retrying_is_the_clobber() {
    let store = TestStore::default();
    let mut genesis = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis_service(&mut genesis).await;
    drop(genesis);
    let mut first = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let mut second = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    let (_same_instance, maintenance) = RataHqService::start(config()).unwrap();
    first
        .commit(|service| {
            service
                .registry_administration(&maintenance)?
                .register_tenant(
                    second_tenant_record(),
                    RegistryRole::TenantApplicationAdministrator,
                )
                .map_err(ServiceError::from)
        })
        .await
        .unwrap();
    let calls_before = store.put_calls();

    second.commit(|_| Ok(())).await.unwrap_err();

    assert_eq!(
        store.put_calls() - calls_before,
        1,
        "a conflict must cost exactly one attempt; retrying would overwrite the other writer"
    );
}

#[tokio::test]
async fn each_successful_commit_advances_the_durable_revision() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    assert_eq!(service.revision(), None);
    genesis_service(&mut service).await;
    assert_eq!(service.revision(), Some(ratahq_store::SnapshotRevision(1)));

    // Identical content still advances: the fence tracks writes, not changes.
    service.commit(|_| Ok(())).await.unwrap();
    assert_eq!(service.revision(), Some(ratahq_store::SnapshotRevision(2)));

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        restarted.revision(),
        Some(ratahq_store::SnapshotRevision(2)),
        "a restart resumes at the durable revision, so its next write is fenced correctly"
    );
}

/// A fenced write is a conflict on its own evidence.
///
/// The store's fence is what protects state; this arm is what makes the refusal *accurate*.
/// With the store unreadable, a service that fell through to observation would report
/// `PersistenceUnobservable` — "I cannot tell" — when the store already told it exactly what
/// happened.
#[tokio::test]
async fn a_fenced_write_is_reported_as_a_conflict_without_needing_to_observe_the_store() {
    let store = TestStore::default();
    let mut genesis = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis_service(&mut genesis).await;
    drop(genesis);
    let mut first = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let mut second = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    let (_same_instance, maintenance) = RataHqService::start(config()).unwrap();
    first
        .commit(|service| {
            service
                .registry_administration(&maintenance)?
                .register_tenant(
                    second_tenant_record(),
                    RegistryRole::TenantApplicationAdministrator,
                )
                .map_err(ServiceError::from)
        })
        .await
        .unwrap();
    store.set_fault(Fault::BlindObservationOnly);

    let error = second.commit(|_| Ok(())).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::PersistenceConflict { .. }),
        "the fence already answered the question; the refusal must not claim ignorance: {error:?}"
    );
}

/// The reported divergence: a multi-effect closure whose first effect succeeds and whose second
/// refuses. The whole closure must leave nothing behind — otherwise the NEXT successful commit
/// seals and persists an effect from a command that reported failure.
#[tokio::test]
async fn a_multi_effect_command_that_refuses_leaves_nothing_for_a_later_commit_to_persist() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    genesis_service(&mut service).await;
    let (_same_instance, maintenance) = RataHqService::start(config()).unwrap();
    let error = service
        .commit(|service| {
            // First effect succeeds.
            service
                .registry_administration(&maintenance)?
                .register_tenant(
                    second_tenant_record(),
                    RegistryRole::TenantApplicationAdministrator,
                )?;
            // Second refuses: the same tenant, again.
            service
                .registry_administration(&maintenance)?
                .register_tenant(
                    second_tenant_record(),
                    RegistryRole::TenantApplicationAdministrator,
                )?;
            Ok(())
        })
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            ServiceError::Tenancy(ratahq_tenancy::TenancyError::TenantAlreadyExists { .. })
        ),
        "{error:?}"
    );
    assert!(
        !service.is_poisoned(),
        "a refused command is not a write failure"
    );
    assert_eq!(
        service.service().registry().tenant_count(),
        1,
        "the succeeded-then-refused effect must have been rolled back"
    );

    // The decisive part: a later successful commit must not carry the refused work into
    // durable state.
    service.commit(|_| Ok(())).await.unwrap();
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        restarted.service().registry().tenant_count(),
        1,
        "an effect from a refused command must never become durable"
    );
}

// ---------------------------------------------------------------------------
// The bypass doors, closed.
// ---------------------------------------------------------------------------

/// A token minted by one service must not open another.
///
/// The token used to be a zero-sized unit type, so starting a throwaway service produced a
/// token that worked on every other one. No forgery was needed — just a second `start`.
#[tokio::test]
async fn a_maintenance_token_from_one_service_does_not_open_another() {
    let mut foreign_config = config();
    // A different operator, therefore different custody, therefore a different authority.
    foreign_config.custody.identity_snapshot = [21u8; 32];
    foreign_config.custody.authn_snapshot = [22u8; 32];
    foreign_config.custody.authz_snapshot = [23u8; 32];
    foreign_config.custody.session_signing = [24u8; 32];
    foreign_config.custody.directory_snapshot = [25u8; 32];
    foreign_config.custody.registry_snapshot = [26u8; 32];

    let (_foreign, foreign_token) = RataHqService::start(foreign_config).unwrap();
    let (mut ours, _our_token) = RataHqService::start(config()).unwrap();

    let error = ours.registry_administration(&foreign_token).unwrap_err();
    assert!(
        matches!(error, ServiceError::MaintenanceTokenForeign),
        "a foreign token must not open this service: {error:?}"
    );

    for outcome in [
        ours.policy_administration(&foreign_token).err(),
        ours.session_administration(&foreign_token).err(),
    ] {
        assert!(
            matches!(outcome, Some(ServiceError::MaintenanceTokenForeign)),
            "every administration accessor must check the token"
        );
    }
}

/// Typed genesis is idempotent only for the exact committed attempt and plan.
#[tokio::test]
async fn genesis_is_exactly_idempotent_and_refuses_a_second_attempt() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    let first = genesis_result(&mut service).await.unwrap();
    let retry = genesis_result(&mut service).await.unwrap();
    assert_eq!(retry, first);

    let error = service
        .genesis(
            genesis_plan(),
            AttemptId::new("attempt-genesis-other").unwrap(),
            TenancySeconds(2_000),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(error, ServiceError::GenesisApprovalMismatch),
        "a second attempt must not reopen genesis: {error:?}"
    );

    // The ordinary pipeline still works — closing the door does not close the service.
    assert!(service.commit(|_| Ok(())).await.is_ok());
}

/// Validation refusal occurs before a candidate exists and does not poison a later valid call.
#[tokio::test]
async fn a_pre_stage_genesis_refusal_does_not_poison_the_instance() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    let error = service
        .genesis(
            genesis_plan(),
            AttemptId::new("attempt-genesis-durable").unwrap(),
            TenancySeconds(10_001),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            ServiceError::Tenancy(ratahq_tenancy::TenancyError::GenesisPlanExpired { .. })
        ),
        "{error:?}"
    );
    assert!(!service.is_poisoned());
    genesis_service(&mut service).await;
}

/// Genesis is a property of durable state, not of one object's history.
#[tokio::test]
async fn a_restart_does_not_reopen_genesis_over_committed_state() {
    let store = TestStore::default();
    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
    }

    // A genuinely new process over the same durable state.
    let mut restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(
        restarted.service().registry().tenant_count(),
        1,
        "the restart loaded the genesis state"
    );

    let error = restarted
        .genesis(
            genesis_plan(),
            AttemptId::new("attempt-after-restart").unwrap(),
            TenancySeconds(2_000),
        )
        .await
        .unwrap_err();

    assert!(
        matches!(error, ServiceError::GenesisApprovalMismatch),
        "a restart must not admit a second genesis: {error:?}"
    );
}

/// The typed genesis operation is open on genuinely empty durable state.
#[tokio::test]
async fn genesis_is_open_on_empty_durable_state() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store).await.unwrap();
    assert!(genesis_result(&mut service).await.is_ok());
}

// ---------------------------------------------------------------------------
// The freshness anchor: a sealed whole state binds the store revision it was sealed at.
//
// Restores are fresh when the store is reachable and the revision is current — and these
// tests name both halves of that sentence: an older sealed state refuses, an unreachable
// store refuses, and a seal taken before any revision exists refuses.
// ---------------------------------------------------------------------------

/// Register the second tenant through a commit, using a token minted by a service started
/// from the SAME custody AND the SAME configured instance id. Under instance binding, same
/// secrets alone no longer suffice: acceptance depends on the same custody and the same
/// configured instance id, which is what lets the durable revision advance a second time here.
async fn advance_with_second_tenant(store: &TestStore) -> SnapshotRevision {
    let (_bare, token) = RataHqService::start(config()).unwrap();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .commit(|service| {
            service
                .registry_administration(&token)?
                .register_tenant(
                    second_tenant_record(),
                    RegistryRole::TenantApplicationAdministrator,
                )
                .map_err(ServiceError::from)
        })
        .await
        .unwrap();
    service.revision().unwrap()
}

#[tokio::test]
async fn a_sealed_state_restores_when_its_revision_is_the_stores_current_one() {
    let store = TestStore::default();
    let sealed = {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
        service.seal_state().unwrap()
    };

    let restored = PersistedService::restore_sealed_state(config(), &store, &sealed)
        .await
        .unwrap();
    assert_eq!(restored.registry().tenant_count(), 1);
    assert_eq!(restored.registry().application_count(), 1);
}

#[tokio::test]
async fn an_older_sealed_state_refuses_once_the_store_revision_has_moved_on() {
    let store = TestStore::default();

    // Sealed at revision 1.
    let older_sealed = {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
        service.seal_state().unwrap()
    };

    // The store moves to revision 2 with newer content.
    assert_eq!(
        advance_with_second_tenant(&store).await,
        SnapshotRevision(2)
    );

    let error = PersistedService::restore_sealed_state(config(), &store, &older_sealed)
        .await
        .unwrap_err();
    assert!(
        matches!(error, ServiceError::StaleSealedState { .. }),
        "a sealed state behind the store's revision must refuse: {error:?}"
    );

    // The refusal left the newer durable state untouched.
    let after = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(after.service().registry().tenant_count(), 2);
}

/// An unreachable store cannot supply a current revision, so the restore refuses instead of
/// skipping the comparison. "Could not check" is never reported as "checked".
#[tokio::test]
async fn a_sealed_state_restore_refuses_when_the_store_cannot_be_read() {
    let store = TestStore::default();
    let sealed = {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
        service.seal_state().unwrap()
    };

    store.set_fault(Fault::FailAndBlindObservation);
    let error = PersistedService::restore_sealed_state(config(), &store, &sealed)
        .await
        .unwrap_err();
    assert!(
        matches!(error, ServiceError::DurableStateUnreadable { .. }),
        "an unreachable store must refuse the restore, not skip the revision check: {error:?}"
    );
}

/// A store with no snapshot has no current revision for a sealed state to match.
#[tokio::test]
async fn a_sealed_state_restore_refuses_against_a_store_that_holds_nothing() {
    let store = TestStore::default();
    // A sealed state from another, seeded store — same operator, so the restore is attempted
    // against the empty one.
    let sealed = {
        let mut service = PersistedService::start(config(), TestStore::default())
            .await
            .unwrap();
        genesis_service(&mut service).await;
        service.seal_state().unwrap()
    };

    let error = PersistedService::restore_sealed_state(config(), &store, &sealed)
        .await
        .unwrap_err();
    assert!(
        matches!(error, ServiceError::StaleSealedState { .. }),
        "{error:?}"
    );
}

/// No revision, no seal: a service that has neither read nor written a durable revision has
/// nothing to anchor the freshness check to, and refuses rather than minting an anchor-less
/// sealed state.
#[tokio::test]
async fn a_seal_before_any_durable_revision_refuses_for_lack_of_an_anchor() {
    let service = PersistedService::start(config(), TestStore::default())
        .await
        .unwrap();
    let error = service.seal_state().unwrap_err();
    assert!(
        matches!(error, ServiceError::StartRefused { .. }),
        "{error:?}"
    );
}

// ---------------------------------------------------------------------------
// Guarantee probes.
//
// Each probe performs a forbidden act and then asserts the resulting state — never WHICH
// error came back. The probes here read domain state directly: what the service and the
// store HOLD after the attack, and what any restored service holds. Where a probe asserts
// that a forbidden object was never constructed (a restore that must produce no service),
// it reads that absence from the call's outcome — the outcome IS the absence — without ever
// reading the error's identity. `scripts/falsify_guards.py` reruns them with guards
// disabled; a probe that stays green under a mutation proves the mutated line does not
// carry the guarantee. Error variants are proved by the ordinary tests above, not here.
// ---------------------------------------------------------------------------

fn second_tenant_record() -> TenantRecord {
    TenantRecord::new(TenantRecordWire {
        tenant: TenantId::new("tenant-durable-two").unwrap(),
        kind: TenantKind::Ordinary,
        display: display(),
        accountable_operator: OperatorReference::new("operator-north").unwrap(),
        created_at: TenancySeconds(1_000),
    })
    .unwrap()
}

#[tokio::test]
async fn probe_a_restart_leaves_no_genesis_bypass_to_spend() {
    let store = TestStore::default();
    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
    }

    // The attack: a genuinely new process over the same durable state submits another genesis
    // attempt. Outcome ignored; only the state afterwards matters.
    let mut restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let _ = restarted
        .genesis(
            genesis_plan(),
            AttemptId::new("attempt-probe-second").unwrap(),
            TenancySeconds(2_000),
        )
        .await;

    assert_eq!(
        restarted.service().registry().tenant_count(),
        1,
        "the restarted service must hold only the tenant from the real genesis"
    );

    let after = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        after.service().registry().tenant_count(),
        1,
        "nothing from the second genesis attempt may be durable"
    );
}

#[tokio::test]
async fn probe_a_refused_commands_effects_never_become_durable() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    genesis_service(&mut service).await;
    let (_same_instance, maintenance) = RataHqService::start(config()).unwrap();

    // The attack: an ordinary post-genesis command that mutates and then refuses.
    let _ = service
        .commit(|service| {
            service
                .registry_administration(&maintenance)?
                .register_tenant(
                    second_tenant_record(),
                    RegistryRole::TenantApplicationAdministrator,
                )?;
            Err::<(), _>(ServiceError::EnrolmentRefused {
                detail: "refused after mutating".to_owned(),
            })
        })
        .await;

    assert_eq!(
        service.service().registry().tenant_count(),
        1,
        "the refused command's effect must be rolled back in memory"
    );

    // The decisive readout: a later successful commit must carry nothing of it into durable
    // state.
    service.commit(|_| Ok(())).await.unwrap();
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        restarted.service().registry().tenant_count(),
        1,
        "an effect from a refused command must never become durable"
    );
}

#[test]
fn probe_a_foreign_maintenance_token_changes_nothing() {
    let mut foreign_config = config();
    foreign_config.custody.identity_snapshot = [31u8; 32];
    foreign_config.custody.authn_snapshot = [32u8; 32];
    foreign_config.custody.authz_snapshot = [33u8; 32];
    foreign_config.custody.session_signing = [34u8; 32];
    foreign_config.custody.directory_snapshot = [35u8; 32];
    foreign_config.custody.registry_snapshot = [36u8; 32];
    let (_foreign, foreign_token) = RataHqService::start(foreign_config).unwrap();
    let (mut ours, _our_token) = RataHqService::start(config()).unwrap();

    // The attack: spend the foreign token on the registry door and, if it opens, mutate.
    if let Ok(registry) = ours.registry_administration(&foreign_token) {
        let _ = registry.register_tenant(
            tenant_record(),
            RegistryRole::TenantApplicationAdministrator,
        );
    }

    assert_eq!(
        ours.registry().tenant_count(),
        0,
        "a foreign token must not have opened the registry"
    );
}

/// Two services started from IDENTICAL custody secrets are the same key authority — but they
/// are distinct running instances, and they must not share a maintenance token.
///
/// The token's binding folds the operator-supplied instance id into the authority digest, so
/// distinct instance ids derive distinct tokens. What the code holds is exactly that:
/// DISTINCT instance ids ⇒ distinct tokens, because distinct derivation inputs cannot
/// collide under the digest. What it does NOT hold is the uniqueness of the ids themselves —
/// two deployments handed the same id and the same secrets still share a token; that half is
/// deployment-held.
///
/// The probe performs the forbidden act — spends service A's token on service B's
/// administration door and, if it opens, registers the attacker's tenant — and then asserts
/// what service B HOLDS. It never asserts which error came back.
#[test]
fn probe_identical_custody_with_distinct_instance_ids_does_not_share_a_token() {
    // Identical custody secrets, distinct instance ids.
    let mut config_a = config();
    config_a.instance_id = InstanceId::new("instance-alpha").unwrap();
    let mut config_b = config();
    config_b.instance_id = InstanceId::new("instance-beta").unwrap();
    let (mut service_a, token_a) = RataHqService::start(config_a).unwrap();
    let (mut service_b, token_b) = RataHqService::start(config_b).unwrap();

    // Service A seeds its own registry with its own token.
    if let Ok(registry) = service_a.registry_administration(&token_a) {
        let _ = registry.register_tenant(
            tenant_record(),
            RegistryRole::TenantApplicationAdministrator,
        );
    }
    assert!(
        service_a
            .registry()
            .tenant(&TenantId::new(TENANT).unwrap())
            .is_some(),
        "service A's own token must open its own registry and seed the tenant"
    );

    // The attack: spend service A's token on service B's administration door and, if it
    // opens, register the attacker's tenant.
    if let Ok(registry) = service_b.registry_administration(&token_a) {
        let _ = registry.register_tenant(
            tenant_record_for("tenant-attacker"),
            RegistryRole::TenantApplicationAdministrator,
        );
    }

    // Service B's resulting state: no mutation landed.
    assert_eq!(
        service_b.registry().tenant_count(),
        0,
        "service A's token must not have opened service B's registry: the two instances \
         share custody secrets, but their instance ids differ"
    );
    assert!(
        service_b
            .registry()
            .tenant(&TenantId::new("tenant-attacker").unwrap())
            .is_none(),
        "the attacker's tenant must not resolve on service B"
    );

    // And service B's own token still opens B: the refusal above is the foreign instance
    // binding, not the door being closed to everyone.
    service_b
        .registry_administration(&token_b)
        .unwrap()
        .register_tenant(
            tenant_record_for("tenant-expected"),
            RegistryRole::TenantApplicationAdministrator,
        )
        .unwrap();
    assert!(
        service_b
            .registry()
            .tenant(&TenantId::new("tenant-expected").unwrap())
            .is_some(),
        "service B under its own token must still resolve the expected tenant"
    );
}

/// A complete OLDER sealed state must never become what the system resolves once the store
/// has moved on.
///
/// The probe runs the attack twice. First the older state as-is against the newer current
/// revision. Then the same state with its revision field rewritten to the current one — the
/// form that only fails because the revision is INSIDE the signed binding; a field merely
/// beside it could be swapped while every signature still verified. Outcomes are ignored;
/// the probe asserts what any restored service HOLDS and what the durable store still
/// resolves — never which error came back.
#[tokio::test]
async fn probe_an_older_sealed_state_never_resolves_over_the_newer_durable_state() {
    let store = TestStore::default();
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();

    // Revision 1: one tenant and its application, sealed whole.
    let older_sealed = {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        genesis_service(&mut service).await;
        service.seal_state().unwrap()
    };

    // Revision 2: a second tenant becomes the newer durable content.
    assert_eq!(
        advance_with_second_tenant(&store).await,
        SnapshotRevision(2)
    );
    let current = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap()
        .revision;

    // The attack: install the older state — as-is, and with its revision rewritten to the
    // store's current one.
    let mut rewritten = older_sealed.clone();
    rewritten.revision = current;
    for candidate in [&rewritten, &older_sealed] {
        if let Ok(restored) =
            PersistedService::restore_sealed_state(config(), &store, candidate).await
        {
            assert_eq!(
                restored.registry().tenant_count(),
                2,
                "an older sealed state must never be what a restore resolves: the store \
                 holds two tenants, this restored state would serve a different registry"
            );
        }
    }

    // And the durable state still resolves the NEWER content, whatever the attack returned.
    let after = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        after.service().registry().tenant_count(),
        2,
        "the newer tenant must still be what the durable registry holds"
    );
    assert_eq!(
        after.revision(),
        Some(SnapshotRevision(2)),
        "the store must still be at the revision the older state tried to supersede"
    );
    assert!(
        after
            .service()
            .registry()
            .application(&ApplicationId::new(APPLICATION).unwrap())
            .is_some(),
        "the newer registry still holds the application the older seal also named"
    );
}
