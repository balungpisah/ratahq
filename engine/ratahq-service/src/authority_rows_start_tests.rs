//! The two-step start-up token read (R8 phase 6): no global token cap, only authenticated
//! bounds. Every store here holds real rows, written by the service or by one signed commit
//! staged on the service's own integrity state; a counting store view records what start-up
//! read.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ratahq_store::{
    AtomicServiceOperationOutcome, AuthoritySnapshotLimits, AuthoritySnapshotRead, InMemoryStore,
    OperationRecord, ServiceStateStore, SnapshotRevision, StoreError, TokenRow,
};
use ratahq_tenancy::domain::{AttemptId, UnixSeconds};

use crate::{
    ManagementOnboardingCommand, PersistedService, ServiceError,
    authority_integrity::AuthorityChanges,
    authority_rows::CommitInput,
    client_auth::{CLIENT_ASSERTION_TYPE, ClientAssertionRequest, TokenEntropy, TokenRowChange},
    test_fixtures::*,
};

/// An in-memory store that counts the token rows start-up's reads return, through the paged
/// read and a bounded whole-snapshot read alike.
#[derive(Clone)]
struct CountingStore {
    inner: InMemoryStore,
    token_rows_served: Arc<AtomicUsize>,
}

impl CountingStore {
    fn new(inner: InMemoryStore) -> Self {
        Self {
            inner,
            token_rows_served: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn served(&self) -> usize {
        self.token_rows_served.load(Ordering::SeqCst)
    }
}

impl ServiceStateStore for CountingStore {
    async fn business_history_detail(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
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
        operator: &ratahq_engine::OperatorPrincipal,
    ) -> Result<Option<ratahq_store::StoredServiceSnapshot>, StoreError> {
        self.inner.get_service_snapshot(operator).await
    }

    async fn commit_authority(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        commit: ratahq_store::AuthorityCommit<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        self.inner.commit_authority(operator, commit).await
    }

    async fn authority_entities_page(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        after: Option<&ratahq_store::EntityKey>,
        limit: usize,
    ) -> Result<ratahq_store::AuthorityEntityPage, StoreError> {
        self.inner
            .authority_entities_page(operator, after, limit)
            .await
    }

    async fn authority_tokens_page(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        after: Option<&str>,
        limit: usize,
    ) -> Result<ratahq_store::AuthorityTokenPage, StoreError> {
        let page = self
            .inner
            .authority_tokens_page(operator, after, limit)
            .await?;
        self.token_rows_served
            .fetch_add(page.rows.len(), Ordering::SeqCst);
        Ok(page)
    }

    async fn authority_snapshot(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        limits: AuthoritySnapshotLimits,
    ) -> Result<AuthoritySnapshotRead, StoreError> {
        let read = self.inner.authority_snapshot(operator, limits).await?;
        // The test-only oracle's unbounded read after a start is not start-up's.
        if limits.max_token_rows != u64::MAX
            && let AuthoritySnapshotRead::Complete(snapshot) = &read
        {
            self.token_rows_served
                .fetch_add(snapshot.tokens.len(), Ordering::SeqCst);
        }
        Ok(read)
    }

    async fn get_operation(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        key: &ratahq_store::OperationKey,
    ) -> Result<Option<OperationRecord>, StoreError> {
        self.inner.get_operation(operator, key).await
    }

    async fn get_operation_by_id(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
        operation_id: &str,
    ) -> Result<Option<OperationRecord>, StoreError> {
        self.inner.get_operation_by_id(operator, operation_id).await
    }

    async fn authority_start_probe(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
    ) -> Result<ratahq_store::AuthorityStartProbe, StoreError> {
        self.inner.authority_start_probe(operator).await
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

impl ratahq_store::EvidenceV2Store for CountingStore {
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

impl ratahq_store::ContributionLedgerStore for CountingStore {
    async fn contribution_chain_head(
        &self,
        operator: &ratahq_engine::OperatorPrincipal,
    ) -> Result<Option<ratahq_store::ContributionChainHead>, StoreError> {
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
        after: Option<ratahq_store::ContributionScopePosition>,
        limit: u16,
    ) -> Result<Vec<ratahq_store::StoredContributionRecord>, ratahq_store::StoreError> {
        self.inner
            .contribution_scope_claims(operator, scope_key, after, limit)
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

async fn exchange(
    service: &mut PersistedService<InMemoryStore>,
    client: &str,
    kid: &str,
    seed: u8,
    jti: &str,
    index: u8,
) -> String {
    let assertion = assertion(client, kid, seed, jti);
    let mut entropy = [7_u8; 32];
    entropy[0] = index;
    service
        .commit(|owner| {
            owner.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: client,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                TokenEntropy::from_csprng(entropy).unwrap(),
                NOW,
            )
        })
        .await
        .unwrap()
        .access_token
}

/// Genesis, the management authority under a per-client token bound of `bound`, one token for
/// the management client, the consumer onboarded and one token for it: two registered clients
/// holding one real token each.
async fn two_clients(bound: usize) -> PersistedService<InMemoryStore> {
    let mut service = PersistedService::start(config(), InMemoryStore::new_with_clock(NOW))
        .await
        .unwrap();
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(NOW))
        .await
        .unwrap();
    let mut authority = initial_management_authority();
    authority.retention_policy.max_live_tokens_per_client = bound;
    service
        .commit(|owner| owner.install_initial_management_authority(authority))
        .await
        .unwrap();
    let manager = exchange(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "start-read-manager",
        1,
    )
    .await;
    service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: "start-read-onboard-consumer".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: CONSUMER_APPLICATION.to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    exchange(
        &mut service,
        CONSUMER_CLIENT,
        CONSUMER_KEY,
        CONSUMER_SEED,
        "start-read-consumer",
        2,
    )
    .await;
    service
}

/// Every token row the store holds for the fixture operator.
async fn stored_tokens(store: &InMemoryStore) -> Vec<TokenRow> {
    match store
        .authority_snapshot(
            &config().operator,
            AuthoritySnapshotLimits {
                max_entity_rows: u64::MAX,
                max_token_rows: u64::MAX,
            },
        )
        .await
        .unwrap()
    {
        AuthoritySnapshotRead::Complete(snapshot) => snapshot.tokens,
        other => panic!("unbounded authority read refused: {other:?}"),
    }
}

/// `count` token rows for `client_id`, copies of `template` (a real token of that client)
/// under fresh verifiers whose first byte is `prefix`.
fn copies(template: &TokenRow, client_id: &str, prefix: u8, count: usize) -> Vec<TokenRowChange> {
    let mut value: serde_json::Value = serde_json::from_slice(&template.value_bytes).unwrap();
    value["client_id"] = serde_json::json!(client_id);
    let value = serde_json::to_vec(&value).unwrap();
    (0..count)
        .map(|index| TokenRowChange {
            verifier: format!("{prefix:02x}{index:062x}"),
            client_id: client_id.to_owned(),
            expires_at_unix_seconds: template.expires_at_unix_seconds,
            value: Some(value.clone()),
        })
        .collect()
}

/// One real commit at the next revision that inserts `tokens` and nothing else: a head signed
/// and tagged by the service's own custody over its own integrity state, its token rows MACed
/// with the same keys, written to the store in one `commit_authority`. The writer `service`
/// is consumed: the store moved past it.
async fn commit_tokens(
    service: PersistedService<InMemoryStore>,
    tokens: Vec<TokenRowChange>,
) -> InMemoryStore {
    let store = service.store_for_test().clone();
    let current = service.revision().unwrap();
    let next = SnapshotRevision(current.0 + 1);
    let staged = service
        .authority_shadow()
        .stage(
            service.service().core.custody(),
            &config().operator,
            next,
            CommitInput {
                changes: Ok(AuthorityChanges {
                    rows: Vec::new(),
                    tokens,
                }),
                scalars: service.service().core.client_authority().head_scalars(),
            },
        )
        .unwrap();
    let outcome = store
        .commit_authority(
            &config().operator,
            ratahq_store::AuthorityCommit {
                head: &ratahq_store::SealedServiceSnapshot {
                    snapshot_bytes: staged.head_bytes().to_vec(),
                },
                expected: Some(current),
                entities: &[],
                token_inserts: staged.durable().token_rows(),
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
    drop(service);
    store
}

fn template_of(tokens: &[TokenRow], client_id: &str) -> TokenRow {
    tokens
        .iter()
        .find(|token| token.client_id == client_id)
        .unwrap()
        .clone()
}

fn assert_token_count_refusal(error: ServiceError, needle: &str) {
    match error {
        ServiceError::AuthorityRowsRefused { check, detail } => {
            assert_eq!(check, "token-count", "{detail}");
            assert!(detail.contains(needle), "{detail}");
        }
        other => panic!("expected the token-count check, got {other:?}"),
    }
}

/// No global token cap: a store holding more than 10,000 valid token rows (the deleted
/// `MAX_RETAINED_TOKENS`), spread over two registered clients each within its verified
/// per-client bound, starts and loads every one of them.
#[tokio::test]
async fn more_than_ten_thousand_tokens_within_their_per_client_bounds_start() {
    let service = two_clients(6_000).await;
    let tokens = stored_tokens(service.store_for_test()).await;
    assert_eq!(tokens.len(), 2);
    let mut extra = copies(
        &template_of(&tokens, MANAGEMENT_CLIENT),
        MANAGEMENT_CLIENT,
        0xa0,
        5_999,
    );
    extra.extend(copies(
        &template_of(&tokens, CONSUMER_CLIENT),
        CONSUMER_CLIENT,
        0xb0,
        5_999,
    ));
    let store = commit_tokens(service, extra).await;
    assert_eq!(stored_tokens(&store).await.len(), 12_000);

    let counting = CountingStore::new(store);
    let started = PersistedService::start(config(), counting.clone())
        .await
        .unwrap();
    assert_eq!(started.revision(), Some(SnapshotRevision(6)));
    assert_eq!(counting.served(), 12_000);
}

/// One client one token past its verified per-client bound refuses start at that row
/// (`token-count`): the token read stops one row past what the verified rows admit and never
/// reads the rest of the stored tokens.
#[tokio::test]
async fn one_token_past_a_client_bound_refuses_start_without_reading_the_rest() {
    const BOUND: usize = 8;
    let service = two_clients(BOUND).await;
    let tokens = stored_tokens(service.store_for_test()).await;
    let extra = copies(
        &template_of(&tokens, MANAGEMENT_CLIENT),
        MANAGEMENT_CLIENT,
        0x00,
        2_000,
    );
    let store = commit_tokens(service, extra).await;
    assert_eq!(stored_tokens(&store).await.len(), 2_002);

    let counting = CountingStore::new(store);
    let error = PersistedService::start(config(), counting.clone())
        .await
        .err()
        .unwrap();
    assert_token_count_refusal(error, MANAGEMENT_CLIENT);
    // Two registered clients at a bound of eight admit sixteen rows: the read asks for one
    // more and stops there.
    assert!(
        counting.served() <= 2 * BOUND + 1,
        "start-up read {} token rows",
        counting.served()
    );
}

/// A token row naming a client the verified rows do not register refuses start
/// (`token-count`), before the loaders finish.
#[tokio::test]
async fn a_token_naming_an_unregistered_client_refuses_start() {
    let service = two_clients(8).await;
    let tokens = stored_tokens(service.store_for_test()).await;
    let extra = copies(
        &template_of(&tokens, CONSUMER_CLIENT),
        "client-never-registered",
        0x00,
        1,
    );
    let store = commit_tokens(service, extra).await;

    let error = PersistedService::start(config(), CountingStore::new(store))
        .await
        .err()
        .unwrap();
    assert_token_count_refusal(error, "client-never-registered");
}

/// R8 phase 6 removed `max_tokens` and `max_assertion_replays` from the retention policy. A
/// store whose policy row still names one, MACed, counted and head-tagged by the service's own
/// custody (so every integrity check passes), refuses START by the loader (`loader`) instead
/// of ignoring the field. The control commit of the unchanged row starts.
#[tokio::test]
async fn a_verified_policy_row_naming_a_retired_field_refuses_start_by_the_loader() {
    use crate::client_auth::META_ROWS;

    for retired in ["max_tokens", "max_assertion_replays"] {
        let service = two_clients(4).await;
        let (rows, _) = service.service().core.client_authority().row_set();
        let meta = rows
            .into_values()
            .find(|row| row.collection == META_ROWS)
            .unwrap();
        let mut stale: serde_json::Value =
            serde_json::from_slice(meta.value.as_deref().unwrap()).unwrap();
        assert!(stale["retention_policy"].is_object(), "{stale}");
        stale["retention_policy"][retired] = serde_json::json!(1_024);
        let row = ratahq_state::RowChange {
            value: Some(serde_json::to_vec(&stale).unwrap()),
            ..meta
        };
        let store = commit_rows(service, vec![row]).await;
        let error = PersistedService::start(config(), store)
            .await
            .err()
            .unwrap_or_else(|| panic!("a policy naming {retired} must refuse start"));
        match error {
            ServiceError::AuthorityRowsRefused { check, detail } => {
                assert_eq!(check, "loader", "{detail}");
                assert!(detail.contains(retired), "{detail}");
            }
            other => panic!("expected the loader check, got {other:?}"),
        }
    }

    // Control: the same signed commit path with the row unchanged starts.
    let service = two_clients(4).await;
    let (rows, _) = service.service().core.client_authority().row_set();
    let meta = rows
        .into_values()
        .find(|row| row.collection == META_ROWS)
        .unwrap();
    let store = commit_rows(service, vec![meta]).await;
    let started = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(started.revision(), Some(SnapshotRevision(6)));
}

// Both the server and removals init restore the signed rows before touching the list.
#[tokio::test]
async fn startup_rejects_an_incomplete_departure_before_opening_or_creating_the_list() {
    for closed in [false, true] {
        for field in ["departure", "id", "before"] {
            let mut service = two_clients(4).await;
            service
                .commit(|owner| {
                    owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                        tenant: "tenant-management".into(),
                        application: CONSUMER_APPLICATION.into(),
                        subject: "person-one".into(),
                        participation_epoch: "epoch-one".into(),
                        account_user: "user-one".into(),
                    })
                })
                .await
                .unwrap();
            let cap = service
                .service()
                .identity()
                .test_subject_capability(
                    &ratahq_engine::SubjectId::new("person-one").unwrap(),
                    Some(&ratahq_identity::ApplicationId::new(CONSUMER_APPLICATION).unwrap()),
                    ratahq_identity::SubjectSessionClass::Ordinary,
                )
                .unwrap();
            let departure = service
                .commit(|owner| owner.subject_leave_application(cap))
                .await
                .unwrap();
            if closed {
                service
                    .commit(|owner| owner.subject_close_departure(&departure))
                    .await
                    .unwrap();
            }
            let mut rows = Vec::new();
            service
                .service()
                .identity()
                .rows(&mut |row| {
                    if row.collection == "identity/membership" {
                        rows.push(row)
                    }
                })
                .unwrap();
            let mut row = rows.pop().unwrap();
            let mut stale: serde_json::Value =
                serde_json::from_slice(row.value.as_ref().unwrap()).unwrap();
            let parent = if field == "departure" {
                &mut stale
            } else {
                &mut stale["departure"]
            };
            parent.as_object_mut().unwrap().remove(field).unwrap();
            row.value = Some(serde_json::to_vec(&stale).unwrap());
            let store = commit_rows(service, vec![row]).await;
            let path = std::env::temp_dir().join(format!("startup-{}-{field}", std::process::id()));
            for init in [false, true] {
                let result = PersistedService::start(config(), store.clone()).await;
                match result {
                    Err(ServiceError::AuthorityRowsRefused { check, detail }) => {
                        assert_eq!(check, "loader", "{detail}")
                    }
                    Err(error) => panic!("unexpected refusal {error:?}"),
                    Ok(mut service) => {
                        if init {
                            service.create_removals(&path).unwrap();
                        } else {
                            let _ = service.settle_removals(&path).await;
                        }
                        panic!("unexpectedly reached list processing");
                    }
                }
            }
            assert!(!path.exists());
        }
    }
}

/// One real commit at the next revision that replaces `rows` (each present in the base):
/// the head signed and tagged and the rows MACed by the service's own custody over its own
/// integrity state, written in one `commit_authority`. The writer is consumed.
async fn commit_rows(
    service: PersistedService<InMemoryStore>,
    rows: Vec<ratahq_state::RowChange>,
) -> InMemoryStore {
    use crate::authority_integrity::{BasePresence, CapturedRow};
    let store = service.store_for_test().clone();
    let current = service.revision().unwrap();
    let staged = service
        .authority_shadow()
        .stage(
            service.service().core.custody(),
            &config().operator,
            SnapshotRevision(current.0 + 1),
            CommitInput {
                changes: Ok(AuthorityChanges {
                    rows: rows
                        .into_iter()
                        .map(|change| CapturedRow {
                            change,
                            base: BasePresence::Present,
                        })
                        .collect(),
                    tokens: Vec::new(),
                }),
                scalars: service.service().core.client_authority().head_scalars(),
            },
        )
        .unwrap();
    let entities = staged.durable().entity_writes();
    let outcome = store
        .commit_authority(
            &config().operator,
            ratahq_store::AuthorityCommit {
                head: &ratahq_store::SealedServiceSnapshot {
                    snapshot_bytes: staged.head_bytes().to_vec(),
                },
                expected: Some(current),
                entities: &entities,
                token_inserts: staged.durable().token_rows(),
                token_deletes: staged.durable().token_deletes(),
                operation: None,
            },
        )
        .await
        .unwrap();
    assert!(
        matches!(outcome, AtomicServiceOperationOutcome::Committed { .. }),
        "{outcome:?}"
    );
    drop(service);
    store
}
