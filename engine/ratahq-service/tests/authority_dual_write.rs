#![allow(clippy::unwrap_used)]

//! Durable authority-row acceptance tests for R8 phase 4.
//!
//! These deliberately stay at the public `PersistedService`/`ServiceStateStore` boundary:
//! they prove when rows are written, how a headless legacy snapshot is bootstrapped, and that
//! restart fails closed when custody or the signed head no longer agrees with durable state.

mod common;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use common::quota_with;
use ed25519_dalek::Signer;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use ratahq_engine::OperatorPrincipal;
use ratahq_identity::domain::HandleDerivationKey;
use ratahq_service::{
    ApplicationActivationDecision, ApprovedConsumerPackage, InitialManagementAuthority,
    LocalGenesisApproval, PersistedService, ServiceConfig, ServiceError,
    client_auth::{
        CLIENT_ASSERTION_TYPE, ClientAssertionRequest, RegisteredWorkloadClient, RetentionPolicy,
        TokenEntropy, WorkloadGrant,
    },
    custody::CustodyMaterial,
    service::InstanceId,
};
use ratahq_store::{
    AtomicServiceOperationOutcome, AuthorityCommit, AuthorityEntityPage, AuthoritySnapshotLimits,
    AuthoritySnapshotRead, AuthorityTokenPage, BusinessHistoryEvent, BusinessHistoryWrite,
    ContributionChainHead, ContributionLedgerStore, EntityKey, EntityRow, EvidenceV2Store,
    HistoryScope, InMemoryStore, OperationKey, OperationRecord, SealedServiceSnapshot,
    ServiceOperationWrite, ServiceStateStore, SnapshotRevision, StoreError, StoredServiceSnapshot,
};
use ratahq_tenancy::{
    GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan,
    domain::{
        ApplicationId, ApplicationLifecycleState, ApprovalReference, AssuranceTierId, AttemptId,
        ConsequenceClass, CredentialReference, Environment, IntegrationCapabilityId,
        OperatorReference, PolicyVersion, ResidencyProfileId, TenantId, TenantKind,
        TransitionReason, UnixSeconds,
    },
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        TenantRecord, TenantRecordWire,
    },
};

const OPERATOR: &str = "operator-authority-dual-write";
const TENANT: &str = "tenant-authority-dual-write";
const APPLICATION: &str = "application-authority-dual-write";
const CREDENTIAL: &str = "credential-authority-dual-write";
const ATTEMPT: &str = "attempt-authority-dual-write";

fn display(name: &str) -> DisplayMetadata {
    DisplayMetadata::new(DisplayMetadataWire {
        display_name: name.to_owned(),
        description: String::new(),
    })
    .unwrap()
}

fn plan() -> GenesisRegistryPlan {
    let credential = CredentialReference::new(CREDENTIAL).unwrap();
    let tenant = TenantRecord::new(TenantRecordWire {
        tenant: TenantId::new(TENANT).unwrap(),
        kind: TenantKind::Ordinary,
        display: display("Authority-row tenant"),
        accountable_operator: OperatorReference::new("operator-authority").unwrap(),
        created_at: UnixSeconds(1_000),
    })
    .unwrap();
    let application = ApplicationRecord::new(ApplicationRecordWire {
        application: ApplicationId::new(APPLICATION).unwrap(),
        owning_tenant: TenantId::new(TENANT).unwrap(),
        environment: Environment::Production,
        display: display("Authority-row application"),
        verified_operator: OperatorReference::new("operator-authority").unwrap(),
        accountable_contacts: BTreeSet::new(),
        declared_endpoints: BTreeSet::new(),
        declared_capabilities: BTreeSet::from([
            IntegrationCapabilityId::new("registry-admin").unwrap()
        ]),
        consequence_ceiling: ConsequenceClass::Ordinary,
        quota_profile: quota_with("authority-row-quota", 100),
        residency_profile: ResidencyProfileId::new("global").unwrap(),
        assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: BTreeSet::from([credential.clone()]),
        predecessor: None,
    })
    .unwrap();
    GenesisRegistryPlan::new(
        GenesisDeploymentId::new("deployment-authority-dual-write").unwrap(),
        GenesisIdentity::new("identity-authority-dual-write").unwrap(),
        tenant,
        application,
        credential,
        None,
        UnixSeconds(10_000),
    )
    .unwrap()
}

fn config() -> ServiceConfig {
    let plan = plan();
    let attempt = AttemptId::new(ATTEMPT).unwrap();
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        instance_id: InstanceId::new("instance-authority-dual-write").unwrap(),
        local_genesis_approval: Some(LocalGenesisApproval::new(attempt, &plan).unwrap()),
        handle_key: HandleDerivationKey::new("authority-dual-write-handle-key").unwrap(),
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

async fn authority_rows(store: &InMemoryStore) -> AuthoritySnapshotRead {
    store
        .authority_snapshot(
            &OperatorPrincipal::new(OPERATOR).unwrap(),
            AuthoritySnapshotLimits {
                max_entity_rows: 100_000,
                max_token_rows: 100_000,
            },
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn configured_custody_writes_rows_and_restart_loads_them() {
    let store = InMemoryStore::new_with_clock(2_000);
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(2_000))
        .await
        .unwrap();

    let AuthoritySnapshotRead::Complete(snapshot) = authority_rows(&store).await else {
        panic!("authority snapshot exceeded the test bounds");
    };
    assert_eq!(
        snapshot.head.as_ref().map(|head| head.revision),
        Some(SnapshotRevision(1))
    );
    assert!(
        !snapshot.entities.is_empty(),
        "genesis must dual-write entity rows"
    );

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), Some(SnapshotRevision(1)));
}

#[tokio::test]
async fn absent_custody_secret_keeps_rows_ephemeral_then_configured_restart_bootstraps() {
    let store = InMemoryStore::new_with_clock(2_000);
    let mut ephemeral = config();
    ephemeral.custody.authority_integrity = None;
    let mut service = PersistedService::start(ephemeral, store.clone())
        .await
        .unwrap();
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(2_000))
        .await
        .unwrap();

    let AuthoritySnapshotRead::Complete(snapshot) = authority_rows(&store).await else {
        panic!("authority snapshot exceeded the test bounds");
    };
    assert!(snapshot.entities.is_empty());
    assert!(snapshot.tokens.is_empty());
    let mut ephemeral_again = config();
    ephemeral_again.custody.authority_integrity = None;
    PersistedService::start(ephemeral_again, store.clone())
        .await
        .unwrap();

    // A deployment that later supplies the durable integrity secret repairs the headless
    // legacy snapshot through the bounded bootstrap path.
    let repaired = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert!(repaired.revision().is_some_and(|revision| revision.0 > 1));
    let AuthoritySnapshotRead::Complete(snapshot) = authority_rows(&store).await else {
        panic!("authority snapshot exceeded the test bounds");
    };
    assert!(snapshot.entities.len() > 1);
    assert!(snapshot.head.is_some());
}

#[tokio::test]
async fn absent_custody_secret_refuses_when_durable_rows_already_exist() {
    let store = InMemoryStore::new_with_clock(2_000);
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(2_000))
        .await
        .unwrap();

    let mut absent = config();
    absent.custody.authority_integrity = None;
    let error = PersistedService::start(absent, store).await.unwrap_err();
    assert_rows_refusal(error, "integrity-secret");
}

#[cfg(feature = "authority-shadow-oracle")]
#[tokio::test]
async fn a_headless_partial_bootstrap_is_repaired_on_the_next_start() {
    let store = FaultStore::new();
    let mut ephemeral = config();
    ephemeral.custody.authority_integrity = None;
    let mut legacy = PersistedService::start(ephemeral, store.clone())
        .await
        .unwrap();
    legacy
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(2_000))
        .await
        .unwrap();
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let original = store
        .inner
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    drop(legacy);

    // The test-only batch limit feeds the production planner/startup path. Every row comes
    // from the real genesis snapshot; no prefix is invented or installed by this test.
    store.fault.lock().unwrap().interrupt_after_first = true;
    let result =
        PersistedService::start_with_bootstrap_batch_for_test(config(), store.clone(), 4).await;
    assert_rows_refusal(result.unwrap_err(), "bootstrap");
    let committed = store.fault.lock().unwrap().committed.clone();
    assert_eq!(committed.len(), 1);
    assert_eq!(store.fault.lock().unwrap().commit_attempts, 2);
    assert!(!committed[0].is_empty());
    assert!(committed[0].len() < 4);
    assert!(
        committed[0]
            .iter()
            .all(|row| row.collection != "authority/head")
    );
    let AuthoritySnapshotRead::Complete(partial) = authority_rows(&store.inner).await else {
        panic!("partial snapshot exceeds bounds");
    };
    // Store snapshot order is lexical; the planner emits in component-export order.
    let by_key = |rows: &[EntityRow]| -> BTreeMap<_, _> {
        rows.iter()
            .map(|row| {
                (
                    (row.collection.clone(), row.entity_key.clone()),
                    row.clone(),
                )
            })
            .collect()
    };
    assert_eq!(by_key(&partial.entities), by_key(&committed[0]));
    let intermediate = store
        .inner
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(intermediate.revision.0, original.revision.0 + 1);
    assert!(
        partial
            .entities
            .iter()
            .all(|row| row.written_revision == intermediate.revision)
    );

    store.fault.lock().unwrap().interrupt_after_first = false;
    let repaired =
        PersistedService::start_with_bootstrap_batch_for_test(config(), store.clone(), 4)
            .await
            .unwrap();
    assert!(repaired.revision().unwrap().0 > intermediate.revision.0);
    let AuthoritySnapshotRead::Complete(complete) = authority_rows(&store.inner).await else {
        panic!("repaired snapshot exceeds bounds");
    };
    assert!(complete.entities.len() > partial.entities.len());
    assert!(
        complete
            .entities
            .iter()
            .any(|row| row.collection == "authority/head")
    );
    // A normal second restart authenticates all rows and cross-checks the restored composite.
    let revision = repaired.revision();
    drop(repaired);
    let restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(restarted.revision(), revision);
    assert_eq!(
        authority_rows(&store.inner).await,
        AuthoritySnapshotRead::Complete(complete)
    );
}

#[tokio::test]
async fn a_changed_integrity_secret_refuses_existing_durable_rows() {
    let store = InMemoryStore::new_with_clock(2_000);
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(2_000))
        .await
        .unwrap();

    let mut wrong = config();
    wrong.custody.authority_integrity = Some([0xa2; 32]);
    let error = PersistedService::start(wrong, store).await.unwrap_err();
    assert_rows_refusal(error, "head-row");
}

#[tokio::test]
async fn a_legacy_composite_only_writer_cannot_resume_a_dual_write_database() {
    let store = InMemoryStore::new_with_clock(2_000);
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(2_000))
        .await
        .unwrap();
    let old_revision = service.revision().unwrap();
    let rows_before = authority_rows(&store).await;
    let snapshot = SealedServiceSnapshot {
        snapshot_bytes: service
            .service()
            .seal(SnapshotRevision(old_revision.0 + 1))
            .unwrap()
            .to_bytes()
            .unwrap(),
    };
    store
        .put_service_snapshot(&operator, &snapshot, Some(old_revision))
        .await
        .unwrap();
    let AuthoritySnapshotRead::Complete(before) = rows_before else {
        panic!("bounded snapshot");
    };
    let AuthoritySnapshotRead::Complete(after) = authority_rows(&store).await else {
        panic!("bounded snapshot");
    };
    assert_eq!(before.entities, after.entities);
    assert_eq!(before.tokens, after.tokens);
    drop(service);
    assert_rows_refusal(
        PersistedService::start(config(), store).await.unwrap_err(),
        "head-revision",
    );
}

#[tokio::test]
async fn a_tampered_head_is_refused_before_authority_rows_can_be_installed() {
    assert_persisted_tamper(Tamper::Head, "head-row").await;
}

#[tokio::test]
async fn a_tampered_persisted_entity_is_refused_on_restart() {
    assert_persisted_tamper(Tamper::Entity, "row-mac").await;
}

#[tokio::test]
async fn a_tampered_persisted_token_is_refused_on_restart() {
    assert_persisted_tamper(Tamper::Token, "token-mac").await;
}

fn assert_rows_refusal(error: ServiceError, expected: &str) {
    match error {
        ServiceError::AuthorityRowsRefused { check, .. } => assert_eq!(check, expected),
        other => panic!("expected authority check {expected}, got {other:?}"),
    }
}

async fn assert_persisted_tamper(tamper: Tamper, expected: &str) {
    let store = FaultStore::new();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(2_000))
        .await
        .unwrap();
    seed_token(&mut service).await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let legacy = store
        .inner
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    let AuthoritySnapshotRead::Complete(original) = authority_rows(&store.inner).await else {
        panic!("snapshot exceeds bounds");
    };
    assert!(
        !original.tokens.is_empty(),
        "token must come from a real assertion exchange"
    );
    assert!(
        original
            .entities
            .iter()
            .any(|row| row.collection != "authority/head")
    );
    drop(service);
    // Persistent fault view models storage corruption between processes. Only the MAC of
    // an actual durable row changes; the legacy composite and all other row fields stay exact.
    store.fault.lock().unwrap().tamper = tamper;
    let error = PersistedService::start(config(), store.clone())
        .await
        .unwrap_err();
    assert_rows_refusal(error, expected);
    assert!(store.fault.lock().unwrap().tampered_reads > 0);
    assert_eq!(
        store
            .inner
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap(),
        legacy
    );
    store.fault.lock().unwrap().tamper = Tamper::None;
    let restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(restarted.revision(), Some(legacy.revision));
    assert_eq!(
        authority_rows(&store.inner).await,
        AuthoritySnapshotRead::Complete(original)
    );
}

#[derive(Clone, Copy, Default)]
enum Tamper {
    #[default]
    None,
    Entity,
    Token,
    Head,
}

#[derive(Default)]
struct Fault {
    tamper: Tamper,
    tampered_reads: usize,
    interrupt_after_first: bool,
    commit_attempts: usize,
    committed: Vec<Vec<EntityRow>>,
}

#[derive(Clone)]
struct FaultStore {
    inner: InMemoryStore,
    fault: Arc<Mutex<Fault>>,
}

impl FaultStore {
    fn new() -> Self {
        Self {
            inner: InMemoryStore::new_with_clock(2_000),
            fault: Arc::new(Mutex::new(Fault::default())),
        }
    }
    fn tamper_entities(&self, rows: &mut [EntityRow]) {
        let mut fault = self.fault.lock().unwrap();
        let row = match fault.tamper {
            Tamper::Entity => rows
                .iter_mut()
                .find(|row| row.collection != "authority/head"),
            Tamper::Head => rows
                .iter_mut()
                .find(|row| row.collection == "authority/head"),
            _ => None,
        };
        if let Some(row) = row {
            row.row_mac[0] ^= 1;
            fault.tampered_reads += 1;
        }
    }
}

impl ServiceStateStore for FaultStore {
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
        write: ServiceOperationWrite<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        self.inner
            .put_service_snapshot_and_operation(operator, write)
            .await
    }
    async fn put_service_snapshot_and_operation_with_history(
        &self,
        operator: &OperatorPrincipal,
        write: ServiceOperationWrite<'_>,
        history: &BusinessHistoryWrite,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        self.inner
            .put_service_snapshot_and_operation_with_history(operator, write, history)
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
        id: &str,
    ) -> Result<Option<OperationRecord>, StoreError> {
        self.inner.get_operation_by_id(operator, id).await
    }
    async fn business_history_detail(
        &self,
        operator: &OperatorPrincipal,
        scope: &HistoryScope,
        id: &str,
        before: u64,
    ) -> Result<Option<BusinessHistoryEvent>, StoreError> {
        self.inner
            .business_history_detail(operator, scope, id, before)
            .await
    }
    async fn commit_authority(
        &self,
        operator: &OperatorPrincipal,
        commit: AuthorityCommit<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        let interrupt = {
            let mut fault = self.fault.lock().unwrap();
            if fault.interrupt_after_first {
                fault.commit_attempts += 1;
            }
            fault.interrupt_after_first && !fault.committed.is_empty()
        };
        if interrupt {
            return Err(StoreError::NotCommitted {
                reason: "interrupted after first real bootstrap page".to_owned(),
            });
        }
        let rows: Vec<_> = commit
            .entities
            .iter()
            .filter_map(|write| match write {
                ratahq_store::EntityWrite::Insert(row)
                | ratahq_store::EntityWrite::Replace { row, .. } => Some((*row).clone()),
                _ => None,
            })
            .collect();
        let outcome = self.inner.commit_authority(operator, commit).await?;
        if self.fault.lock().unwrap().interrupt_after_first
            && matches!(outcome, AtomicServiceOperationOutcome::Committed { .. })
        {
            self.fault.lock().unwrap().committed.push(rows);
        }
        Ok(outcome)
    }
    async fn authority_entities_page(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&EntityKey>,
        limit: usize,
    ) -> Result<AuthorityEntityPage, StoreError> {
        let mut page = self
            .inner
            .authority_entities_page(operator, after, limit)
            .await?;
        self.tamper_entities(&mut page.rows);
        Ok(page)
    }
    async fn authority_tokens_page(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&str>,
        limit: usize,
    ) -> Result<AuthorityTokenPage, StoreError> {
        self.inner
            .authority_tokens_page(operator, after, limit)
            .await
    }
    async fn authority_snapshot(
        &self,
        operator: &OperatorPrincipal,
        limits: AuthoritySnapshotLimits,
    ) -> Result<AuthoritySnapshotRead, StoreError> {
        let mut read = self.inner.authority_snapshot(operator, limits).await?;
        if let AuthoritySnapshotRead::Complete(snapshot) = &mut read {
            self.tamper_entities(&mut snapshot.entities);
            let mut fault = self.fault.lock().unwrap();
            if matches!(fault.tamper, Tamper::Token) {
                let token = snapshot.tokens.first_mut().unwrap();
                token.row_mac[0] ^= 1;
                fault.tampered_reads += 1;
            }
        }
        Ok(read)
    }
}
impl ContributionLedgerStore for FaultStore {
    async fn contribution_chain_head(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<ContributionChainHead>, StoreError> {
        self.inner.contribution_chain_head(operator).await
    }
}
impl EvidenceV2Store for FaultStore {}

async fn seed_token(service: &mut PersistedService<FaultStore>) {
    use ratahq_engine::{
        AdmissionPolicySet, AuthorityGroup, AuthorityGroupId, AuthorityPolicy, ControllerId,
        EvidenceEpochId, FirstPartyControlRoster, IssuerId, PolicyScopeId, SubjectId,
    };
    use ratahq_tenancy::lifecycle::RecordedApprovals;
    const NOW: u64 = 2_000;
    const AUDIENCE: &str = "https://api.ratahq.test/api/v1/token";
    let registration = |client: &str, app: &str, credential: &str, seed| RegisteredWorkloadClient {
        client_id: client.to_owned(),
        token_endpoint_audience: AUDIENCE.to_owned(),
        key_id: format!("{client}-key"),
        verifying_key: common::signing_key(seed).verifying_key().to_bytes(),
        enabled: true,
        client_epoch: 1,
        key_epoch: 1,
        workload_id: format!("{client}-workload"),
        application_id: app.to_owned(),
        tenant_id: TENANT.to_owned(),
        environment: "production".to_owned(),
        credential_reference: credential.to_owned(),
    };
    let grant = |client: &str, app: &str, scope: &str| WorkloadGrant {
        client_id: client.to_owned(),
        workload_id: format!("{client}-workload"),
        application_id: app.to_owned(),
        tenant_id: TENANT.to_owned(),
        environment: "production".to_owned(),
        audience: "ratahq-consumer-api".to_owned(),
        purpose: if scope == "management-onboard" {
            "consumer-management"
        } else {
            "trust-computation"
        }
        .to_owned(),
        scopes: vec![scope.to_owned()],
        mandate_epoch: 1,
        grant_epoch: 1,
        policy_root_epoch: 1,
        expires_at: NOW + 3_600,
    };
    let activation = |at| ApplicationActivationDecision {
        approvals: RecordedApprovals::new([
            ApprovalReference::new("one").unwrap(),
            ApprovalReference::new("two").unwrap(),
        ])
        .unwrap(),
        reason: TransitionReason::new("reviewed").unwrap(),
        effective_at: at,
    };
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let subject = SubjectId::new("alice").unwrap();
    let issuer = IssuerId::new("issuer").unwrap();
    let group = AuthorityGroupId::new("group").unwrap();
    let policy = AuthorityPolicy::new(
        operator.clone(),
        subject.clone(),
        EvidenceEpochId::new("e").unwrap(),
        PolicyScopeId::new("p").unwrap(),
        BTreeMap::from([(
            group,
            AuthorityGroup {
                members: BTreeMap::from([(
                    issuer,
                    hex::encode(common::signing_key(31).verifying_key().to_bytes()),
                )]),
            },
        )]),
        1,
    )
    .unwrap();
    let mut application: ApplicationRecordWire =
        serde_json::from_value(serde_json::to_value(plan().application()).unwrap()).unwrap();
    application.application = ApplicationId::new("application-consumer").unwrap();
    application.credential_references =
        BTreeSet::from([CredentialReference::new("credential-consumer").unwrap()]);
    let initial = InitialManagementAuthority {
        registration: registration("manager", APPLICATION, CREDENTIAL, 11),
        grant: grant("manager", APPLICATION, "management-onboard"),
        approved_packages: vec![ApprovedConsumerPackage {
            tenant_template: serde_json::from_value(serde_json::to_value(plan().tenant()).unwrap())
                .unwrap(),
            application_template: application,
            registration: registration(
                "consumer",
                "application-consumer",
                "credential-consumer",
                12,
            ),
            grant: grant("consumer", "application-consumer", "trust-submit"),
            roster: FirstPartyControlRoster {
                operator_principal: operator,
                entries: BTreeMap::from([(
                    subject.clone(),
                    ControllerId::new("alice-owner").unwrap(),
                )]),
            },
            admission_policies: AdmissionPolicySet::new(BTreeMap::from([(subject, policy)]))
                .unwrap(),
            activation: activation(NOW - 2),
            application_registration_at: NOW - 3,
            application_credential_expires_at: NOW + 3_600,
        }],
        management_activation: activation(NOW - 10),
        retention_policy: RetentionPolicy {
            idempotency_max_age_seconds: 600,
            idempotency_max_future_skew_seconds: 10,
            replay_horizon_seconds: 610,
            max_assertion_replays: 128,
            max_tokens: 128,
            max_live_assertions_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_ASSERTIONS_PER_CLIENT,
            max_live_tokens_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_TOKENS_PER_CLIENT,
        },
    };
    service
        .commit(|owner| owner.install_initial_management_authority(initial))
        .await
        .unwrap();
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"EdDSA","kid":"manager-key","typ":"JWT"}"#);
    let claims = URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&serde_json::json!({
            "iss":"manager", "sub":"manager", "aud": AUDIENCE, "iat":NOW, "exp":NOW+120,
            "jti":"persisted-authority-tamper-assertion"
        }))
        .unwrap(),
    );
    let input = format!("{header}.{claims}");
    let signature = common::signing_key(11).sign(input.as_bytes());
    let assertion = format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()));
    let token = service
        .commit(|owner| {
            owner.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: "manager",
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                TokenEntropy::from_csprng([9; 32]).unwrap(),
                NOW,
            )
        })
        .await
        .unwrap();
    assert!(token.access_token.starts_with("rt1_"));
}
