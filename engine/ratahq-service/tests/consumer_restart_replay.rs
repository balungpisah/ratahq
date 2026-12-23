#![allow(clippy::unwrap_used)]

mod common;

use common::{quota_with, signing_key};
use ed25519_dalek::Signer;
use parking_lot::Mutex;
use std::{
    collections::{BTreeMap, BTreeSet},
    future::{Future, pending},
    sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    sync::{Arc, OnceLock},
    task::{Context, Poll, Waker},
};

use ratahq_engine::{
    AdmissionPolicySet, AuthorityGroup, AuthorityGroupId, AuthorityPolicy, ControllerId,
    EvidenceEpochId, FirstPartyControlRoster, IssuerId, OperatorPrincipal, PolicyScopeId,
    SubjectId,
};
use ratahq_identity::domain::HandleDerivationKey;
use ratahq_service::{
    AffectedParties, ApplicationActivationDecision, ApprovedConsumerPackage, ClientLifecycleAction,
    ClientLifecycleCommand, ContributionClaimState, ContributionClaimType,
    ContributionLifecycleEvent, ContributionLifecycleKind, ContributionOrigin, ContributionPeriod,
    ContributionPurpose, ContributionSensitivity, IdentityMembershipProvisioning,
    InitialManagementAuthority, LocalGenesisApproval, ManagementOnboardingCommand,
    OnboardingResult, OwnerPresentedProjectionRequest, PersistedService, PersistenceStatus,
    RegistrationDecision, RegistrationDecisionCommand, RegistrationFilingCommand, RetentionPolicy,
    ServiceConfig, ServiceError, SubmitLifecycleEventCommand, SubmitTypedClaimCommand,
    TestimonyVantage, TypedClaimResult, UnstampedContributionClaimEnvelope, UnstampedTypedClaim,
    client_auth::{
        CLIENT_ASSERTION_TYPE, ClientAssertionRequest, RegisteredWorkloadClient, TokenEntropy,
        WorkloadGrant,
    },
    custody::CustodyMaterial,
    service::InstanceId,
};
use ratahq_store::{
    AtomicServiceOperationOutcome, ContributionChainHead, ContributionLedgerStore,
    ContributionRecordKind, EvidenceV2Store, InMemoryStore, OperationKey, OperationRecord,
    ServiceStateStore, SnapshotRevision, StoreError, StoredContributionRecord,
    StoredServiceSnapshot,
};
use ratahq_tenancy::{
    GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan,
    domain::{
        ApplicationId, ApplicationLifecycleState, ApprovalReference, AssuranceTierId, AttemptId,
        ConsequenceClass, CredentialReference, Environment, IntegrationCapabilityId,
        OperatorReference, PolicyVersion, ResidencyProfileId, TenantId, TenantKind,
        TransitionReason, UnixSeconds,
    },
    lifecycle::RecordedApprovals,
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        TenantRecord, TenantRecordWire,
    },
};

const OPERATOR: &str = "operator-complete-state";
const ATTEMPT: &str = "attempt-complete-state";
const NOW: u64 = 2_000;

#[derive(Clone, Default)]
enum ArchiveRead {
    #[default]
    Stored,
    Missing,
    Override(Box<ratahq_store::RegistrationArchiveRecord>),
    Unavailable,
}

#[derive(Clone)]
struct SharedStore {
    inner: Arc<InMemoryStore>,
    block_service_put: Arc<AtomicBool>,
    /// The next complete-state or atomic write fails the way an adapter reports a failure it
    /// can prove happened before COMMIT was sent: nothing is written.
    fail_before_commit: Arc<AtomicBool>,
    fail_after_service_put: Arc<AtomicBool>,
    fail_reads_after_service_put: Arc<AtomicBool>,
    fail_service_reads: Arc<AtomicBool>,
    get_operation_calls: Arc<AtomicUsize>,
    registration_archive_override: Arc<Mutex<ArchiveRead>>,
    /// Registration archive scans/writes outside the atomic path fail; startup must not need them.
    fail_archive_scans: Arc<AtomicBool>,
    contribution_read_calls: Arc<AtomicUsize>,
    fail_contribution_reads: Arc<AtomicBool>,
    contribution_records_override: Arc<Mutex<Option<Vec<StoredContributionRecord>>>>,
    contribution_page_override: Arc<Mutex<Option<ratahq_store::ContributionProjectionPage>>>,
    block_projection: Arc<AtomicBool>,
    projection_release: Arc<tokio::sync::Notify>,
    /// Hold successful committed writes after the inner store commits and before the write
    /// acknowledges, so the durable revision is ahead of the service's publication.
    gate_acks: Arc<AtomicBool>,
    writes_committed: Arc<tokio::sync::Semaphore>,
    ack_release: Arc<tokio::sync::Semaphore>,
    /// When set, every read of the head and the authority rows returns this view, as an
    /// adversary who rewrote those tables between processes would leave them.
    presented: Arc<Mutex<Option<ratahq_store::AuthoritySnapshot>>>,
    presented_pages: Arc<Mutex<common::PresentedPages>>,
}

impl Default for SharedStore {
    fn default() -> Self {
        Self {
            inner: Arc::new(InMemoryStore::new_with_clock(NOW)),
            block_service_put: Arc::new(AtomicBool::new(false)),
            fail_before_commit: Arc::new(AtomicBool::new(false)),
            fail_after_service_put: Arc::new(AtomicBool::new(false)),
            fail_reads_after_service_put: Arc::new(AtomicBool::new(false)),
            fail_service_reads: Arc::new(AtomicBool::new(false)),
            get_operation_calls: Arc::new(AtomicUsize::new(0)),
            registration_archive_override: Arc::new(Mutex::new(ArchiveRead::Stored)),
            fail_archive_scans: Arc::new(AtomicBool::new(false)),
            contribution_read_calls: Arc::new(AtomicUsize::new(0)),
            fail_contribution_reads: Arc::new(AtomicBool::new(false)),
            contribution_records_override: Arc::new(Mutex::new(None)),
            contribution_page_override: Arc::new(Mutex::new(None)),
            block_projection: Arc::new(AtomicBool::new(false)),
            projection_release: Arc::new(tokio::sync::Notify::new()),
            gate_acks: Arc::new(AtomicBool::new(false)),
            writes_committed: Arc::new(tokio::sync::Semaphore::new(0)),
            ack_release: Arc::new(tokio::sync::Semaphore::new(0)),
            presented: Arc::new(Mutex::new(None)),
            presented_pages: Arc::new(Mutex::new(common::PresentedPages::default())),
        }
    }
}

impl SharedStore {
    /// Present `view` to every later read of the head and the authority rows; `None`
    /// restores the truth. Writes still reach the real store.
    fn present(&self, view: Option<ratahq_store::AuthoritySnapshot>) {
        *self.presented.lock() = view;
    }

    /// The operator's complete durable authority view: head, entity rows and token rows.
    async fn authority_view(&self) -> ratahq_store::AuthoritySnapshot {
        match self
            .inner
            .authority_snapshot(
                &OperatorPrincipal::new(OPERATOR).unwrap(),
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

    async fn hold_acknowledgement(&self, committed: bool) {
        if committed && self.gate_acks.load(Ordering::SeqCst) {
            self.writes_committed.add_permits(1);
            self.ack_release.acquire().await.unwrap().forget();
        }
    }

    fn archive_scan(&self) -> Result<(), StoreError> {
        if self.fail_archive_scans.load(Ordering::SeqCst) {
            return Err(StoreError::Backend {
                reason: "injected unavailable registration archive scan".to_owned(),
            });
        }
        Ok(())
    }

    fn contribution_read(&self) -> Result<(), StoreError> {
        self.contribution_read_calls.fetch_add(1, Ordering::SeqCst);
        if self.fail_contribution_reads.load(Ordering::SeqCst) {
            return Err(StoreError::Backend {
                reason: "injected unavailable contribution read".to_owned(),
            });
        }
        Ok(())
    }

    fn projection_override(
        &self,
        query: &ratahq_store::ContributionProjectionQuery,
    ) -> Result<Option<ratahq_store::ContributionProjectionPage>, StoreError> {
        let override_rows = self.contribution_records_override.lock();
        let Some(rows) = override_rows.as_ref() else {
            return Ok(None);
        };
        let mut latest: BTreeMap<&str, &StoredContributionRecord> = BTreeMap::new();
        for row in rows.iter().filter(|row| {
            row.kind == ContributionRecordKind::Claim && query.scope_keys.contains(&row.scope_key)
        }) {
            let previous = latest.entry(&row.record_key).or_insert(row);
            if row.sequence > previous.sequence {
                *previous = row;
            }
        }
        let mut page = ratahq_store::ContributionProjectionPage::default();
        for row in latest.into_values() {
            let fields = row
                .projection
                .as_ref()
                .ok_or_else(|| StoreError::RecordRefused {
                    reason: "claim projection fields are missing".to_owned(),
                })?;
            ratahq_store::check_contribution_projection_fields(fields)?;
            if fields.grant_id != query.grant_id
                || fields.purpose != query.purpose
                || fields.recipient != query.recipient
                || fields.consent_start > query.period_end
                || fields.consent_end < query.period_start
            {
                continue;
            }
            page.matched_grant = true;
            if fields.state == ratahq_store::ContributionProjectionState::Ineligible
                || fields.activity_at < query.period_start
                || fields.activity_at > query.period_end
                || (fields.confidential && query.purpose != "safety")
            {
                continue;
            }
            let counts = page
                .counts_by_type
                .entry(fields.signal_type.clone())
                .or_default();
            if fields.state == ratahq_store::ContributionProjectionState::Disputed {
                counts.disputed += 1;
            } else {
                counts.active += 1;
            }
            if page.records.len() <= usize::from(query.limit)
                && query
                    .after_record_key
                    .as_ref()
                    .is_none_or(|cursor| &row.record_key > cursor)
            {
                ratahq_store::check_stored_contribution_record(row)?;
                page.records.push(row.clone());
            }
        }
        Ok(Some(page))
    }
}

impl ServiceStateStore for SharedStore {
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
        if self.fail_service_reads.load(Ordering::SeqCst) {
            return Err(StoreError::Backend {
                reason: "injected unobservable complete-state read".to_owned(),
            });
        }
        if let Some(view) = self.presented.lock().as_ref() {
            return Ok(view.head.clone());
        }
        self.inner.get_service_snapshot(operator).await
    }
    /// The service's one commit path, with every injection point: block, a proven pre-commit
    /// failure, a held acknowledgement and a lost acknowledgement after the inner commit.
    async fn commit_authority(
        &self,
        operator: &OperatorPrincipal,
        commit: ratahq_store::AuthorityCommit<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        if self.block_service_put.load(Ordering::SeqCst) {
            pending::<()>().await;
        }
        if self.fail_before_commit.swap(false, Ordering::SeqCst) {
            return Err(StoreError::NotCommitted {
                reason: "injected pre-commit authority failure".to_owned(),
            });
        }
        let outcome = self.inner.commit_authority(operator, commit).await?;
        self.hold_acknowledgement(matches!(
            outcome,
            AtomicServiceOperationOutcome::Committed { .. }
        ))
        .await;
        if self.fail_after_service_put.swap(false, Ordering::SeqCst) {
            if self
                .fail_reads_after_service_put
                .swap(false, Ordering::SeqCst)
            {
                self.fail_service_reads.store(true, Ordering::SeqCst);
            }
            return Err(StoreError::Backend {
                reason: "injected lost authority acknowledgement".to_owned(),
            });
        }
        Ok(outcome)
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
        if let Some(view) = self.presented.lock().as_ref() {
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
        if let Some(view) = self.presented.lock().as_ref() {
            return Ok(self
                .presented_pages
                .lock()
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
        if let Some(view) = self.presented.lock().as_ref() {
            return Ok(self
                .presented_pages
                .lock()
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
        self.get_operation_calls.fetch_add(1, Ordering::SeqCst);
        if self.fail_service_reads.load(Ordering::SeqCst) {
            return Err(StoreError::Backend {
                reason: "injected unobservable operation read".to_owned(),
            });
        }
        self.inner.get_operation(operator, key).await
    }
    async fn get_operation_by_id(
        &self,
        operator: &OperatorPrincipal,
        operation_id: &str,
    ) -> Result<Option<OperationRecord>, StoreError> {
        self.get_operation_calls.fetch_add(1, Ordering::SeqCst);
        if self.fail_service_reads.load(Ordering::SeqCst) {
            return Err(StoreError::Backend {
                reason: "injected unobservable operation read".to_owned(),
            });
        }
        self.inner.get_operation_by_id(operator, operation_id).await
    }
    async fn get_registration_archive(
        &self,
        operator: &OperatorPrincipal,
        request_id: &str,
    ) -> Result<Option<ratahq_store::RegistrationArchiveRecord>, StoreError> {
        let outcome = self.registration_archive_override.lock().clone();
        match outcome {
            ArchiveRead::Stored => {
                self.inner
                    .get_registration_archive(operator, request_id)
                    .await
            }
            ArchiveRead::Missing => Ok(None),
            ArchiveRead::Override(archive) => Ok(Some(*archive)),
            ArchiveRead::Unavailable => Err(StoreError::Backend {
                reason: "registration archive lookup is unavailable".to_owned(),
            }),
        }
    }
    async fn registration_archives(
        &self,
        operator: &OperatorPrincipal,
        application_id: &str,
        key_id: &str,
        verifying_key: &[u8; 32],
    ) -> Result<Vec<ratahq_store::RegistrationArchiveRecord>, StoreError> {
        self.archive_scan()?;
        self.inner
            .registration_archives(operator, application_id, key_id, verifying_key)
            .await
    }
    async fn business_history(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        query: &ratahq_store::BusinessHistoryQuery,
    ) -> Result<ratahq_store::BusinessHistoryPage, ratahq_store::StoreError> {
        self.inner.business_history(operator, query).await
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

impl ContributionLedgerStore for SharedStore {
    async fn list_contribution_records(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Vec<StoredContributionRecord>, StoreError> {
        self.contribution_read()?;
        if let Some(rows) = self.contribution_records_override.lock().as_ref() {
            for row in rows {
                ratahq_store::check_stored_contribution_record(row)?;
            }
            ratahq_store::check_contribution_record_chain(rows)?;
            return Ok(rows.clone());
        }
        self.inner.list_contribution_records(operator).await
    }
    async fn contribution_chain_head(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<ContributionChainHead>, StoreError> {
        self.contribution_read()?;
        if let Some(rows) = self.contribution_records_override.lock().as_ref() {
            return rows
                .iter()
                .max_by_key(|row| row.sequence)
                .map(|row| {
                    ratahq_store::check_stored_contribution_record(row)?;
                    Ok(ContributionChainHead {
                        sequence: row.sequence,
                        chain_sha256: row.chain_sha256.clone(),
                    })
                })
                .transpose();
        }
        self.inner.contribution_chain_head(operator).await
    }
    async fn latest_contribution_record(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        record_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        self.contribution_read()?;
        ratahq_store::check_contribution_record_key(record_key)?;
        if let Some(rows) = self.contribution_records_override.lock().as_ref() {
            return rows
                .iter()
                .filter(|row| row.kind == kind && row.record_key == record_key)
                .max_by_key(|row| row.sequence)
                .map(|row| {
                    ratahq_store::check_stored_contribution_record(row)?;
                    Ok(row.clone())
                })
                .transpose();
        }
        self.inner
            .latest_contribution_record(operator, kind, record_key)
            .await
    }
    async fn first_contribution_record_in_scope(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        scope_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        self.contribution_read()?;
        ratahq_store::check_contribution_record_key(scope_key)?;
        if let Some(rows) = self.contribution_records_override.lock().as_ref() {
            return rows
                .iter()
                .filter(|row| row.kind == kind && row.scope_key == scope_key)
                .min_by_key(|row| row.sequence)
                .map(|row| {
                    ratahq_store::check_stored_contribution_record(row)?;
                    Ok(row.clone())
                })
                .transpose();
        }
        self.inner
            .first_contribution_record_in_scope(operator, kind, scope_key)
            .await
    }
    async fn contribution_projection(
        &self,
        operator: &OperatorPrincipal,
        query: &ratahq_store::ContributionProjectionQuery,
    ) -> Result<ratahq_store::ContributionProjectionPage, StoreError> {
        let result = async {
            self.contribution_read()?;
            ratahq_store::check_contribution_projection_query(query)?;
            let page_override = self.contribution_page_override.lock().clone();
            if let Some(page) = page_override {
                return Ok(page);
            }
            if let Some(mut page) = self.projection_override(query)? {
                page.snapshot_revision = self
                    .inner
                    .get_service_snapshot(operator)
                    .await?
                    .map(|snapshot| snapshot.revision);
                return Ok(page);
            }
            self.inner.contribution_projection(operator, query).await
        }
        .await;
        if self.block_projection.load(Ordering::SeqCst) {
            self.projection_release.notified().await;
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

impl EvidenceV2Store for SharedStore {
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

fn plan() -> GenesisRegistryPlan {
    let credential = CredentialReference::new("credential-management-v1").unwrap();
    let tenant = TenantRecord::new(TenantRecordWire {
        tenant: TenantId::new("tenant-management").unwrap(),
        kind: TenantKind::Ordinary,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Management tenant".to_owned(),
            description: String::new(),
        })
        .unwrap(),
        accountable_operator: OperatorReference::new("operator-custodian").unwrap(),
        created_at: UnixSeconds(1_000),
    })
    .unwrap();
    let quota = quota_with("quota-standard", 100);
    let application = ApplicationRecord::new(ApplicationRecordWire {
        application: ApplicationId::new("application-management").unwrap(),
        owning_tenant: TenantId::new("tenant-management").unwrap(),
        environment: Environment::Production,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Management application".to_owned(),
            description: String::new(),
        })
        .unwrap(),
        verified_operator: OperatorReference::new("operator-custodian").unwrap(),
        accountable_contacts: BTreeSet::new(),
        declared_endpoints: BTreeSet::new(),
        declared_capabilities: BTreeSet::from([
            IntegrationCapabilityId::new("registry-admin").unwrap()
        ]),
        consequence_ceiling: ConsequenceClass::Ordinary,
        quota_profile: quota,
        residency_profile: ResidencyProfileId::new("global").unwrap(),
        assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: BTreeSet::from([credential.clone()]),
        predecessor: None,
    })
    .unwrap();
    GenesisRegistryPlan::new(
        GenesisDeploymentId::new("deployment-complete-state").unwrap(),
        GenesisIdentity::new("identity-complete-state").unwrap(),
        tenant,
        application,
        credential,
        None,
        UnixSeconds(10_000),
    )
    .unwrap()
}

fn config() -> ServiceConfig {
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        instance_id: InstanceId::new("instance-complete-state").unwrap(),
        local_genesis_approval: Some(
            LocalGenesisApproval::new(AttemptId::new(ATTEMPT).unwrap(), &plan()).unwrap(),
        ),
        handle_key: HandleDerivationKey::new("complete-state-handle-key").unwrap(),
        custody: CustodyMaterial {
            history_cursor_secret: [4; 32],
            state_binding: [5; 32],
            evidence: ratahq_service::EvidenceCustodyMaterial::default(),
            authority_integrity: Some([7; 32]),
            provider_client_secrets: Vec::new(),
        },
        contextual_evidence: ratahq_service::ContextualEvidenceCatalog::default(),
    }
}

fn initial_management_authority() -> InitialManagementAuthority {
    let subject = SubjectId::new("subject-restart").unwrap();
    let issuer = IssuerId::new("issuer-restart").unwrap();
    let issuer_key: String = signing_key(31)
        .verifying_key()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let policies = AdmissionPolicySet::new(BTreeMap::from([(
        subject.clone(),
        AuthorityPolicy::new(
            OperatorPrincipal::new(OPERATOR).unwrap(),
            subject.clone(),
            EvidenceEpochId::new("evidence-restart").unwrap(),
            PolicyScopeId::new("policy-restart").unwrap(),
            BTreeMap::from([(
                AuthorityGroupId::new("group-restart").unwrap(),
                AuthorityGroup {
                    members: BTreeMap::from([(issuer, issuer_key)]),
                },
            )]),
            1,
        )
        .unwrap(),
    )]))
    .unwrap();
    let quota = quota_with("quota-consumer", 50);
    let template = ApplicationRecordWire {
        application: ApplicationId::new("application-consumer-restart").unwrap(),
        owning_tenant: TenantId::new("tenant-management").unwrap(),
        environment: Environment::Production,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Restart consumer".to_owned(),
            description: String::new(),
        })
        .unwrap(),
        verified_operator: OperatorReference::new("operator-custodian").unwrap(),
        accountable_contacts: BTreeSet::new(),
        declared_endpoints: BTreeSet::new(),
        declared_capabilities: BTreeSet::from([
            IntegrationCapabilityId::new("trust-submit").unwrap()
        ]),
        consequence_ceiling: ConsequenceClass::Ordinary,
        quota_profile: quota,
        residency_profile: ResidencyProfileId::new("global").unwrap(),
        assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: BTreeSet::from([CredentialReference::new(
            "credential-consumer-restart",
        )
        .unwrap()]),
        predecessor: None,
    };
    InitialManagementAuthority {
        registration: RegisteredWorkloadClient {
            client_id: "client-management-restart".to_owned(),
            token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
            key_id: "management-restart-key".to_owned(),
            verifying_key: signing_key(21).verifying_key().to_bytes(),
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: "workload-management-restart".to_owned(),
            application_id: "application-management".to_owned(),
            tenant_id: "tenant-management".to_owned(),
            environment: "production".to_owned(),
            credential_reference: "credential-management-v1".to_owned(),
        },
        grant: WorkloadGrant {
            client_id: "client-management-restart".to_owned(),
            workload_id: "workload-management-restart".to_owned(),
            application_id: "application-management".to_owned(),
            tenant_id: "tenant-management".to_owned(),
            environment: "production".to_owned(),
            audience: "ratahq-consumer-api".to_owned(),
            purpose: "consumer-management".to_owned(),
            scopes: vec!["management-onboard".to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            expires_at: 3_000,
        },
        approved_packages: vec![ApprovedConsumerPackage {
            tenant_template: TenantRecordWire {
                tenant: TenantId::new("tenant-management").unwrap(),
                kind: TenantKind::Ordinary,
                display: DisplayMetadata::new(DisplayMetadataWire {
                    display_name: "Management tenant".to_owned(),
                    description: String::new(),
                })
                .unwrap(),
                accountable_operator: OperatorReference::new("operator-custodian").unwrap(),
                created_at: UnixSeconds(1_000),
            },
            application_template: template,
            registration: RegisteredWorkloadClient {
                client_id: "client-consumer-restart".to_owned(),
                token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
                key_id: "consumer-restart-key".to_owned(),
                verifying_key: signing_key(22).verifying_key().to_bytes(),
                enabled: true,
                client_epoch: 1,
                key_epoch: 1,
                workload_id: "workload-consumer-restart".to_owned(),
                application_id: "application-consumer-restart".to_owned(),
                tenant_id: "tenant-management".to_owned(),
                environment: "production".to_owned(),
                credential_reference: "credential-consumer-restart".to_owned(),
            },
            grant: WorkloadGrant {
                client_id: "client-consumer-restart".to_owned(),
                workload_id: "workload-consumer-restart".to_owned(),
                application_id: "application-consumer-restart".to_owned(),
                tenant_id: "tenant-management".to_owned(),
                environment: "production".to_owned(),
                audience: "ratahq-consumer-api".to_owned(),
                purpose: "trust-computation".to_owned(),
                scopes: vec!["trust-submit".to_owned()],
                mandate_epoch: 1,
                grant_epoch: 1,
                policy_root_epoch: 1,
                expires_at: 3_000,
            },
            roster: FirstPartyControlRoster {
                operator_principal: OperatorPrincipal::new(OPERATOR).unwrap(),
                entries: BTreeMap::from([(
                    subject,
                    ControllerId::new("controller-restart").unwrap(),
                )]),
            },
            admission_policies: policies,
            activation: ApplicationActivationDecision {
                approvals: RecordedApprovals::new([
                    ApprovalReference::new("restart-consumer-approval-one").unwrap(),
                    ApprovalReference::new("restart-consumer-approval-two").unwrap(),
                ])
                .unwrap(),
                reason: TransitionReason::new("reviewed-restart-package").unwrap(),
                effective_at: 1_998,
            },
            application_registration_at: 1_997,
            application_credential_expires_at: 3_000,
        }],
        management_activation: ApplicationActivationDecision {
            approvals: RecordedApprovals::new([
                ApprovalReference::new("restart-management-approval-one").unwrap(),
                ApprovalReference::new("restart-management-approval-two").unwrap(),
            ])
            .unwrap(),
            reason: TransitionReason::new("reviewed-restart-management").unwrap(),
            effective_at: 1_900,
        },
        retention_policy: RetentionPolicy {
            idempotency_max_age_seconds: 600,
            idempotency_max_future_skew_seconds: 10,
            replay_horizon_seconds: 610,
            max_live_assertions_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_ASSERTIONS_PER_CLIENT,
            max_live_tokens_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_TOKENS_PER_CLIENT,
        },
    }
}

fn base64url(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut output = String::new();
    for chunk in bytes.chunks(3) {
        let word = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        output.push(char::from(TABLE[((word >> 18) & 63) as usize]));
        output.push(char::from(TABLE[((word >> 12) & 63) as usize]));
        if chunk.len() > 1 {
            output.push(char::from(TABLE[((word >> 6) & 63) as usize]));
        }
        if chunk.len() > 2 {
            output.push(char::from(TABLE[(word & 63) as usize]));
        }
    }
    output
}

fn management_assertion() -> String {
    let header = base64url(br#"{"alg":"EdDSA","kid":"management-restart-key","typ":"JWT"}"#);
    let claims = base64url(br#"{"iss":"client-management-restart","sub":"client-management-restart","aud":"https://api.ratahq.test/v1/token","iat":2000,"exp":2120,"jti":"restart-jti"}"#);
    let input = format!("{header}.{claims}");
    let signature = signing_key(21).sign(input.as_bytes());
    format!("{input}.{}", base64url(&signature.to_bytes()))
}

async fn initialized(store: SharedStore) -> PersistedService<SharedStore> {
    let mut service = PersistedService::start(config(), store).await.unwrap();
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(NOW))
        .await
        .unwrap();
    service
}

fn restart_jwt(client: &str, kid: &str, seed: u8, jti: &str) -> String {
    let header = format!(r#"{{"alg":"EdDSA","kid":"{kid}","typ":"JWT"}}"#);
    let claims = format!(
        r#"{{"iss":"{client}","sub":"{client}","aud":"https://api.ratahq.test/v1/token","iat":{NOW},"exp":{},"jti":"{jti}"}}"#,
        NOW + 120
    );
    let header = base64url(header.as_bytes());
    let claims = base64url(claims.as_bytes());
    let input = format!("{header}.{claims}");
    let signature = signing_key(seed).sign(input.as_bytes());
    format!("{input}.{}", base64url(&signature.to_bytes()))
}

async fn restart_token(
    service: &mut PersistedService<SharedStore>,
    client: &str,
    kid: &str,
    seed: u8,
    jti: &str,
    entropy: u8,
) -> String {
    let assertion = restart_jwt(client, kid, seed, jti);
    service
        .commit(|owner| {
            owner.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: client,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                TokenEntropy::from_csprng([entropy; 32]).unwrap(),
                NOW,
            )
        })
        .await
        .unwrap()
        .access_token
}

fn persist_02_claim() -> UnstampedTypedClaim {
    UnstampedTypedClaim {
        claim_id: "claim-poison-operation".to_owned(),
        signal_type: "test:affirmation/v1".to_owned(),
        category: ContributionClaimType::Affirmation,
        origin: ContributionOrigin::Human,
        envelope: UnstampedContributionClaimEnvelope {
            actor: "actor".to_owned(),
            subject: subject_handle().to_owned(),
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
        value: Some(serde_json::json!({"expression": "negative"})),
        incentive_context: None,
    }
}

fn projection_request() -> OwnerPresentedProjectionRequest {
    OwnerPresentedProjectionRequest {
        subject: subject_handle().to_owned(),
        sources: Vec::new(),
        owner_presentation_grant_id: "grant".to_owned(),
        purpose: ContributionPurpose::LivingRecord,
        recipient: "recipient".to_owned(),
        period: ContributionPeriod {
            starts_at_unix_seconds: NOW - 100,
            ends_at_unix_seconds: NOW + 100,
        },
        after_claim_id: None,
        limit: None,
    }
}
static MEMBER_HANDLE: OnceLock<String> = OnceLock::new();

/// The consumer-restart workload's admitted member handle — the only coordinate claims and
/// projection subjects may carry. Deterministic per (key, application, subject).
fn subject_handle() -> &'static str {
    MEMBER_HANDLE.get().unwrap().as_str()
}

/// Provision an identity membership for the consumer-restart application and return its
/// handle. Idempotent across calls; the caller chooses whether to cache it.
async fn provision_member(service: &mut PersistedService<SharedStore>, subject: &str) -> String {
    service
        .commit(|service| {
            service.provision_identity_membership(IdentityMembershipProvisioning {
                application: "application-consumer-restart".to_owned(),
                tenant: "tenant-management".to_owned(),
                subject: subject.to_owned(),
                participation_epoch: "epoch-restart".to_owned(),
                account_user: format!("user-{subject}"),
            })
        })
        .await
        .unwrap()
        .handle
}

fn disable_consumer() -> ClientLifecycleCommand {
    ClientLifecycleCommand {
        idempotency_key: "restart-disable-consumer-01".to_owned(),
        created_at_unix_seconds: NOW,
        client_id: "client-consumer-restart".to_owned(),
        expected_client_epoch: 1,
        expected_key_epoch: 1,
        expected_grant_epoch: 1,
        action: ClientLifecycleAction::DisableAuthority,
    }
}

struct PoisonedConsumerFixture {
    service: PersistedService<SharedStore>,
    manager: String,
    consumer: String,
    onboard_operation_id: String,
    claim_operation_id: String,
}

async fn poisoned_consumer_fixture(store: SharedStore) -> PoisonedConsumerFixture {
    consumer_fixture(store, initial_management_authority()).await
}

async fn consumer_fixture(
    store: SharedStore,
    initial_authority: InitialManagementAuthority,
) -> PoisonedConsumerFixture {
    let mut service = initialized(store.clone()).await;
    service
        .commit(|owner| owner.install_initial_management_authority(initial_authority))
        .await
        .unwrap();
    let manager = restart_token(
        &mut service,
        "client-management-restart",
        "management-restart-key",
        21,
        "manager-poison-jti",
        44,
    )
    .await;
    let onboarded = service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: "restart-onboard-consumer-01".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: "application-consumer-restart".to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let consumer = restart_token(
        &mut service,
        "client-consumer-restart",
        "consumer-restart-key",
        22,
        "consumer-poison-jti",
        45,
    )
    .await;
    let _ = MEMBER_HANDLE
        .set(provision_member(&mut service, "subject").await)
        .ok();
    let admitted = service
        .submit_typed_claim(
            &consumer,
            SubmitTypedClaimCommand {
                idempotency_key: "restart-typed-claim-key-01".to_owned(),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                claim: persist_02_claim(),
            },
            NOW,
        )
        .await
        .unwrap();
    PoisonedConsumerFixture {
        service,
        manager,
        consumer,
        onboard_operation_id: onboarded.result.operation_id,
        claim_operation_id: admitted.result.operation_id,
    }
}

async fn assert_poisoned_business_reads(
    service: &PersistedService<SharedStore>,
    store: &SharedStore,
    manager: &str,
    consumer: &str,
    onboard_operation_id: &str,
    claim_operation_id: &str,
) {
    assert!(service.is_poisoned());
    assert_eq!(service.health().status(), PersistenceStatus::Poisoned);
    assert!(service.service().registry().genesis_disposition().is_some());
    let calls = store.get_operation_calls.load(Ordering::SeqCst);
    let contribution_reads = store.contribution_read_calls.load(Ordering::SeqCst);
    let consumer_operation = service
        .read_authority_handle()
        .get_consumer_operation::<TypedClaimResult>(
            consumer,
            claim_operation_id,
            "trust-submit",
            NOW,
        )
        .await;
    let manager_operation = service
        .read_authority_handle()
        .get_consumer_operation::<OnboardingResult>(
            manager,
            onboard_operation_id,
            "management-onboard",
            NOW,
        )
        .await;
    assert!(
        matches!(consumer_operation, Err(ServiceError::Poisoned)),
        "{consumer_operation:?}"
    );
    assert!(
        matches!(manager_operation, Err(ServiceError::Poisoned)),
        "{manager_operation:?}"
    );
    assert_eq!(
        store.get_operation_calls.load(Ordering::SeqCst),
        calls,
        "poisoned GET operation must not read the store"
    );
    let projection = service
        .read_authority_handle()
        .owner_presented_passport_projection(consumer, projection_request(), || NOW)
        .await;
    assert!(
        matches!(projection, Err(ServiceError::Poisoned)),
        "{projection:?}"
    );
    let dispute = service
        .read_authority_handle()
        .contribution_dispute_state(consumer, "claim-poison-operation", NOW)
        .await;
    assert!(
        matches!(dispute, Err(ServiceError::Poisoned)),
        "{dispute:?}"
    );
    assert_eq!(
        store.contribution_read_calls.load(Ordering::SeqCst),
        contribution_reads,
        "poisoned contribution reads must not query the store"
    );
}

#[tokio::test]
async fn complete_service_state_is_atomic_and_durable() {
    let store = SharedStore::default();
    let mut service = initialized(store.clone()).await;
    service
        .commit(|service| {
            service.install_initial_management_authority(initial_management_authority())
        })
        .await
        .unwrap();
    let assertion = management_assertion();
    let token = service
        .commit(|service| {
            service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: "client-management-restart",
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                TokenEntropy::from_csprng([44; 32]).unwrap(),
                2_000,
            )
        })
        .await
        .unwrap()
        .access_token;

    let stored = store
        .get_service_snapshot(&OperatorPrincipal::new(OPERATOR).unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.revision, SnapshotRevision(3));
    let mut restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(restarted.revision(), Some(SnapshotRevision(3)));
    assert_eq!(restarted.service().registry().tenant_count(), 1);
    assert_eq!(restarted.service().registry().application_count(), 1);
    restarted
        .commit(|service| {
            service.install_initial_management_authority(initial_management_authority())
        })
        .await
        .unwrap();
    let exact_revision = restarted.revision();
    let mut substituted = initial_management_authority();
    substituted.grant.purpose = "substituted-purpose".to_owned();
    assert!(matches!(
        restarted
            .commit(|service| service.install_initial_management_authority(substituted))
            .await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "management-bootstrap-mismatch"
    ));
    assert_eq!(restarted.revision(), exact_revision);
    assert!(matches!(
        restarted.commit(|service| service.exchange_client_assertion(
            ClientAssertionRequest {
                client_id: "client-management-restart",
                client_assertion_type: CLIENT_ASSERTION_TYPE,
                client_assertion: &assertion,
            },
            TokenEntropy::from_csprng([45; 32]).unwrap(),
            2_000,
        )).await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "client_assertion_replayed"
    ));
    store.fail_after_service_put.store(true, Ordering::SeqCst);
    restarted
        .onboard_workload(
            &token,
            ManagementOnboardingCommand {
                idempotency_key: "restart-onboard-key-0001".to_owned(),
                created_at_unix_seconds: 2_000,
                application_id: "application-consumer-restart".to_owned(),
            },
            2_000,
        )
        .await
        .unwrap();
    assert_eq!(restarted.service().registry().application_count(), 2);
}

#[tokio::test]
async fn overlapping_operation_retry_preserves_its_live_checkpoint() {
    let store = SharedStore::default();
    let mut first = initialized(store.clone()).await;
    first
        .commit(|service| {
            service.install_initial_management_authority(initial_management_authority())
        })
        .await
        .unwrap();
    let assertion = management_assertion();
    let token = first
        .commit(|service| {
            service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: "client-management-restart",
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                TokenEntropy::from_csprng([77; 32]).unwrap(),
                2_000,
            )
        })
        .await
        .unwrap()
        .access_token;
    let mut overlapping = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let revision = overlapping.revision();
    let checkpoint = overlapping.state_fingerprint_for_test().unwrap();
    let command = ManagementOnboardingCommand {
        idempotency_key: "concurrent-onboard-0001".to_owned(),
        created_at_unix_seconds: 2_000,
        application_id: "application-consumer-restart".to_owned(),
    };
    let original = first
        .onboard_workload(&token, command.clone(), 2_000)
        .await
        .unwrap();
    let replay = overlapping
        .onboard_workload(&token, command, 2_000)
        .await
        .unwrap();
    assert_eq!(original.result_bytes, replay.result_bytes);
    assert_eq!(overlapping.revision(), revision);
    assert_eq!(
        overlapping.state_fingerprint_for_test().unwrap(),
        checkpoint
    );
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), first.revision());
    assert_eq!(restarted.service().registry().application_count(), 2);
    assert!(!overlapping.is_poisoned());
}

/// R8 phase 5: the composite is gone, so the tamper table runs against the stored head and
/// authority rows. Each alteration an adversary who rewrites the tables (but holds no key) can
/// make refuses the restart by the check it breaks, and a clean restart afterwards still loads
/// the untouched durable state.
#[tokio::test]
async fn restart_revalidates_complete_authority_and_refuses_bad_composites() {
    let store = SharedStore::default();
    let mut service = initialized(store.clone()).await;
    service.commit(|_| Ok(())).await.unwrap();
    let before_client_authority = store.authority_view().await;
    service
        .commit(|service| {
            service.install_initial_management_authority(initial_management_authority())
        })
        .await
        .unwrap();
    let sealed = store.authority_view().await;
    let revision = service.revision();
    let fingerprint = service.state_fingerprint_for_test().unwrap();
    assert!(
        PersistedService::start(config(), store.clone())
            .await
            .is_ok()
    );

    let refusal = |result: Result<PersistedService<SharedStore>, ServiceError>| match result {
        Err(ServiceError::AuthorityRowsRefused { check, .. }) => check,
        other => panic!(
            "expected an authority-row refusal, got {:?}",
            other.map(|_| ())
        ),
    };
    let client_rows = |view: &ratahq_store::AuthoritySnapshot| {
        view.entities
            .iter()
            .filter(|row| row.collection.starts_with("client/"))
            .cloned()
            .collect::<Vec<_>>()
    };

    // The stale head: the previous revision's head over the store's current revision.
    let mut stale = sealed.clone();
    stale.head = Some(StoredServiceSnapshot {
        snapshot: before_client_authority.head.clone().unwrap().snapshot,
        revision: sealed.head.as_ref().unwrap().revision,
    });
    store.present(Some(stale));
    assert_eq!(
        refusal(PersistedService::start(config(), store.clone()).await),
        "head-revision"
    );

    // The previous revision's client-authority rows spliced under the current head.
    let mut spliced = sealed.clone();
    spliced
        .entities
        .retain(|row| !row.collection.starts_with("client/"));
    spliced
        .entities
        .extend(client_rows(&before_client_authority));
    spliced.entities.sort_by_key(ratahq_store::EntityRow::key);
    assert_ne!(client_rows(&sealed), client_rows(&before_client_authority));
    // The older client authority has fewer rows: the verified head's count refuses first.
    assert!(spliced.entities.len() < sealed.entities.len());
    store.present(Some(spliced));
    assert_eq!(
        refusal(PersistedService::start(config(), store.clone()).await),
        "set-count"
    );

    // One flipped byte in a client-authority row, and in a registry row.
    for collection in ["client/", "tenancy/"] {
        let mut corrupted = sealed.clone();
        let row = corrupted
            .entities
            .iter_mut()
            .find(|row| row.collection.starts_with(collection))
            .unwrap();
        row.value_bytes[0] ^= 1;
        store.present(Some(corrupted));
        assert_eq!(
            refusal(PersistedService::start(config(), store.clone()).await),
            "row-mac",
            "a corrupted {collection} row must refuse"
        );
    }

    // A dropped row, and a flipped head byte.
    let mut dropped = sealed.clone();
    dropped.entities.pop();
    store.present(Some(dropped));
    assert_eq!(
        refusal(PersistedService::start(config(), store.clone()).await),
        "set-count"
    );
    let mut forged = sealed.clone();
    let head = forged.head.as_mut().unwrap();
    let mut wire: serde_json::Value =
        serde_json::from_slice(&head.snapshot.snapshot_bytes).unwrap();
    wire["clock_high_water_unix_seconds"] =
        serde_json::json!(wire["clock_high_water_unix_seconds"].as_u64().unwrap() + 1);
    head.snapshot.snapshot_bytes = serde_json::to_vec(&wire).unwrap();
    store.present(Some(forged));
    assert_eq!(
        refusal(PersistedService::start(config(), store.clone()).await),
        "head-signature"
    );

    // Nothing was written or installed: the untouched store restarts to the same state.
    store.present(None);
    assert_eq!(store.authority_view().await, sealed);
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), revision);
    assert_eq!(restarted.state_fingerprint_for_test().unwrap(), fingerprint);
}

#[tokio::test]
async fn refused_cancelled_and_ambiguous_commands_preserve_one_lineage() {
    let store = SharedStore::default();
    let mut first = initialized(store.clone()).await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    // Genesis published the complete state at revision 1; that row is the whole lineage.
    let genesis_row = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(genesis_row.revision, SnapshotRevision(1));

    let refusal = first
        .commit(|_| -> Result<(), ServiceError> {
            Err(ServiceError::StartRefused {
                detail: "injected refusal".to_owned(),
            })
        })
        .await;
    assert!(refusal.is_err());
    assert_eq!(first.revision(), Some(SnapshotRevision(1)));
    assert_eq!(
        store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap(),
        genesis_row,
        "a refused command writes nothing"
    );

    store.block_service_put.store(true, Ordering::SeqCst);
    let mut cancelled = Box::pin(first.commit(|_| Ok(())));
    let mut context = Context::from_waker(Waker::noop());
    assert!(matches!(
        cancelled.as_mut().poll(&mut context),
        Poll::Pending
    ));
    drop(cancelled);
    assert!(first.is_poisoned());
    assert_eq!(first.revision(), Some(SnapshotRevision(1)));
    assert_eq!(
        store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap(),
        genesis_row,
        "a cancelled command writes nothing"
    );
    store.block_service_put.store(false, Ordering::SeqCst);

    let mut first = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let mut overlapping = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    store.fail_after_service_put.store(true, Ordering::SeqCst);
    // The store commits and loses its acknowledgement; exact readback makes success truthful.
    first.commit(|_| Ok(())).await.unwrap();
    // The overlapping writer staged the exact same no-op state for the exact same revision.
    // Exact readback is therefore a truthful idempotent success, not a false acknowledgement.
    overlapping.commit(|_| Ok(())).await.unwrap();
    assert_eq!(overlapping.revision(), Some(SnapshotRevision(2)));
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), Some(SnapshotRevision(2)));
}

/// A write the adapter proves never committed leaves durable state and live memory at the
/// pre-command checkpoint, so the instance stays ready, reports a retryable refusal, and the
/// identical command through the same idempotency key then succeeds exactly once.
#[tokio::test]
async fn a_consumer_write_proven_not_committed_is_retryable_without_poisoning() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    let health = fixture.service.health();
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let durable_before = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    let revision_before = fixture.service.revision();
    // Receipts and history are what a committed write adds besides the head.
    let probe_before = store.inner.authority_start_probe(&operator).await.unwrap();

    store.fail_before_commit.store(true, Ordering::SeqCst);
    let manager = fixture.manager.clone();
    let outcome = fixture
        .service
        .manage_client_lifecycle(&manager, disable_consumer(), NOW)
        .await;
    assert!(
        matches!(outcome, Err(ServiceError::PersistenceRetryable { .. })),
        "{outcome:?}"
    );
    assert_eq!(health.status(), PersistenceStatus::Ready);
    assert!(!fixture.service.is_poisoned());
    assert_eq!(fixture.service.revision(), revision_before);
    assert_eq!(
        store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap(),
        durable_before,
        "a write proven not committed leaves durable state untouched"
    );
    assert_eq!(
        store.inner.authority_start_probe(&operator).await.unwrap(),
        probe_before,
        "a write proven not committed appends no receipt and no history"
    );
    // The checkpoint is what serves: the disable did not take effect, so the consumer's token
    // still authorizes its receipt read.
    assert!(
        fixture
            .service
            .read_authority_handle()
            .get_consumer_operation::<TypedClaimResult>(
                &fixture.consumer,
                &fixture.claim_operation_id,
                "trust-submit",
                NOW,
            )
            .await
            .unwrap()
            .is_some()
    );

    let retried = fixture
        .service
        .manage_client_lifecycle(&manager, disable_consumer(), NOW)
        .await
        .unwrap();
    assert_eq!(
        fixture.service.revision(),
        revision_before.map(|revision| SnapshotRevision(revision.0 + 1))
    );
    let probe_after = store.inner.authority_start_probe(&operator).await.unwrap();
    assert_eq!(
        probe_after.operation_max_revision,
        fixture.service.revision(),
        "the retried write commits exactly once, its receipt at the new revision"
    );
    assert!(
        probe_before
            .operation_max_revision
            .is_none_or(|before| Some(before) < probe_after.operation_max_revision),
        "the refused attempt left no receipt at the retried revision"
    );
    assert_eq!(
        store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap()
            .revision,
        fixture.service.revision().unwrap()
    );
    let replay = fixture
        .service
        .manage_client_lifecycle(&manager, disable_consumer(), NOW)
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_vec(&replay.result).unwrap(),
        serde_json::to_vec(&retried.result).unwrap()
    );
    assert!(
        fixture
            .service
            .read_authority_handle()
            .get_consumer_operation::<TypedClaimResult>(
                &fixture.consumer,
                &fixture.claim_operation_id,
                "trust-submit",
                NOW,
            )
            .await
            .is_err(),
        "after the retried disable commits, the consumer's authority is revoked"
    );
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.revision(), fixture.service.revision());
}

#[tokio::test]
async fn remediation_persist_02_unobservable_revocation_poisons_before_store_read() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    let health = fixture.service.health();
    assert_eq!(health.status(), PersistenceStatus::Ready);
    assert!(
        fixture
            .service
            .read_authority_handle()
            .get_consumer_operation::<TypedClaimResult>(
                &fixture.consumer,
                &fixture.claim_operation_id,
                "trust-submit",
                NOW,
            )
            .await
            .unwrap()
            .is_some()
    );

    store.fail_after_service_put.store(true, Ordering::SeqCst);
    store
        .fail_reads_after_service_put
        .store(true, Ordering::SeqCst);
    let manager = fixture.manager.clone();
    let outcome = fixture
        .service
        .manage_client_lifecycle(&manager, disable_consumer(), NOW)
        .await;
    store.fail_after_service_put.store(false, Ordering::SeqCst);
    store.fail_service_reads.store(false, Ordering::SeqCst);
    assert!(
        matches!(outcome, Err(ServiceError::PersistenceUnobservable { .. })),
        "{outcome:?}"
    );
    assert_eq!(health.status(), PersistenceStatus::Poisoned);
    assert_eq!(health.status(), fixture.service.health().status());
    assert_poisoned_business_reads(
        &fixture.service,
        &store,
        &fixture.manager,
        &fixture.consumer,
        &fixture.onboard_operation_id,
        &fixture.claim_operation_id,
    )
    .await;

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert!(!restarted.is_poisoned());
    assert_eq!(restarted.health().status(), PersistenceStatus::Ready);
    assert!(
        restarted
            .read_authority_handle()
            .get_consumer_operation::<OnboardingResult>(
                &fixture.manager,
                &fixture.onboard_operation_id,
                "management-onboard",
                NOW,
            )
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn remediation_persist_02_cancellation_revocation_poisons_before_store_read() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    store.block_service_put.store(true, Ordering::SeqCst);
    let manager = fixture.manager.clone();
    let mut cancelled = Box::pin(fixture.service.manage_client_lifecycle(
        &manager,
        disable_consumer(),
        NOW,
    ));
    let mut context = Context::from_waker(Waker::noop());
    assert!(matches!(
        cancelled.as_mut().poll(&mut context),
        Poll::Pending
    ));
    drop(cancelled);
    store.block_service_put.store(false, Ordering::SeqCst);
    assert_poisoned_business_reads(
        &fixture.service,
        &store,
        &fixture.manager,
        &fixture.consumer,
        &fixture.onboard_operation_id,
        &fixture.claim_operation_id,
    )
    .await;

    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert!(!restarted.is_poisoned());
    assert!(
        restarted
            .read_authority_handle()
            .get_consumer_operation::<TypedClaimResult>(
                &fixture.consumer,
                &fixture.claim_operation_id,
                "trust-submit",
                NOW,
            )
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn remediation_persist_02_clean_restart_restores_authoritative_access() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    store.block_service_put.store(true, Ordering::SeqCst);
    let manager = fixture.manager.clone();
    let mut cancelled = Box::pin(fixture.service.manage_client_lifecycle(
        &manager,
        disable_consumer(),
        NOW,
    ));
    let mut context = Context::from_waker(Waker::noop());
    assert!(matches!(
        cancelled.as_mut().poll(&mut context),
        Poll::Pending
    ));
    drop(cancelled);
    assert!(fixture.service.is_poisoned());
    store.block_service_put.store(false, Ordering::SeqCst);

    let mut restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert!(!restarted.is_poisoned());
    assert!(
        restarted
            .read_authority_handle()
            .get_consumer_operation::<TypedClaimResult>(
                &fixture.consumer,
                &fixture.claim_operation_id,
                "trust-submit",
                NOW,
            )
            .await
            .unwrap()
            .is_some()
    );
    let projection = restarted
        .read_authority_handle()
        .owner_presented_passport_projection(&fixture.consumer, projection_request(), || NOW)
        .await
        .unwrap();
    assert_eq!(projection.signals.len(), 1);
    let restored = &projection.signals[0].claim;
    assert_eq!(restored.signal_type, "test:affirmation/v1");
    assert_eq!(
        restored.value,
        Some(serde_json::json!({"expression": "negative"}))
    );
    assert_eq!(
        restored.envelope.protected_origin_attribution,
        "tenant:tenant-management/application:application-consumer-restart"
    );
    assert_eq!(
        restored.envelope.witness_source,
        "application-consumer-restart"
    );
    restarted
        .manage_client_lifecycle(&fixture.manager, disable_consumer(), NOW)
        .await
        .unwrap();
    assert!(
        restarted
            .read_authority_handle()
            .get_consumer_operation::<TypedClaimResult>(
                &fixture.consumer,
                &fixture.claim_operation_id,
                "trust-submit",
                NOW,
            )
            .await
            .is_err()
    );
    assert!(
        restarted
            .read_authority_handle()
            .get_consumer_operation::<OnboardingResult>(
                &fixture.manager,
                &fixture.onboard_operation_id,
                "management-onboard",
                NOW,
            )
            .await
            .unwrap()
            .is_some()
    );
}

/// SEC-05: one atomic observation distinguishes pending work, cancellation, and success.
#[tokio::test]
async fn remediation_sec_05_atomic_lifecycle_separates_pending_work_from_terminal_poison() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    let health = fixture.service.health();
    let observer = health.clone();
    assert_eq!(health.status(), PersistenceStatus::Ready);

    // Pending: the store has not answered yet.
    store.block_service_put.store(true, Ordering::SeqCst);
    let manager = fixture.manager.clone();
    let mut pending = Box::pin(fixture.service.manage_client_lifecycle(
        &manager,
        disable_consumer(),
        NOW,
    ));
    let mut context = Context::from_waker(Waker::noop());
    assert!(matches!(pending.as_mut().poll(&mut context), Poll::Pending));
    assert_eq!(health.status(), PersistenceStatus::Committing);
    assert_eq!(observer.status(), PersistenceStatus::Committing);

    // Cancellation atomically changes Committing to Poisoned for every observer.
    drop(pending);
    store.block_service_put.store(false, Ordering::SeqCst);
    assert_eq!(health.status(), PersistenceStatus::Poisoned);

    // A clean restart, then an unobservable commit: terminal poison.
    let mut restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(observer.status(), PersistenceStatus::Poisoned);
    assert!(fixture.service.is_poisoned());
    let health = restarted.health();
    assert_eq!(health.status(), PersistenceStatus::Ready);
    store.fail_after_service_put.store(true, Ordering::SeqCst);
    store
        .fail_reads_after_service_put
        .store(true, Ordering::SeqCst);
    let manager = fixture.manager.clone();
    let outcome = restarted
        .manage_client_lifecycle(&manager, disable_consumer(), NOW)
        .await;
    store.fail_after_service_put.store(false, Ordering::SeqCst);
    store.fail_service_reads.store(false, Ordering::SeqCst);
    assert!(
        matches!(outcome, Err(ServiceError::PersistenceUnobservable { .. })),
        "{outcome:?}"
    );
    assert_eq!(health.status(), PersistenceStatus::Poisoned);

    // A successful install returns to Ready even after the commit guard drops.
    let mut healthy = PersistedService::start(config(), store).await.unwrap();
    let health = healthy.health();
    let manager = fixture.manager.clone();
    healthy
        .manage_client_lifecycle(&manager, disable_consumer(), NOW)
        .await
        .unwrap();
    assert_eq!(health.status(), PersistenceStatus::Ready);
}

#[tokio::test]
async fn contribution_chain_refuses_changed_head_missing_or_extra_rows_without_writing() {
    let store = SharedStore::default();
    let fixture = poisoned_consumer_fixture(store.clone()).await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let snapshot = store.get_service_snapshot(&operator).await.unwrap();
    let rows = store.list_contribution_records(&operator).await.unwrap();
    assert_eq!(rows.len(), 1);
    // R8 phase 5: start-up is the only restore; it checks the durable chain head against the
    // verified head's scalars.
    let restored = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(
        restored
            .read_authority_handle()
            .owner_presented_passport_projection(&fixture.consumer, projection_request(), || NOW)
            .await
            .unwrap(),
        fixture
            .service
            .read_authority_handle()
            .owner_presented_passport_projection(&fixture.consumer, projection_request(), || NOW)
            .await
            .unwrap()
    );

    // A digest-valid, internally consistent replacement chain still disagrees with the seal.
    let mut altered = rows.clone();
    altered[0].record_bytes.push(b' ');
    altered[0].record_sha256 = ratahq_store::contribution_record_sha256(&altered[0].record_bytes);
    altered[0].chain_sha256 = ratahq_store::contribution_chain_step_sha256(
        &ratahq_store::contribution_chain_genesis_sha256(),
        altered[0].kind,
        &altered[0].record_key,
        &altered[0].record_sha256,
    );
    let mut extra = rows.clone();
    let mut appended = rows[0].clone();
    appended.sequence += 1;
    appended.chain_sha256 = ratahq_store::contribution_chain_step_sha256(
        &rows[0].chain_sha256,
        appended.kind,
        &appended.record_key,
        &appended.record_sha256,
    );
    extra.push(appended);

    for (name, corrupted) in [
        ("changed head", altered),
        ("missing", Vec::new()),
        ("extra", extra),
    ] {
        *store.contribution_records_override.lock() = Some(corrupted.clone());
        // Replaces the removed explicit and direct restores: the chain head the store reports
        // differs from the verified head's scalars, and start-up refuses with that check.
        match PersistedService::start(config(), store.clone()).await {
            Err(ServiceError::StartRefused { detail }) => assert!(
                detail.starts_with("the contribution ledger does not match its sealed authority"),
                "{name}: {detail}"
            ),
            other => panic!("{name} rows must refuse startup: {:?}", other.err()),
        }
        assert_eq!(
            store.get_service_snapshot(&operator).await.unwrap(),
            snapshot
        );
        assert_eq!(
            store.list_contribution_records(&operator).await.unwrap(),
            corrupted
        );
        assert_eq!(
            store
                .inner
                .list_contribution_records(&operator)
                .await
                .unwrap(),
            rows
        );
    }
}

#[tokio::test]
async fn corrupted_contribution_rows_refuse_reads_and_write_preflights_without_hydrating_at_start()
{
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let mut healthy_claim = persist_02_claim();
    healthy_claim.claim_id = "claim-healthy-head".to_owned();
    fixture
        .service
        .submit_typed_claim(
            &fixture.consumer,
            SubmitTypedClaimCommand {
                idempotency_key: "read-corruption-healthy-head".to_owned(),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                claim: healthy_claim,
            },
            NOW,
        )
        .await
        .unwrap();
    let checkpoint = fixture.service.state_fingerprint_for_test().unwrap();
    let snapshot = store.get_service_snapshot(&operator).await.unwrap();
    let rows = store.list_contribution_records(&operator).await.unwrap();
    let mut corrupted = rows.clone();
    // Do not re-sign the row checksum; the untouched last row remains a valid startup anchor.
    corrupted[0].record_bytes.push(b' ');
    *store.contribution_records_override.lock() = Some(corrupted);
    let restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();

    for service in [&fixture.service, &restarted] {
        assert!(matches!(
            service
                .read_authority_handle()
                .owner_presented_passport_projection(
                    &fixture.consumer,
                    projection_request(),
                    || NOW
                )
                .await,
            Err(ServiceError::DurableStateUnreadable { .. })
        ));
        assert!(matches!(
            service
                .read_authority_handle()
                .contribution_dispute_state(&fixture.consumer, "claim-poison-operation", NOW,)
                .await,
            Err(ServiceError::DurableStateUnreadable { .. })
        ));
        assert_eq!(
            service
                .read_authority_handle()
                .contribution_dispute_state(&fixture.consumer, "claim-healthy-head", NOW,)
                .await
                .unwrap()
                .state,
            ContributionClaimState::Active
        );
    }
    // The duplicate check reads the corrupt key; the new claim reads its first subject row.
    for claim_id in ["claim-poison-operation", "claim-new-same-subject"] {
        let mut claim = persist_02_claim();
        claim.claim_id = claim_id.to_owned();
        assert!(matches!(
            fixture
                .service
                .submit_typed_claim(
                    &fixture.consumer,
                    SubmitTypedClaimCommand {
                        idempotency_key: format!("read-corruption-{claim_id}"),
                        created_at_unix_seconds: NOW,
                        expected_participation_epoch: 1,
                        claim,
                    },
                    NOW,
                )
                .await,
            Err(ServiceError::DurableStateUnreadable { .. })
        ));
    }
    assert!(matches!(
        fixture
            .service
            .submit_contribution_lifecycle_event(
                &fixture.consumer,
                SubmitLifecycleEventCommand {
                    idempotency_key: "read-corruption-lifecycle".to_owned(),
                    created_at_unix_seconds: NOW,
                    expected_participation_epoch: 1,
                    event: ContributionLifecycleEvent {
                        event_id: "event-corrupt-target".to_owned(),
                        target_claim_id: "claim-poison-operation".to_owned(),
                        kind: ContributionLifecycleKind::Dispute,
                        actor: "actor".to_owned(),
                        reason: "contested claim".to_owned(),
                        occurred_at_unix_seconds: NOW,
                        replacement_claim_id: None,
                    },
                },
                NOW,
            )
            .await,
        Err(ServiceError::DurableStateUnreadable { .. })
    ));
    assert!(!fixture.service.is_poisoned());
    assert_eq!(
        fixture.service.state_fingerprint_for_test().unwrap(),
        checkpoint
    );
    assert_eq!(
        store.get_service_snapshot(&operator).await.unwrap(),
        snapshot
    );
    assert_eq!(
        store
            .inner
            .list_contribution_records(&operator)
            .await
            .unwrap(),
        rows
    );
    assert!(store.list_contribution_records(&operator).await.is_err());
}

#[tokio::test]
async fn passport_decodes_only_the_cursor_bounded_page_and_its_lookahead() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    for claim_id in ["claim-a", "claim-b", "claim-c", "claim-z"] {
        let mut claim = persist_02_claim();
        claim.claim_id = claim_id.to_owned();
        fixture
            .service
            .submit_typed_claim(
                &fixture.consumer,
                SubmitTypedClaimCommand {
                    idempotency_key: format!("bounded-projection-{claim_id}"),
                    created_at_unix_seconds: NOW,
                    expected_participation_epoch: 1,
                    claim,
                },
                NOW,
            )
            .await
            .unwrap();
    }
    let mut request = projection_request();
    request.limit = Some(1);
    let first = fixture
        .service
        .read_authority_handle()
        .owner_presented_passport_projection(&fixture.consumer, request.clone(), || NOW)
        .await
        .unwrap();
    request.after_claim_id = Some(first.next_cursor.unwrap());
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let mut rows = store.list_contribution_records(&operator).await.unwrap();
    for row in &mut rows {
        if row.record_key.ends_with("\u{1f}claim-a")
            || row.record_key.ends_with("\u{1f}claim-poison-operation")
        {
            row.record_bytes = b"not a contribution claim".to_vec();
            row.record_sha256 = ratahq_store::contribution_record_sha256(&row.record_bytes);
        }
    }
    *store.contribution_records_override.lock() = Some(rows);
    let page = fixture
        .service
        .read_authority_handle()
        .owner_presented_passport_projection(&fixture.consumer, request.clone(), || NOW)
        .await
        .unwrap();
    assert_eq!(
        page.signals
            .iter()
            .map(|signal| signal.claim.claim_id.as_str())
            .collect::<Vec<_>>(),
        ["claim-b"]
    );
    // The opaque cursor encodes the complete record key of the emitted row; consume it, do
    // not pin its bytes.
    let cursor = page.next_cursor.unwrap();
    assert_eq!(page.counts_by_type["test:affirmation/v1"].active, 5);

    // The corrupt payload is now the lookahead, so even though it would not be rendered,
    // the fetched row must be rejected rather than used to manufacture a cursor.
    request.after_claim_id = Some(cursor);
    assert!(matches!(
        fixture
            .service
            .read_authority_handle()
            .owner_presented_passport_projection(&fixture.consumer, request, || NOW)
            .await,
        Err(ServiceError::DurableStateUnreadable { .. })
    ));
}

#[tokio::test]
async fn passport_and_dispute_reads_refuse_payload_projection_disagreement() {
    let store = SharedStore::default();
    let fixture = poisoned_consumer_fixture(store.clone()).await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let rows = store.list_contribution_records(&operator).await.unwrap();
    for state_mismatch in [false, true] {
        let mut corrupted = rows.clone();
        let fields = corrupted[0].projection.as_mut().unwrap();
        if state_mismatch {
            fields.state = ratahq_store::ContributionProjectionState::Disputed;
        } else {
            fields.signal_type = "test:misattributed/v1".to_owned();
        }
        *store.contribution_records_override.lock() = Some(corrupted);
        assert!(matches!(
            fixture
                .service
                .read_authority_handle()
                .owner_presented_passport_projection(
                    &fixture.consumer,
                    projection_request(),
                    || NOW
                )
                .await,
            Err(ServiceError::DurableStateUnreadable { .. })
        ));
        assert!(matches!(
            fixture
                .service
                .read_authority_handle()
                .contribution_dispute_state(&fixture.consumer, "claim-poison-operation", NOW)
                .await,
            Err(ServiceError::DurableStateUnreadable { .. })
        ));
    }
}

#[tokio::test]
async fn stored_claim_semantics_and_provenance_are_revalidated() {
    let store = SharedStore::default();
    let fixture = poisoned_consumer_fixture(store.clone()).await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let rows = store.list_contribution_records(&operator).await.unwrap();
    let target = rows
        .iter()
        .position(|row| {
            row.kind == ContributionRecordKind::Claim
                && row.record_key.ends_with("\u{1f}claim-poison-operation")
        })
        .unwrap();
    let original = String::from_utf8(rows[target].record_bytes.clone()).unwrap();
    let authority = "tenant:tenant-management/application:application-consumer-restart";
    let cases = [
        (
            "\"evidence_kind\":\"human-testimony\"".to_owned(),
            "\"evidence_kind\":\"app-witnessed-activity\"".to_owned(),
        ),
        (
            "\"evidence_kind\":\"human-testimony\",".to_owned(),
            String::new(),
        ),
        (
            format!("\"protected_origin_attribution\":\"{authority}\""),
            "\"protected_origin_attribution\":\"forged\"".to_owned(),
        ),
        (
            "\"witness_source\":\"application-consumer-restart\"".to_owned(),
            "\"witness_source\":\"forged\"".to_owned(),
        ),
        (
            format!("\"accountable_operator\":\"{authority}\""),
            "\"accountable_operator\":\"forged\"".to_owned(),
        ),
    ];
    let revision = fixture.service.revision();
    for (stored, altered) in cases {
        assert_eq!(original.matches(&stored).count(), 1, "{stored}");
        let mut corrupted = rows.clone();
        corrupted[target].record_bytes = original.replacen(&stored, &altered, 1).into_bytes();
        corrupted[target].record_sha256 =
            ratahq_store::contribution_record_sha256(&corrupted[target].record_bytes);
        // The row is intact at the storage layer; only its claim semantics are wrong.
        ratahq_store::check_stored_contribution_record(&corrupted[target]).unwrap();
        *store.contribution_records_override.lock() = Some(corrupted);
        assert!(
            matches!(
                fixture
                    .service
                    .read_authority_handle()
                    .owner_presented_passport_projection(
                        &fixture.consumer,
                        projection_request(),
                        || NOW
                    )
                    .await,
                Err(ServiceError::DurableStateUnreadable { .. })
            ),
            "{altered}"
        );
        assert!(
            matches!(
                fixture
                    .service
                    .read_authority_handle()
                    .contribution_dispute_state(&fixture.consumer, "claim-poison-operation", NOW)
                    .await,
                Err(ServiceError::DurableStateUnreadable { .. })
            ),
            "{altered}"
        );
        *store.contribution_records_override.lock() = Some(rows.clone());
        let projection = fixture
            .service
            .read_authority_handle()
            .owner_presented_passport_projection(&fixture.consumer, projection_request(), || NOW)
            .await
            .unwrap();
        assert!(
            projection
                .signals
                .iter()
                .any(|signal| signal.claim.claim_id == "claim-poison-operation")
        );
        fixture
            .service
            .read_authority_handle()
            .contribution_dispute_state(&fixture.consumer, "claim-poison-operation", NOW)
            .await
            .unwrap();
        assert_eq!(fixture.service.revision(), revision);
    }
}

#[tokio::test]
async fn passport_refuses_foreign_scope_disordered_and_out_of_bound_store_pages() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    for (claim_id, subject) in [
        ("claim-z", subject_handle().to_owned()),
        (
            "claim-foreign",
            provision_member(&mut fixture.service, "other-subject").await,
        ),
    ] {
        let mut claim = persist_02_claim();
        claim.claim_id = claim_id.to_owned();
        claim.envelope.subject = subject;
        fixture
            .service
            .submit_typed_claim(
                &fixture.consumer,
                SubmitTypedClaimCommand {
                    idempotency_key: format!("page-selection-{claim_id}"),
                    created_at_unix_seconds: NOW,
                    expected_participation_epoch: 1,
                    claim,
                },
                NOW,
            )
            .await
            .unwrap();
    }
    let rows = store
        .list_contribution_records(&OperatorPrincipal::new(OPERATOR).unwrap())
        .await
        .unwrap();
    let mut request = projection_request();
    request.limit = Some(1);
    let first = fixture
        .service
        .read_authority_handle()
        .owner_presented_passport_projection(&fixture.consumer, request.clone(), || NOW)
        .await
        .unwrap();
    let cursor = first.next_cursor.unwrap();
    let counts_by_type = BTreeMap::from([(
        "test:affirmation/v1".to_owned(),
        ratahq_store::ContributionProjectionCounts {
            active: 2,
            disputed: 0,
        },
    )]);
    let cases = [
        (None, vec![rows[2].clone()]),
        (None, vec![rows[1].clone(), rows[0].clone()]),
        (None, vec![rows[0].clone(), rows[0].clone()]),
        (
            None,
            vec![rows[0].clone(), rows[1].clone(), rows[1].clone()],
        ),
        (Some(cursor), vec![rows[0].clone(), rows[1].clone()]),
    ];
    for (cursor, records) in cases {
        request.after_claim_id = cursor;
        *store.contribution_page_override.lock() = Some(ratahq_store::ContributionProjectionPage {
            snapshot_revision: fixture.service.revision(),
            matched_grant: true,
            counts_by_type: counts_by_type.clone(),
            records,
        });
        assert!(matches!(
            fixture
                .service
                .read_authority_handle()
                .owner_presented_passport_projection(&fixture.consumer, request.clone(), || NOW)
                .await,
            Err(ServiceError::DurableStateUnreadable { .. })
        ));
    }
}

#[tokio::test]
async fn passport_preserves_count_width_boundaries_without_wrapping() {
    let store = SharedStore::default();
    let fixture = poisoned_consumer_fixture(store.clone()).await;
    for (active, disputed, overflows) in [
        (u64::from(u32::MAX), u64::from(u32::MAX), false),
        (u64::from(u32::MAX) + 1, 0, true),
        (0, u64::from(u32::MAX) + 1, true),
    ] {
        *store.contribution_page_override.lock() = Some(ratahq_store::ContributionProjectionPage {
            snapshot_revision: fixture.service.revision(),
            matched_grant: true,
            counts_by_type: BTreeMap::from([(
                "test:affirmation/v1".to_owned(),
                ratahq_store::ContributionProjectionCounts { active, disputed },
            )]),
            records: Vec::new(),
        });
        let request = projection_request();
        let result = fixture
            .service
            .read_authority_handle()
            .owner_presented_passport_projection(&fixture.consumer, request, || NOW)
            .await;
        if overflows {
            assert!(matches!(
                result,
                Err(ServiceError::ConsumerRefused {
                    code: "projection-count-exhausted",
                    ..
                })
            ));
        } else {
            let projection = result.unwrap();
            assert_eq!(
                projection.counts_by_type["test:affirmation/v1"].active,
                u32::MAX
            );
            assert_eq!(
                projection.counts_by_type["test:affirmation/v1"].disputed,
                u32::MAX
            );
            assert_eq!(
                projection.coverage_states,
                [ratahq_service::ContributionCoverageState::ObservedActivity]
            );
        }
    }
}

#[tokio::test]
async fn unavailable_contribution_reads_refuse_queries_and_startup_without_mutation() {
    let store = SharedStore::default();
    let fixture = poisoned_consumer_fixture(store.clone()).await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let snapshot = store.get_service_snapshot(&operator).await.unwrap();
    let rows = store.list_contribution_records(&operator).await.unwrap();
    store.fail_contribution_reads.store(true, Ordering::SeqCst);
    assert!(matches!(
        fixture
            .service
            .read_authority_handle()
            .owner_presented_passport_projection(&fixture.consumer, projection_request(), || NOW)
            .await,
        Err(ServiceError::DurableStateUnreadable { .. })
    ));
    assert!(matches!(
        fixture
            .service
            .read_authority_handle()
            .contribution_dispute_state(&fixture.consumer, "claim-poison-operation", NOW,)
            .await,
        Err(ServiceError::DurableStateUnreadable { .. })
    ));
    assert!(matches!(
        PersistedService::start(config(), store.clone()).await,
        Err(ServiceError::DurableStateUnreadable { .. })
    ));
    assert!(!fixture.service.is_poisoned());
    assert_eq!(
        store.get_service_snapshot(&operator).await.unwrap(),
        snapshot
    );
    assert_eq!(
        store
            .inner
            .list_contribution_records(&operator)
            .await
            .unwrap(),
        rows
    );
}

#[tokio::test]
async fn contribution_rows_without_a_complete_snapshot_refuse_start_and_restore() {
    let source = SharedStore::default();
    let _fixture = poisoned_consumer_fixture(source.clone()).await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let rows = source.list_contribution_records(&operator).await.unwrap();
    let orphaned = SharedStore::default();
    *orphaned.contribution_records_override.lock() = Some(rows.clone());
    // Start-up is the only restore (R8 phase 5): rows without a head refuse with this detail.
    assert!(matches!(
        PersistedService::start(config(), orphaned.clone()).await,
        Err(ServiceError::StartRefused { detail })
            if detail == "contribution records exist without a complete service snapshot"
    ));
    assert_eq!(
        orphaned.get_service_snapshot(&operator).await.unwrap(),
        None
    );
    assert_eq!(
        orphaned.list_contribution_records(&operator).await.unwrap(),
        rows
    );
}

#[tokio::test]
async fn ambiguous_contribution_success_preserves_replay_but_fences_stale_passport_reads() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let rows = store.list_contribution_records(&operator).await.unwrap();
    let mut claim = persist_02_claim();
    claim.claim_id = "claim-after-lost-ack".to_owned();
    let command = SubmitTypedClaimCommand {
        idempotency_key: "restart-lost-ack-claim-01".to_owned(),
        created_at_unix_seconds: NOW,
        expected_participation_epoch: 1,
        claim,
    };
    let consumer = fixture.consumer.clone();
    let mut overlapping = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let overlapping_revision = overlapping.revision();
    let overlapping_checkpoint = overlapping.state_fingerprint_for_test().unwrap();
    // Exact readback after a lost acknowledgement must install the committed chain seal.
    store.fail_after_service_put.store(true, Ordering::SeqCst);
    let original = fixture
        .service
        .submit_typed_claim(&consumer, command.clone(), NOW)
        .await
        .unwrap();
    // A stored-result retry is read-only, even for an overlapping handle with a stale checkpoint.
    let replay = overlapping
        .submit_typed_claim(&consumer, command, NOW)
        .await
        .unwrap();
    assert_eq!(replay.result_bytes, original.result_bytes);
    assert_eq!(overlapping.revision(), overlapping_revision);
    assert_eq!(
        overlapping.state_fingerprint_for_test().unwrap(),
        overlapping_checkpoint
    );
    assert!(matches!(
        overlapping
            .read_authority_handle()
            .owner_presented_passport_projection(&consumer, projection_request(), || NOW)
            .await,
        Err(ServiceError::DurableStateUnreadable { .. })
    ));
    let durable_rows = store.list_contribution_records(&operator).await.unwrap();
    assert_eq!(durable_rows.len(), 2);
    assert_eq!(durable_rows[0], rows[0]);
    let restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    for service in [&fixture.service, &restarted] {
        assert_eq!(
            service
                .read_authority_handle()
                .owner_presented_passport_projection(&consumer, projection_request(), || NOW)
                .await
                .unwrap()
                .signals
                .iter()
                .map(|signal| signal.claim.claim_id.as_str())
                .collect::<Vec<_>>(),
            vec!["claim-after-lost-ack", "claim-poison-operation"]
        );
    }
    assert_eq!(
        store.list_contribution_records(&operator).await.unwrap(),
        durable_rows
    );
    // Dispute reads retain their existing behavior; Passport requires current local authority.
    fixture
        .service
        .submit_contribution_lifecycle_event(
            &consumer,
            SubmitLifecycleEventCommand {
                idempotency_key: "stale-reader-withdrawal".to_owned(),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                event: ContributionLifecycleEvent {
                    event_id: "event-stale-reader-withdrawal".to_owned(),
                    target_claim_id: "claim-after-lost-ack".to_owned(),
                    kind: ContributionLifecycleKind::Withdrawal,
                    actor: "actor".to_owned(),
                    reason: "withdraw the added claim".to_owned(),
                    occurred_at_unix_seconds: NOW,
                    replacement_claim_id: None,
                },
            },
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(
        overlapping
            .read_authority_handle()
            .contribution_dispute_state(&consumer, "claim-after-lost-ack", NOW)
            .await
            .unwrap()
            .state,
        ContributionClaimState::Withdrawn
    );
    assert!(matches!(
        overlapping
            .read_authority_handle()
            .owner_presented_passport_projection(&consumer, projection_request(), || NOW)
            .await,
        Err(ServiceError::DurableStateUnreadable { .. })
    ));
    let projection = fixture
        .service
        .read_authority_handle()
        .owner_presented_passport_projection(&consumer, projection_request(), || NOW)
        .await
        .unwrap();
    assert_eq!(projection.counts_by_type["test:affirmation/v1"].active, 1);
    assert_eq!(
        projection
            .signals
            .iter()
            .map(|signal| signal.claim.claim_id.as_str())
            .collect::<Vec<_>>(),
        vec!["claim-poison-operation"]
    );
    assert_eq!(overlapping.revision(), overlapping_revision);
    assert_eq!(
        overlapping.state_fingerprint_for_test().unwrap(),
        overlapping_checkpoint
    );
}

#[tokio::test]
async fn subject_epochs_derive_from_first_admission_and_survive_withdrawal_and_restart() {
    let store = SharedStore::default();
    let fixture = poisoned_consumer_fixture(store.clone()).await;
    let consumer = fixture.consumer;
    let mut service = fixture.service;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let derived_subject = provision_member(&mut service, "subject-derived-epoch").await;
    let command = |claim_id: &str, epoch| {
        let mut claim = persist_02_claim();
        claim.claim_id = claim_id.to_owned();
        claim.envelope.subject = derived_subject.clone();
        SubmitTypedClaimCommand {
            idempotency_key: format!("epoch-derivation-{claim_id}"),
            created_at_unix_seconds: NOW,
            expected_participation_epoch: epoch,
            claim,
        }
    };
    let initial_seal = service.state_fingerprint_for_test().unwrap();
    assert!(matches!(
        service
            .submit_typed_claim(&consumer, command("claim-zero-epoch", 0), NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "participation-epoch-mismatch",
            ..
        })
    ));
    assert_eq!(service.state_fingerprint_for_test().unwrap(), initial_seal);
    let first = service
        .submit_typed_claim(&consumer, command("claim-first-derived-epoch", 7), NOW)
        .await
        .unwrap();
    assert_eq!(first.result.participation_epoch, 7);
    service
        .submit_contribution_lifecycle_event(
            &consumer,
            SubmitLifecycleEventCommand {
                idempotency_key: "epoch-derivation-withdraw-first".to_owned(),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 7,
                event: ContributionLifecycleEvent {
                    event_id: "event-withdraw-first-epoch".to_owned(),
                    target_claim_id: "claim-first-derived-epoch".to_owned(),
                    kind: ContributionLifecycleKind::Withdrawal,
                    actor: "actor".to_owned(),
                    reason: "withdraw without resetting the subject epoch".to_owned(),
                    occurred_at_unix_seconds: NOW,
                    replacement_claim_id: None,
                },
            },
            NOW,
        )
        .await
        .unwrap();

    for phase in ["live", "restarted"] {
        if phase == "restarted" {
            service = PersistedService::start(config(), store.clone())
                .await
                .unwrap();
        }
        let checkpoint = service.state_fingerprint_for_test().unwrap();
        let snapshot = store.get_service_snapshot(&operator).await.unwrap();
        let rows = store.list_contribution_records(&operator).await.unwrap();
        assert!(matches!(
            service
                .submit_typed_claim(
                    &consumer,
                    command(&format!("claim-{phase}-wrong-epoch"), 8),
                    NOW,
                )
                .await,
            Err(ServiceError::ConsumerRefused {
                code: "participation-epoch-mismatch",
                ..
            })
        ));
        let mut duplicate = command("claim-first-derived-epoch", 7);
        duplicate.idempotency_key = format!("epoch-derived-duplicate-{phase}");
        assert!(matches!(
            service.submit_typed_claim(&consumer, duplicate, NOW).await,
            Err(ServiceError::ConsumerRefused {
                code: "claim-conflict",
                ..
            })
        ));
        assert_eq!(service.state_fingerprint_for_test().unwrap(), checkpoint);
        assert_eq!(
            store.get_service_snapshot(&operator).await.unwrap(),
            snapshot
        );
        assert_eq!(
            store.list_contribution_records(&operator).await.unwrap(),
            rows
        );
        let claim_id = format!("claim-{phase}-matching-epoch");
        let admitted = service
            .submit_typed_claim(&consumer, command(&claim_id, 7), NOW)
            .await
            .unwrap();
        assert_eq!(admitted.result.participation_epoch, 7);
        let dispute = service
            .read_authority_handle()
            .contribution_dispute_state(&consumer, &claim_id, NOW)
            .await
            .unwrap();
        assert_eq!(dispute.participation_epoch, 7);
        assert_eq!(dispute.state, ContributionClaimState::Active);
    }
    let mut request = projection_request();
    request.subject = derived_subject.clone();
    let projection = service
        .read_authority_handle()
        .owner_presented_passport_projection(&consumer, request, || NOW)
        .await
        .unwrap();
    assert_eq!(projection.counts_by_type["test:affirmation/v1"].active, 2);
    assert_eq!(
        service
            .read_authority_handle()
            .contribution_dispute_state(&consumer, "claim-first-derived-epoch", NOW)
            .await
            .unwrap()
            .state,
        ContributionClaimState::Withdrawn
    );
    // Another subject in the same workload keeps its independently established epoch.
    assert_eq!(
        service
            .read_authority_handle()
            .contribution_dispute_state(&consumer, "claim-poison-operation", NOW)
            .await
            .unwrap()
            .participation_epoch,
        1
    );
}

#[tokio::test]
async fn corrupt_event_preflight_refuses_without_hiding_a_committed_operation_replay() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    let command = SubmitLifecycleEventCommand {
        idempotency_key: "event-corruption-original-command".to_owned(),
        created_at_unix_seconds: NOW,
        expected_participation_epoch: 1,
        event: ContributionLifecycleEvent {
            event_id: "event-corruption-dispute".to_owned(),
            target_claim_id: "claim-poison-operation".to_owned(),
            kind: ContributionLifecycleKind::Dispute,
            actor: "actor".to_owned(),
            reason: "contest the original claim".to_owned(),
            occurred_at_unix_seconds: NOW,
            replacement_claim_id: None,
        },
    };
    let original = fixture
        .service
        .submit_contribution_lifecycle_event(&fixture.consumer, command.clone(), NOW)
        .await
        .unwrap();
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let rows = store.list_contribution_records(&operator).await.unwrap();
    let mut corrupted = rows.clone();
    corrupted
        .iter_mut()
        .find(|row| row.kind == ContributionRecordKind::Event)
        .unwrap()
        .record_bytes
        .push(b' ');
    *store.contribution_records_override.lock() = Some(corrupted);
    let checkpoint = fixture.service.state_fingerprint_for_test().unwrap();
    let snapshot = store.get_service_snapshot(&operator).await.unwrap();
    let replay = fixture
        .service
        .submit_contribution_lifecycle_event(&fixture.consumer, command.clone(), NOW)
        .await
        .unwrap();
    assert_eq!(replay.result_bytes, original.result_bytes);
    let mut different_command = command;
    different_command.idempotency_key = "event-corruption-new-command".to_owned();
    assert!(matches!(
        fixture
            .service
            .submit_contribution_lifecycle_event(&fixture.consumer, different_command, NOW,)
            .await,
        Err(ServiceError::DurableStateUnreadable { .. })
    ));
    assert_eq!(
        fixture
            .service
            .read_authority_handle()
            .contribution_dispute_state(&fixture.consumer, "claim-poison-operation", NOW,)
            .await
            .unwrap()
            .state,
        ContributionClaimState::Disputed
    );
    assert!(!fixture.service.is_poisoned());
    assert_eq!(
        fixture.service.state_fingerprint_for_test().unwrap(),
        checkpoint
    );
    assert_eq!(
        store.get_service_snapshot(&operator).await.unwrap(),
        snapshot
    );
    assert_eq!(
        store
            .inner
            .list_contribution_records(&operator)
            .await
            .unwrap(),
        rows
    );
}

#[tokio::test]
async fn passport_in_flight_lifecycle_read_keeps_its_coherent_old_snapshot() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    store.block_projection.store(true, Ordering::SeqCst);
    let prepared = fixture
        .service
        .read_authority()
        .prepare_passport_read(&fixture.consumer, projection_request(), NOW)
        .unwrap();
    let mut fetch = Box::pin(prepared.fetch());
    let mut context = Context::from_waker(Waker::noop());
    assert!(matches!(fetch.as_mut().poll(&mut context), Poll::Pending));

    fixture
        .service
        .submit_contribution_lifecycle_event(
            &fixture.consumer,
            SubmitLifecycleEventCommand {
                idempotency_key: "in-flight-snapshot-withdrawal".to_owned(),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                event: ContributionLifecycleEvent {
                    event_id: "event-in-flight-withdrawal".to_owned(),
                    target_claim_id: "claim-poison-operation".to_owned(),
                    kind: ContributionLifecycleKind::Withdrawal,
                    actor: "actor".to_owned(),
                    reason: "withdraw while the earlier snapshot is in flight".to_owned(),
                    occurred_at_unix_seconds: NOW,
                    replacement_claim_id: None,
                },
            },
            NOW,
        )
        .await
        .unwrap();
    store.projection_release.notify_waiters();
    let old = fixture
        .service
        .read_authority()
        .finalize_passport_read(fetch.await, NOW)
        .unwrap();
    assert_eq!(old.counts_by_type["test:affirmation/v1"].active, 1);
    assert_eq!(old.signals[0].state, ContributionClaimState::Active);

    store.block_projection.store(false, Ordering::SeqCst);
    let current = fixture
        .service
        .read_authority_handle()
        .owner_presented_passport_projection(&fixture.consumer, projection_request(), || NOW)
        .await
        .unwrap();
    assert!(current.signals.is_empty());
    assert!(current.counts_by_type.is_empty());
}

#[tokio::test]
async fn shared_passport_json_reauthorizes_each_reader_after_encoding() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    store.block_projection.store(true, Ordering::SeqCst);
    let mut fetches = Vec::new();
    for _ in 0..4 {
        let prepared = fixture
            .service
            .read_authority()
            .prepare_passport_read(&fixture.consumer, projection_request(), NOW)
            .unwrap();
        let mut fetch = Box::pin(prepared.fetch());
        assert!(
            fetch
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        fetches.push(fetch);
    }
    store.projection_release.notify_waiters();
    let mut fetched = Vec::new();
    for fetch in fetches {
        fetched.push(fetch.await);
    }
    let first = fixture
        .service
        .read_authority()
        .finalize_shared_passport_read(fetched.remove(0), NOW)
        .unwrap();
    let encoded = first.json_bytes().unwrap();
    assert_eq!(encoded.as_ref(), serde_json::to_vec(&**first).unwrap());
    let second = fixture
        .service
        .read_authority()
        .finalize_shared_passport_read(fetched.remove(0), NOW)
        .unwrap();
    assert!(Arc::ptr_eq(&encoded, &second.json_bytes().unwrap()));
    assert!(matches!(
        fixture.service.read_authority().finalize_shared_passport_read(fetched.remove(0), NOW + 600),
        Err(ServiceError::ClientAuth(error)) if error.code() == "access_token_expired"
    ));
    fixture
        .service
        .manage_client_lifecycle(&fixture.manager, disable_consumer(), NOW)
        .await
        .unwrap();
    assert!(matches!(
        fixture.service.read_authority().finalize_shared_passport_read(fetched.remove(0), NOW),
        Err(ServiceError::ClientAuth(error)) if error.code() == "workload_authority_revoked"
    ));
}

#[tokio::test]
async fn passport_public_read_resamples_expiry_before_releasing_success_or_store_failure() {
    for failed_fetch in [false, true] {
        let store = SharedStore::default();
        let fixture = poisoned_consumer_fixture(store.clone()).await;
        store.block_projection.store(true, Ordering::SeqCst);
        store
            .fail_contribution_reads
            .store(failed_fetch, Ordering::SeqCst);
        let clock = AtomicU64::new(NOW);
        let reads = fixture.service.read_authority_handle();
        let mut read = Box::pin(reads.owner_presented_passport_projection(
            &fixture.consumer,
            projection_request(),
            || clock.load(Ordering::SeqCst),
        ));
        let mut context = Context::from_waker(Waker::noop());
        assert!(matches!(read.as_mut().poll(&mut context), Poll::Pending));
        clock.store(NOW + 600, Ordering::SeqCst);
        store.projection_release.notify_waiters();
        assert!(matches!(
            read.await,
            Err(ServiceError::ClientAuth(error)) if error.code() == "access_token_expired"
        ));
    }
}

#[tokio::test]
async fn passport_revocation_during_fetch_refuses_success_and_decode_failure() {
    for malformed_page in [false, true] {
        let store = SharedStore::default();
        let mut fixture = poisoned_consumer_fixture(store.clone()).await;
        store.block_projection.store(true, Ordering::SeqCst);
        if malformed_page {
            *store.contribution_page_override.lock() =
                Some(ratahq_store::ContributionProjectionPage {
                    snapshot_revision: fixture.service.revision(),
                    matched_grant: true,
                    counts_by_type: BTreeMap::from([(
                        "test:affirmation/v1".to_owned(),
                        ratahq_store::ContributionProjectionCounts {
                            active: u64::from(u32::MAX) + 1,
                            disputed: 0,
                        },
                    )]),
                    records: Vec::new(),
                });
        }
        let prepared = fixture
            .service
            .read_authority()
            .prepare_passport_read(&fixture.consumer, projection_request(), NOW)
            .unwrap();
        let mut fetch = Box::pin(prepared.fetch());
        let mut context = Context::from_waker(Waker::noop());
        assert!(matches!(fetch.as_mut().poll(&mut context), Poll::Pending));
        fixture
            .service
            .manage_client_lifecycle(&fixture.manager, disable_consumer(), NOW)
            .await
            .unwrap();
        store.projection_release.notify_waiters();
        assert!(matches!(
            fixture.service.read_authority().finalize_passport_read(fetch.await, NOW),
            Err(ServiceError::ClientAuth(error)) if error.code() == "workload_authority_revoked"
        ));
    }
}

#[tokio::test]
async fn passport_poison_during_fetch_refuses_success_and_store_failure() {
    for failed_fetch in [false, true] {
        let store = SharedStore::default();
        let mut fixture = poisoned_consumer_fixture(store.clone()).await;
        store.block_projection.store(true, Ordering::SeqCst);
        store
            .fail_contribution_reads
            .store(failed_fetch, Ordering::SeqCst);
        let prepared = fixture
            .service
            .read_authority()
            .prepare_passport_read(&fixture.consumer, projection_request(), NOW)
            .unwrap();
        let mut fetch = Box::pin(prepared.fetch());
        let mut context = Context::from_waker(Waker::noop());
        assert!(matches!(fetch.as_mut().poll(&mut context), Poll::Pending));
        store.block_service_put.store(true, Ordering::SeqCst);
        let mut write = Box::pin(fixture.service.commit(|_| Ok(())));
        assert!(matches!(write.as_mut().poll(&mut context), Poll::Pending));
        drop(write);
        store.projection_release.notify_waiters();
        assert!(matches!(
            fixture
                .service
                .read_authority()
                .finalize_passport_read(fetch.await, NOW),
            Err(ServiceError::Poisoned)
        ));
    }
}

#[tokio::test]
async fn passport_refuses_missing_rolled_back_and_external_snapshot_revisions() {
    let store = SharedStore::default();
    let fixture = poisoned_consumer_fixture(store.clone()).await;
    let revision = fixture.service.revision().unwrap();
    for observed in [
        None,
        Some(SnapshotRevision(revision.0 - 1)),
        Some(SnapshotRevision(revision.0 + 1)),
    ] {
        *store.contribution_page_override.lock() = Some(ratahq_store::ContributionProjectionPage {
            snapshot_revision: observed,
            matched_grant: true,
            ..Default::default()
        });
        assert!(matches!(
            fixture
                .service
                .read_authority_handle()
                .owner_presented_passport_projection(
                    &fixture.consumer,
                    projection_request(),
                    || NOW,
                )
                .await,
            Err(ServiceError::DurableStateUnreadable { .. })
        ));
    }
}

#[tokio::test]
async fn passport_capability_cannot_cross_instances_even_with_identical_store_and_authority() {
    let store = SharedStore::default();
    let fixture = poisoned_consumer_fixture(store.clone()).await;
    let other = PersistedService::start(config(), store).await.unwrap();
    let prepared = fixture
        .service
        .read_authority()
        .prepare_passport_read(&fixture.consumer, projection_request(), NOW)
        .unwrap();
    let fetched = prepared.fetch().await;
    assert!(matches!(
        other.read_authority().finalize_passport_read(fetched, NOW),
        Err(ServiceError::DurableStateUnreadable { .. })
    ));
    assert_eq!(
        fixture
            .service
            .read_authority_handle()
            .owner_presented_passport_projection(&fixture.consumer, projection_request(), || NOW,)
            .await
            .unwrap()
            .signals[0]
            .claim
            .claim_id,
        "claim-poison-operation",
    );
}

#[tokio::test]
async fn registration_queue_survives_restart() {
    let store = SharedStore::default();
    let fixture = poisoned_consumer_fixture(store.clone()).await;
    let mut first = fixture.service;
    let filed = first
        .file_registration_request(
            &fixture.consumer,
            RegistrationFilingCommand {
                idempotency_key: "restart-registration-file-01".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: "application-restart-applicant".to_owned(),
                key_id: "restart-applicant-key".to_owned(),
                verifying_key: signing_key(78).verifying_key().to_bytes(),
                contact: "restart@example.test".to_owned(),
                subjects: vec!["restart-carol".to_owned()],
            },
            NOW,
        )
        .await
        .unwrap();
    drop(first);
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let durable = || async {
        let archive = store
            .inner
            .get_registration_archive(&operator, &filed.result.request_id)
            .await
            .unwrap()
            .unwrap();
        let history = store
            .inner
            .business_history(
                &operator,
                &ratahq_store::BusinessHistoryQuery {
                    scope: ratahq_store::HistoryScope::Tenant {
                        tenant_id: "tenant-management".to_owned(),
                    },
                    cursor_position: None,
                    upper_revision: None,
                    limit: 100,
                    kind: None,
                    state: None,
                    from_unix_seconds: None,
                    to_unix_seconds: None,
                    identifier: None,
                    retention_before_unix_seconds: 0,
                },
            )
            .await
            .unwrap();
        (archive, history)
    };
    // Startup restores sealed state without scanning or rewriting the side tables that live
    // operations already maintain atomically.
    let filed_durable = durable().await;
    assert!(
        filed_durable
            .1
            .events
            .iter()
            .any(|event| event.provenance == "atomic-operation")
    );
    store.fail_archive_scans.store(true, Ordering::SeqCst);
    let mut second = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    store.fail_archive_scans.store(false, Ordering::SeqCst);
    assert_eq!(durable().await, filed_durable);
    let view = second
        .read_authority()
        .registration_request(&fixture.manager, &filed.result.request_id, NOW)
        .await
        .unwrap();
    assert_eq!(view.status, "pending");
    assert_eq!(view.application_id, "application-restart-applicant");
    let decided = second
        .decide_registration_request(
            &fixture.manager,
            RegistrationDecisionCommand {
                idempotency_key: "restart-registration-decide-01".to_owned(),
                created_at_unix_seconds: NOW,
                request_id: filed.result.request_id.clone(),
                decision: RegistrationDecision::Approve,
                reason: None,
                operator_principal: String::new(),
            },
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(decided.result.decision, "approved");
    assert_eq!(
        decided.result.client_id.as_deref(),
        Some("client-application-restart-applicant")
    );
    drop(second);
    let decided_durable = durable().await;
    assert_eq!(
        decided_durable.0.decision.as_ref().unwrap().status,
        "approved"
    );
    store.fail_archive_scans.store(true, Ordering::SeqCst);
    let third = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    store.fail_archive_scans.store(false, Ordering::SeqCst);
    assert_eq!(durable().await, decided_durable);
    let decided_view = third
        .read_authority()
        .registration_request(&fixture.manager, &filed.result.request_id, NOW)
        .await
        .unwrap();
    assert_eq!(decided_view.status, "approved");
    assert_eq!(decided_view.application_id, "application-restart-applicant");
}

#[tokio::test]
async fn pruned_registration_receipt_replay_requires_valid_archive_ownership() {
    let store = SharedStore::default();
    let fixture = poisoned_consumer_fixture(store.clone()).await;
    let mut service = fixture.service;
    let mut oldest = None;
    // The queue retains only 200 decisions. Give the first a strictly earlier decision
    // time so pruning is independent of opaque request-id ordering.
    for index in 0..=200 {
        let now = NOW + u64::from(index > 0);
        let filed = service
            .file_registration_request(
                &fixture.consumer,
                RegistrationFilingCommand {
                    idempotency_key: format!("pruned-registration-file-{index:03}"),
                    created_at_unix_seconds: now,
                    application_id: format!("application-pruned-{index:03}"),
                    key_id: "pruned-key".to_owned(),
                    verifying_key: signing_key(78).verifying_key().to_bytes(),
                    contact: "pruned@example.test".to_owned(),
                    subjects: vec!["pruned-subject".to_owned()],
                },
                now,
            )
            .await
            .unwrap();
        let command = RegistrationDecisionCommand {
            idempotency_key: format!("pruned-registration-decide-{index:03}"),
            created_at_unix_seconds: now,
            request_id: filed.result.request_id,
            decision: RegistrationDecision::Refuse,
            reason: Some("owner refusal".to_owned()),
            operator_principal: String::new(),
        };
        let decided = service
            .decide_registration_request(&fixture.manager, command.clone(), now)
            .await
            .unwrap();
        if index == 0 {
            oldest = Some((command, decided));
        }
    }
    let (mut command, decided) = oldest.unwrap();
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    assert!(matches!(
        service
            .read_authority()
            .registration_request(&fixture.manager, &command.request_id, NOW + 2)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "registration-request-not-found",
            ..
        })
    ));
    let revision = service.revision();
    command.created_at_unix_seconds = NOW + 2;
    assert_eq!(
        service
            .decide_registration_request(&fixture.manager, command.clone(), NOW + 2)
            .await
            .unwrap()
            .result_bytes,
        decided.result_bytes
    );
    assert_eq!(service.revision(), revision);
    drop(service);
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let before = store.inner.get_service_snapshot(&operator).await.unwrap();
    assert_eq!(
        service
            .decide_registration_request(&fixture.manager, command.clone(), NOW + 2)
            .await
            .unwrap()
            .result_bytes,
        decided.result_bytes
    );
    assert_eq!(
        store.inner.get_service_snapshot(&operator).await.unwrap(),
        before
    );
    let archive = store
        .inner
        .get_registration_archive(&operator, &command.request_id)
        .await
        .unwrap()
        .unwrap();

    // An archive authorizes retained receipt replay, never a fresh ruling of a pruned target.
    let mut fresh = command.clone();
    fresh.idempotency_key = "pruned-registration-new-ruling-01".to_owned();
    assert!(matches!(
        service
            .decide_registration_request(&fixture.manager, fresh, NOW + 2)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "registration-request-not-found",
            ..
        })
    ));
    let calls = store.get_operation_calls.load(Ordering::SeqCst);
    for fault in [
        "missing",
        "unscoped",
        "foreign",
        "wrong-request",
        "wrong-operator",
        "malformed",
        "unavailable",
    ] {
        let mut altered = archive.clone();
        let outcome = match fault {
            "missing" => ArchiveRead::Missing,
            "unavailable" => ArchiveRead::Unavailable,
            _ => {
                match fault {
                    "unscoped" => altered.scope_tenant_id = None,
                    "foreign" => altered.scope_tenant_id = Some("tenant-other".to_owned()),
                    "wrong-request" => altered.request_id = "request-other".to_owned(),
                    "wrong-operator" => altered.operator_principal = "operator-other".to_owned(),
                    "malformed" => altered.verifying_key = [0; 32],
                    _ => unreachable!(),
                }
                ArchiveRead::Override(Box::new(altered))
            }
        };
        *store.registration_archive_override.lock() = outcome;
        let result = service
            .decide_registration_request(&fixture.manager, command.clone(), NOW + 2)
            .await;
        if matches!(fault, "missing" | "unscoped" | "foreign") {
            assert!(
                matches!(
                    result,
                    Err(ServiceError::ConsumerRefused {
                        code: "registration-request-not-found",
                        ..
                    })
                ),
                "{fault}: {result:?}"
            );
        } else {
            assert!(
                matches!(result, Err(ServiceError::DurableStateUnreadable { .. })),
                "{fault}: {result:?}"
            );
        }
        assert_eq!(
            store.get_operation_calls.load(Ordering::SeqCst),
            calls,
            "{fault}"
        );
        assert_eq!(
            store.inner.get_service_snapshot(&operator).await.unwrap(),
            before,
            "{fault}"
        );
    }
    *store.registration_archive_override.lock() = ArchiveRead::Stored;
    assert_eq!(
        service
            .decide_registration_request(&fixture.manager, command, NOW + 2)
            .await
            .unwrap()
            .result_bytes,
        decided.result_bytes
    );
}

#[tokio::test]
async fn bootstrap_reinstall_accepts_registration_approved_clients_after_restart() {
    let store = SharedStore::default();
    let fixture = poisoned_consumer_fixture(store.clone()).await;
    let mut first = fixture.service;
    let filed = first
        .file_registration_request(
            &fixture.consumer,
            RegistrationFilingCommand {
                idempotency_key: "restart-approved-reinstall-file-01".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: "application-restart-approved".to_owned(),
                key_id: "restart-approved-key".to_owned(),
                verifying_key: signing_key(79).verifying_key().to_bytes(),
                contact: "restart-approved@example.test".to_owned(),
                subjects: vec!["restart-dana".to_owned()],
            },
            NOW,
        )
        .await
        .unwrap();
    let decided = first
        .decide_registration_request(
            &fixture.manager,
            RegistrationDecisionCommand {
                idempotency_key: "restart-approved-reinstall-decide-01".to_owned(),
                created_at_unix_seconds: NOW,
                request_id: filed.result.request_id.clone(),
                decision: RegistrationDecision::Approve,
                reason: None,
                operator_principal: String::new(),
            },
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(decided.result.decision, "approved");
    drop(first);
    let mut restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    restarted
        .commit(|service| {
            service.install_initial_management_authority(initial_management_authority())
        })
        .await
        .unwrap();
}

struct CountingWaker(AtomicUsize, tokio::sync::Notify);

impl std::task::Wake for CountingWaker {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
        self.1.notify_one();
    }
}

fn counting_waker() -> (Arc<CountingWaker>, Waker) {
    let counter = Arc::new(CountingWaker(
        AtomicUsize::new(0),
        tokio::sync::Notify::new(),
    ));
    (Arc::clone(&counter), Waker::from(Arc::clone(&counter)))
}

fn wakes(counter: &CountingWaker) -> usize {
    counter.0.load(Ordering::SeqCst)
}

fn poll_with<F: Future + ?Sized>(future: std::pin::Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(waker))
}

/// Fetch may await bounded CPU work. Reach the publication phase before measuring
/// its wakes, so these tests keep proving settlement behavior rather than poll count.
async fn poll_until_phase<F: Future + ?Sized>(
    mut future: std::pin::Pin<&mut F>,
    counter: &CountingWaker,
    waker: &Waker,
    reached: impl Fn() -> bool,
) -> Poll<F::Output> {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let result = poll_with(future.as_mut(), waker);
            if result.is_ready() || reached() {
                counter.0.store(0, Ordering::SeqCst);
                return result;
            }
            counter.1.notified().await;
        }
    })
    .await
    .unwrap()
}

/// An unrelated provisioning write that changes the durable revision.
fn unrelated_member(subject: &str) -> IdentityMembershipProvisioning {
    IdentityMembershipProvisioning {
        application: "application-consumer-restart".to_owned(),
        tenant: "tenant-management".to_owned(),
        subject: subject.to_owned(),
        participation_epoch: "epoch-restart".to_owned(),
        account_user: format!("user-{subject}"),
    }
}

/// The diagnosed ordering through the public convenience read: the store holds revision N+1
/// while publication is still N. The read fetches once, waits for that local commit, then
/// finalizes with a trusted time sampled after the wait.
#[tokio::test]
async fn passport_convenience_waits_once_for_local_commit_publication() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    let reads = fixture.service.read_authority_handle();
    let published = fixture.service.revision();
    store.gate_acks.store(true, Ordering::SeqCst);
    let (_, writer_waker) = counting_waker();
    let mut writer = Box::pin(fixture.service.commit(|service| {
        service.provision_identity_membership(unrelated_member("subject-catch-up"))
    }));
    assert!(poll_with(writer.as_mut(), &writer_waker).is_pending());
    assert_eq!(store.writes_committed.available_permits(), 1);

    let released = Arc::new(AtomicBool::new(false));
    let samples = Arc::new(Mutex::new(Vec::new()));
    let calls = store.contribution_read_calls.load(Ordering::SeqCst);
    let mut read = Box::pin(reads.owner_presented_passport_projection(
        &fixture.consumer,
        projection_request(),
        {
            let released = Arc::clone(&released);
            let samples = Arc::clone(&samples);
            move || {
                samples.lock().push(released.load(Ordering::SeqCst));
                NOW
            }
        },
    ));
    let (read_wakes, read_waker) = counting_waker();
    assert!(
        poll_until_phase(read.as_mut(), &read_wakes, &read_waker, || samples
            .lock()
            .len()
            >= 2)
        .await
        .is_pending(),
        "the read finished before its snapshot's local commit was published"
    );
    assert_eq!(reads.read_authority().revision(), published);

    released.store(true, Ordering::SeqCst);
    store.ack_release.add_permits(1);
    assert!(matches!(
        poll_with(writer.as_mut(), &writer_waker),
        Poll::Ready(Ok(_))
    ));
    drop(writer);
    assert_eq!(wakes(&read_wakes), 1);
    let Poll::Ready(projection) = poll_with(read.as_mut(), &read_waker) else {
        panic!("publication did not complete the waiting read");
    };
    let projection = projection.unwrap();
    assert_eq!(
        projection
            .signals
            .iter()
            .map(|signal| signal.claim.claim_id.as_str())
            .collect::<Vec<_>>(),
        ["claim-poison-operation"]
    );
    assert_eq!(projection.counts_by_type["test:affirmation/v1"].active, 1);
    assert_eq!(
        store.contribution_read_calls.load(Ordering::SeqCst) - calls,
        1,
        "catch-up repeated the fetch"
    );
    assert_eq!(*samples.lock(), [false, false, true]);
}

/// Committing alone authorizes nothing: only a fetched revision equal to the exact active
/// local target waits; any other future revision refuses after fetch, without waiting
/// for the unrelated commit.
#[tokio::test]
async fn passport_convenience_waits_only_for_the_exact_active_local_target() {
    for (ahead, waits) in [(1, true), (2, false)] {
        let store = SharedStore::default();
        let mut fixture = poisoned_consumer_fixture(store.clone()).await;
        let reads = fixture.service.read_authority_handle();
        let published = fixture.service.revision().unwrap();
        *store.contribution_page_override.lock() = Some(ratahq_store::ContributionProjectionPage {
            snapshot_revision: Some(SnapshotRevision(published.0 + ahead)),
            matched_grant: true,
            ..Default::default()
        });
        store.gate_acks.store(true, Ordering::SeqCst);
        let (_, writer_waker) = counting_waker();
        let mut writer = Box::pin(fixture.service.commit(|service| {
            service.provision_identity_membership(unrelated_member("subject-target"))
        }));
        assert!(poll_with(writer.as_mut(), &writer_waker).is_pending());
        let samples = AtomicUsize::new(0);
        let mut read = Box::pin(reads.owner_presented_passport_projection(
            &fixture.consumer,
            projection_request(),
            || {
                samples.fetch_add(1, Ordering::SeqCst);
                NOW
            },
        ));
        let (read_wakes, read_waker) = counting_waker();
        let first = poll_until_phase(read.as_mut(), &read_wakes, &read_waker, || {
            samples.load(Ordering::SeqCst) >= 2
        })
        .await;
        if waits {
            assert!(first.is_pending(), "the exact local target did not wait");
        } else {
            assert!(
                matches!(
                    first,
                    Poll::Ready(Err(ServiceError::DurableStateUnreadable { .. }))
                ),
                "an unexplained future revision was not refused at once: {first:?}"
            );
        }
        store.ack_release.add_permits(1);
        assert!(matches!(
            poll_with(writer.as_mut(), &writer_waker),
            Poll::Ready(Ok(_))
        ));
        drop(writer);
        if waits {
            let Poll::Ready(projection) = poll_with(read.as_mut(), &read_waker) else {
                panic!("publication of the exact target did not complete the read");
            };
            assert!(projection.unwrap().signals.is_empty());
        }
    }
}

/// Cancelling the commit a read waits for poisons the service and wakes the read, which then
/// refuses on poison rather than releasing its fetched snapshot.
#[tokio::test]
async fn passport_convenience_wait_is_woken_by_a_cancelled_commit() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    let reads = fixture.service.read_authority_handle();
    store.gate_acks.store(true, Ordering::SeqCst);
    let (_, writer_waker) = counting_waker();
    let mut writer = Box::pin(fixture.service.commit(|service| {
        service.provision_identity_membership(unrelated_member("subject-cancelled"))
    }));
    assert!(poll_with(writer.as_mut(), &writer_waker).is_pending());
    let samples = AtomicUsize::new(0);
    let mut read = Box::pin(reads.owner_presented_passport_projection(
        &fixture.consumer,
        projection_request(),
        || {
            samples.fetch_add(1, Ordering::SeqCst);
            NOW
        },
    ));
    let (read_wakes, read_waker) = counting_waker();
    assert!(
        poll_until_phase(read.as_mut(), &read_wakes, &read_waker, || samples
            .load(Ordering::SeqCst)
            >= 2)
        .await
        .is_pending()
    );
    drop(writer);
    assert_eq!(wakes(&read_wakes), 1);
    assert!(matches!(
        poll_with(read.as_mut(), &read_waker),
        Poll::Ready(Err(ServiceError::Poisoned))
    ));
    assert_eq!(
        fixture.service.health().status(),
        PersistenceStatus::Poisoned
    );
}

/// A cancelled reader unregisters; the writer and the surviving reader still complete, and
/// only the surviving reader is woken.
#[tokio::test]
async fn passport_convenience_cancelled_reader_leaves_other_waiters_intact() {
    let store = SharedStore::default();
    let mut fixture = poisoned_consumer_fixture(store.clone()).await;
    let reads = fixture.service.read_authority_handle();
    store.gate_acks.store(true, Ordering::SeqCst);
    let (_, writer_waker) = counting_waker();
    let mut writer = Box::pin(fixture.service.commit(|service| {
        service.provision_identity_membership(unrelated_member("subject-two-readers"))
    }));
    assert!(poll_with(writer.as_mut(), &writer_waker).is_pending());
    let cancelled_samples = AtomicUsize::new(0);
    let surviving_samples = AtomicUsize::new(0);
    let mut cancelled = Box::pin(reads.owner_presented_passport_projection(
        &fixture.consumer,
        projection_request(),
        || {
            cancelled_samples.fetch_add(1, Ordering::SeqCst);
            NOW
        },
    ));
    let mut surviving = Box::pin(reads.owner_presented_passport_projection(
        &fixture.consumer,
        projection_request(),
        || {
            surviving_samples.fetch_add(1, Ordering::SeqCst);
            NOW
        },
    ));
    let (cancelled_wakes, cancelled_waker) = counting_waker();
    let (surviving_wakes, surviving_waker) = counting_waker();
    assert!(
        poll_until_phase(
            cancelled.as_mut(),
            &cancelled_wakes,
            &cancelled_waker,
            || cancelled_samples.load(Ordering::SeqCst) >= 2
        )
        .await
        .is_pending()
    );
    assert!(
        poll_until_phase(
            surviving.as_mut(),
            &surviving_wakes,
            &surviving_waker,
            || surviving_samples.load(Ordering::SeqCst) >= 2
        )
        .await
        .is_pending()
    );
    drop(cancelled);
    store.ack_release.add_permits(1);
    assert!(matches!(
        poll_with(writer.as_mut(), &writer_waker),
        Poll::Ready(Ok(_))
    ));
    drop(writer);
    assert_eq!(wakes(&cancelled_wakes), 0);
    assert_eq!(wakes(&surviving_wakes), 1);
    assert!(matches!(
        poll_with(surviving.as_mut(), &surviving_waker),
        Poll::Ready(Ok(_))
    ));
}
