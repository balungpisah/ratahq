#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    future::Future,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    task::{Context, Poll, Waker},
    time::Duration,
};

use axum::{Router, body::Body, http::StatusCode};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signer, SigningKey};
use ratahq_engine::OperatorPrincipal;
use ratahq_service::{
    AffectedParties, ContributionClaimType, ContributionOrigin, ContributionPeriod,
    ContributionPurpose, ContributionSensitivity, IdentityMembershipProvisioning, ServiceError,
    SubmitTypedClaimCommand, TestimonyVantage, UnstampedContributionClaimEnvelope,
    UnstampedTypedClaim,
};
use ratahq_store::{
    AtomicServiceOperationOutcome, ContributionChainHead, ContributionLedgerStore,
    ContributionProjectionPage, ContributionProjectionQuery, ContributionRecordKind,
    EvidenceV2Store, InMemoryStore, OperationKey, OperationRecord, RegistrationArchiveRecord,
    ServiceStateStore, SnapshotRevision, StatusChallengeRecord, StoreError,
    StoredContributionRecord, StoredServiceSnapshot,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

use crate::{
    consumer::{
        ConsumerAppState, MAX_CONCURRENT_PASSPORT_READS, SERVICE_LOCK_WAIT, consumer_router,
    },
    test_support::{
        PUBLIC_ISSUER, TENANT, assertion, command_request, exchange_token,
        initialized_service_with_store_at, request, send, until, waiting_reads_leave_room,
    },
};

const NOW: u64 = 1_700_000_000;
fn read_path(subject: &str) -> String {
    format!(
        "/api/v1/passport/subjects/{subject}/projection?owner_presentation_grant_id=grant&purpose=living_record&recipient=recipient&period_starts_at_unix_seconds=1699999900&period_ends_at_unix_seconds=1700000100"
    )
}
const DEADLINE: Duration = Duration::from_secs(15);
const ONE_CLIENTS_PASSPORT_READS: usize = MAX_CONCURRENT_PASSPORT_READS / 4 * 3;

#[path = "consumer/evidence_http_tests.rs"]
mod evidence_http_tests;
#[path = "consumer/mutation_http_tests.rs"]
mod mutation_http_tests;

pub(crate) struct ReadGate {
    entered: Semaphore,
    release: Semaphore,
    enabled: AtomicBool,
    fail: AtomicBool,
    /// Gate the single-row claim and operation-receipt lookups behind the same semaphores.
    gate_row_reads: AtomicBool,
    gate_writes: AtomicBool,
    writes: AtomicU64,
    /// Injected latency (milliseconds) on the two claim-submission lookups, proving
    /// they overlap instead of running sequentially. Zero disables.
    submit_read_delay_ms: AtomicU64,
    /// Delayed claim-submission lookups in flight now, and the peak observed. Overlapping
    /// lookups reach a peak of two; sequential lookups never exceed one.
    submit_reads_in_flight: AtomicU64,
    submit_reads_peak: AtomicU64,
    /// Fail both claim-submission lookups with distinct reasons, proving error
    /// precedence and fail-closed retry.
    fail_submit_reads: AtomicBool,
    /// Hold successful committed snapshot writes after the inner store commits and before
    /// acknowledgement returns, independent of `gate_writes` and the projection gate.
    gate_acks: AtomicBool,
    writes_committed: Semaphore,
    ack_release: Semaphore,
    /// Panic once the held acknowledgement is released, as a committed-then-panicking writer.
    panic_after_ack_gate: AtomicBool,
    projection_calls: AtomicU64,
    /// Hold evidence record/transition writes behind `entered`/`release` before they reach the
    /// inner store, counting each one that does.
    gate_evidence_writes: AtomicBool,
    evidence_writes: AtomicU64,
    /// Refuse evidence record/transition writes as a backend failure.
    fail_evidence_writes: AtomicBool,
    /// Refuse to end a subject session.
    pub(crate) fail_session_ends: AtomicBool,
}

impl ReadGate {
    fn new() -> Self {
        Self {
            entered: Semaphore::new(0),
            release: Semaphore::new(0),
            enabled: AtomicBool::new(false),
            fail: AtomicBool::new(false),
            gate_row_reads: AtomicBool::new(false),
            gate_writes: AtomicBool::new(false),
            writes: AtomicU64::new(0),
            submit_read_delay_ms: AtomicU64::new(0),
            submit_reads_in_flight: AtomicU64::new(0),
            submit_reads_peak: AtomicU64::new(0),
            fail_submit_reads: AtomicBool::new(false),
            gate_acks: AtomicBool::new(false),
            writes_committed: Semaphore::new(0),
            ack_release: Semaphore::new(0),
            panic_after_ack_gate: AtomicBool::new(false),
            projection_calls: AtomicU64::new(0),
            gate_evidence_writes: AtomicBool::new(false),
            evidence_writes: AtomicU64::new(0),
            fail_evidence_writes: AtomicBool::new(false),
            fail_session_ends: AtomicBool::new(false),
        }
    }

    async fn hold_evidence_write(&self) -> Result<(), StoreError> {
        if self.gate_evidence_writes.load(Ordering::SeqCst) {
            self.entered.add_permits(1);
            self.release.acquire().await.unwrap().forget();
        }
        if self.fail_evidence_writes.load(Ordering::SeqCst) {
            return Err(StoreError::Backend {
                reason: "injected evidence write failure".to_owned(),
            });
        }
        self.evidence_writes.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    async fn wait_for_reads(&self, count: u32) {
        tokio::time::timeout(DEADLINE, self.entered.acquire_many(count))
            .await
            .expect("Passport reads did not overlap at the store")
            .unwrap()
            .forget();
    }

    /// Wait until one gated write has committed in the store and is holding its acknowledgement.
    async fn wait_for_commit(&self) {
        tokio::time::timeout(DEADLINE, self.writes_committed.acquire())
            .await
            .expect("no write committed behind the acknowledgement gate")
            .unwrap()
            .forget();
    }

    async fn hold_write(&self) {
        if self.gate_writes.load(Ordering::SeqCst) {
            self.entered.add_permits(1);
            self.release.acquire().await.unwrap().forget();
        }
        self.writes.fetch_add(1, Ordering::SeqCst);
    }

    /// After the inner store returned: hold a committed write's acknowledgement when armed,
    /// then return the store's original result unchanged.
    async fn acknowledge<T>(
        &self,
        committed: bool,
        result: Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        if committed && self.gate_acks.load(Ordering::SeqCst) {
            self.writes_committed.add_permits(1);
            self.ack_release.acquire().await.unwrap().forget();
            assert!(
                !self.panic_after_ack_gate.load(Ordering::SeqCst),
                "injected writer panic after a committed write"
            );
        }
        result
    }

    async fn hold_row_read(&self) {
        if self.gate_row_reads.load(Ordering::SeqCst) {
            self.entered.add_permits(1);
            self.release.acquire().await.unwrap().forget();
        }
    }

    async fn submit_read_delay(&self) {
        let millis = self.submit_read_delay_ms.load(Ordering::SeqCst);
        if millis > 0 {
            let in_flight = self.submit_reads_in_flight.fetch_add(1, Ordering::SeqCst) + 1;
            self.submit_reads_peak
                .fetch_max(in_flight, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(millis)).await;
            self.submit_reads_in_flight.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

// Clone is safe: `inner` shares the in-memory store's state and `gate` is already Arc-shared,
// so a clone gates through the identical read path rather than an independent store.
#[derive(Clone)]
pub(crate) struct GatedStore {
    inner: InMemoryStore,
    pub(crate) gate: Arc<ReadGate>,
}

impl GatedStore {
    pub(crate) fn over(inner: InMemoryStore) -> Self {
        Self {
            inner,
            gate: Arc::new(ReadGate::new()),
        }
    }
}

impl ServiceStateStore for GatedStore {
    async fn get_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredServiceSnapshot>, StoreError> {
        self.inner.get_service_snapshot(operator).await
    }
    async fn commit_authority(
        &self,
        operator: &OperatorPrincipal,
        commit: ratahq_store::AuthorityCommit<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        self.gate.hold_write().await;
        let result = self.inner.commit_authority(operator, commit).await;
        let committed = matches!(result, Ok(AtomicServiceOperationOutcome::Committed { .. }));
        self.gate.acknowledge(committed, result).await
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
        let result = self.inner.get_operation_by_id(operator, operation_id).await;
        self.gate.hold_row_read().await;
        result
    }
    async fn business_history(
        &self,
        operator: &OperatorPrincipal,
        query: &ratahq_store::BusinessHistoryQuery,
    ) -> Result<ratahq_store::BusinessHistoryPage, StoreError> {
        let result = self.inner.business_history(operator, query).await;
        self.gate.hold_row_read().await;
        result
    }
    async fn business_history_detail(
        &self,
        operator: &OperatorPrincipal,
        scope: &ratahq_store::HistoryScope,
        event_id: &str,
        retention_before_unix_seconds: u64,
    ) -> Result<Option<ratahq_store::BusinessHistoryEvent>, StoreError> {
        let result = self
            .inner
            .business_history_detail(operator, scope, event_id, retention_before_unix_seconds)
            .await;
        if retention_before_unix_seconds > 0 {
            self.gate.hold_row_read().await;
        }
        result
    }
    async fn get_registration_archive(
        &self,
        operator: &OperatorPrincipal,
        request_id: &str,
    ) -> Result<Option<RegistrationArchiveRecord>, StoreError> {
        self.inner
            .get_registration_archive(operator, request_id)
            .await
    }
    async fn registration_archives(
        &self,
        operator: &OperatorPrincipal,
        application_id: &str,
        key_id: &str,
        verifying_key: &[u8; 32],
    ) -> Result<Vec<RegistrationArchiveRecord>, StoreError> {
        self.inner
            .registration_archives(operator, application_id, key_id, verifying_key)
            .await
    }
    async fn put_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge: &StatusChallengeRecord,
    ) -> Result<(), StoreError> {
        self.inner.put_status_challenge(operator, challenge).await
    }
    async fn consume_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
        now_unix_seconds: u64,
    ) -> Result<Option<StatusChallengeRecord>, StoreError> {
        self.inner
            .consume_status_challenge(operator, challenge_id, now_unix_seconds)
            .await
    }
    async fn get_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
    ) -> Result<Option<StatusChallengeRecord>, StoreError> {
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
        if self.gate.fail_session_ends.load(Ordering::SeqCst) {
            return Err(StoreError::Backend {
                reason: "injected session end failure".to_owned(),
            });
        }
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

impl ContributionLedgerStore for GatedStore {
    async fn list_contribution_records(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Vec<StoredContributionRecord>, StoreError> {
        self.inner.list_contribution_records(operator).await
    }
    async fn contribution_chain_head(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<ContributionChainHead>, StoreError> {
        self.inner.contribution_chain_head(operator).await
    }
    async fn latest_contribution_record(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        record_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        if self.gate.fail_submit_reads.load(Ordering::SeqCst) {
            return Err(StoreError::Backend {
                reason: "injected claim lookup failure".to_owned(),
            });
        }
        let result = self
            .inner
            .latest_contribution_record(operator, kind, record_key)
            .await;
        self.gate.submit_read_delay().await;
        self.gate.hold_row_read().await;
        result
    }
    async fn first_contribution_record_in_scope(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        scope_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        if self.gate.fail_submit_reads.load(Ordering::SeqCst) {
            return Err(StoreError::Backend {
                reason: "injected subject lookup failure".to_owned(),
            });
        }
        let result = self
            .inner
            .first_contribution_record_in_scope(operator, kind, scope_key)
            .await;
        self.gate.submit_read_delay().await;
        result
    }
    async fn contribution_projection(
        &self,
        operator: &OperatorPrincipal,
        query: &ContributionProjectionQuery,
    ) -> Result<ContributionProjectionPage, StoreError> {
        self.gate.projection_calls.fetch_add(1, Ordering::SeqCst);
        let result = if self.gate.fail.load(Ordering::SeqCst) {
            Err(StoreError::Backend {
                reason: "injected Passport read failure".to_owned(),
            })
        } else {
            self.inner.contribution_projection(operator, query).await
        };
        if self.gate.enabled.load(Ordering::SeqCst) {
            self.gate.entered.add_permits(1);
            self.gate.release.acquire().await.unwrap().forget();
        }
        result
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
}

impl EvidenceV2Store for GatedStore {
    async fn put_evidence_record(
        &self,
        envelope: &ratahq_store::EvidenceRecordEnvelope,
    ) -> Result<ratahq_store::EvidencePutOutcome, StoreError> {
        self.gate.hold_evidence_write().await?;
        self.inner.put_evidence_record(envelope).await
    }
    async fn get_evidence_record(
        &self,
        tenant_id: &str,
        record_kind: &str,
        record_id: &str,
    ) -> Result<Option<ratahq_store::StoredEvidenceRecord>, StoreError> {
        self.inner
            .get_evidence_record(tenant_id, record_kind, record_id)
            .await
    }
    async fn list_evidence_records(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<ratahq_store::StoredEvidenceRecord>, StoreError> {
        self.inner.list_evidence_records(tenant_id).await
    }
    async fn put_evidence_transition(
        &self,
        envelope: &ratahq_store::EvidenceTransitionEnvelope,
    ) -> Result<ratahq_store::EvidencePutOutcome, StoreError> {
        self.gate.hold_evidence_write().await?;
        self.inner.put_evidence_transition(envelope).await
    }
    async fn get_evidence_transition(
        &self,
        tenant_id: &str,
        transition_id: &str,
    ) -> Result<Option<ratahq_store::StoredEvidenceTransition>, StoreError> {
        self.inner
            .get_evidence_transition(tenant_id, transition_id)
            .await
    }
    async fn list_evidence_transitions(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<ratahq_store::StoredEvidenceTransition>, StoreError> {
        self.inner.list_evidence_transitions(tenant_id).await
    }
    async fn erase_evidence_record(
        &self,
        request: &ratahq_store::EvidenceErasureRequest,
    ) -> Result<(), StoreError> {
        self.inner.erase_evidence_record(request).await
    }
    async fn get_evidence_delivery(
        &self,
        delivery: &ratahq_store::EvidenceDeliveryKey,
    ) -> Result<Option<String>, StoreError> {
        self.inner.get_evidence_delivery(delivery).await
    }
    async fn list_evidence_deliveries(
        &self,
        tenant_id: &str,
    ) -> Result<std::collections::BTreeMap<ratahq_store::EvidenceDeliveryKey, String>, StoreError>
    {
        self.inner.list_evidence_deliveries(tenant_id).await
    }
    async fn put_continuity_roster(
        &self,
        tenant_id: &str,
        roster: &ratahq_store::SealedContinuityRoster,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        self.inner
            .put_continuity_roster(tenant_id, roster, expected)
            .await
    }
    async fn get_continuity_roster(
        &self,
        tenant_id: &str,
    ) -> Result<Option<ratahq_store::StoredContinuityRoster>, StoreError> {
        self.inner.get_continuity_roster(tenant_id).await
    }
    async fn tenant_journal(
        &self,
        tenant_id: &str,
        after_tenant_sequence: u64,
        limit: usize,
    ) -> Result<Vec<ratahq_store::TenantJournalRecord>, StoreError> {
        self.inner
            .tenant_journal(tenant_id, after_tenant_sequence, limit)
            .await
    }
    async fn tenant_journal_high_water(&self, tenant_id: &str) -> Result<u64, StoreError> {
        self.inner.tenant_journal_high_water(tenant_id).await
    }
    async fn tenant_journal_head(&self, tenant_id: &str) -> Result<u64, StoreError> {
        self.inner.tenant_journal_head(tenant_id).await
    }
}

struct Fixture {
    app: Router,
    state: ConsumerAppState<GatedStore>,
    gate: Arc<ReadGate>,
    clock: Arc<AtomicU64>,
    token: String,
    manager: String,
    onboard_operation_id: String,
    /// Membership handle emitted by identity provisioning; the only subject the
    /// consumer surface admits for claims and owner-presented reads.
    subject: String,
}

async fn fixture() -> Fixture {
    let gate = Arc::new(ReadGate::new());
    let service = initialized_service_with_store_at(
        NOW,
        GatedStore {
            inner: InMemoryStore::new(),
            gate: Arc::clone(&gate),
        },
    )
    .await;
    let clock = Arc::new(AtomicU64::new(NOW));
    let state = ConsumerAppState::for_test(
        service,
        PUBLIC_ISSUER,
        Arc::clone(&clock),
        SERVICE_LOCK_WAIT,
    )
    .unwrap();
    let app = consumer_router(state.clone());
    let manager = exchange_token(&app, NOW).await;
    let (status, _, body) = send(
        &app,
        command_request(
            "/api/v1/management/applications",
            json!({"created_at_unix_seconds": NOW, "application_id": "application-http-consumer"}),
            &manager,
            "passport-concurrency-onboard",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let onboard_operation_id = body["result"]["operation_id"].as_str().unwrap().to_owned();
    let (status, _, body) = send(&app, request(
        "POST", "/api/v1/token",
        json!({
            "client_id": "client-http-consumer",
            "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
            "client_assertion": assertion("client-http-consumer", "consumer-http-key", 12, NOW, 120),
        }).to_string(),
        None,
    )).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let token = body["access_token"].as_str().unwrap().to_owned();
    // Claims and owner-presented reads admit only an emitted membership handle; the
    // fixture provisions one through the service-owned identity seam before any of
    // the gated store reads are armed.
    let subject = state
        .shared_service()
        .lock()
        .await
        .commit(|service| {
            service.provision_identity_membership(IdentityMembershipProvisioning {
                application: "application-http-consumer".to_owned(),
                tenant: TENANT.to_owned(),
                subject: "subject".to_owned(),
                participation_epoch: "epoch-http-consumer".to_owned(),
                account_user: "user-subject".to_owned(),
            })
        })
        .await
        .unwrap()
        .handle;
    state
        .shared_service()
        .lock()
        .await
        .submit_typed_claim(
            &token,
            SubmitTypedClaimCommand {
                idempotency_key: "passport-concurrency-claim".to_owned(),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                claim: claim_with_id("claim-concurrent", &subject),
            },
            NOW,
        )
        .await
        .unwrap();
    gate.enabled.store(true, Ordering::SeqCst);
    Fixture {
        app,
        state,
        gate,
        clock,
        token,
        manager,
        onboard_operation_id,
        subject,
    }
}

fn claim_with_id(claim_id: &str, subject: &str) -> UnstampedTypedClaim {
    UnstampedTypedClaim {
        claim_id: claim_id.to_owned(),
        signal_type: "test:affirmation/v1".to_owned(),
        category: ContributionClaimType::Affirmation,
        origin: ContributionOrigin::Human,
        envelope: UnstampedContributionClaimEnvelope {
            actor: "actor".to_owned(),
            subject: subject.to_owned(),
            activity_context: "context".to_owned(),
            vantage: Some(TestimonyVantage::Direct),
            authority: "authority".to_owned(),
            audience_purpose: ContributionPurpose::LivingRecord,
            evidence_uris: vec!["test://evidence/affirmation".to_owned()],
            known_gaps: "none".to_owned(),
            activity_at_unix_seconds: NOW - 10,
            observed_at_unix_seconds: NOW - 9,
            claimed_at_unix_seconds: NOW - 8,
            book_open_at_unix_seconds: NOW - 20,
            consent_grant_id: "grant".to_owned(),
            consent_recipient: "recipient".to_owned(),
            consent_period: ContributionPeriod {
                starts_at_unix_seconds: NOW - 100,
                ends_at_unix_seconds: NOW + 100,
            },
            contest_path: "contest".to_owned(),
            sensitivity: ContributionSensitivity::MemberVisible,
            processing_basis: "basis".to_owned(),
            jurisdiction: "jurisdiction".to_owned(),
            affected_parties: AffectedParties::Available(vec![]),
        },
        domain: None,
        claim_text: None,
        basis: None,
        modifier: None,
        stake: None,
        outcome: None,
        criteria: None,
        role_label: None,
        period: None,
        assisted_by: None,
        supersedes: None,
        value: Some(json!({"expression": "negative"})),
        incentive_context: None,
    }
}

fn read_future(
    fixture: &Fixture,
    limit: Option<u16>,
) -> std::pin::Pin<
    Box<dyn Future<Output = (StatusCode, axum::http::HeaderMap, serde_json::Value)> + Send>,
> {
    let app = fixture.app.clone();
    let token = fixture.token.clone();
    // A distinct `limit` gives a read its own single-flight key: identical
    // concurrent queries share one store fetch, so store-level overlap can only
    // be observed between reads whose keys differ.
    let mut uri = read_path(&fixture.subject);
    if let Some(limit) = limit {
        uri.push_str(&format!("&limit={limit}"));
    }
    Box::pin(async move { send(&app, request("GET", &uri, Body::empty(), Some(&token))).await })
}

fn spawn_read(
    fixture: &Fixture,
    limit: Option<u16>,
) -> tokio::task::JoinHandle<(StatusCode, axum::http::HeaderMap, serde_json::Value)> {
    tokio::spawn(read_future(fixture, limit))
}

/// Poll a manually driven request once; it must still be pending at a known gate.
fn assert_pending<T: std::fmt::Debug>(
    future: &mut std::pin::Pin<Box<dyn Future<Output = T> + Send>>,
    reason: &str,
) {
    if let Poll::Ready(output) = future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        panic!("{reason}: completed with {output:?}");
    }
}

/// An ordinary, uncontended read through the projection gate.
async fn control_read(fixture: &Fixture) -> serde_json::Value {
    let read = spawn_read(fixture, None);
    fixture.gate.wait_for_reads(1).await;
    fixture.gate.release.add_permits(1);
    let (status, _, body) = tokio::time::timeout(DEADLINE, read).await.unwrap().unwrap();
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

#[tokio::test]
async fn passport_shared_fetch_failure_releases_all_waiters_without_retry() {
    let fixture = fixture().await;
    fixture.gate.fail.store(true, Ordering::SeqCst);
    let mut reads: Vec<_> = (0..ONE_CLIENTS_PASSPORT_READS)
        .map(|_| read_future(&fixture, None))
        .collect();
    for read in &mut reads {
        assert_pending(read, "shared failure must wait for the store");
    }
    assert_eq!(fixture.gate.projection_calls.load(Ordering::SeqCst), 1);
    fixture.gate.wait_for_reads(1).await;
    fixture.gate.release.add_permits(1);
    for read in reads {
        let (status, _, body) = tokio::time::timeout(DEADLINE, read).await.unwrap();
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
        assert_eq!(body["code"], "dependency-unavailable");
    }
    assert_eq!(fixture.gate.projection_calls.load(Ordering::SeqCst), 1);
    fixture.gate.fail.store(false, Ordering::SeqCst);
    control_read(&fixture).await;
    assert_eq!(fixture.gate.projection_calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn passport_shared_fetch_leader_cancellation_settles_followers_and_recovers() {
    let fixture = fixture().await;
    let mut leader = read_future(&fixture, None);
    let mut follower = read_future(&fixture, None);
    assert_pending(&mut leader, "leader must reach the store");
    assert_pending(&mut follower, "follower must join the store attempt");
    fixture.gate.wait_for_reads(1).await;
    drop(leader);
    let (status, _, body) = tokio::time::timeout(DEADLINE, follower).await.unwrap();
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(fixture.gate.projection_calls.load(Ordering::SeqCst), 1);
    control_read(&fixture).await;
    assert_eq!(fixture.gate.projection_calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn passport_shared_fetch_follower_cancellation_preserves_leader_result() {
    let fixture = fixture().await;
    let mut leader = read_future(&fixture, None);
    let mut cancelled = read_future(&fixture, None);
    let mut follower = read_future(&fixture, None);
    assert_pending(&mut leader, "leader must reach the store");
    assert_pending(&mut cancelled, "cancelled follower must join");
    assert_pending(&mut follower, "surviving follower must join");
    fixture.gate.wait_for_reads(1).await;
    drop(cancelled);
    fixture.gate.release.add_permits(1);
    let (status, _, page) = tokio::time::timeout(DEADLINE, leader).await.unwrap();
    assert_eq!(status, StatusCode::OK, "{page}");
    let (status, _, shared) = tokio::time::timeout(DEADLINE, follower).await.unwrap();
    assert_eq!(status, StatusCode::OK, "{shared}");
    assert_eq!(shared, page);
    assert_eq!(fixture.gate.projection_calls.load(Ordering::SeqCst), 1);
    control_read(&fixture).await;
    assert_eq!(fixture.gate.projection_calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn passport_shared_fetch_reauthorizes_each_waiter_after_revocation() {
    let fixture = fixture().await;
    let mut leader = read_future(&fixture, None);
    let mut follower = read_future(&fixture, None);
    assert_pending(&mut leader, "leader must reach the store");
    assert_pending(&mut follower, "follower must join");
    fixture.gate.wait_for_reads(1).await;
    let (status, _, body) = send(
        &fixture.app,
        disable_authority_request(&fixture, "shared-fetch-disable-authority"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    fixture.gate.release.add_permits(1);
    for read in [leader, follower] {
        let (status, _, body) = tokio::time::timeout(DEADLINE, read).await.unwrap();
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
        assert_eq!(body["code"], "workload_authority_revoked");
    }
    assert_eq!(fixture.gate.projection_calls.load(Ordering::SeqCst), 1);
}

fn published_revision(fixture: &Fixture) -> Option<SnapshotRevision> {
    fixture
        .state
        .read_for_authorized_now()
        .unwrap()
        .0
        .revision()
}

fn disable_authority_request(fixture: &Fixture, key: &str) -> axum::http::Request<Body> {
    command_request(
        "/api/v1/management/clients/client-http-consumer/lifecycle",
        json!({
            "created_at_unix_seconds": NOW,
            "expected_client_epoch": 1,
            "expected_key_epoch": 1,
            "expected_grant_epoch": 1,
            "action": {"action": "disable-authority"},
        }),
        &fixture.manager,
        key,
    )
}

/// Start an unrelated real token exchange whose store commit holds its acknowledgement, and
/// return once that revision is durable but not yet published.
async fn commit_unacknowledged_token_exchange(
    fixture: &Fixture,
) -> tokio::task::JoinHandle<String> {
    fixture.gate.gate_acks.store(true, Ordering::SeqCst);
    let app = fixture.app.clone();
    let writer = tokio::spawn(async move { exchange_token(&app, NOW).await });
    fixture.gate.wait_for_commit().await;
    writer
}

/// Prepare at the old publication, then let the fetch observe the durable-but-unpublished
/// revision; the read must then park in catch-up rather than complete.
async fn read_parked_in_catch_up(
    fixture: &Fixture,
) -> std::pin::Pin<
    Box<dyn Future<Output = (StatusCode, axum::http::HeaderMap, serde_json::Value)> + Send>,
> {
    let mut read = read_future(fixture, None);
    assert_pending(&mut read, "the read did not reach its fetch");
    fixture.gate.wait_for_reads(1).await;
    fixture.gate.release.add_permits(1);
    assert_pending(
        &mut read,
        "the read finished before its snapshot's local commit was published",
    );
    read
}

#[tokio::test]
async fn published_reads_serve_last_acknowledged_state_until_the_commit_installs() {
    let fixture = fixture().await;
    let path = format!(
        "/api/v1/passport/grants/publish-test-grant-00000001?subject={}",
        fixture.subject
    );
    let (status, _, before) = send(
        &fixture.app,
        request("GET", &path, Body::empty(), Some(&fixture.token)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{before}");
    assert_eq!(before["grant"], serde_json::Value::Null);
    let consent_revision = before["consent_revision"].as_u64().unwrap();
    let publication_revision = fixture
        .state
        .read_for_authorized_now()
        .unwrap()
        .0
        .revision()
        .unwrap();
    fixture.gate.gate_writes.store(true, Ordering::SeqCst);
    let writer = tokio::spawn({
        let app = fixture.app.clone();
        let token = fixture.token.clone();
        let subject = fixture.subject.clone();
        async move {
            let mut command = command_request(
                "/api/v1/passport/grants",
                json!({
                    "subject": subject,
                    "purpose": "living_record",
                    "recipient": "recipient",
                    "period_starts_at_unix_seconds": NOW - 100,
                    "period_ends_at_unix_seconds": NOW + 100,
                    "expected_consent_revision": consent_revision,
                }),
                &token,
                "PublishGrantRegisterKey1",
            );
            command.headers_mut().insert(
                "Owner-Presentation-Grant-Id",
                "publish-test-grant-00000001".parse().unwrap(),
            );
            send(&app, command).await
        }
    });
    fixture.gate.wait_for_reads(1).await;
    let (status, _, during) = tokio::time::timeout(
        DEADLINE,
        send(
            &fixture.app,
            request("GET", &path, Body::empty(), Some(&fixture.token)),
        ),
    )
    .await
    .expect("a staged write blocked a published inspection");
    assert_eq!(status, StatusCode::OK, "{during}");
    assert_eq!(during["consent_revision"], consent_revision);
    assert_eq!(during["grant"], serde_json::Value::Null);
    assert_eq!(
        fixture
            .state
            .read_for_authorized_now()
            .unwrap()
            .0
            .revision(),
        Some(publication_revision),
    );
    fixture.gate.gate_writes.store(false, Ordering::SeqCst);
    fixture.gate.release.add_permits(1);
    let (status, _, written) = tokio::time::timeout(DEADLINE, writer)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(status, StatusCode::OK, "{written}");
    let (status, _, after) = send(
        &fixture.app,
        request("GET", &path, Body::empty(), Some(&fixture.token)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{after}");
    assert_eq!(after["consent_revision"], consent_revision + 1);
    assert_eq!(
        after["grant"],
        json!({
            "grant_id": "publish-test-grant-00000001",
            "subject": fixture.subject,
            "purpose": "living_record",
            "recipient": "recipient",
            "period_starts_at_unix_seconds": NOW - 100,
            "period_ends_at_unix_seconds": NOW + 100,
            "registered_at_unix_seconds": NOW,
        }),
    );
    assert_eq!(
        fixture
            .state
            .read_for_authorized_now()
            .unwrap()
            .0
            .revision(),
        Some(SnapshotRevision(publication_revision.0 + 1)),
    );
}

#[tokio::test]
async fn passport_http_finalize_authorizes_against_the_latest_publication() {
    let fixture = fixture().await;
    let read = spawn_read(&fixture, None);
    fixture.gate.wait_for_reads(1).await;
    let (status, _, body) = tokio::time::timeout(
        DEADLINE,
        send(
            &fixture.app,
            command_request(
                "/api/v1/management/clients/client-http-consumer/lifecycle",
                json!({
                    "created_at_unix_seconds": NOW,
                    "expected_client_epoch": 1,
                    "expected_key_epoch": 1,
                    "expected_grant_epoch": 1,
                    "action": {"action": "disable-authority"},
                }),
                &fixture.manager,
                "DisableMidFetchKey_0001",
            ),
        ),
    )
    .await
    .expect("client disablement was blocked by a fetched read");
    assert_eq!(status, StatusCode::OK, "{body}");
    fixture.gate.release.add_permits(1);
    let (status, _, body) = tokio::time::timeout(DEADLINE, read).await.unwrap().unwrap();
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "workload_authority_revoked");
    assert!(body.get("signals").is_none());
}

/// The diagnosed ordering: prepare at publication N; the store commits N+1 and holds its
/// acknowledgement; the fetch observes N+1. The read must wait for that local commit's
/// publication — neither refusing nor refetching — and then finalize against it.
#[tokio::test]
async fn passport_http_waits_for_local_commit_publication_without_refetch() {
    let fixture = fixture().await;
    let control = control_read(&fixture).await;
    let published = published_revision(&fixture);
    let writer = commit_unacknowledged_token_exchange(&fixture).await;
    let calls = fixture.gate.projection_calls.load(Ordering::SeqCst);
    let read = read_parked_in_catch_up(&fixture).await;
    assert_eq!(published_revision(&fixture), published);

    fixture.gate.ack_release.add_permits(1);
    tokio::time::timeout(DEADLINE, writer)
        .await
        .expect("the held token exchange never acknowledged")
        .unwrap();
    let (status, _, body) = tokio::time::timeout(DEADLINE, read)
        .await
        .expect("the read was not woken by its commit's publication");
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["signals"][0]["claim"]["claim_id"], "claim-concurrent");
    assert_eq!(body["counts_by_type"]["test:affirmation/v1"]["active"], 1);
    assert_eq!(body["signals"], control["signals"]);
    assert_eq!(
        fixture.gate.projection_calls.load(Ordering::SeqCst) - calls,
        1,
        "catch-up repeated the fetch"
    );
}

/// A fetched snapshot already covered by committed authority never waits: it completes while
/// a later commit holds both its acknowledgement and the writer's service mutex.
#[tokio::test]
async fn passport_http_covered_reads_finish_while_a_commit_is_unacknowledged() {
    let fixture = fixture().await;
    let inspect = format!(
        "/api/v1/passport/grants/publish-test-grant-00000001?subject={}",
        fixture.subject
    );
    let (status, _, before) = send(
        &fixture.app,
        request("GET", &inspect, Body::empty(), Some(&fixture.token)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{before}");
    let control = control_read(&fixture).await;
    let published = published_revision(&fixture);

    let mut read = read_future(&fixture, None);
    assert_pending(&mut read, "the read did not reach its fetch");
    fixture.gate.wait_for_reads(1).await;
    let writer = commit_unacknowledged_token_exchange(&fixture).await;
    fixture.gate.release.add_permits(1);
    let (status, _, body) = tokio::time::timeout(DEADLINE, read)
        .await
        .expect("a covered read waited for an unrelated unacknowledged commit");
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["signals"], control["signals"]);
    let (status, _, during) = tokio::time::timeout(
        DEADLINE,
        send(
            &fixture.app,
            request("GET", &inspect, Body::empty(), Some(&fixture.token)),
        ),
    )
    .await
    .expect("an unacknowledged commit blocked a published inspection");
    assert_eq!(status, StatusCode::OK, "{during}");
    assert_eq!(during, before);
    assert_eq!(published_revision(&fixture), published);
    assert_eq!(fixture.gate.ack_release.available_permits(), 0);

    fixture.gate.ack_release.add_permits(1);
    tokio::time::timeout(DEADLINE, writer)
        .await
        .unwrap()
        .unwrap();
}

/// The commit a read waits for revokes the caller: final authorization against the new
/// publication refuses rather than releasing the fetched page.
#[tokio::test]
async fn passport_http_catch_up_reauthorizes_a_revoking_publication() {
    let fixture = fixture().await;
    fixture.gate.gate_acks.store(true, Ordering::SeqCst);
    let writer = tokio::spawn({
        let app = fixture.app.clone();
        let command = disable_authority_request(&fixture, "DisableCatchUpKey_00001");
        async move { send(&app, command).await }
    });
    fixture.gate.wait_for_commit().await;
    let read = read_parked_in_catch_up(&fixture).await;
    fixture.gate.ack_release.add_permits(1);
    let (status, _, body) = tokio::time::timeout(DEADLINE, writer)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, _, body) = tokio::time::timeout(DEADLINE, read).await.unwrap();
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "workload_authority_revoked");
    assert!(body.get("signals").is_none());
}

/// Trusted time is resampled after the catch-up wait, not reused from before it.
#[tokio::test]
async fn passport_http_catch_up_resamples_trusted_time_after_publication() {
    let fixture = fixture().await;
    let writer = commit_unacknowledged_token_exchange(&fixture).await;
    let read = read_parked_in_catch_up(&fixture).await;
    fixture.clock.store(NOW + 600, Ordering::SeqCst);
    fixture.gate.ack_release.add_permits(1);
    tokio::time::timeout(DEADLINE, writer)
        .await
        .unwrap()
        .unwrap();
    let (status, _, body) = tokio::time::timeout(DEADLINE, read).await.unwrap();
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(body["code"], "invalid-token");
    assert!(body.get("signals").is_none());
}

/// Closing supervision wakes a read parked in catch-up even though the commit it waits for
/// is still unacknowledged, and the read returns its page slot and admission.
#[tokio::test]
async fn passport_http_closed_supervision_wakes_a_pending_catch_up() {
    let fixture = fixture().await;
    let writer = commit_unacknowledged_token_exchange(&fixture).await;
    let read_capacity = fixture.state.read_capacity_permits().available_permits();
    let read = read_parked_in_catch_up(&fixture).await;
    fixture.state.close_mutations();
    let (status, _, body) = tokio::time::timeout(DEADLINE, read)
        .await
        .expect("closing supervision did not wake the catch-up wait");
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["code"], "dependency-unavailable");
    assert!(body.get("signals").is_none());
    assert_eq!(fixture.gate.ack_release.available_permits(), 0);
    assert_eq!(
        fixture.state.passport_read_permits().available_permits(),
        MAX_CONCURRENT_PASSPORT_READS
    );
    assert_eq!(
        fixture.state.read_capacity_permits().available_permits(),
        read_capacity
    );
    // The already-owned write may still settle after the fence.
    fixture.gate.ack_release.add_permits(1);
    tokio::time::timeout(DEADLINE, writer)
        .await
        .unwrap()
        .unwrap();
}

/// A writer that panics after its store commit fails its owner: the waiting read is woken
/// by supervision and refused without a payload, and its slots are restored.
#[tokio::test]
async fn passport_http_writer_panic_after_commit_fails_a_waiting_read_closed() {
    let fixture = fixture().await;
    fixture.gate.gate_acks.store(true, Ordering::SeqCst);
    fixture
        .gate
        .panic_after_ack_gate
        .store(true, Ordering::SeqCst);
    let writer = tokio::spawn({
        let app = fixture.app.clone();
        let command = disable_authority_request(&fixture, "DisablePanicKey_0000001");
        async move { send(&app, command).await }
    });
    fixture.gate.wait_for_commit().await;
    let read_capacity = fixture.state.read_capacity_permits().available_permits();
    let read = read_parked_in_catch_up(&fixture).await;
    fixture.gate.ack_release.add_permits(1);
    let (status, _, body) = tokio::time::timeout(DEADLINE, read).await.unwrap();
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["code"], "dependency-unavailable");
    assert!(body.get("signals").is_none());
    let (status, _, body) = tokio::time::timeout(DEADLINE, writer)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert!(!fixture.state.mutations_healthy());
    assert_eq!(
        fixture.state.passport_read_permits().available_permits(),
        MAX_CONCURRENT_PASSPORT_READS
    );
    assert_eq!(
        fixture.state.read_capacity_permits().available_permits(),
        read_capacity
    );
}

#[tokio::test]
async fn passport_http_reads_overlap_and_completed_writes_do_not_restart_them() {
    let fixture = fixture().await;
    let read_capacity = fixture.state.read_capacity_permits().available_permits();
    let first = spawn_read(&fixture, Some(64));
    let second = spawn_read(&fixture, Some(65));
    fixture.gate.wait_for_reads(2).await;
    // An admitted read keeps its slot until it is answered.
    assert_eq!(
        fixture.state.read_capacity_permits().available_permits(),
        read_capacity - 2
    );

    // This real token exchange commits while both SQL snapshots are held in flight.
    let _manager = tokio::time::timeout(DEADLINE, exchange_token(&fixture.app, NOW))
        .await
        .expect("an unrelated token write was blocked by Passport reads");

    fixture.gate.release.add_permits(2);
    for read in [first, second] {
        let (status, _, body) = tokio::time::timeout(DEADLINE, read)
            .await
            .expect("read retried instead of accepting its coherent snapshot")
            .unwrap();
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["signals"][0]["claim"]["claim_id"], "claim-concurrent");
        assert_eq!(body["counts_by_type"]["test:affirmation/v1"]["active"], 1);
    }
}

/// One client gets three quarters of the page slots; its further reads queue for one of them.
#[tokio::test]
async fn passport_http_reads_queue_for_a_bounded_number_of_page_slots() {
    let fixture = fixture().await;
    let most = ONE_CLIENTS_PASSPORT_READS;
    let held = (0..most)
        .map(|index| spawn_read(&fixture, Some(64 + u16::try_from(index).unwrap())))
        .collect::<Vec<_>>();
    fixture
        .gate
        .wait_for_reads(u32::try_from(most).unwrap())
        .await;
    let mut queued = read_future(&fixture, Some(64 + most as u16));
    // The queued read authorizes, but cannot reach the store while its client's slots are held.
    assert_pending(&mut queued, "a queued read bypassed the page-slot bound");
    assert_eq!(
        fixture.state.passport_read_permits().available_permits(),
        MAX_CONCURRENT_PASSPORT_READS - most
    );
    let queued = tokio::spawn(queued);
    assert_eq!(fixture.gate.entered.available_permits(), 0);
    assert!(!queued.is_finished());
    fixture.gate.release.add_permits(1);
    fixture.gate.wait_for_reads(1).await;
    fixture.gate.release.add_permits(most);
    for read in held.into_iter().chain([queued]) {
        let (status, _, body) = tokio::time::timeout(DEADLINE, read)
            .await
            .expect("a Passport read never received a page slot")
            .unwrap();
        assert_eq!(status, StatusCode::OK, "{body}");
    }
}

#[tokio::test]
async fn waiting_passport_reads_leave_room_for_other_requests() {
    let fixture = fixture().await;
    let expected = control_read(&fixture).await;
    fixture.gate.release.add_permits(2);
    let path = read_path(&fixture.subject);
    let answer = waiting_reads_leave_room(
        &fixture.app,
        &fixture.state,
        fixture.state.passport_read_permits(),
        || request("GET", &path, Body::empty(), Some(&fixture.token)),
        request(
            "GET",
            "/api/v1/management/clients",
            Body::empty(),
            Some(&fixture.manager),
        ),
    )
    .await;
    assert_eq!(answer, expected);
}

/// With every read place taken by slow reads, reads whose turn came wait for a read place and hold
/// nothing else: all write places stay usable.
#[tokio::test]
async fn reads_whose_turn_came_leave_every_write_place() {
    let fixture = fixture().await;
    let (reads, places) = (
        fixture.state.read_capacity_permits(),
        fixture.state.in_flight_permits(),
    );
    let class = u32::try_from(reads.available_permits()).unwrap();
    let writes = places.available_permits() - reads.available_permits();
    let turns = fixture.state.passport_read_permits();
    let held = Arc::clone(&turns)
        .try_acquire_many_owned(MAX_CONCURRENT_PASSPORT_READS as u32)
        .unwrap();
    let waiting: Vec<_> = (0..ONE_CLIENTS_PASSPORT_READS)
        .map(|_| spawn_read(&fixture, None))
        .collect();
    until(|| fixture.state.waiting_reads() == waiting.len()).await;
    // Slow reads, as admission counts them.
    let slow = (
        Arc::clone(&reads).try_acquire_many_owned(class).unwrap(),
        Arc::clone(&places).try_acquire_many_owned(class).unwrap(),
    );
    drop(held);
    until(|| turns.available_permits() == MAX_CONCURRENT_PASSPORT_READS - waiting.len()).await;
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    let commit = fixture.state.shared_service().lock().await;
    let written: Vec<_> = (0..writes)
        .map(|index| {
            let app = fixture.app.clone();
            let write = command_request(
                "/api/v1/memberships",
                json!({"account_ref": format!("beside-turns-{index}")}),
                &fixture.token,
                &format!("beside-turns-membership-{index}"),
            );
            tokio::spawn(async move { send(&app, write).await })
        })
        .collect();
    until(|| {
        places.available_permits() == 0 || written.iter().any(tokio::task::JoinHandle::is_finished)
    })
    .await;
    drop(commit);
    for write in written {
        let (status, _, body) = write.await.unwrap();
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    drop(slow);
    fixture.gate.release.add_permits(waiting.len());
    for read in waiting {
        let (status, _, body) = tokio::time::timeout(DEADLINE, read).await.unwrap().unwrap();
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    until(|| reads.available_permits() == class as usize).await;
}

/// A token that ended while its read waited is refused before the store is asked.
#[tokio::test]
async fn a_token_that_ends_while_its_passport_read_waits_reads_nothing() {
    let fixture = fixture().await;
    let held = fixture
        .state
        .passport_read_permits()
        .try_acquire_many_owned(MAX_CONCURRENT_PASSPORT_READS as u32)
        .unwrap();
    let read = spawn_read(&fixture, None);
    until(|| fixture.state.waiting_reads() == 1).await;
    fixture.clock.store(NOW + 601, Ordering::SeqCst);
    drop(held);
    let (status, _, body) = tokio::time::timeout(Duration::from_secs(5), read)
        .await
        .expect("the read went on to the store")
        .unwrap();
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(body["code"], "invalid-token");
    assert_eq!(fixture.gate.projection_calls.load(Ordering::SeqCst), 0);
}

/// A request that would be refused is refused at once, however many reads wait; one that waits in
/// vain gets the same retryable refusal as ever.
#[tokio::test]
async fn a_passport_read_is_refused_before_it_waits_or_as_retryable() {
    let mut fixture = fixture().await;
    let held = fixture
        .state
        .passport_read_permits()
        .try_acquire_many_owned(MAX_CONCURRENT_PASSPORT_READS as u32)
        .unwrap();
    let path = read_path(&fixture.subject);
    for (path, token, expected) in [
        (&path, "unknown", "invalid-token"),
        (
            &path,
            fixture.manager.as_str(),
            "access_token_scope_insufficient",
        ),
        (
            &format!("{path}&limit=none"),
            fixture.token.as_str(),
            "malformed-request",
        ),
    ] {
        let read = send(
            &fixture.app,
            request("GET", path, Body::empty(), Some(token)),
        );
        let (_, _, body) = tokio::time::timeout(Duration::from_secs(5), read)
            .await
            .unwrap();
        assert_eq!(body["code"], expected, "{body}");
    }
    fixture.app = consumer_router(
        fixture
            .state
            .clone()
            .with_lock_wait(Duration::from_millis(50)),
    );
    let (status, headers, body) = read_future(&fixture, None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["code"], "dependency-unavailable");
    assert!(headers.contains_key(axum::http::header::RETRY_AFTER));
    drop(held);
}

/// A body that arrives when the test says so.
struct LateBody(Option<tokio::sync::oneshot::Receiver<axum::body::Bytes>>);

impl http_body::Body for LateBody {
    type Data = axum::body::Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        mut self: std::pin::Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        let Some(arrival) = self.0.as_mut() else {
            return Poll::Ready(None);
        };
        let Poll::Ready(bytes) = std::pin::Pin::new(arrival).poll(context) else {
            return Poll::Pending;
        };
        self.0 = None;
        Poll::Ready(Some(Ok(http_body::Frame::data(bytes.unwrap()))))
    }
}

/// The access token is checked again when the body is complete: one that ended meanwhile, by
/// time or by revocation, writes nothing.
#[tokio::test]
async fn a_token_that_ends_while_its_body_arrives_writes_nothing() {
    for end in ["none", "expired", "revoked"] {
        let fixture = fixture().await;
        let body = json!({"account_ref": "late-account"});
        let (arrive, arrival) = tokio::sync::oneshot::channel();
        let mut write = command_request(
            "/api/v1/memberships",
            json!({}),
            &fixture.token,
            "passport-late-body-account",
        );
        *write.body_mut() = Body::new(LateBody(Some(arrival)));
        let app = fixture.app.clone();
        let mut write: std::pin::Pin<Box<dyn Future<Output = _> + Send>> =
            Box::pin(async move { send(&app, write).await });
        assert_pending(&mut write, "the write did not wait for its body");
        match end {
            "expired" => fixture.clock.store(NOW + 601, Ordering::SeqCst),
            "revoked" => {
                let revoke = disable_authority_request(&fixture, "DisableLateBody_0000001");
                let (status, _, body) = send(&fixture.app, revoke).await;
                assert_eq!(status, StatusCode::OK, "{body}");
            }
            _ => {}
        }
        let writes = fixture.gate.writes.load(Ordering::SeqCst);
        arrive.send(body.to_string().into()).unwrap();
        let (status, _, body) = write.await;
        let written = fixture.gate.writes.load(Ordering::SeqCst) - writes;
        if end == "none" {
            assert_eq!((status, written), (StatusCode::OK, 1), "{body}");
        } else {
            let (refusal, code) = if end == "revoked" {
                (StatusCode::FORBIDDEN, "workload_authority_revoked")
            } else {
                (StatusCode::UNAUTHORIZED, "invalid-token")
            };
            assert_eq!((status, written), (refusal, 0), "{body}");
            assert_eq!(body["code"], code);
        }
    }
}

#[tokio::test]
async fn passport_http_resamples_trusted_time_after_fetch_including_failures() {
    for failed_fetch in [false, true] {
        let fixture = fixture().await;
        fixture.gate.fail.store(failed_fetch, Ordering::SeqCst);
        let read = spawn_read(&fixture, None);
        fixture.gate.wait_for_reads(1).await;
        fixture.clock.store(NOW + 600, Ordering::SeqCst);
        fixture.gate.release.add_permits(1);
        let (status, _, body) = tokio::time::timeout(DEADLINE, read).await.unwrap().unwrap();
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
        assert_eq!(body["code"], "invalid-token");
        assert!(body.get("signals").is_none());
    }
}

#[tokio::test]
async fn passport_http_rechecks_time_after_waiting_to_finalize() {
    let fixture = fixture().await;
    let mut read = Box::pin(send(
        &fixture.app,
        request(
            "GET",
            &read_path(&fixture.subject),
            Body::empty(),
            Some(&fixture.token),
        ),
    ));
    let mut context = Context::from_waker(Waker::noop());
    assert!(matches!(read.as_mut().poll(&mut context), Poll::Pending));
    fixture.gate.wait_for_reads(1).await;
    fixture.gate.release.add_permits(1);
    fixture.clock.store(NOW + 600, Ordering::SeqCst);
    let (status, _, body) = tokio::time::timeout(DEADLINE, read).await.unwrap();
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(body["code"], "invalid-token");
}

/// A single-row read (dispute state or operation receipt) must not hold the owning-service lock
/// across its store round-trip, and must reauthorize with a trusted time sampled after the fetch.
async fn assert_row_read_releases_lock_and_reauthorizes(
    path: String,
    bearer: fn(&Fixture) -> String,
) {
    for advance_clock in [false, true] {
        let fixture = fixture().await;
        fixture.gate.gate_row_reads.store(true, Ordering::SeqCst);
        let app = fixture.app.clone();
        let token = bearer(&fixture);
        let uri = path.replace("{operation_id}", &fixture.onboard_operation_id);
        let read = tokio::spawn(async move {
            send(&app, request("GET", &uri, Body::empty(), Some(&token))).await
        });
        fixture.gate.wait_for_reads(1).await;
        let guard = tokio::time::timeout(DEADLINE, fixture.state.shared_service().lock())
            .await
            .expect("the row fetch retained the service lock");
        drop(guard);
        if advance_clock {
            fixture.clock.store(NOW + 600, Ordering::SeqCst);
        }
        fixture.gate.release.add_permits(1);
        let (status, _, body) = tokio::time::timeout(DEADLINE, read).await.unwrap().unwrap();
        if advance_clock {
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
            assert_eq!(body["code"], "invalid-token");
        } else {
            assert_eq!(status, StatusCode::OK, "{body}");
        }
    }
}

#[tokio::test]
async fn dispute_state_http_read_releases_the_service_lock_during_fetch() {
    assert_row_read_releases_lock_and_reauthorizes(
        "/api/v1/contribution/claims/claim-concurrent/dispute-state".to_owned(),
        |fixture| fixture.token.clone(),
    )
    .await;
}

#[tokio::test]
async fn operation_http_read_releases_the_service_lock_during_fetch() {
    assert_row_read_releases_lock_and_reauthorizes(
        "/api/v1/management/operations/{operation_id}".to_owned(),
        |fixture| fixture.manager.clone(),
    )
    .await;
}

/// Each claim-submission lookup sleeps 250 ms. Overlap is proven by the peak
/// number of lookups in flight at once, not by wall time, so a slow or
/// instrumented runner cannot turn it into a false failure.
#[tokio::test]
async fn claim_submission_overlaps_its_two_store_reads() {
    let fixture = fixture().await;
    fixture
        .gate
        .submit_read_delay_ms
        .store(250, Ordering::SeqCst);
    let started = tokio::time::Instant::now();
    fixture
        .state
        .shared_service()
        .lock()
        .await
        .submit_typed_claim(
            &fixture.token,
            SubmitTypedClaimCommand {
                idempotency_key: "passport-concurrency-claim-two".to_owned(),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                claim: claim_with_id("claim-concurrent-two", &fixture.subject),
            },
            NOW,
        )
        .await
        .unwrap();
    let elapsed = started.elapsed();
    assert_eq!(
        fixture.gate.submit_reads_peak.load(Ordering::SeqCst),
        2,
        "claim-submission reads ran sequentially"
    );
    assert!(
        elapsed >= Duration::from_millis(250),
        "injected read latency did not apply: {elapsed:?}"
    );
}

/// Both submission lookups fail: the claim lookup's error wins (sequential
/// precedence), nothing is staged or poisoned, and the identical retry after
/// healing commits once and replays byte-identically.
#[tokio::test]
async fn failed_claim_reads_fail_closed_and_retry_cleanly() {
    let fixture = fixture().await;
    let service = fixture.state.shared_service();
    let before = service.lock().await.revision();
    fixture.gate.fail_submit_reads.store(true, Ordering::SeqCst);
    let command = || SubmitTypedClaimCommand {
        idempotency_key: "passport-concurrency-claim-retry".to_owned(),
        created_at_unix_seconds: NOW,
        expected_participation_epoch: 1,
        claim: claim_with_id("claim-concurrent-retry", &fixture.subject),
    };
    let error = service
        .lock()
        .await
        .submit_typed_claim(&fixture.token, command(), NOW)
        .await
        .unwrap_err();
    let ServiceError::DurableStateUnreadable { detail } = error else {
        panic!("failed reads must stay opaque, got {error:?}");
    };
    assert_eq!(
        detail,
        "storage backend failed: injected claim lookup failure"
    );
    {
        let guard = service.lock().await;
        assert_eq!(guard.revision(), before);
        assert!(!guard.is_poisoned());
    }
    fixture
        .gate
        .fail_submit_reads
        .store(false, Ordering::SeqCst);
    let committed = service
        .lock()
        .await
        .submit_typed_claim(&fixture.token, command(), NOW)
        .await
        .unwrap();
    let after = service.lock().await.revision();
    assert_ne!(before, after);
    let replayed = service
        .lock()
        .await
        .submit_typed_claim(&fixture.token, command(), NOW)
        .await
        .unwrap();
    assert_eq!(service.lock().await.revision(), after);
    assert_eq!(replayed.result_bytes, committed.result_bytes);
}

/// Sign a status proof in the dedicated applicant-proof domain for one issued challenge.
fn status_proof(
    signing_key: &SigningKey,
    application_id: &str,
    key_id: &str,
    challenge_id: &str,
    nonce: &str,
    at: u64,
) -> String {
    let nonce_bytes = URL_SAFE_NO_PAD
        .decode(nonce)
        .expect("challenge nonce decodes");
    let header = json!({
        "alg": "EdDSA",
        "typ": "ratahq-registration-status+jwt",
        "kid": key_id,
    });
    let claims = json!({
        "iss": format!("client-{application_id}"),
        "sub": format!("client-{application_id}"),
        "aud": "ratahq-registration-status",
        "iat": at,
        "exp": at + 30,
        "jti": "status-proof-lock-independence",
        "challenge_id": challenge_id,
        "nonce_digest": URL_SAFE_NO_PAD.encode(Sha256::digest(&nonce_bytes)),
        "key_id": key_id,
        "verifying_key": URL_SAFE_NO_PAD.encode(signing_key.verifying_key().to_bytes()),
    });
    let encoded_header = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).unwrap());
    let encoded_claims = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap());
    let input = format!("{encoded_header}.{encoded_claims}");
    let signature = signing_key.sign(input.as_bytes());
    format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()))
}

/// Applicant status work lives in the durable store, not the single-writer service: both
/// endpoints must complete while a concurrent caller holds the PersistedService mutex.
#[tokio::test]
async fn registration_status_endpoints_do_not_wait_on_service_lock() {
    let fixture = fixture().await;

    // File one registration before the lock is held so a durable archive exists for the
    // applicant identity the challenge binds.
    let applicant_signing_key = SigningKey::from_bytes(&[61_u8; 32]);
    let applicant_verifying_key = applicant_signing_key.verifying_key().to_bytes();
    let (status, _, body) = send(
        &fixture.app,
        command_request(
            "/api/v1/registration-requests",
            json!({
                "created_at_unix_seconds": NOW,
                "application_id": "application-status-locked",
                "key_id": "status-locked-key",
                "verifying_key": URL_SAFE_NO_PAD.encode(applicant_verifying_key),
                "contact": "locked@example.test",
                "subjects": ["status-locked-subject"],
            }),
            &fixture.token,
            "status-lock-filing-key-12345",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let _held = fixture.state.shared_service().lock().await;

    let (status, _, challenge) = tokio::time::timeout(
        DEADLINE,
        send(
            &fixture.app,
            request(
                "POST",
                "/api/v1/registration-status/challenge",
                json!({
                    "application_id": "application-status-locked",
                    "key_id": "status-locked-key",
                    "verifying_key": URL_SAFE_NO_PAD.encode(applicant_verifying_key),
                })
                .to_string(),
                None,
            ),
        ),
    )
    .await
    .expect("challenge issuance waited on the service lock");
    assert_eq!(status, StatusCode::OK, "{challenge}");
    let challenge_id = challenge["challenge_id"].as_str().unwrap().to_owned();
    assert!(challenge_id.starts_with("ch_"));
    let nonce = challenge["nonce"].as_str().unwrap().to_owned();

    let proof = status_proof(
        &applicant_signing_key,
        "application-status-locked",
        "status-locked-key",
        &challenge_id,
        &nonce,
        NOW,
    );
    let (status, _, body) = tokio::time::timeout(
        DEADLINE,
        send(
            &fixture.app,
            request(
                "POST",
                "/api/v1/registration-status",
                json!({
                    "challenge_id": challenge_id,
                    "proof": proof,
                })
                .to_string(),
                None,
            ),
        ),
    )
    .await
    .expect("status proof check waited on the service lock");
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["application_id"], "application-status-locked");
    assert_eq!(body["status"], "pending");
}

#[tokio::test]
async fn business_history_http_reads_release_the_service_lock_and_reauthorize() {
    for advance_clock in [false, true] {
        let fixture = fixture().await;
        let event_id = format!("history-{}", fixture.onboard_operation_id);
        fixture.gate.gate_row_reads.store(true, Ordering::SeqCst);

        for (method, uri, body, token) in [
            (
                "POST",
                "/api/v1/history".to_owned(),
                "{}".to_owned(),
                fixture.token.clone(),
            ),
            (
                "POST",
                "/api/v1/history/detail".to_owned(),
                json!({ "event_id": format!("history-{}", fixture.onboard_operation_id) })
                    .to_string(),
                fixture.token.clone(),
            ),
            (
                "GET",
                "/api/v1/management/history".to_owned(),
                String::new(),
                fixture.manager.clone(),
            ),
            (
                "GET",
                format!("/api/v1/management/history/{event_id}"),
                String::new(),
                fixture.manager.clone(),
            ),
        ] {
            let app = fixture.app.clone();
            let read = tokio::spawn(async move {
                send(&app, request(method, &uri, Body::from(body), Some(&token))).await
            });
            fixture.gate.wait_for_reads(1).await;
            let guard = tokio::time::timeout(DEADLINE, fixture.state.shared_service().lock())
                .await
                .expect("the history fetch retained the service lock");
            drop(guard);
            if advance_clock {
                fixture.clock.store(NOW + 600, Ordering::SeqCst);
            }
            fixture.gate.release.add_permits(1);
            let (status, _, response_body) =
                tokio::time::timeout(DEADLINE, read).await.unwrap().unwrap();
            if advance_clock {
                assert_eq!(status, StatusCode::UNAUTHORIZED, "{response_body}");
                assert_eq!(response_body["code"], "invalid-token");
            } else {
                assert_eq!(status, StatusCode::OK, "{response_body}");
            }
            fixture.clock.store(NOW, Ordering::SeqCst);
        }
    }
}

#[tokio::test]
async fn lifecycle_submission_overlaps_its_store_reads() {
    let fixture = fixture().await;
    // Seed a replacement claim so Supersession exercises all three contribution lookups.
    fixture
        .state
        .shared_service()
        .lock()
        .await
        .submit_typed_claim(
            &fixture.token,
            SubmitTypedClaimCommand {
                idempotency_key: "passport-concurrency-replacement-claim".to_owned(),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                claim: claim_with_id("claim-concurrent-replacement", &fixture.subject),
            },
            NOW,
        )
        .await
        .unwrap();

    fixture.gate.submit_reads_peak.store(0, Ordering::SeqCst);
    fixture
        .gate
        .submit_read_delay_ms
        .store(250, Ordering::SeqCst);
    let started = tokio::time::Instant::now();
    fixture
        .state
        .shared_service()
        .lock()
        .await
        .submit_contribution_lifecycle_event(
            &fixture.token,
            ratahq_service::SubmitLifecycleEventCommand {
                idempotency_key: "passport-concurrency-lifecycle-supersede".to_owned(),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                event: ratahq_service::ContributionLifecycleEvent {
                    event_id: "event-concurrent-supersede".to_owned(),
                    target_claim_id: "claim-concurrent".to_owned(),
                    kind: ratahq_service::ContributionLifecycleKind::Supersession,
                    actor: fixture.subject.clone(),
                    reason: "superseded by replacement".to_owned(),
                    occurred_at_unix_seconds: NOW,
                    replacement_claim_id: Some("claim-concurrent-replacement".to_owned()),
                },
            },
            NOW,
        )
        .await
        .unwrap();
    let elapsed = started.elapsed();
    assert_eq!(
        fixture.gate.submit_reads_peak.load(Ordering::SeqCst),
        3,
        "lifecycle-submission reads (target claim, event, replacement claim) did not overlap"
    );
    assert!(
        elapsed >= Duration::from_millis(250),
        "injected read latency did not apply: {elapsed:?}"
    );
}
