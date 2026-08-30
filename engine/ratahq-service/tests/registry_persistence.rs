//! The durable boundary: does a registry actually survive a restart, and what happens when the
//! write fails?
//!
//! These tests restart the service for real — a fresh `PersistedService` over the same store —
//! rather than asserting on a seal/restore round trip in memory. A round trip proves the bytes
//! are reversible; only a restart proves the loop is wired.

#![allow(clippy::unwrap_used)]

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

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
    PersistedService, ServiceConfig, ServiceError,
    custody::CustodyMaterial,
    service::{MaintenanceToken, RataHqService},
};
use ratahq_store::{
    JournalRecord, SealedRegistrySnapshot, SnapshotRevision, Store, StoreError,
    StoredRegistrySnapshot, memory::InMemoryStore,
};
use ratahq_tenancy::{
    domain::{
        ApplicationId, ApplicationLifecycleState, AssuranceTierId, AttemptId, ConsequenceClass,
        CredentialReference, Environment, IntegrationCapabilityId, OperatorReference,
        PolicyVersion, QuotaClass, QuotaProfileId, RegistryRole, ResidencyProfileId, TenantId,
        TenantKind, TransitionReason, UnixSeconds as TenancySeconds,
    },
    lifecycle::RecordedApprovals,
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        QuotaProfile, QuotaProfileWire, TenantRecord, TenantRecordWire,
    },
    registry::{RegisterApplication, TransitionApplication},
};

const OPERATOR: &str = "operator-principal";
const TENANT: &str = "tenant-durable";
const APPLICATION: &str = "app-durable";
const CREDENTIAL: &str = "cred-durable";

fn config() -> ServiceConfig {
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        control_scope: (
            ratahq_authz::TenantId::new("tenant-control").unwrap(),
            ratahq_authz::ApplicationId::new("app-control").unwrap(),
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
    let mut ceilings = BTreeMap::new();
    for class in QuotaClass::ALL {
        ceilings.insert(class, 100);
    }
    QuotaProfile::new(QuotaProfileWire {
        profile: QuotaProfileId::new("standard").unwrap(),
        ceilings,
    })
    .unwrap()
}

fn tenant_record() -> TenantRecord {
    TenantRecord::new(TenantRecordWire {
        tenant: TenantId::new(TENANT).unwrap(),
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

fn registration() -> RegisterApplication {
    RegisterApplication {
        record: application_record(),
        attempt: AttemptId::new("attempt-durable").unwrap(),
        credential: CredentialReference::new(CREDENTIAL).unwrap(),
        credential_expires_at: None,
        now: TenancySeconds(2_000),
        actor_role: RegistryRole::TenantApplicationAdministrator,
    }
}

/// Register a tenant and an application directly on the service.
///
/// These tests are about the durable boundary, not the session pipeline — which
/// `owning_service_journey.rs` covers — so they drive the registry through the service's own
/// `&mut` registry administration rather than standing up a full login ceremony.
fn seed(service: &mut RataHqService, maintenance: &MaintenanceToken) -> Result<(), ServiceError> {
    service
        .registry_administration(maintenance)?
        .register_tenant(
            tenant_record(),
            RegistryRole::TenantApplicationAdministrator,
        )?;
    service
        .registry_administration(maintenance)?
        .register_application(registration())?;
    Ok(())
}

fn tombstone(
    service: &mut RataHqService,
    maintenance: &MaintenanceToken,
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
    async fn put_registry_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedRegistrySnapshot,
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
                    .put_registry_snapshot(operator, snapshot, expected)
                    .await
            }
            Fault::CommitThenReportFailure => {
                self.inner
                    .put_registry_snapshot(operator, snapshot, expected)
                    .await?;
                Err(injected())
            }
            Fault::FailWithoutCommitting | Fault::FailAndBlindObservation => Err(injected()),
            Fault::BlindObservationOnly => {
                self.inner
                    .put_registry_snapshot(operator, snapshot, expected)
                    .await
            }
            Fault::FailTimes(remaining) => {
                if remaining == 0 {
                    self.inner
                        .put_registry_snapshot(operator, snapshot, expected)
                        .await
                } else {
                    *self.fault.lock().unwrap() = Fault::FailTimes(remaining - 1);
                    Err(injected())
                }
            }
        }
    }

    async fn get_registry_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredRegistrySnapshot>, StoreError> {
        let fault = *self.fault.lock().unwrap();
        if fault == Fault::FailAndBlindObservation || fault == Fault::BlindObservationOnly {
            return Err(StoreError::Backend {
                reason: "injected read failure".to_owned(),
            });
        }
        self.inner.get_registry_snapshot(operator).await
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
}

// ---------------------------------------------------------------------------

#[tokio::test]
async fn a_registered_application_and_its_owning_tenant_survive_a_restart() {
    let store = TestStore::default();

    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        service.bootstrap(seed).await.unwrap();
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
        // One bootstrap call: the door is one-shot, so everything genesis needs happens in it.
        service
            .bootstrap(|service, maintenance| {
                seed(service, maintenance)?;
                tombstone(service, maintenance)
            })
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
    // `ratahq-tenancy`: attempting it here would need either a bootstrap, which is now refused
    // on non-empty state, or a session, which does not survive a restart.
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
    let error = service.bootstrap(seed).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::PersistenceFailed { .. }),
        "{error:?}"
    );
    assert!(service.is_poisoned());

    // The command DID take effect in memory. That is exactly why the service must stop.
    assert_eq!(service.service().registry().tenant_count(), 1);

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
        service.bootstrap(seed).await.unwrap_err();
        assert_eq!(service.service().registry().tenant_count(), 1);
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

    let error = service
        .bootstrap(|service, maintenance| {
            service
                .registry_administration(maintenance)?
                .register_application(registration())
                .map_err(ServiceError::from)
        })
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            ServiceError::Tenancy(ratahq_tenancy::TenancyError::TenantNotFound { .. })
        ),
        "{error:?}"
    );
    assert!(!service.is_poisoned());
    assert!(
        store
            .get_registry_snapshot(&OperatorPrincipal::new(OPERATOR).unwrap())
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
        service.bootstrap(seed).await.unwrap();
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
        .get_registry_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    stored.snapshot.snapshot_bytes[10] ^= 0x01;
    store
        .put_registry_snapshot(&operator, &stored.snapshot, Some(stored.revision))
        .await
        .unwrap();

    let error = PersistedService::start(config(), store).await.unwrap_err();
    assert!(
        matches!(
            error,
            ServiceError::Tenancy(ratahq_tenancy::TenancyError::SnapshotSignatureInvalid { .. })
        ),
        "{error:?}"
    );
}

/// The limitation, tested so it cannot quietly become folklore that everything persists.
#[tokio::test]
async fn nothing_but_the_registry_survives_a_restart() {
    let store = TestStore::default();
    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        service.bootstrap(seed).await.unwrap();
        assert!(service.service().directory().is_empty());
    }

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        restarted.service().registry().application_count(),
        1,
        "the registry survives"
    );
    assert!(
        restarted.service().directory().is_empty(),
        "the principal directory does not: a restarted service has no enrolments"
    );
    assert_eq!(
        restarted.service().identity().events().len(),
        0,
        "and no identity history"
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
    service.bootstrap(seed).await.unwrap();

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
    service.bootstrap(seed).await.unwrap();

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
    let error = service.bootstrap(seed).await.unwrap_err();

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
    let error = service.bootstrap(seed).await.unwrap_err();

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

/// Two services, one durable row. Without the fence the second silently discards the first.
#[tokio::test]
async fn a_second_writer_is_fenced_out_rather_than_clobbering_the_first() {
    let store = TestStore::default();

    let mut first = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    // Both started from the same durable state — the overlapping-restart shape.
    let mut second = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    first.bootstrap(seed).await.unwrap();
    assert_eq!(first.revision(), Some(ratahq_store::SnapshotRevision(1)));

    let error = second
        .bootstrap(|service, maintenance| {
            service
                .registry_administration(maintenance)?
                .register_tenant(
                    tenant_record(),
                    RegistryRole::TenantApplicationAdministrator,
                )
                .map_err(ServiceError::from)
        })
        .await
        .unwrap_err();

    assert!(
        matches!(error, ServiceError::PersistenceConflict { .. }),
        "the second writer must be fenced, not merged: {error:?}"
    );
    assert!(second.is_poisoned());

    // The first writer's state is intact and still at its own revision.
    let durable = store
        .get_registry_snapshot(&OperatorPrincipal::new(OPERATOR).unwrap())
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
    let mut first = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let mut second = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    first.bootstrap(seed).await.unwrap();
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
    service.bootstrap(seed).await.unwrap();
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
    let mut first = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let mut second = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    first.bootstrap(seed).await.unwrap();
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

    let error = service
        .bootstrap(|service, maintenance| {
            // First effect succeeds.
            service
                .registry_administration(maintenance)?
                .register_tenant(
                    tenant_record(),
                    RegistryRole::TenantApplicationAdministrator,
                )?;
            // Second refuses: the same tenant, again.
            service
                .registry_administration(maintenance)?
                .register_tenant(
                    tenant_record(),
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
        0,
        "the succeeded-then-refused effect must have been rolled back"
    );

    // The decisive part: a later successful commit must not carry the refused work into
    // durable state.
    service.commit(|_| Ok(())).await.unwrap();
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        restarted.service().registry().tenant_count(),
        0,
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

/// Bootstrap is a genesis door, not a permanent one.
#[tokio::test]
async fn bootstrap_is_one_shot_and_refuses_every_later_call() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    service.bootstrap(seed).await.unwrap();

    let error = service.bootstrap(|_, _| Ok(())).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::BootstrapAlreadyUsed),
        "the bypass must not stay open for the life of the process: {error:?}"
    );

    // The ordinary pipeline still works — closing the door does not close the service.
    assert!(service.commit(|_| Ok(())).await.is_ok());
}

/// A refused bootstrap has still spent its one chance. A door that reopens on failure is not
/// one-shot: a caller could retry until it succeeded.
#[tokio::test]
async fn a_refused_bootstrap_does_not_reopen_the_door() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    service
        .bootstrap(|_, _| {
            Err::<(), _>(ServiceError::EnrolmentRefused {
                detail: "declined on purpose".to_owned(),
            })
        })
        .await
        .unwrap_err();

    let error = service.bootstrap(seed).await.unwrap_err();
    assert!(
        matches!(error, ServiceError::BootstrapAlreadyUsed),
        "{error:?}"
    );
}

/// A restart used to reopen bootstrap: `start` mints a fresh token, and "consumed" lived only
/// in the dropped object. Genesis is a property of the durable state, not of one object's
/// history.
#[tokio::test]
async fn a_restart_does_not_reopen_bootstrap_over_bootstrapped_state() {
    let store = TestStore::default();
    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        service.bootstrap(seed).await.unwrap();
    }

    // A genuinely new process over the same durable state.
    let mut restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(
        restarted.service().registry().tenant_count(),
        1,
        "the restart loaded the bootstrapped state"
    );

    let error = restarted
        .bootstrap(|service, maintenance| {
            service
                .registry_administration(maintenance)?
                .register_tenant(
                    tenant_record(),
                    RegistryRole::TenantApplicationAdministrator,
                )
                .map_err(ServiceError::from)
        })
        .await
        .unwrap_err();

    assert!(
        matches!(error, ServiceError::BootstrapAlreadyUsed),
        "a restart must not hand out a second bootstrap: {error:?}"
    );
}

/// The door is open on genuinely empty state, or bootstrap could never happen at all.
#[tokio::test]
async fn bootstrap_is_open_on_empty_durable_state() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store).await.unwrap();
    assert!(service.bootstrap(seed).await.is_ok());
}

// ---------------------------------------------------------------------------
// Guarantee probes.
//
// Each probe performs a forbidden act and then asserts what the service and the store HOLD —
// never which error came back. `scripts/falsify_guards.py` reruns them with guards disabled;
// a probe that stays green under a mutation proves the mutated line does not carry the
// guarantee. Error variants are proved by the ordinary tests above, not here.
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
async fn probe_a_restart_leaves_no_bootstrap_bypass_to_spend() {
    let store = TestStore::default();
    {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        service.bootstrap(seed).await.unwrap();
    }

    // The attack: a genuinely new process over the same durable state spends bootstrap again
    // to register a second tenant with no session and no permit. Outcome ignored; only the
    // state afterwards matters.
    let mut restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let _ = restarted
        .bootstrap(|service, maintenance| {
            service
                .registry_administration(maintenance)?
                .register_tenant(
                    second_tenant_record(),
                    RegistryRole::TenantApplicationAdministrator,
                )
                .map_err(ServiceError::from)
        })
        .await;

    assert_eq!(
        restarted.service().registry().tenant_count(),
        1,
        "the restarted service must hold only the tenant from the real bootstrap"
    );

    let after = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        after.service().registry().tenant_count(),
        1,
        "nothing from the second bootstrap attempt may be durable"
    );
}

#[tokio::test]
async fn probe_a_refused_commands_effects_never_become_durable() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    // The attack: a command that mutates and then refuses.
    let _ = service
        .bootstrap(|service, maintenance| {
            service
                .registry_administration(maintenance)?
                .register_tenant(
                    tenant_record(),
                    RegistryRole::TenantApplicationAdministrator,
                )?;
            Err::<(), _>(ServiceError::EnrolmentRefused {
                detail: "refused after mutating".to_owned(),
            })
        })
        .await;

    assert_eq!(
        service.service().registry().tenant_count(),
        0,
        "the refused command's effect must be rolled back in memory"
    );

    // The decisive readout: a later successful commit must carry nothing of it into durable
    // state.
    service.commit(|_| Ok(())).await.unwrap();
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        restarted.service().registry().tenant_count(),
        0,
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
