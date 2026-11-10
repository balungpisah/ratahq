#![allow(clippy::unwrap_used)]

//! Durable authority-row acceptance tests for R8 phase 4.
//!
//! These deliberately stay at the public `PersistedService`/`ServiceStateStore` boundary:
//! they prove when rows are written, how a headless legacy snapshot is bootstrapped, and that
//! restart fails closed when custody or the signed head no longer agrees with durable state.

mod common;

use common::quota_with;
use std::collections::BTreeSet;

use ratahq_engine::OperatorPrincipal;
use ratahq_identity::domain::HandleDerivationKey;
use ratahq_service::{
    LocalGenesisApproval, PersistedService, ServiceConfig,
    custody::CustodyMaterial,
    service::InstanceId,
};
use ratahq_store::{
    AuthorityCommit, AuthoritySnapshotLimits, AuthoritySnapshotRead, EntityWrite, InMemoryStore,
    SealedServiceSnapshot, ServiceStateStore, SnapshotRevision,
};
use ratahq_tenancy::{
    GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan,
    domain::{
        ApplicationId, ApplicationLifecycleState, AssuranceTierId, AttemptId, ConsequenceClass,
        CredentialReference, Environment, IntegrationCapabilityId, OperatorReference,
        PolicyVersion, ResidencyProfileId, TenantId, TenantKind, UnixSeconds,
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
            IntegrationCapabilityId::new("registry-admin").unwrap(),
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
    assert_eq!(snapshot.head.as_ref().map(|head| head.revision), Some(SnapshotRevision(1)));
    assert!(!snapshot.entities.is_empty(), "genesis must dual-write entity rows");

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
    let repaired = PersistedService::start(config(), store.clone()).await.unwrap();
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
    assert!(error.to_string().contains("authority") || error.to_string().contains("integrity"));
}

#[tokio::test]
async fn a_headless_partial_bootstrap_is_repaired_on_the_next_start() {
    // Build a valid revision-three head and row set in one service. The head is reused below
    // only to make the synthetic interrupted bootstrap's revision fence valid; the destination
    // starts with the same sealed state but has no authority rows.
    let source_store = InMemoryStore::new_with_clock(2_000);
    let mut source = PersistedService::start(config(), source_store.clone())
        .await
        .unwrap();
    source
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(2_000))
        .await
        .unwrap();
    source.commit(|_| Ok(())).await.unwrap();
    source.commit(|_| Ok(())).await.unwrap();
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let source_head = source_store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(source_head.revision, SnapshotRevision(3));
    let AuthoritySnapshotRead::Complete(source_rows) = authority_rows(&source_store).await else {
        panic!("source authority snapshot exceeded the test bounds");
    };
    let mut prefix = source_rows
        .entities
        .into_iter()
        .find(|row| row.collection != "authority/head")
        .unwrap();
    prefix.written_revision = SnapshotRevision(3);

    let destination_store = InMemoryStore::new_with_clock(2_000);
    let mut legacy_config = config();
    legacy_config.custody.authority_integrity = None;
    let mut legacy = PersistedService::start(legacy_config, destination_store.clone())
        .await
        .unwrap();
    legacy
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(2_000))
        .await
        .unwrap();
    legacy.commit(|_| Ok(())).await.unwrap();
    assert_eq!(
        destination_store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap()
            .revision,
        SnapshotRevision(2)
    );

    // This is the durable prefix left when a bootstrap process crashes before writing its
    // final head row. The row has the right shape and revision but an old MAC, so the next
    // bootstrap must replace it and then write the complete export plus the head.
    let entity_writes = [EntityWrite::Insert(&prefix)];
    let outcome = destination_store
        .commit_authority(
            &operator,
            AuthorityCommit {
                head: &source_head.snapshot,
                expected: Some(SnapshotRevision(2)),
                entities: &entity_writes,
                token_inserts: &[],
                token_deletes: &[],
                operation: None,
            },
        )
        .await
        .unwrap();
    assert!(matches!(
        outcome,
        ratahq_store::AtomicServiceOperationOutcome::Committed {
            revision: SnapshotRevision(3)
        }
    ));
    let AuthoritySnapshotRead::Complete(partial) = authority_rows(&destination_store).await else {
        panic!("partial authority snapshot exceeded the test bounds");
    };
    assert!(
        partial
            .entities
            .iter()
            .all(|row| row.collection != "authority/head")
    );
    assert_eq!(partial.entities.len(), 1);

    let repaired = PersistedService::start(config(), destination_store.clone())
        .await
        .unwrap();
    assert!(repaired.revision().is_some_and(|revision| revision.0 > 3));
    let AuthoritySnapshotRead::Complete(repaired_rows) = authority_rows(&destination_store).await else {
        panic!("repaired authority snapshot exceeded the test bounds");
    };
    assert!(
        repaired_rows
            .entities
            .iter()
            .any(|row| row.collection == "authority/head")
    );
    assert!(repaired_rows.entities.len() > 1);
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
    let rendered = error.to_string();
    assert!(
        rendered.contains("authority") || rendered.contains("integrity") || rendered.contains("row"),
        "wrong custody key must identify the authority-row refusal: {rendered}"
    );
}

#[tokio::test]
async fn a_tampered_head_is_refused_before_authority_rows_can_be_installed() {
    let store = InMemoryStore::new_with_clock(2_000);
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(2_000))
        .await
        .unwrap();
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let stored = store.get_service_snapshot(&operator).await.unwrap().unwrap();
    let mut bytes = stored.snapshot.snapshot_bytes;
    bytes[0] ^= 1;
    store
        .put_service_snapshot(
            &operator,
            &SealedServiceSnapshot { snapshot_bytes: bytes },
            Some(stored.revision),
        )
        .await
        .unwrap();

    let error = PersistedService::start(config(), store).await.unwrap_err();
    let rendered = error.to_string();
    assert!(
        rendered.contains("sealed")
            || rendered.contains("snapshot")
            || rendered.contains("state")
            || rendered.contains("signature"),
        "tampered head must fail closed during startup: {rendered}"
    );
}
