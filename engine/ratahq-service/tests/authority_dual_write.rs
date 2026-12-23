#![allow(clippy::unwrap_used)]

//! Durable authority-row acceptance tests, R8 phase 5: the rows and their signed head are the
//! persisted authority.
//!
//! These stay at the public `PersistedService`/`ServiceStateStore` boundary. Every state is
//! persisted through the service; the tamper is applied to the store between runs, either
//! by a `commit_authority` that writes a format-10 composite as the head and no row (what a
//! legacy writer would leave) or by a store view that
//! returns rewritten tables (`FaultStore`), the way an adversary who writes every table but
//! holds no key would leave them. Each restart must refuse with the named check, install
//! nothing, and leave the untouched durable state loadable.

mod common;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use common::quota_with;
use ed25519_dalek::Signer;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};

use ratahq_engine::OperatorPrincipal;
use ratahq_identity::domain::HandleDerivationKey;
use ratahq_service::{
    ApplicationActivationDecision, ApprovedConsumerPackage, InitialManagementAuthority,
    LocalGenesisApproval, ManagementOnboardingCommand, PersistedService, ServiceConfig,
    ServiceError,
    client_auth::{
        CLIENT_ASSERTION_TYPE, ClientAssertionRequest, RegisteredWorkloadClient, RetentionPolicy,
        TokenEntropy, WorkloadGrant,
    },
    custody::CustodyMaterial,
    service::InstanceId,
};
use ratahq_store::{
    AtomicServiceOperationOutcome, AuthorityCommit, AuthorityEntityPage, AuthoritySnapshot,
    AuthoritySnapshotLimits, AuthoritySnapshotRead, AuthorityTokenPage, BusinessHistoryEvent,
    ContributionChainHead, ContributionLedgerStore, EntityKey, EntityRow, EvidenceV2Store,
    HistoryScope, InMemoryStore, OperationKey, OperationRecord, SealedServiceSnapshot,
    ServiceStateStore, SnapshotRevision, StoreError, StoredServiceSnapshot,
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
            history_cursor_secret: [4; 32],
            state_binding: [5; 32],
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

async fn view(store: &InMemoryStore) -> AuthoritySnapshot {
    match authority_rows(store).await {
        AuthoritySnapshotRead::Complete(view) => view,
        other => panic!("authority snapshot exceeded the test bounds: {other:?}"),
    }
}

async fn genesis(service: &mut PersistedService<FaultStore>) {
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(2_000))
        .await
        .unwrap();
}

/// A store holding genesis, the management authority and one real token exchange, and its
/// complete authority view after each of those three commits.
async fn persisted() -> (FaultStore, Vec<AuthoritySnapshot>) {
    let store = FaultStore::new();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis(&mut service).await;
    let mut views = vec![view(&store.inner).await];
    install_management(&mut service).await;
    views.push(view(&store.inner).await);
    exchange(&mut service, "persisted-authority-first-assertion", NOW, 9).await;
    views.push(view(&store.inner).await);
    (store, views)
}

fn assert_rows_refusal(error: ServiceError, expected: &str) -> String {
    match error {
        ServiceError::AuthorityRowsRefused { check, detail } => {
            assert_eq!(check, expected, "{detail}");
            detail
        }
        other => panic!("expected authority check {expected}, got {other:?}"),
    }
}

/// Start over `store` presenting `presented`: the refusal it must give, then a clean start
/// over the untouched store that loads the true head.
async fn assert_presented_refusal(
    store: &FaultStore,
    presented: AuthoritySnapshot,
    expected: &str,
) -> String {
    let truth = view(&store.inner).await;
    store.fault.lock().unwrap().current = Some(presented);
    let error = PersistedService::start(config(), store.clone())
        .await
        .err()
        .unwrap_or_else(|| panic!("a start over the presented view must refuse {expected}"));
    store.fault.lock().unwrap().current = None;
    let detail = assert_rows_refusal(error, expected);
    assert_eq!(
        view(&store.inner).await,
        truth,
        "a refused start wrote nothing"
    );
    let restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(
        restarted.revision(),
        truth.head.as_ref().map(|head| head.revision)
    );
    detail
}

fn without_key(view: &AuthoritySnapshot, key: &EntityKey) -> AuthoritySnapshot {
    let mut view = view.clone();
    view.entities.retain(|row| row.key() != *key);
    view
}

fn with_row(view: &AuthoritySnapshot, row: EntityRow) -> AuthoritySnapshot {
    let mut view = without_key(view, &row.key());
    view.entities.push(row);
    view.entities.sort_by_key(EntityRow::key);
    view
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
    let head = snapshot.head.as_ref().unwrap();
    assert_eq!(head.revision, SnapshotRevision(1));
    // The signed head (format 11) is the service snapshot; no reserved head row is written.
    let wire: serde_json::Value = serde_json::from_slice(&head.snapshot.snapshot_bytes).unwrap();
    assert_eq!(wire["format_version"], 11);
    assert_eq!(
        wire["entity_count"].as_u64().unwrap(),
        snapshot.entities.len() as u64
    );
    assert!(
        !snapshot.entities.is_empty(),
        "genesis must write entity rows"
    );
    assert!(
        snapshot
            .entities
            .iter()
            .all(|row| row.collection != "authority/head")
    );

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), Some(SnapshotRevision(1)));
}

/// R8 phase 5: the secret is mandatory. Without it start-up refuses (`integrity-secret`)
/// before reading or writing anything; the configured deployment then starts and writes rows.
#[tokio::test]
async fn absent_custody_secret_refuses_the_start_and_writes_nothing() {
    let store = InMemoryStore::new_with_clock(2_000);
    let mut absent = config();
    absent.custody.authority_integrity = None;
    let error = PersistedService::start(absent, store.clone())
        .await
        .unwrap_err();
    assert_rows_refusal(error, "integrity-secret");
    let AuthoritySnapshotRead::Complete(snapshot) = authority_rows(&store).await else {
        panic!("authority snapshot exceeded the test bounds");
    };
    assert!(snapshot.head.is_none());
    assert!(snapshot.entities.is_empty());
    assert!(snapshot.tokens.is_empty());

    let mut configured = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    configured
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(2_000))
        .await
        .unwrap();
    let AuthoritySnapshotRead::Complete(snapshot) = authority_rows(&store).await else {
        panic!("authority snapshot exceeded the test bounds");
    };
    assert!(snapshot.entities.len() > 1);
    assert_eq!(
        snapshot.head.map(|head| head.revision),
        Some(SnapshotRevision(1))
    );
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

/// R8 phase 5: there is no bootstrap and no headless repair (clean cut). Rows without a head —
/// for example the prefix an interrupted phase-4 bootstrap left — refuse the start, and the
/// refusal writes nothing.
#[tokio::test]
async fn headless_authority_rows_refuse_the_start_and_are_not_repaired() {
    let (store, views) = persisted().await;
    let mut headless = views[0].clone();
    headless.head = None;
    headless.entities.truncate(4);
    headless.tokens.clear();
    assert_presented_refusal(&store, headless, "rows-without-snapshot").await;
}

/// Rows MACed under another integrity secret do not verify (R8 phase 5: the head carries no
/// row MAC; the first row's MAC is the check that breaks).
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
    assert_rows_refusal(error, "row-mac");
}

/// A legacy composite-only writer puts a format-10 composite over the head, writing no row:
/// the next start refuses it by format and names re-initialisation, and the rows it did not
/// touch stay exactly as they were.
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
    let before = view(&store).await;
    put_head(
        &store,
        &operator,
        &format_10_composite(),
        Some(old_revision),
    )
    .await;
    let after = view(&store).await;
    assert_eq!(before.entities, after.entities);
    assert_eq!(before.tokens, after.tokens);
    drop(service);
    let detail = assert_rows_refusal(
        PersistedService::start(config(), store).await.unwrap_err(),
        "head-format",
    );
    assert!(detail.contains("re-initialise"), "{detail}");
}

#[tokio::test]
async fn a_tampered_head_is_refused_before_authority_rows_can_be_installed() {
    assert_persisted_tamper(Tamper::Head, "head-signature").await;
}

/// The bounded start-up read takes its row budget from the head, so the head is verified
/// first: a head that fails its signature refuses before any row read is issued.
#[tokio::test]
async fn an_unverified_head_refuses_before_any_bounded_row_read() {
    let (store, _) = persisted().await;
    {
        let mut fault = store.fault.lock().unwrap();
        fault.tamper = Tamper::Head;
        fault.snapshot_reads = 0;
        fault.reads.clear();
    }
    let error = PersistedService::start(config(), store.clone())
        .await
        .unwrap_err();
    assert_rows_refusal(error, "head-signature");
    let fault = store.fault.lock().unwrap();
    assert!(fault.tampered_reads > 0);
    assert_eq!(fault.reads[..2], ["probe", "head"]);
    assert_eq!(fault.snapshot_reads, 0);
}

#[tokio::test]
async fn a_tampered_persisted_entity_is_refused_on_restart() {
    assert_persisted_tamper(Tamper::Entity, "row-mac").await;
}

#[tokio::test]
async fn a_tampered_persisted_token_is_refused_on_restart() {
    assert_persisted_tamper(Tamper::Token, "token-mac").await;
}

/// Design section 8: replaces the composite splice test. One row rolled back to the version
/// an earlier commit wrote — a version with a valid MAC — refuses by the set digest.
#[tokio::test]
async fn load_refuses_one_row_rolled_back_to_an_older_valid_version() {
    let (store, views) = persisted().await;
    let current = views.last().unwrap();
    let older = views
        .iter()
        .flat_map(|view| view.entities.iter())
        .find(|old| {
            current
                .entities
                .iter()
                .any(|row| row.key() == old.key() && row.written_revision > old.written_revision)
        })
        .unwrap()
        .clone();
    assert_presented_refusal(&store, with_row(current, older), "set-digest").await;
}

/// Design section 8: a dropped row, and a deleted row resurrected with its valid MAC, both
/// refuse by the set count; the resurrected one is refused while reading, one row past `n`.
#[tokio::test]
async fn load_refuses_a_dropped_or_resurrected_row() {
    let (store, views) = persisted().await;
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    // A later exchange prunes the first assertion's replay row and token: real deletions.
    exchange(
        &mut service,
        "persisted-authority-later-assertion",
        NOW + 1_000,
        10,
    )
    .await;
    drop(service);
    let current = view(&store.inner).await;
    // The later exchange must delete a row.
    let deleted = views
        .last()
        .unwrap()
        .entities
        .iter()
        .find(|old| !current.entities.iter().any(|row| row.key() == old.key()))
        .unwrap()
        .clone();
    let dropped = current.entities.first().unwrap().key();
    assert_presented_refusal(&store, without_key(&current, &dropped), "set-count").await;
    assert_presented_refusal(&store, with_row(&current, deleted), "set-count").await;
}

/// Design section 8: replaces the foreign-key composite tests. A head or rows authenticated
/// under keys this deployment does not hold refuse: another integrity secret fails the rows,
/// another state-binding key fails the head, and a whole head-and-rows set written by another
/// deployment (another integrity secret) fails its rows here.
#[tokio::test]
async fn load_refuses_a_head_or_rows_authenticated_under_other_keys() {
    let (store, _) = persisted().await;
    let other_integrity = || {
        let mut config = config();
        config.custody.authority_integrity = Some([0xa2; 32]);
        config
    };
    assert_rows_refusal(
        PersistedService::start(other_integrity(), store.clone())
            .await
            .unwrap_err(),
        "row-mac",
    );
    let mut other_binding = config();
    other_binding.custody.state_binding = [0x55; 32];
    assert_rows_refusal(
        PersistedService::start(other_binding, store.clone())
            .await
            .unwrap_err(),
        "head-signature",
    );

    let foreign_store = FaultStore::new();
    let mut foreign = PersistedService::start(other_integrity(), foreign_store.clone())
        .await
        .unwrap();
    genesis(&mut foreign).await;
    drop(foreign);
    assert_presented_refusal(&store, view(&foreign_store.inner).await, "row-mac").await;
}

/// `operations/development-host-custody.md`: the history-cursor secret authenticates no durable
/// row, so it is the one custody secret that can be replaced in place.
#[tokio::test]
async fn a_rotated_history_cursor_secret_starts_over_durable_rows() {
    let (store, views) = persisted().await;
    let mut rotated = config();
    rotated.custody.history_cursor_secret = [0x44; 32];
    let restarted = PersistedService::start(rotated, store).await.unwrap();
    assert_eq!(
        restarted.revision(),
        views
            .last()
            .unwrap()
            .head
            .as_ref()
            .map(|head| head.revision)
    );
}

/// Design section 8: replaces the restore-freshness tests. A head from another revision than
/// the store's refuses (`head-revision`); an older head consistent with its own revision but
/// over newer rows refuses by the rows written after it (`row-revision`).
#[tokio::test]
async fn load_refuses_a_head_whose_revision_is_not_the_stores() {
    let (store, views) = persisted().await;
    let current = views.last().unwrap().clone();
    let older_head = views[1].head.clone().unwrap();

    let mut stale = current.clone();
    stale.head = Some(StoredServiceSnapshot {
        snapshot: older_head.snapshot.clone(),
        revision: current.head.as_ref().unwrap().revision,
    });
    assert_presented_refusal(&store, stale, "head-revision").await;

    // The older head over the whole newer set stops reading one row past its count.
    let mut older_over_newer = current.clone();
    older_over_newer.head = Some(older_head.clone());
    assert_presented_refusal(&store, older_over_newer, "set-count").await;

    // An older head over its own set with one row replaced by its newer version (genesis
    // rows the management install rewrote).
    let mut older = views[0].clone();
    let older_head = views[0].head.clone().unwrap();
    let newer_row = views[1]
        .entities
        .iter()
        .find(|row| {
            older
                .entities
                .iter()
                .any(|old| old.key() == row.key() && row.written_revision > old.written_revision)
        })
        .unwrap()
        .clone();
    older = with_row(&older, newer_row);
    assert_eq!(older.head, Some(older_head));
    assert_presented_refusal(&store, older, "row-revision").await;
}

/// Design section 5, step 3: every page reports the head revision it read with its rows. A
/// revision other than the verified one (a commit landed between the head read and the entity
/// read) restarts the load from the head the store then holds; a store that keeps moving
/// refuses after three load attempts (`store-moved`).
#[tokio::test]
async fn a_page_from_another_revision_is_retried_then_refused() {
    let (store, mut views) = persisted().await;
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    exchange(
        &mut service,
        "persisted-authority-moving-assertion",
        NOW,
        11,
    )
    .await;
    drop(service);
    views.push(view(&store.inner).await);
    assert_eq!(views.len(), 4);
    let revisions: Vec<_> = views
        .iter()
        .map(|view| view.head.as_ref().unwrap().revision.0)
        .collect();
    assert_eq!(revisions, [1, 2, 3, 4]);

    // One commit lands between the head read and the row read: the load retries from the
    // newer head and starts there.
    {
        let mut fault = store.fault.lock().unwrap();
        fault.current = Some(views[2].clone());
        fault.timeline = VecDeque::from([views[3].clone()]);
        fault.load_attempts = 0;
    }
    let started = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(started.revision(), Some(SnapshotRevision(4)));
    assert_eq!(store.fault.lock().unwrap().load_attempts, 2);
    drop(started);

    // A writer that commits between every pair of reads: refused after three reads.
    {
        let mut fault = store.fault.lock().unwrap();
        fault.current = Some(views[0].clone());
        fault.timeline = views[1..].iter().cloned().collect();
        fault.load_attempts = 0;
    }
    let error = PersistedService::start(config(), store.clone())
        .await
        .unwrap_err();
    assert_rows_refusal(error, "store-moved");
    assert_eq!(store.fault.lock().unwrap().load_attempts, 3);
    store.fault.lock().unwrap().current = None;
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), Some(SnapshotRevision(4)));
}

/// Design section 8: replaces `v9_sealed_state_requires_a_fresh_ledger`. A format-10
/// composite in `snapshot_bytes` refuses by format and names re-initialisation; so does a
/// phase-4 store whose rows still include the reserved `authority/head` row.
#[tokio::test]
async fn a_format_10_snapshot_refuses_start_and_names_reinitialisation() {
    let (store, views) = persisted().await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let current = views.last().unwrap().clone();

    let mut phase_4 = current.clone();
    let mut reserved = phase_4.entities.first().unwrap().clone();
    reserved.collection = "authority/head".to_owned();
    reserved.entity_key = "-".to_owned();
    phase_4.entities.push(reserved);
    phase_4.entities.sort_by_key(EntityRow::key);
    phase_4.entities.pop();
    let detail = assert_presented_refusal(&store, phase_4, "head-row").await;
    assert!(detail.contains("re-initialise"), "{detail}");

    // A real format-10 composite replaces the head; no row is written.
    put_head(
        &store.inner,
        &operator,
        &format_10_composite(),
        current.head.as_ref().map(|head| head.revision),
    )
    .await;
    let detail = assert_rows_refusal(
        PersistedService::start(config(), store.clone())
            .await
            .unwrap_err(),
        "head-format",
    );
    assert!(detail.contains("re-initialise"), "{detail}");
    assert_eq!(view(&store.inner).await.entities, current.entities);
}

/// R8 phase 6 removed the global token read bound: the token read is bounded only by the
/// verified rows. A token table stuffed with 10,001 copies of a real row under other verifiers
/// (no key, so no valid MAC) refuses at the first forged row it reads, and start-up reads no
/// further page.
#[tokio::test]
async fn load_refuses_a_stuffed_token_table_at_its_first_forged_row() {
    let (store, views) = persisted().await;
    let mut stuffed = views.last().unwrap().clone();
    let token = stuffed.tokens.first().unwrap().clone();
    stuffed.tokens = (0..=10_000_u32)
        .map(|index| ratahq_store::TokenRow {
            verifier: format!("{index:064x}"),
            ..token.clone()
        })
        .collect();
    store.fault.lock().unwrap().token_rows_served = 0;
    assert_presented_refusal(&store, stuffed, "token-mac").await;
    let served = store.fault.lock().unwrap().token_rows_served;
    assert!(served > 0 && served < 10_001, "{served} token rows read");
    // Exactly one start-up page (1,024 rows) for the refused start, which stops at the first
    // forged row, plus the true store's tokens read by the clean restart that
    // `assert_presented_refusal` performs.
    let truth = views.last().unwrap().tokens.len();
    assert_eq!(served, 1_024 + truth, "{served} token rows read");
}

/// The two-step read: entity rows first, then token pages that must each report the verified
/// head's revision. A commit landing between the entity read and the first token page restarts
/// the load from the newer head and starts there; a writer that commits between every entity
/// read and token read is refused after three load attempts (`store-moved`).
#[tokio::test]
async fn a_head_that_moves_between_the_entity_and_token_reads_restarts_then_refuses() {
    let (store, mut views) = persisted().await;
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    exchange(
        &mut service,
        "persisted-authority-token-moving-assertion",
        NOW,
        12,
    )
    .await;
    drop(service);
    views.push(view(&store.inner).await);
    let revisions: Vec<_> = views
        .iter()
        .map(|view| view.head.as_ref().unwrap().revision.0)
        .collect();
    assert_eq!(revisions, [1, 2, 3, 4]);

    {
        let mut fault = store.fault.lock().unwrap();
        fault.current = Some(views[2].clone());
        fault.token_timeline = VecDeque::from([views[3].clone()]);
        fault.load_attempts = 0;
    }
    let started = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(started.revision(), Some(SnapshotRevision(4)));
    assert_eq!(store.fault.lock().unwrap().load_attempts, 2);
    drop(started);

    {
        let mut fault = store.fault.lock().unwrap();
        fault.current = Some(views[0].clone());
        fault.token_timeline = views[1..].iter().cloned().collect();
        fault.load_attempts = 0;
    }
    let error = PersistedService::start(config(), store.clone())
        .await
        .unwrap_err();
    assert_rows_refusal(error, "store-moved");
    assert_eq!(store.fault.lock().unwrap().load_attempts, 3);
    store.fault.lock().unwrap().current = None;
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), Some(SnapshotRevision(4)));
}

/// Review M1: token rows sit outside the set digest. Two writers at the same revision that
/// exchange the same assertion in the same second stage byte-identical heads and entity rows
/// with different random tokens. The fenced writer must not accept the other's head as its
/// own: it gets a conflict, installs nothing, and only the stored token works anywhere.
#[tokio::test]
async fn two_writers_with_identical_heads_but_different_tokens_do_not_both_install() {
    let (store, _) = persisted().await;
    let mut first = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let mut second = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(first.revision(), second.revision());
    let jti = "two-writers-same-assertion";
    let winner = try_exchange(&mut first, jti, NOW, 41).await.unwrap();
    let head = view(&store.inner).await.head.unwrap();
    let loser_before = second.state_fingerprint_for_test().unwrap();
    let loser = try_exchange(&mut second, jti, NOW, 42).await;
    match loser {
        Err(ServiceError::PersistenceConflict { detail }) => {
            assert!(detail.contains("other token rows"), "{detail}")
        }
        other => panic!("the fenced writer must conflict, got {other:?}"),
    }
    // The heads were byte-identical: the case the token check exists for.
    assert_eq!(view(&store.inner).await.head.unwrap(), head);
    assert_eq!(second.revision(), Some(SnapshotRevision(3)));
    assert!(second.is_poisoned());

    let scope = "management-onboard";
    assert!(first.service().authorize(&winner, scope, NOW).is_ok());
    let restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(restarted.revision(), Some(SnapshotRevision(4)));
    assert!(restarted.service().authorize(&winner, scope, NOW).is_ok());
    // No service holds a token the store lacks: the loser's live state is exactly what it was
    // before the attempt (its token was never installed), and the store holds only the
    // winner's new token beside the fixture's one.
    assert_eq!(second.state_fingerprint_for_test().unwrap(), loser_before);
    assert_eq!(view(&store.inner).await.tokens.len(), 2);
    assert!(second.service().authorize(&winner, scope, NOW).is_err());
}

/// Review M1, single writer: the commit with a token insert lands but its acknowledgement is
/// lost. The readback finds the same head and this commit's token row, so the write reconciles,
/// installs, and the token works now and after a restart.
#[tokio::test]
async fn a_lost_acknowledgement_with_a_token_insert_reconciles() {
    let (store, _) = persisted().await;
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    store.fault.lock().unwrap().lose_next_ack = true;
    let token = try_exchange(&mut service, "lost-ack-assertion", NOW, 43)
        .await
        .unwrap();
    assert!(
        !store.fault.lock().unwrap().lose_next_ack,
        "the fault fired"
    );
    assert_eq!(service.revision(), Some(SnapshotRevision(4)));
    assert!(!service.is_poisoned());
    let scope = "management-onboard";
    assert!(service.service().authorize(&token, scope, NOW).is_ok());
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), Some(SnapshotRevision(4)));
    assert!(restarted.service().authorize(&token, scope, NOW).is_ok());
}

/// One business-history row as a maintenance writer appends it; the store stamps the head
/// revision it holds at the time (0 before genesis).
fn history_row(id: &str) -> BusinessHistoryEvent {
    BusinessHistoryEvent {
        event_id: id.to_owned(),
        schema_version: 1,
        scope: HistoryScope::Workload {
            client_id: "manager".to_owned(),
            application_id: APPLICATION.to_owned(),
            tenant_id: TENANT.to_owned(),
        },
        actor_client_id: "manager".to_owned(),
        kind: ratahq_store::BusinessEventKind::ClaimSubmitted,
        target: ratahq_store::HistoryTarget {
            resource_type: "claim".to_owned(),
            resource_id: id.to_owned(),
            secondary_id: None,
        },
        operation_id: Some(format!("operation-{id}")),
        recorded_at_unix_seconds: NOW,
        result_state: "committed".to_owned(),
        summary: ratahq_store::BusinessEventSummary {
            label: Some("claim submitted".to_owned()),
            state: Some("committed".to_owned()),
            idempotency_key: Some(format!("idem-{id}")),
            ..ratahq_store::BusinessEventSummary::default()
        },
        provenance: "atomic-operation".to_owned(),
        coverage_revision: 0,
        service_revision: 0,
        event_position: 0,
        history_mac: None,
    }
}

async fn probe(store: &InMemoryStore) -> ratahq_store::AuthorityStartProbe {
    store
        .authority_start_probe(&OperatorPrincipal::new(OPERATOR).unwrap())
        .await
        .unwrap()
}

/// Design section 12, F4 (a): the head and the authority rows rolled back to an older
/// consistent pair while business history stayed current. The older pair is itself valid
/// (it would load), so only the history revision above its head refuses it.
#[tokio::test]
async fn load_refuses_business_history_above_the_head_revision() {
    let (store, views) = persisted().await;
    store
        .inner
        .append_business_history_for_test(
            &OperatorPrincipal::new(OPERATOR).unwrap(),
            &[history_row("f4-history-at-head")],
        )
        .unwrap();
    assert_eq!(
        probe(&store.inner).await.business_history_max_revision,
        Some(SnapshotRevision(3))
    );
    let rolled_back = views[1].clone();
    assert_eq!(
        rolled_back.head.as_ref().map(|head| head.revision),
        Some(SnapshotRevision(2))
    );
    let detail = assert_presented_refusal(&store, rolled_back, "history-revision").await;
    assert!(detail.contains("revision 3"), "{detail}");
}

/// History at exactly the head revision is the ordinary state after a commit: it starts.
#[tokio::test]
async fn business_history_at_the_head_revision_starts() {
    let (store, _) = persisted().await;
    store
        .inner
        .append_business_history_for_test(
            &OperatorPrincipal::new(OPERATOR).unwrap(),
            &[history_row("f4-history-equal")],
        )
        .unwrap();
    let probed = probe(&store.inner).await;
    assert_eq!(
        probed.business_history_max_revision,
        Some(SnapshotRevision(3))
    );
    let started = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(started.revision(), Some(SnapshotRevision(3)));
}

/// F4, pre-genesis: the head and every authority row are gone but an operation receipt a real
/// commit wrote remains. The start refuses instead of offering genesis again.
#[tokio::test]
async fn a_pre_genesis_store_with_a_receipt_refuses() {
    let (store, _) = persisted().await;
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .commit_operation_receipt_for_test(OperationRecord {
            key: OperationKey {
                client_id: "manager".to_owned(),
                application_id: APPLICATION.to_owned(),
                tenant_id: TENANT.to_owned(),
                api_major: "v1".to_owned(),
                operation_kind: "consumer-submission".to_owned(),
                idempotency_key: "f4-receipt-without-snapshot".to_owned(),
            },
            operation_id: "f4-receipt-operation".to_owned(),
            semantic_fingerprint_sha256: format!("sha256:{}", "ab".repeat(32)),
            created_at_unix_seconds: NOW,
            result_bytes: b"{}".to_vec(),
            receipt_mac: None,
        })
        .await
        .unwrap();
    drop(service);
    let probed = probe(&store.inner).await;
    assert!(probed.has_operations && !probed.has_business_history);
    let headless = AuthoritySnapshot {
        head: None,
        entities: Vec::new(),
        tokens: Vec::new(),
    };
    assert_presented_refusal(&store, headless, "receipts-without-snapshot").await;
}

/// F4, pre-genesis: one business-history row stored before any head (revision 0, through the
/// store's test seam: no commit can write history without a head) refuses the start; nothing
/// else exists.
#[tokio::test]
async fn a_pre_genesis_store_with_a_history_row_refuses() {
    let store = FaultStore::new();
    store
        .inner
        .append_business_history_for_test(
            &OperatorPrincipal::new(OPERATOR).unwrap(),
            &[history_row("f4-history-before-genesis")],
        )
        .unwrap();
    let probed = probe(&store.inner).await;
    assert!(probed.has_business_history && !probed.has_operations);
    assert_eq!(
        probed.business_history_max_revision,
        Some(SnapshotRevision(0))
    );
    let error = PersistedService::start(config(), store.clone())
        .await
        .err()
        .unwrap_or_else(|| panic!("a pre-genesis store with history must refuse"));
    assert_rows_refusal(error, "history-without-snapshot");
    assert!(view(&store.inner).await.head.is_none());
}

/// An empty store starts a fresh service that requires genesis, and start-up reads the F4
/// probe before the head (the order the race argument in `PersistedService::start` needs).
#[tokio::test]
async fn an_empty_store_starts_and_reads_the_probe_before_the_head() {
    let store = FaultStore::new();
    assert_eq!(
        probe(&store.inner).await,
        ratahq_store::AuthorityStartProbe::default()
    );
    let started = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(started.revision(), None);
    assert_eq!(store.fault.lock().unwrap().reads[..2], ["probe", "head"]);

    let (store, _) = persisted().await;
    store.fault.lock().unwrap().reads.clear();
    PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(store.fault.lock().unwrap().reads[..2], ["probe", "head"]);
}

/// A store at revision 3 with the management authority installed and the consumer package
/// approved but not onboarded, its complete authority view at that revision, and the
/// manager's token from the real exchange that produced revision 3.
async fn pending_onboarding() -> (FaultStore, AuthoritySnapshot, String) {
    let store = FaultStore::new();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis(&mut service).await;
    install_management(&mut service).await;
    let token = try_exchange(&mut service, "f4-receipt-manager-assertion", NOW, 51)
        .await
        .unwrap();
    assert_eq!(service.revision(), Some(SnapshotRevision(3)));
    (store.clone(), view(&store.inner).await, token)
}

fn onboarding_command() -> ManagementOnboardingCommand {
    ManagementOnboardingCommand {
        idempotency_key: "f4-receipt-onboard-consumer".to_owned(),
        created_at_unix_seconds: NOW,
        application_id: "application-consumer".to_owned(),
    }
}

/// Review F4 counterexample: the onboarding commits at revision 4 and writes its receipt and
/// its history row there. The head, entity rows and token rows of revision 3 are restored (the
/// presented view), the revision-4 receipt is left untouched and the revision-4 history row is
/// deleted. History alone no longer shows the rollback; the receipt's stamp above the head must
/// refuse the start, or the successful onboarding would replay against the pre-onboarding
/// client authority.
///
/// What this proves is narrower than "an attacker with database write access": the stamp and
/// the receipt are not authenticated, so an attacker who also rewrites `operations` (lowers
/// `service_revision`, forges a receipt) is not caught. The check catches a rollback that left
/// newer receipts untouched (partial restore, or tampering that does not rewrite `operations`),
/// the same strength as `history-revision`. A per-receipt MAC would close the gap; not built.
#[tokio::test]
async fn load_refuses_an_operation_receipt_above_the_head_revision() {
    let (store, pending, token) = pending_onboarding().await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let onboarded = service
        .onboard_workload(&token, onboarding_command(), NOW)
        .await
        .unwrap();
    assert_eq!(service.revision(), Some(SnapshotRevision(4)));
    drop(service);
    assert_eq!(
        probe(&store.inner).await.business_history_max_revision,
        Some(SnapshotRevision(4)),
        "the onboarding wrote its history row at revision 4"
    );
    store
        .inner
        .remove_business_history_above_for_test(&operator, 3)
        .unwrap();
    assert!(
        store
            .inner
            .get_operation_by_id(&operator, &onboarded.result.operation_id)
            .await
            .unwrap()
            .is_some(),
        "the revision-4 receipt is kept"
    );
    let probed = probe(&store.inner).await;
    assert!(
        probed.business_history_max_revision <= Some(SnapshotRevision(3)),
        "no history row above the presented head remains"
    );
    assert_eq!(probed.operation_max_revision, Some(SnapshotRevision(4)));
    let detail = assert_presented_refusal(&store, pending, "operation-revision").await;
    assert!(detail.contains("revision 4"), "{detail}");
}

/// The check-then-read race of the F4 probe, receipt leg (existing head). The first probe runs
/// while the store is at revision 3; then the onboarding commits revision 4 with its receipt and
/// history row, and a partial rollback restores the head, entity and token rows of revision 3,
/// deletes the newer history and keeps the revision-4 receipt, all before start-up reads the
/// head. Every page then reports revision 3. A probe read only before the head would pass; the
/// deciding probe runs after the last page and must refuse `operation-revision`.
#[tokio::test]
async fn a_receipt_that_appears_after_the_first_probe_refuses_the_start() {
    let (store, pending, token) = pending_onboarding().await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let before = probe(&store.inner).await;
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .onboard_workload(&token, onboarding_command(), NOW)
        .await
        .unwrap();
    drop(service);
    store
        .inner
        .remove_business_history_above_for_test(&operator, 3)
        .unwrap();
    assert_eq!(
        probe(&store.inner).await.operation_max_revision,
        Some(SnapshotRevision(4))
    );
    store
        .fault
        .lock()
        .unwrap()
        .scripted_probes
        .push_back(before);
    let detail = assert_presented_refusal(&store, pending, "operation-revision").await;
    assert!(detail.contains("revision 4"), "{detail}");
}

/// The same race, history leg: the rollback keeps the revision-4 history row as well. The first
/// probe saw revision 3; the deciding probe after the last page refuses `history-revision`.
#[tokio::test]
async fn history_that_appears_after_the_first_probe_refuses_the_start() {
    let (store, pending, token) = pending_onboarding().await;
    let before = probe(&store.inner).await;
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .onboard_workload(&token, onboarding_command(), NOW)
        .await
        .unwrap();
    drop(service);
    assert_eq!(
        probe(&store.inner).await.business_history_max_revision,
        Some(SnapshotRevision(4))
    );
    store
        .fault
        .lock()
        .unwrap()
        .scripted_probes
        .push_back(before);
    let detail = assert_presented_refusal(&store, pending, "history-revision").await;
    assert!(detail.contains("revision 4"), "{detail}");
}

/// No false refusal: a legitimate commit that lands after the last page and before the deciding
/// probe leaves a receipt and history above the head the pages reported. Re-reading the head
/// shows it moved, so the load restarts from the new head and starts cleanly.
#[tokio::test]
async fn a_commit_between_the_last_page_and_the_deciding_probe_restarts_the_load() {
    let (store, pending, token) = pending_onboarding().await;
    let before = probe(&store.inner).await;
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .onboard_workload(&token, onboarding_command(), NOW)
        .await
        .unwrap();
    drop(service);
    {
        let mut fault = store.fault.lock().unwrap();
        fault.reads.clear();
        fault.load_attempts = 0;
        // Start-up first sees revision 3 (probe and pages); the commit to revision 4 lands just
        // before the second probe, the one after the last page.
        fault.current = Some(pending);
        fault.scripted_probes.push_back(before);
        fault.release_view_at_probe = Some(2);
    }
    let started = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(started.revision(), Some(SnapshotRevision(4)));
    let fault = store.fault.lock().unwrap();
    assert_eq!(
        fault.load_attempts, 2,
        "the moved head restarted the load once"
    );
    assert_eq!(fault.reads.last(), Some(&"probe"), "{:?}", fault.reads);
}

/// The race on the absent-head path: the first probe sees an empty store; a receipt appears
/// (a concurrent onboarding, then a rollback that removed the head, the authority rows and the
/// history but kept the receipt) before the head read returns nothing. The deciding probe runs
/// after the head and emptiness reads and refuses `receipts-without-snapshot`.
#[tokio::test]
async fn a_receipt_that_appears_after_the_first_probe_refuses_a_headless_start() {
    let (store, _) = persisted().await;
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .commit_operation_receipt_for_test(OperationRecord {
            key: OperationKey {
                client_id: "manager".to_owned(),
                application_id: APPLICATION.to_owned(),
                tenant_id: TENANT.to_owned(),
                api_major: "v1".to_owned(),
                operation_kind: "consumer-submission".to_owned(),
                idempotency_key: "f4-race-receipt-without-snapshot".to_owned(),
            },
            operation_id: "f4-race-receipt-operation".to_owned(),
            semantic_fingerprint_sha256: format!("sha256:{}", "ab".repeat(32)),
            created_at_unix_seconds: NOW,
            result_bytes: b"{}".to_vec(),
            receipt_mac: None,
        })
        .await
        .unwrap();
    drop(service);
    let probed = probe(&store.inner).await;
    assert!(probed.has_operations && !probed.has_business_history);
    store
        .fault
        .lock()
        .unwrap()
        .scripted_probes
        .push_back(ratahq_store::AuthorityStartProbe::default());
    let headless = AuthoritySnapshot {
        head: None,
        entities: Vec::new(),
        tokens: Vec::new(),
    };
    assert_presented_refusal(&store, headless, "receipts-without-snapshot").await;
}

/// No false refusal on the absent-head path: start-up reads no head (the store is empty when
/// it starts), then genesis and an onboarding commit before the deciding probe. That probe
/// sees their receipt and history, the re-read finds a head, and start-up loads that head
/// instead of refusing; nothing is installed from the empty read.
#[tokio::test]
async fn a_head_that_appears_before_the_deciding_probe_is_loaded_not_refused() {
    let (store, _, token) = pending_onboarding().await;
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .onboard_workload(&token, onboarding_command(), NOW)
        .await
        .unwrap();
    drop(service);
    let probed = probe(&store.inner).await;
    assert!(probed.has_operations && probed.has_business_history);
    {
        let mut fault = store.fault.lock().unwrap();
        fault.reads.clear();
        fault.load_attempts = 0;
        fault.current = Some(AuthoritySnapshot {
            head: None,
            entities: Vec::new(),
            tokens: Vec::new(),
        });
        fault
            .scripted_probes
            .push_back(ratahq_store::AuthorityStartProbe::default());
        fault.release_view_at_probe = Some(2);
    }
    let started = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(started.revision(), Some(SnapshotRevision(4)));
    let fault = store.fault.lock().unwrap();
    // The empty read, the deciding probe, the re-read that found the head, then one load of it
    // (its second attempt of the three) ending with its own deciding probe.
    assert_eq!(
        fault.reads[..4],
        ["probe", "head", "probe", "head"],
        "{:?}",
        fault.reads
    );
    assert_eq!(fault.reads.last(), Some(&"probe"), "{:?}", fault.reads);
    assert_eq!(
        fault.load_attempts, 1,
        "one load, of the head that appeared"
    );
}

/// The attempt budget holds on the final-check path: every attempt's deciding probe finds a
/// receipt above the head its pages verified, and every re-read finds that the head moved
/// (revisions 1, 2, 3, then the store's 4). Three attempts, then `store-moved`.
#[tokio::test]
async fn a_head_that_moves_before_every_deciding_probe_refuses_store_moved() {
    let (store, views) = persisted().await;
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .commit_operation_receipt_for_test(OperationRecord {
            key: OperationKey {
                client_id: "manager".to_owned(),
                application_id: APPLICATION.to_owned(),
                tenant_id: TENANT.to_owned(),
                api_major: "v1".to_owned(),
                operation_kind: "consumer-submission".to_owned(),
                idempotency_key: "f4-moving-receipt".to_owned(),
            },
            operation_id: "f4-moving-receipt-operation".to_owned(),
            semantic_fingerprint_sha256: format!("sha256:{}", "ab".repeat(32)),
            created_at_unix_seconds: NOW,
            result_bytes: b"{}".to_vec(),
            receipt_mac: None,
        })
        .await
        .unwrap();
    drop(service);
    assert_eq!(
        probe(&store.inner).await.operation_max_revision,
        Some(SnapshotRevision(4))
    );
    {
        let mut fault = store.fault.lock().unwrap();
        fault.reads.clear();
        fault.load_attempts = 0;
        fault.current = Some(views[0].clone());
        fault
            .scripted_probes
            .push_back(ratahq_store::AuthorityStartProbe::default());
        fault
            .views_at_probe
            .extend([Some(views[1].clone()), Some(views[2].clone()), None]);
    }
    let error = PersistedService::start(config(), store.clone())
        .await
        .err()
        .unwrap_or_else(|| panic!("a head that moves before every deciding probe must refuse"));
    assert_rows_refusal(error, "store-moved");
    assert_eq!(store.fault.lock().unwrap().load_attempts, 3);
}

/// Controls for the receipt check: a receipt at the head revision is the ordinary state after
/// a commit and starts; once a later commit moves the head past it, it is below the head and
/// still starts.
#[tokio::test]
async fn an_operation_receipt_at_or_below_the_head_revision_starts() {
    let (store, _, token) = pending_onboarding().await;
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .onboard_workload(&token, onboarding_command(), NOW)
        .await
        .unwrap();
    drop(service);
    assert_eq!(
        probe(&store.inner).await.operation_max_revision,
        Some(SnapshotRevision(4))
    );
    let mut at_head = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(at_head.revision(), Some(SnapshotRevision(4)));
    exchange(&mut at_head, "f4-receipt-after-onboarding", NOW, 52).await;
    drop(at_head);
    assert_eq!(
        probe(&store.inner).await.operation_max_revision,
        Some(SnapshotRevision(4)),
        "the token exchange at 5 wrote no receipt"
    );
    let below_head = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(below_head.revision(), Some(SnapshotRevision(5)));
}

/// A real format-10 envelope, as the deleted legacy codec wrote it for components `{}` (base64
/// `e30=`), all-zero signatures and revision 1. Only its format peek matters: start-up must
/// refuse it by format and name re-initialisation.
fn format_10_composite() -> SealedServiceSnapshot {
    let signature = "00".repeat(64);
    SealedServiceSnapshot {
        snapshot_bytes: format!(
            concat!(
                r#"{{"format_version":10,"#,
                r#""identity":{{"snapshot":"e30=","signature_hex":"{signature}"}},"#,
                r#""registry":{{"snapshot":"e30=","signature_hex":"{signature}"}},"#,
                r#""client_authority":"e30=","owner_grants":"e30=","#,
                r#""binding_signature_hex":"{signature}","revision":1}}"#
            ),
            signature = signature
        )
        .into_bytes(),
    }
}

/// Test (b) of the R8 phase 6 review: a real format-10 composite is far larger than the head
/// bound, so the store refuses it before transfer rather than handing it to the format check.
/// Start-up must still refuse it as `head-format` and name re-initialisation, exactly as for
/// the small composite, and must not degrade it to an unreadable-state or size error.
#[tokio::test]
async fn a_real_size_format_10_composite_refuses_start_by_format() {
    let (store, views) = persisted().await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let current = views.last().unwrap().clone();
    let composite = real_size_format_10_composite();
    assert!(
        composite.len() > 4 * ratahq_store::MAX_AUTHORITY_HEAD_BYTES,
        "{}",
        composite.len()
    );
    store
        .inner
        .overwrite_service_snapshot_bytes_for_test(&operator, composite)
        .unwrap();
    let detail = assert_rows_refusal(
        PersistedService::start(config(), store.clone())
            .await
            .unwrap_err(),
        "head-format",
    );
    assert!(detail.contains("re-initialise"), "{detail}");
    assert!(detail.contains("format-10"), "{detail}");
    assert_eq!(view(&store.inner).await.entities, current.entities);
}

/// A format-10 composite at the size an earlier build wrote one: the deleted codec's exact
/// compact wire form (fields in declaration order, base64 components) over components of
/// 16 KiB each, all-zero signatures and revision 1.
fn real_size_format_10_composite() -> Vec<u8> {
    let component = "AAAA".repeat(16 * 1024 / 3 + 1);
    let signature = "00".repeat(64);
    format!(
        concat!(
            r#"{{"format_version":10,"#,
            r#""identity":{{"snapshot":"{component}","signature_hex":"{signature}"}},"#,
            r#""registry":{{"snapshot":"{component}","signature_hex":"{signature}"}},"#,
            r#""client_authority":"{component}","owner_grants":"{component}","#,
            r#""binding_signature_hex":"{signature}","revision":1}}"#
        ),
        component = component,
        signature = signature
    )
    .into_bytes()
}

/// Replace the stored head with `head` through the one authority write, writing no entity or
/// token row: the forger's write the store cannot tell from a real one.
async fn put_head(
    store: &InMemoryStore,
    operator: &OperatorPrincipal,
    head: &SealedServiceSnapshot,
    expected: Option<SnapshotRevision>,
) {
    let outcome = store
        .commit_authority(
            operator,
            AuthorityCommit {
                head,
                expected,
                entities: &[],
                token_inserts: &[],
                token_deletes: &[],
                operation: None,
            },
        )
        .await
        .unwrap();
    assert!(
        matches!(outcome, AtomicServiceOperationOutcome::Committed { .. }),
        "{outcome:?}"
    );
}

async fn assert_persisted_tamper(tamper: Tamper, expected: &str) {
    let store = FaultStore::new();
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    genesis(&mut service).await;
    seed_token(&mut service).await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let head = store
        .inner
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    let original = view(&store.inner).await;
    assert!(
        !original.tokens.is_empty(),
        "token must come from a real assertion exchange"
    );
    drop(service);
    // A persistent fault view models storage corruption between processes. Only one durable
    // value changes; every other field stays exact.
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
        head
    );
    store.fault.lock().unwrap().tamper = Tamper::None;
    let restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(restarted.revision(), Some(head.revision));
    assert_eq!(view(&store.inner).await, original);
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
    /// When set, reads of the head and the rows return this view instead of the store's.
    current: Option<AuthoritySnapshot>,
    /// Views that later commits produce: each load attempt's first entity read first moves
    /// `current` to the next one, as a concurrent writer committing between start-up's head
    /// read and its row reads would.
    timeline: VecDeque<AuthoritySnapshot>,
    /// As `timeline`, moved at each load attempt's first token read: a writer committing
    /// between start-up's entity read and its token read.
    token_timeline: VecDeque<AuthoritySnapshot>,
    /// Start-up's bounded row reads: every entity and token page and every bounded snapshot
    /// (the oracle's unbounded read after a start is not counted).
    snapshot_reads: usize,
    /// Load attempts: entity reads that start from the first row.
    load_attempts: usize,
    /// Entity and token rows the paged reads returned.
    entity_rows_served: usize,
    token_rows_served: usize,
    /// Positional paging over `current`.
    pages: common::PresentedPages,
    /// The order of the F4 probe and the head reads, as start-up issued them.
    reads: Vec<&'static str>,
    /// The next `commit_authority` lands and then reports an unknown outcome.
    lose_next_ack: bool,
    /// Probe answers to give, in order, instead of the store's: a probe that ran before a
    /// concurrent commit or a rollback the later reads then see.
    scripted_probes: VecDeque<ratahq_store::AuthorityStartProbe>,
    /// At this probe call (1-based), first drop `current`: a commit lands between the last page
    /// read and this probe, and every later read sees the store's own state.
    release_view_at_probe: Option<usize>,
    /// From the second probe call on, each call first moves `current` to the next entry
    /// (`None`: the store's own state): a commit that lands between the last read of an
    /// attempt and its deciding probe.
    views_at_probe: VecDeque<Option<AuthoritySnapshot>>,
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

    fn tamper_head(&self, head: &mut StoredServiceSnapshot) {
        let mut fault = self.fault.lock().unwrap();
        if matches!(fault.tamper, Tamper::Head) {
            let mut wire: serde_json::Value =
                serde_json::from_slice(&head.snapshot.snapshot_bytes).unwrap();
            let signature = wire["signature_hex"].as_str().unwrap().to_owned();
            let flipped = if signature.starts_with('0') { "1" } else { "0" };
            wire["signature_hex"] = serde_json::json!(format!("{flipped}{}", &signature[1..]));
            head.snapshot.snapshot_bytes = serde_json::to_vec(&wire).unwrap();
            fault.tampered_reads += 1;
        }
    }

    fn tamper_rows(&self, snapshot: &mut AuthoritySnapshot) {
        let mut fault = self.fault.lock().unwrap();
        match fault.tamper {
            Tamper::Entity => {
                snapshot.entities.first_mut().unwrap().row_mac[0] ^= 1;
                fault.tampered_reads += 1;
            }
            Tamper::Token => {
                snapshot.tokens.first_mut().unwrap().row_mac[0] ^= 1;
                fault.tampered_reads += 1;
            }
            Tamper::None | Tamper::Head => {}
        }
    }
}

fn bounded(view: &AuthoritySnapshot, limits: AuthoritySnapshotLimits) -> AuthoritySnapshotRead {
    if view.entities.len() as u64 > limits.max_entity_rows {
        AuthoritySnapshotRead::EntityRowsExceedLimit
    } else if view.tokens.len() as u64 > limits.max_token_rows {
        AuthoritySnapshotRead::TokenRowsExceedLimit
    } else {
        AuthoritySnapshotRead::Complete(view.clone())
    }
}

impl ServiceStateStore for FaultStore {
    async fn get_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredServiceSnapshot>, StoreError> {
        self.fault.lock().unwrap().reads.push("head");
        if let Some(current) = self.fault.lock().unwrap().current.as_ref() {
            return Ok(current.head.clone());
        }
        let mut head = self.inner.get_service_snapshot(operator).await?;
        if let Some(head) = head.as_mut() {
            self.tamper_head(head);
        }
        Ok(head)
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
        let lose = std::mem::take(&mut self.fault.lock().unwrap().lose_next_ack);
        let outcome = self.inner.commit_authority(operator, commit).await;
        if lose && outcome.is_ok() {
            return Err(StoreError::Backend {
                reason: "connection lost after COMMIT was sent".to_owned(),
            });
        }
        outcome
    }
    async fn authority_entities_page(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&EntityKey>,
        limit: usize,
    ) -> Result<AuthorityEntityPage, StoreError> {
        let first = after.is_none();
        {
            let mut fault = self.fault.lock().unwrap();
            fault.snapshot_reads += 1;
            if first {
                fault.load_attempts += 1;
                if let Some(next) = fault.timeline.pop_front() {
                    fault.current = Some(next);
                }
            }
            let fault = &mut *fault;
            if let Some(current) = fault.current.as_ref() {
                let page = fault.pages.entities(current, first, limit);
                fault.entity_rows_served += page.rows.len();
                return Ok(page);
            }
        }
        let mut page = self
            .inner
            .authority_entities_page(operator, after, limit)
            .await?;
        let mut fault = self.fault.lock().unwrap();
        fault.entity_rows_served += page.rows.len();
        if first
            && matches!(fault.tamper, Tamper::Entity)
            && let Some(row) = page.rows.first_mut()
        {
            row.row_mac[0] ^= 1;
            fault.tampered_reads += 1;
        }
        Ok(page)
    }
    async fn authority_tokens_page(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&str>,
        limit: usize,
    ) -> Result<AuthorityTokenPage, StoreError> {
        let first = after.is_none();
        {
            let mut fault = self.fault.lock().unwrap();
            fault.snapshot_reads += 1;
            if first && let Some(next) = fault.token_timeline.pop_front() {
                fault.current = Some(next);
            }
            let fault = &mut *fault;
            if let Some(current) = fault.current.as_ref() {
                let page = fault.pages.tokens(current, first, limit);
                fault.token_rows_served += page.rows.len();
                return Ok(page);
            }
        }
        let mut page = self
            .inner
            .authority_tokens_page(operator, after, limit)
            .await?;
        let mut fault = self.fault.lock().unwrap();
        fault.token_rows_served += page.rows.len();
        if first
            && matches!(fault.tamper, Tamper::Token)
            && let Some(token) = page.rows.first_mut()
        {
            token.row_mac[0] ^= 1;
            fault.tampered_reads += 1;
        }
        Ok(page)
    }
    async fn authority_start_probe(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<ratahq_store::AuthorityStartProbe, StoreError> {
        {
            let mut fault = self.fault.lock().unwrap();
            fault.reads.push("probe");
            let calls = fault.reads.iter().filter(|read| **read == "probe").count();
            if fault.release_view_at_probe == Some(calls) {
                fault.current = None;
            }
            if calls > 1
                && let Some(next) = fault.views_at_probe.pop_front()
            {
                fault.current = next;
            }
            if let Some(scripted) = fault.scripted_probes.pop_front() {
                return Ok(scripted);
            }
        }
        self.inner.authority_start_probe(operator).await
    }
    async fn authority_snapshot(
        &self,
        operator: &OperatorPrincipal,
        limits: AuthoritySnapshotLimits,
    ) -> Result<AuthoritySnapshotRead, StoreError> {
        {
            let mut fault = self.fault.lock().unwrap();
            if limits.max_entity_rows != u64::MAX {
                fault.snapshot_reads += 1;
            }
            if let Some(next) = fault.timeline.pop_front() {
                fault.current = Some(next);
            }
            if let Some(current) = fault.current.as_ref() {
                return Ok(bounded(current, limits));
            }
        }
        let mut read = self.inner.authority_snapshot(operator, limits).await?;
        if let AuthoritySnapshotRead::Complete(snapshot) = &mut read {
            if let Some(head) = snapshot.head.as_mut() {
                self.tamper_head(head);
            }
            self.tamper_rows(snapshot);
        }
        Ok(read)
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
impl ContributionLedgerStore for FaultStore {
    async fn contribution_chain_head(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<ContributionChainHead>, StoreError> {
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
        limit: u16,
    ) -> Result<Vec<ratahq_store::StoredContributionRecord>, ratahq_store::StoreError> {
        self.inner
            .contribution_scope_claims(operator, scope_key, limit)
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
impl EvidenceV2Store for FaultStore {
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

const NOW: u64 = 2_000;
const AUDIENCE: &str = "https://api.ratahq.test/api/v1/token";

async fn seed_token(service: &mut PersistedService<FaultStore>) {
    install_management(service).await;
    exchange(service, "persisted-authority-tamper-assertion", NOW, 9).await;
}

/// One real token exchange by the management client, with `jti`, at `now`.
async fn exchange(service: &mut PersistedService<FaultStore>, jti: &str, now: u64, entropy: u8) {
    let token = try_exchange(service, jti, now, entropy).await.unwrap();
    assert!(token.starts_with("rt1_"));
}

async fn try_exchange(
    service: &mut PersistedService<FaultStore>,
    jti: &str,
    now: u64,
    entropy: u8,
) -> Result<String, ServiceError> {
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"EdDSA","kid":"manager-key","typ":"JWT"}"#);
    let claims = URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&serde_json::json!({
            "iss":"manager", "sub":"manager", "aud": AUDIENCE, "iat":now, "exp":now+120,
            "jti":jti
        }))
        .unwrap(),
    );
    let input = format!("{header}.{claims}");
    let signature = common::signing_key(11).sign(input.as_bytes());
    let assertion = format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()));
    service
        .commit(|owner| {
            owner.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: "manager",
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                TokenEntropy::from_csprng([entropy; 32]).unwrap(),
                now,
            )
        })
        .await
        .map(|outcome| outcome.access_token)
}

async fn install_management(service: &mut PersistedService<FaultStore>) {
    use ratahq_engine::{
        AdmissionPolicySet, AuthorityGroup, AuthorityGroupId, AuthorityPolicy, ControllerId,
        EvidenceEpochId, FirstPartyControlRoster, IssuerId, PolicyScopeId, SubjectId,
    };
    use ratahq_tenancy::lifecycle::RecordedApprovals;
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
}
