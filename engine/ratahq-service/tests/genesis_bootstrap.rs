#![allow(clippy::unwrap_used)]

mod common;

use common::quota_with;
use std::{
    collections::BTreeSet,
    future::pending,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use ratahq_engine::OperatorPrincipal;
use ratahq_identity::domain::HandleDerivationKey;
use ratahq_service::{
    DurableGenesisReceipt, IdentityMembershipProvisioning, LocalGenesisApproval, PersistedService,
    ServiceConfig, ServiceError,
    custody::CustodyMaterial,
    service::{InstanceId, RataHqService},
};
use ratahq_store::{
    AtomicServiceOperationOutcome, ContributionLedgerStore, EvidenceV2Store, InMemoryStore,
    OperationKey, OperationRecord, SealedServiceSnapshot, ServiceOperationWrite, ServiceStateStore,
    SnapshotRevision, StoreError, StoredServiceSnapshot,
};
use ratahq_tenancy::{
    GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan, ResolutionOutcome,
    domain::{
        ApplicationId, ApplicationLifecycleState, AssuranceTierId, AttemptId, ConsequenceClass,
        CredentialReference, Environment, IntegrationCapabilityId, OperatorReference,
        PolicyVersion, ResidencyProfileId, TenantId, TenantKind, UnixSeconds,
    },
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        QuotaProfile, TenantRecord, TenantRecordWire,
    },
};
const OPERATOR: &str = "operator-genesis";
const TENANT: &str = "tenant-management";
const APPLICATION: &str = "application-management";
const CREDENTIAL: &str = "credential-management-v1";
const ATTEMPT: &str = "attempt-genesis-one";

fn config() -> ServiceConfig {
    config_approving(&plan(), &attempt())
}

fn config_approving(plan: &GenesisRegistryPlan, attempt: &AttemptId) -> ServiceConfig {
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        instance_id: InstanceId::new("instance-genesis").unwrap(),
        local_genesis_approval: Some(LocalGenesisApproval::new(attempt.clone(), plan).unwrap()),
        handle_key: HandleDerivationKey::new("genesis-handle-key").unwrap(),
        custody: CustodyMaterial {
            identity_snapshot: [1; 32],
            history_cursor_secret: [4; 32],
            state_binding: [5; 32],
            registry_snapshot: [6; 32],
            evidence: ratahq_service::EvidenceCustodyMaterial::default(),
            authority_integrity: Some([0xa1; 32]),
        },
        contextual_evidence: ratahq_service::ContextualEvidenceCatalog::default(),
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
    quota_with("quota-standard", 100)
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

    fn put_count(&self) -> usize {
        self.state.lock().unwrap().puts
    }

    /// The operator's complete durable authority view: head, entity rows and token rows.
    async fn authority_view(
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
        let (fault, put_number) = {
            let mut state = self.state.lock().unwrap();
            state.puts += 1;
            (state.fault, state.puts)
        };
        let injected = || StoreError::Backend {
            reason: "injected genesis persistence fault".to_owned(),
        };
        match fault {
            Fault::None => {
                self.inner
                    .put_service_snapshot(operator, snapshot, expected)
                    .await
            }
            Fault::Fail | Fault::FailBlind => Err(injected()),
            Fault::CommitThenError | Fault::CommitThenErrorBlind => {
                self.inner
                    .put_service_snapshot(operator, snapshot, expected)
                    .await?;
                Err(injected())
            }
            Fault::ReturnWrongRevision => {
                let revision = self
                    .inner
                    .put_service_snapshot(operator, snapshot, expected)
                    .await?;
                Ok(SnapshotRevision(revision.0 + 1))
            }
            Fault::LostAckStaleThenConflict if put_number == 1 => {
                self.inner
                    .put_service_snapshot(operator, snapshot, expected)
                    .await?;
                Err(injected())
            }
            Fault::LostAckStaleThenConflict => {
                self.inner
                    .put_service_snapshot(operator, snapshot, expected)
                    .await
            }
            Fault::BlockBeforeCommit => {
                self.entered.store(true, Ordering::SeqCst);
                pending::<()>().await;
                unreachable!()
            }
            Fault::BlockAfterCommit => {
                self.inner
                    .put_service_snapshot(operator, snapshot, expected)
                    .await?;
                self.entered.store(true, Ordering::SeqCst);
                pending::<()>().await;
                unreachable!()
            }
        }
    }

    async fn get_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredServiceSnapshot>, StoreError> {
        let (fault, read_number) = {
            let mut state = self.state.lock().unwrap();
            state.reads += 1;
            (state.fault, state.reads)
        };
        match fault {
            Fault::FailBlind | Fault::CommitThenErrorBlind => Err(StoreError::Backend {
                reason: "injected blind readback".to_owned(),
            }),
            Fault::LostAckStaleThenConflict if read_number == 1 => Ok(None),
            _ => self.inner.get_service_snapshot(operator).await,
        }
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

    /// Genesis now commits through `commit_authority` with its authority rows (R8 phase 4):
    /// a commit without an operation takes exactly the faults `put_service_snapshot` takes.
    async fn commit_authority(
        &self,
        operator: &OperatorPrincipal,
        commit: ratahq_store::AuthorityCommit<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        if commit.operation.is_some() {
            return self.inner.commit_authority(operator, commit).await;
        }
        let (fault, put_number) = {
            let mut state = self.state.lock().unwrap();
            state.puts += 1;
            (state.fault, state.puts)
        };
        let injected = || StoreError::Backend {
            reason: "injected genesis persistence fault".to_owned(),
        };
        match fault {
            Fault::None => self.inner.commit_authority(operator, commit).await,
            Fault::Fail | Fault::FailBlind => Err(injected()),
            Fault::CommitThenError | Fault::CommitThenErrorBlind => {
                self.inner.commit_authority(operator, commit).await?;
                Err(injected())
            }
            Fault::ReturnWrongRevision => {
                match self.inner.commit_authority(operator, commit).await? {
                    AtomicServiceOperationOutcome::Committed { revision } => {
                        Ok(AtomicServiceOperationOutcome::Committed {
                            revision: SnapshotRevision(revision.0 + 1),
                        })
                    }
                    existing => Ok(existing),
                }
            }
            Fault::LostAckStaleThenConflict if put_number == 1 => {
                self.inner.commit_authority(operator, commit).await?;
                Err(injected())
            }
            Fault::LostAckStaleThenConflict => self.inner.commit_authority(operator, commit).await,
            Fault::BlockBeforeCommit => {
                self.entered.store(true, Ordering::SeqCst);
                pending::<()>().await;
                unreachable!()
            }
            Fault::BlockAfterCommit => {
                self.inner.commit_authority(operator, commit).await?;
                self.entered.store(true, Ordering::SeqCst);
                pending::<()>().await;
                unreachable!()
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
    assert_eq!(service.revision(), None);
    assert!(service.service().registry().requires_genesis());

    let receipt = genesis(&mut service).await.unwrap();
    assert_eq!(receipt.publication_revision(), SnapshotRevision(1));
    assert_eq!(receipt.owner().attempt(), &attempt());
    assert_eq!(receipt.owner().publication_revision().get(), 1);
    assert_eq!(receipt.owner().plan_digest(), &expected_digest);
    assert_eq!(receipt.owner().application(), &application_id(""));
    assert_eq!(service.revision(), Some(SnapshotRevision(1)));
    assert!(service.service().registry().genesis_disposition().is_some());
    assert!(!service.service().registry().requires_genesis());
    assert!(matches!(
        service.service().registry().resolve_application(
            &credential(""),
            Environment::Production,
            UnixSeconds(2_000)
        ),
        Ok(ResolutionOutcome::NotYetServing { .. })
    ));

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), Some(SnapshotRevision(1)));
    assert!(!restarted.service().registry().requires_genesis());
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
        Ok(ResolutionOutcome::NotYetServing { .. })
    ));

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
    assert_eq!(restarted.revision(), Some(SnapshotRevision(2)));
    assert!(!restarted.service().registry().requires_genesis());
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
}

#[tokio::test]
async fn ordinary_commit_cannot_bypass_genesis() {
    let store = TestStore::default();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let result = service
        .commit(|service| {
            service
                .provision_identity_membership(IdentityMembershipProvisioning {
                    application: "application-ordinary".to_owned(),
                    tenant: "tenant-ordinary".to_owned(),
                    subject: "subject-ordinary".to_owned(),
                    participation_epoch: "epoch-ordinary".to_owned(),
                    account_user: "account-ordinary".to_owned(),
                })
                .map(|_| ())
        })
        .await;
    assert!(matches!(result, Err(ServiceError::GenesisRequired)));
    assert_eq!(store.put_count(), 0);
    assert!(service.service().registry().genesis_disposition().is_none());
    assert_unresolvable(&service, "");

    // Once typed genesis completes, the same retained identity-provisioning path may perform
    // ordinary writes, but it cannot alter the immutable disposition.
    genesis(&mut service).await.unwrap();
    let disposition = service
        .service()
        .registry()
        .genesis_disposition()
        .cloned()
        .unwrap();
    service
        .commit(|service| {
            service
                .provision_identity_membership(IdentityMembershipProvisioning {
                    application: "application-ordinary".to_owned(),
                    tenant: "tenant-ordinary".to_owned(),
                    subject: "subject-ordinary".to_owned(),
                    participation_epoch: "epoch-ordinary".to_owned(),
                    account_user: "account-ordinary".to_owned(),
                })
                .map(|_| ())
        })
        .await
        .unwrap();
    assert_eq!(
        service.service().registry().genesis_disposition(),
        Some(&disposition)
    );

    // A complete snapshot restores its exact revision and needs no new genesis.
    let revision = service.revision();
    let mut restored = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restored.revision(), revision);
    assert!(!restored.service().registry().requires_genesis());
    let replay = genesis(&mut restored).await.unwrap();
    assert_eq!(replay.publication_revision(), SnapshotRevision(1));
    assert_eq!(restored.revision(), revision);
    assert_eq!(
        restored.service().registry().genesis_disposition(),
        Some(&disposition)
    );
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
                Ok(ResolutionOutcome::NotYetServing { .. })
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

/// R8 phase 5: genesis writes every component's rows at revision 1, but changes only the
/// registry: the identity register is the fresh one, and the client-authority and owner-grant
/// rows it writes are exactly a fresh start's export of those components.
#[tokio::test]
async fn genesis_changes_only_registry_state() {
    let store = TestStore::default();
    let baseline = RataHqService::start(config()).unwrap();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis(&mut service).await.unwrap();

    assert_eq!(service.service().identity(), baseline.identity());
    assert_ne!(
        format!("{:?}", service.service().registry()),
        format!("{:?}", baseline.registry())
    );
    let mut fresh = Vec::new();
    ratahq_service::client_auth::ClientAuthAuthority::new()
        .rows(
            |row| fresh.push((row.collection.to_owned(), row.key, row.value)),
            |_| panic!("a fresh client authority holds no token"),
        )
        .unwrap();
    ratahq_service::owner_grants::OwnerGrantAuthority::new()
        .rows(|row| fresh.push((row.collection.to_owned(), row.key, row.value)))
        .unwrap();
    fresh.sort();
    let rows = store
        .authority_view(&OperatorPrincipal::new(OPERATOR).unwrap())
        .await;
    let written: Vec<_> = rows
        .entities
        .iter()
        .filter(|row| {
            row.collection.starts_with("client/") || row.collection.starts_with("grants/")
        })
        .map(|row| {
            (
                row.collection.clone(),
                row.entity_key.clone(),
                Some(row.value_bytes.clone()),
            )
        })
        .collect();
    assert_eq!(written, fresh);
    assert!(
        rows.entities
            .iter()
            .any(|row| row.collection.starts_with("tenancy/"))
    );
    assert!(rows.tokens.is_empty());
    assert!(service.service().identity().events().is_empty());
}
