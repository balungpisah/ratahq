#![allow(clippy::unwrap_used)]

use std::{
    collections::{BTreeMap, BTreeSet},
    future::pending,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use ed25519_dalek::{Signer, SigningKey};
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
    DurableGenesisReceipt, LocalGenesisApproval, PersistedService, ServiceConfig, ServiceError,
    custody::CustodyMaterial,
    service::{InstanceId, RataHqService},
};
use ratahq_store::{
    AtomicServiceOperationOutcome, InMemoryStore, JournalRecord, OperationKey, OperationRecord,
    SealedRegistrySnapshot, SealedServiceSnapshot, SnapshotRevision, Store, StoreError,
    StoredRegistrySnapshot, StoredServiceSnapshot,
};
use ratahq_tenancy::{
    GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan, ResolutionOutcome,
    domain::{
        ApplicationId, ApplicationLifecycleState, AssuranceTierId, AttemptId, ConsequenceClass,
        CredentialReference, Environment, IntegrationCapabilityId, OperatorReference,
        PolicyVersion, QuotaClass, QuotaProfileId, RegistryRole, ResidencyProfileId, TenantId,
        TenantKind, UnixSeconds,
    },
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        QuotaProfile, QuotaProfileWire, TenantRecord, TenantRecordWire,
    },
    snapshot::REGISTRY_SNAPSHOT_SIGNING_DOMAIN,
};
use sha2::{Digest, Sha256};
const OPERATOR: &str = "operator-genesis";
const TENANT: &str = "tenant-management";
const APPLICATION: &str = "application-management";
const CREDENTIAL: &str = "credential-management-v1";
const ATTEMPT: &str = "attempt-genesis-one";

fn config() -> ServiceConfig {
    config_approving(&plan(), &attempt())
}

fn config_approving(plan: &GenesisRegistryPlan, attempt: &AttemptId) -> ServiceConfig {
    let profile = AssuranceProfileId::new("assurance.passkey.v1").unwrap();
    let assurance_catalog = AssuranceCatalog::new(
        BTreeMap::from([(
            profile.clone(),
            AssuranceProfile {
                profile,
                factor_class: FactorClass::Passkey,
                permitted_provider_namespaces: BTreeSet::from([ProviderNamespaceId::new(
                    "namespace.first-party",
                )
                .unwrap()]),
                requires_user_verification: true,
                absolute_session_lifetime_seconds: 3_600,
                idle_session_lifetime_seconds: 900,
                rank: 10,
                step_up_boundaries: BTreeSet::from([StepUpBoundary::Export]),
            },
        )]),
        AssuranceProfileId::new("assurance.passkey.v1").unwrap(),
    )
    .unwrap();
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        instance_id: InstanceId::new("instance-genesis").unwrap(),
        control_scope: (
            ratahq_authz::TenantId::new("tenant-control").unwrap(),
            ratahq_authz::ApplicationId::new("application-control").unwrap(),
        ),
        local_genesis_approval: Some(LocalGenesisApproval::new(attempt.clone(), plan).unwrap()),
        handle_key: HandleDerivationKey::new("genesis-handle-key").unwrap(),
        custody: CustodyMaterial {
            identity_snapshot: [1; 32],
            authn_snapshot: [2; 32],
            authz_snapshot: [3; 32],
            session_signing: [4; 32],
            directory_snapshot: [5; 32],
            registry_snapshot: [6; 32],
            session_signing_key_id: "session-key.v1".to_owned(),
        },
        assurance_catalog,
        max_authentication_fact_age_seconds: 300,
        provider_routes: ProviderRouteRegistry::default(),
    }
}

fn display(name: &str) -> DisplayMetadata {
    DisplayMetadata::new(DisplayMetadataWire {
        display_name: name.to_owned(),
        description: String::new(),
    })
    .unwrap()
}

fn quota() -> QuotaProfile {
    QuotaProfile::new(QuotaProfileWire {
        profile: QuotaProfileId::new("quota-standard").unwrap(),
        ceilings: QuotaClass::ALL
            .into_iter()
            .map(|class| (class, 100))
            .collect(),
    })
    .unwrap()
}

fn plan_named(
    suffix: &str,
    plan_expires_at: u64,
    credential_expires_at: Option<u64>,
) -> GenesisRegistryPlan {
    let tenant_id = if suffix.is_empty() {
        TENANT.to_owned()
    } else {
        format!("{TENANT}-{suffix}")
    };
    let application_id = if suffix.is_empty() {
        APPLICATION.to_owned()
    } else {
        format!("{APPLICATION}-{suffix}")
    };
    let credential_id = if suffix.is_empty() {
        CREDENTIAL.to_owned()
    } else {
        format!("{CREDENTIAL}-{suffix}")
    };
    let credential = CredentialReference::new(credential_id).unwrap();
    let tenant = TenantRecord::new(TenantRecordWire {
        tenant: TenantId::new(tenant_id.clone()).unwrap(),
        kind: TenantKind::Ordinary,
        display: display("Management tenant"),
        accountable_operator: OperatorReference::new("operator-custodian").unwrap(),
        created_at: UnixSeconds(1_000),
    })
    .unwrap();
    let application = ApplicationRecord::new(ApplicationRecordWire {
        application: ApplicationId::new(application_id).unwrap(),
        owning_tenant: TenantId::new(tenant_id).unwrap(),
        environment: Environment::Production,
        display: display("Management application"),
        verified_operator: OperatorReference::new("operator-custodian").unwrap(),
        accountable_contacts: BTreeSet::new(),
        declared_endpoints: BTreeSet::new(),
        declared_capabilities: BTreeSet::from([
            IntegrationCapabilityId::new("registry-admin").unwrap()
        ]),
        consequence_ceiling: ConsequenceClass::Ordinary,
        quota_profile: quota(),
        residency_profile: ResidencyProfileId::new("global").unwrap(),
        assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: BTreeSet::from([credential.clone()]),
        predecessor: None,
    })
    .unwrap();
    GenesisRegistryPlan::new(
        GenesisDeploymentId::new(format!("deployment-genesis{suffix}")).unwrap(),
        GenesisIdentity::new(format!("identity-genesis{suffix}")).unwrap(),
        tenant,
        application,
        credential,
        credential_expires_at.map(UnixSeconds),
        UnixSeconds(plan_expires_at),
    )
    .unwrap()
}

fn plan() -> GenesisRegistryPlan {
    plan_named("", 10_000, None)
}

fn attempt() -> AttemptId {
    AttemptId::new(ATTEMPT).unwrap()
}

fn application_id(suffix: &str) -> ApplicationId {
    ApplicationId::new(if suffix.is_empty() {
        APPLICATION.to_owned()
    } else {
        format!("{APPLICATION}-{suffix}")
    })
    .unwrap()
}

fn credential(suffix: &str) -> CredentialReference {
    CredentialReference::new(if suffix.is_empty() {
        CREDENTIAL.to_owned()
    } else {
        format!("{CREDENTIAL}-{suffix}")
    })
    .unwrap()
}

fn legacy_empty_snapshot() -> SealedRegistrySnapshot {
    let (empty, _) = RataHqService::start(config()).unwrap();
    legacy_snapshot(empty.seal(SnapshotRevision(1)).unwrap().registry)
}

fn legacy_snapshot(
    current: ratahq_tenancy::snapshot::SealedRegistrySnapshot,
) -> SealedRegistrySnapshot {
    let mut document = serde_json::from_slice::<serde_json::Value>(&current.snapshot).unwrap();
    document.as_object_mut().unwrap().remove("genesis");
    let snapshot_bytes = serde_json::to_vec(&document).unwrap();
    let digest = format!("sha256:{:x}", Sha256::digest(&snapshot_bytes));
    let snapshot_hex = snapshot_bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let mut message = Vec::new();
    for field in [
        REGISTRY_SNAPSHOT_SIGNING_DOMAIN,
        digest.as_str(),
        snapshot_hex.as_str(),
    ] {
        message.extend_from_slice(&(field.len() as u64).to_be_bytes());
        message.extend_from_slice(field.as_bytes());
    }
    let signature_hex = SigningKey::from_bytes(&[6; 32])
        .sign(&message)
        .to_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    SealedRegistrySnapshot {
        signature_hex,
        snapshot_bytes,
    }
}

fn assert_unresolvable(service: &PersistedService<TestStore>, suffix: &str) {
    assert!(
        service
            .service()
            .registry()
            .application(&application_id(suffix))
            .is_none()
    );
    assert!(
        service
            .service()
            .registry()
            .resolve_application(
                &credential(suffix),
                Environment::Production,
                UnixSeconds(2_000)
            )
            .is_err()
    );
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Fault {
    #[default]
    None,
    Fail,
    FailBlind,
    CommitThenError,
    CommitThenErrorBlind,
    ReturnWrongRevision,
    LostAckStaleThenConflict,
    BlockBeforeCommit,
    BlockAfterCommit,
}

#[derive(Default)]
struct FaultState {
    fault: Fault,
    puts: usize,
    reads: usize,
    seeded_registry: Option<StoredRegistrySnapshot>,
}

#[derive(Clone, Default)]
struct TestStore {
    inner: Arc<InMemoryStore>,
    state: Arc<Mutex<FaultState>>,
    entered: Arc<AtomicBool>,
}

impl TestStore {
    fn fault(&self, fault: Fault) {
        let mut state = self.state.lock().unwrap();
        state.fault = fault;
        state.puts = 0;
        state.reads = 0;
        self.entered.store(false, Ordering::SeqCst);
    }

    fn seed_registry_snapshot(&self, snapshot: SealedRegistrySnapshot, revision: SnapshotRevision) {
        let mut state = self.state.lock().unwrap();
        state.seeded_registry = Some(StoredRegistrySnapshot { snapshot, revision });
        state.puts = 0;
        state.reads = 0;
    }

    fn put_count(&self) -> usize {
        self.state.lock().unwrap().puts
    }
}

impl Store for TestStore {
    async fn put_registry_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedRegistrySnapshot,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        let (fault, put_number, seeded_revision) = {
            let mut state = self.state.lock().unwrap();
            state.puts += 1;
            (
                state.fault,
                state.puts,
                state.seeded_registry.as_ref().map(|stored| stored.revision),
            )
        };
        if let Some(found) = seeded_revision {
            return Err(StoreError::RevisionConflict {
                expected: expected.map(|revision| revision.0),
                found: Some(found.0),
            });
        }
        let injected = || StoreError::Backend {
            reason: "injected genesis persistence fault".to_owned(),
        };
        match fault {
            Fault::None => {
                self.inner
                    .put_registry_snapshot(operator, snapshot, expected)
                    .await
            }
            Fault::Fail | Fault::FailBlind => Err(injected()),
            Fault::CommitThenError | Fault::CommitThenErrorBlind => {
                self.inner
                    .put_registry_snapshot(operator, snapshot, expected)
                    .await?;
                Err(injected())
            }
            Fault::ReturnWrongRevision => {
                let revision = self
                    .inner
                    .put_registry_snapshot(operator, snapshot, expected)
                    .await?;
                Ok(SnapshotRevision(revision.0 + 1))
            }
            Fault::LostAckStaleThenConflict if put_number == 1 => {
                self.inner
                    .put_registry_snapshot(operator, snapshot, expected)
                    .await?;
                Err(injected())
            }
            Fault::LostAckStaleThenConflict => {
                self.inner
                    .put_registry_snapshot(operator, snapshot, expected)
                    .await
            }
            Fault::BlockBeforeCommit => {
                self.entered.store(true, Ordering::SeqCst);
                pending::<()>().await;
                unreachable!()
            }
            Fault::BlockAfterCommit => {
                self.inner
                    .put_registry_snapshot(operator, snapshot, expected)
                    .await?;
                self.entered.store(true, Ordering::SeqCst);
                pending::<()>().await;
                unreachable!()
            }
        }
    }

    async fn get_registry_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredRegistrySnapshot>, StoreError> {
        let (fault, read_number, seeded_registry) = {
            let mut state = self.state.lock().unwrap();
            state.reads += 1;
            (state.fault, state.reads, state.seeded_registry.clone())
        };
        match fault {
            Fault::FailBlind | Fault::CommitThenErrorBlind => Err(StoreError::Backend {
                reason: "injected blind readback".to_owned(),
            }),
            Fault::LostAckStaleThenConflict if read_number == 1 => Ok(None),
            _ => match seeded_registry {
                Some(stored) => Ok(Some(stored)),
                None => self.inner.get_registry_snapshot(operator).await,
            },
        }
    }

    async fn put_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        self.inner
            .put_service_snapshot(operator, snapshot, expected)
            .await
    }

    async fn get_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredServiceSnapshot>, StoreError> {
        self.inner.get_service_snapshot(operator).await
    }

    async fn put_service_snapshot_and_operation(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: SnapshotRevision,
        operation: &OperationRecord,
        prune_before_unix_seconds: u64,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        self.inner
            .put_service_snapshot_and_operation(
                operator,
                snapshot,
                expected,
                operation,
                prune_before_unix_seconds,
            )
            .await
    }
    async fn get_operation(
        &self,
        operator: &OperatorPrincipal,
        key: &OperationKey,
    ) -> Result<Option<OperationRecord>, StoreError> {
        self.inner.get_operation(operator, key).await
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

async fn genesis(
    service: &mut PersistedService<TestStore>,
) -> Result<DurableGenesisReceipt, ServiceError> {
    service.genesis(plan(), attempt(), UnixSeconds(2_000)).await
}

#[tokio::test]
async fn genesis_commits_exact_plan_and_returns_revision_bound_receipt() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let expected_digest = plan().canonical_digest().unwrap();

    let receipt = genesis(&mut service).await.unwrap();
    assert_eq!(receipt.publication_revision(), SnapshotRevision(1));
    assert_eq!(receipt.owner().attempt(), &attempt());
    assert_eq!(receipt.owner().publication_revision().get(), 1);
    assert_eq!(receipt.owner().plan_digest(), &expected_digest);
    assert_eq!(receipt.owner().application(), &application_id(""));
    assert_eq!(service.revision(), Some(SnapshotRevision(1)));
    assert!(service.service().registry().genesis_disposition().is_some());
    assert!(matches!(
        service.service().registry().resolve_application(
            &credential(""),
            Environment::Production,
            UnixSeconds(2_000)
        ),
        Ok(ResolutionOutcome::Suspended { .. })
    ));

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert!(
        restarted
            .service()
            .registry()
            .genesis_disposition()
            .is_some()
    );
}

#[tokio::test]
async fn local_genesis_approval_refuses_missing_attempt_and_plan_substitution() {
    let missing_store = TestStore::default();
    let mut missing_config = config();
    missing_config.local_genesis_approval = None;
    let mut missing = PersistedService::start(missing_config, missing_store.clone())
        .await
        .unwrap();
    assert!(matches!(
        genesis(&mut missing).await,
        Err(ServiceError::GenesisApprovalMissing)
    ));
    assert_eq!(missing_store.put_count(), 0);
    assert!(!missing.is_poisoned());
    assert_unresolvable(&missing, "");

    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert!(matches!(
        service
            .genesis(
                plan(),
                AttemptId::new("attempt-not-approved").unwrap(),
                UnixSeconds(2_000),
            )
            .await,
        Err(ServiceError::GenesisApprovalMismatch)
    ));
    assert!(matches!(
        service
            .genesis(
                plan_named("not-approved", 10_000, None),
                attempt(),
                UnixSeconds(2_000),
            )
            .await,
        Err(ServiceError::GenesisApprovalMismatch)
    ));
    assert_eq!(store.put_count(), 0);
    assert!(!service.is_poisoned());
    genesis(&mut service).await.unwrap();
}

#[tokio::test]
async fn genesis_persistence_failures_never_publish_partial_success() {
    // A backend error after commit is not a failure when exact readback proves the bytes.
    let acknowledged_badly = TestStore::default();
    let mut observed = PersistedService::start(config(), acknowledged_badly.clone())
        .await
        .unwrap();
    acknowledged_badly.fault(Fault::CommitThenError);
    genesis(&mut observed).await.unwrap();
    assert!(!observed.is_poisoned());
    assert!(
        observed
            .service()
            .registry()
            .application(&application_id(""))
            .is_some()
    );

    for fault in [Fault::Fail, Fault::FailBlind] {
        let store = TestStore::default();
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        store.fault(fault);
        assert!(genesis(&mut service).await.is_err());
        assert!(service.is_poisoned());
        assert_unresolvable(&service, "");
        store.fault(Fault::None);
        let restarted = PersistedService::start(config(), store).await.unwrap();
        assert_unresolvable(&restarted, "");
    }

    // Even an acknowledgement claiming success is insufficient when it contradicts the exact
    // revision staged into the signed disposition. The live candidate stays detached and the
    // restart settles the store's actual committed revision.
    let wrong_revision_store = TestStore::default();
    let mut wrong_revision = PersistedService::start(config(), wrong_revision_store.clone())
        .await
        .unwrap();
    wrong_revision_store.fault(Fault::ReturnWrongRevision);
    assert!(matches!(
        genesis(&mut wrong_revision).await,
        Err(ServiceError::GenesisPublicationRevisionMismatch {
            expected: SnapshotRevision(1),
            found: SnapshotRevision(2),
        })
    ));
    assert!(wrong_revision.is_poisoned());
    assert_unresolvable(&wrong_revision, "");
    wrong_revision_store.fault(Fault::None);
    let mut settled = PersistedService::start(config(), wrong_revision_store)
        .await
        .unwrap();
    assert_eq!(
        genesis(&mut settled).await.unwrap().publication_revision(),
        SnapshotRevision(1)
    );

    // A store-side commit followed by both a lost acknowledgement and failed readback is truly
    // ambiguous to this instance: it must report no success, expose no live candidate, and stop.
    // Restart is the authority that settles the committed bytes and reconstructs the receipt.
    let ambiguous_store = TestStore::default();
    let mut ambiguous = PersistedService::start(config(), ambiguous_store.clone())
        .await
        .unwrap();
    ambiguous_store.fault(Fault::CommitThenErrorBlind);
    assert!(matches!(
        genesis(&mut ambiguous).await,
        Err(ServiceError::PersistenceUnobservable { .. })
    ));
    assert!(ambiguous.is_poisoned());
    assert_unresolvable(&ambiguous, "");
    ambiguous_store.fault(Fault::None);
    let mut recovered = PersistedService::start(config(), ambiguous_store)
        .await
        .unwrap();
    let recovered_receipt = genesis(&mut recovered).await.unwrap();
    assert_eq!(
        recovered_receipt.publication_revision(),
        SnapshotRevision(1)
    );
    assert!(matches!(
        recovered.service().registry().resolve_application(
            &credential(""),
            Environment::Production,
            UnixSeconds(2_000),
        ),
        Ok(ResolutionOutcome::Suspended { .. })
    ));

    // An eligible restored empty row at the maximum revision cannot reserve a successor
    // revision. This refuses before staging, sealing, or putting and therefore stays healthy.
    let exhausted_store = TestStore::default();
    exhausted_store.seed_registry_snapshot(legacy_empty_snapshot(), SnapshotRevision(u64::MAX));
    let mut exhausted = PersistedService::start(config(), exhausted_store.clone())
        .await
        .unwrap();
    assert!(matches!(
        genesis(&mut exhausted).await,
        Err(ServiceError::GenesisPublicationRevisionExhausted {
            current: SnapshotRevision(u64::MAX),
        })
    ));
    assert_eq!(exhausted_store.put_count(), 0);
    assert!(!exhausted.is_poisoned());
    assert_unresolvable(&exhausted, "");
    assert!(
        exhausted
            .service()
            .registry()
            .genesis_disposition()
            .is_none()
    );

    let store = TestStore::default();
    let mut winner = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let foreign_plan = plan_named("foreign", 10_000, None);
    let foreign_attempt = AttemptId::new("attempt-foreign").unwrap();
    let mut loser = PersistedService::start(
        config_approving(&foreign_plan, &foreign_attempt),
        store.clone(),
    )
    .await
    .unwrap();
    genesis(&mut winner).await.unwrap();
    let error = loser
        .genesis(foreign_plan, foreign_attempt, UnixSeconds(2_000))
        .await
        .unwrap_err();
    assert!(matches!(error, ServiceError::PersistenceConflict { .. }));
    assert_unresolvable(&loser, "foreign");
    assert!(loser.is_poisoned());
}

#[tokio::test]
async fn committed_genesis_is_irreversible_across_restart() {
    let store = TestStore::default();
    let first_receipt = {
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        let receipt = genesis(&mut service).await.unwrap();
        service.commit(|_| Ok(())).await.unwrap();
        assert_eq!(service.revision(), Some(SnapshotRevision(2)));
        let retry = genesis(&mut service).await.unwrap();
        assert_eq!(retry, receipt);
        receipt
    };

    let mut restarted = PersistedService::start(config(), store).await.unwrap();
    let retry = genesis(&mut restarted).await.unwrap();
    assert_eq!(retry, first_receipt);
    assert_eq!(retry.publication_revision(), SnapshotRevision(1));
    let changed_attempt = restarted
        .genesis(
            plan(),
            AttemptId::new("attempt-second").unwrap(),
            UnixSeconds(2_000),
        )
        .await;
    assert!(matches!(
        changed_attempt,
        Err(ServiceError::GenesisApprovalMismatch)
    ));
    let changed_plan = restarted
        .genesis(
            plan_named("changed", 10_000, None),
            attempt(),
            UnixSeconds(2_000),
        )
        .await;
    assert!(matches!(
        changed_plan,
        Err(ServiceError::GenesisApprovalMismatch)
    ));
    assert_eq!(restarted.service().registry().tenant_count(), 1);
    assert_eq!(restarted.service().registry().application_count(), 1);

    // An empty snapshot written by the pre-genesis format is eligible. Its existing row means
    // the first genesis publication is revision 2, and that exact original revision survives a
    // later write, restart, and idempotent retry.
    let legacy_store = TestStore::default();
    legacy_store
        .put_registry_snapshot(
            &OperatorPrincipal::new(OPERATOR).unwrap(),
            &legacy_empty_snapshot(),
            None,
        )
        .await
        .unwrap();
    let legacy_receipt = {
        let mut legacy = PersistedService::start(config(), legacy_store.clone())
            .await
            .unwrap();
        let receipt = genesis(&mut legacy).await.unwrap();
        assert_eq!(receipt.publication_revision(), SnapshotRevision(2));
        assert_eq!(receipt.owner().publication_revision().get(), 2);
        assert_eq!(legacy.revision(), Some(SnapshotRevision(2)));
        legacy.commit(|_| Ok(())).await.unwrap();
        assert_eq!(legacy.revision(), Some(SnapshotRevision(3)));
        assert_eq!(genesis(&mut legacy).await.unwrap(), receipt);
        receipt
    };
    let mut legacy_restarted = PersistedService::start(config(), legacy_store)
        .await
        .unwrap();
    assert_eq!(
        genesis(&mut legacy_restarted).await.unwrap(),
        legacy_receipt
    );
    assert!(matches!(
        legacy_restarted.service().registry().resolve_application(
            &credential(""),
            Environment::Production,
            UnixSeconds(2_000),
        ),
        Ok(ResolutionOutcome::Suspended { application }) if application == application_id("")
    ));
    assert_eq!(legacy_restarted.service().registry().application_count(), 1);
}

#[tokio::test]
async fn ordinary_commit_cannot_bypass_genesis() {
    let store = TestStore::default();
    let (_same_binding, token) = RataHqService::start(config()).unwrap();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let result = service
        .commit(|service| {
            service.registry_administration(&token)?.register_tenant(
                plan().tenant().clone(),
                RegistryRole::TenantApplicationAdministrator,
            )?;
            Ok(())
        })
        .await;
    assert!(matches!(result, Err(ServiceError::GenesisRequired)));
    assert_eq!(store.put_count(), 0);
    assert!(service.service().registry().genesis_disposition().is_none());
    assert_unresolvable(&service, "");

    // Once typed genesis completes, the same residual maintenance path may perform ordinary
    // administration, but it cannot alter the immutable disposition.
    genesis(&mut service).await.unwrap();
    let disposition = service
        .service()
        .registry()
        .genesis_disposition()
        .cloned()
        .unwrap();
    service
        .commit(|service| {
            service.registry_administration(&token)?.register_tenant(
                plan_named("maintenance", 10_000, None).tenant().clone(),
                RegistryRole::TenantApplicationAdministrator,
            )?;
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(
        service.service().registry().genesis_disposition(),
        Some(&disposition)
    );

    // A directly persisted partial legacy registry is not reinterpreted as a fresh namespace.
    let partial_store = TestStore::default();
    let (mut partial, partial_token) = RataHqService::start(config()).unwrap();
    partial
        .registry_administration(&partial_token)
        .unwrap()
        .register_tenant(
            plan_named("partial", 10_000, None).tenant().clone(),
            RegistryRole::TenantApplicationAdministrator,
        )
        .unwrap();
    let partial_seal = legacy_snapshot(partial.seal(SnapshotRevision(1)).unwrap().registry);
    partial_store
        .put_registry_snapshot(
            &OperatorPrincipal::new(OPERATOR).unwrap(),
            &partial_seal,
            None,
        )
        .await
        .unwrap();
    let mut restored = PersistedService::start(config(), partial_store.clone())
        .await
        .unwrap();
    assert!(matches!(
        genesis(&mut restored).await,
        Err(ServiceError::Tenancy(
            ratahq_tenancy::TenancyError::GenesisPermanentlyIneligible
        ))
    ));
    assert_unresolvable(&restored, "");
    assert!(!restored.is_poisoned());
    assert_eq!(restored.revision(), Some(SnapshotRevision(1)));
    restored.commit(|_| Ok(())).await.unwrap();
    assert_eq!(restored.revision(), Some(SnapshotRevision(2)));
    assert_eq!(restored.service().registry().tenant_count(), 1);

    let mut legacy_restarted = PersistedService::start(config(), partial_store)
        .await
        .unwrap();
    assert_eq!(legacy_restarted.revision(), Some(SnapshotRevision(2)));
    assert_eq!(legacy_restarted.service().registry().tenant_count(), 1);
    assert!(matches!(
        genesis(&mut legacy_restarted).await,
        Err(ServiceError::Tenancy(
            ratahq_tenancy::TenancyError::GenesisPermanentlyIneligible
        ))
    ));
    legacy_restarted.commit(|_| Ok(())).await.unwrap();
    assert_eq!(legacy_restarted.revision(), Some(SnapshotRevision(3)));
}

#[tokio::test]
async fn cancelled_genesis_is_settled_only_by_restart() {
    for (fault, durable_after_restart) in [
        (Fault::BlockBeforeCommit, false),
        (Fault::BlockAfterCommit, true),
    ] {
        let store = TestStore::default();
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        store.fault(fault);
        {
            let future = service.genesis(plan(), attempt(), UnixSeconds(2_000));
            tokio::pin!(future);
            loop {
                tokio::select! {
                    result = &mut future => panic!("blocking fault unexpectedly completed: {result:?}"),
                    () = tokio::task::yield_now() => {
                        if store.entered.load(Ordering::SeqCst) {
                            break;
                        }
                    }
                }
            }
        }

        assert!(service.is_poisoned());
        assert_unresolvable(&service, "");
        store.fault(Fault::None);
        let mut restarted = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        assert_eq!(
            restarted
                .service()
                .registry()
                .application(&application_id(""))
                .is_some(),
            durable_after_restart
        );
        if durable_after_restart {
            let receipt = genesis(&mut restarted).await.unwrap();
            assert_eq!(receipt.publication_revision(), SnapshotRevision(1));
            assert!(matches!(
                restarted.service().registry().resolve_application(
                    &credential(""),
                    Environment::Production,
                    UnixSeconds(2_000),
                ),
                Ok(ResolutionOutcome::Suspended { .. })
            ));
        }
    }
}

#[tokio::test]
async fn retry_conflict_after_lost_acknowledgement_recovers_own_commit() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    store.fault(Fault::LostAckStaleThenConflict);

    let receipt = genesis(&mut service).await.unwrap();
    assert_eq!(receipt.publication_revision(), SnapshotRevision(1));
    assert_eq!(store.put_count(), 2);
    assert!(!service.is_poisoned());
    assert!(
        service
            .service()
            .registry()
            .application(&application_id(""))
            .is_some()
    );
}

#[tokio::test]
async fn genesis_time_boundaries_are_explicit() {
    for now in [9_999, 10_000] {
        let store = TestStore::default();
        let mut service = PersistedService::start(config(), store).await.unwrap();
        service
            .genesis(plan(), attempt(), UnixSeconds(now))
            .await
            .unwrap();
    }
    let store = TestStore::default();
    let mut expired = PersistedService::start(config(), store).await.unwrap();
    assert!(
        expired
            .genesis(plan(), attempt(), UnixSeconds(10_001))
            .await
            .is_err()
    );
    assert!(!expired.is_poisoned());

    let store = TestStore::default();
    let credential_plan = plan_named("credential-expiry", 10_000, Some(3_000));
    let mut credential_bounds =
        PersistedService::start(config_approving(&credential_plan, &attempt()), store)
            .await
            .unwrap();
    credential_bounds
        .genesis(credential_plan, attempt(), UnixSeconds(2_000))
        .await
        .unwrap();
    for now in [2_999, 3_000] {
        assert!(
            credential_bounds
                .service()
                .registry()
                .resolve_application(
                    &credential("credential-expiry"),
                    Environment::Production,
                    UnixSeconds(now)
                )
                .is_ok()
        );
    }
    assert!(
        credential_bounds
            .service()
            .registry()
            .resolve_application(
                &credential("credential-expiry"),
                Environment::Production,
                UnixSeconds(3_001)
            )
            .is_err()
    );

    let store = TestStore::default();
    let maximum_plan = plan_named("maximum", u64::MAX, None);
    let mut maximum = PersistedService::start(config_approving(&maximum_plan, &attempt()), store)
        .await
        .unwrap();
    maximum
        .genesis(maximum_plan, attempt(), UnixSeconds(u64::MAX))
        .await
        .unwrap();
    assert!(
        maximum
            .service()
            .registry()
            .resolve_application(
                &credential("maximum"),
                Environment::Production,
                UnixSeconds(u64::MAX)
            )
            .is_ok()
    );
}

#[tokio::test]
async fn genesis_changes_only_registry_state() {
    let store = TestStore::default();
    let (baseline, _) = RataHqService::start(config()).unwrap();
    let baseline = baseline.seal(SnapshotRevision(1)).unwrap();
    let mut service = PersistedService::start(config(), store).await.unwrap();
    genesis(&mut service).await.unwrap();
    let after = service.seal_state().unwrap();

    assert_eq!(after.identity, baseline.identity);
    assert_eq!(after.sessions, baseline.sessions);
    assert_eq!(after.decisions, baseline.decisions);
    assert_eq!(after.directory, baseline.directory);
    assert_ne!(after.registry, baseline.registry);
    assert!(service.service().directory().is_empty());
    assert!(service.service().identity().events().is_empty());
}
