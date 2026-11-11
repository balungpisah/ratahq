//! Authority rows: exact entity writes, token rows, pages, partitioning and per-commit bounds.
//!
//! Every refusal is proven by comparing a complete observation of the operator before and
//! after: head bytes and revision, every entity and token page, every stored operation receipt
//! of every operator (all fields) and the start probe, ledger rows, history, the fixture
//! tenant's evidence journal and the whole journal's totals.

use ratahq_engine::OperatorPrincipal;
use sha2::{Digest, Sha256};

use super::support::{
    Ctx, JournalTotals, OperationRowForTest, Outcome, ReceiptWitness, commit_operation,
    commit_operation_with_history, history_event, journal_witness, operation, operator,
    projection_query, publish_head, record, sealed, workload, write,
};
use crate::{
    AtomicServiceOperationOutcome, AuthorityCommit, AuthoritySnapshot, AuthoritySnapshotLimits,
    AuthoritySnapshotRead, AuthorityStartProbe, BusinessEventKind, BusinessHistoryEvent,
    BusinessHistoryQuery, BusinessHistoryWrite, ContributionRecordKind, ContributionRecordWrite,
    EntityKey, EntityRow, EntityWrite, MAX_AUTHORITY_COLLECTION_BYTES,
    MAX_AUTHORITY_COMMIT_VALUE_BYTES, MAX_AUTHORITY_HEAD_BYTES, MAX_AUTHORITY_IDENTIFIER_BYTES,
    MAX_AUTHORITY_PAGE_ROWS, MAX_BUSINESS_HISTORY_PAGE, MAX_ENTITY_KEY_BYTES,
    MAX_ENTITY_SCHEMA_VERSION, MAX_ENTITY_VALUE_BYTES, MAX_ENTITY_WRITES_PER_COMMIT,
    MAX_TOKEN_VALUE_BYTES, OperationCommit, OperationRecord, SealedServiceSnapshot,
    SnapshotRevision, Store, StoreError, StoredContributionRecord, StoredServiceSnapshot,
    TenantJournalRecord, TokenRow,
};

const FIXTURE_TENANT: &str = "tenant.one";

/// Every operation identifier the suites in this module commit. [`observe_authority`] reads
/// each by identifier through the store contract, and separately carries every stored receipt
/// of every operator with every field through the adapter's [`ReceiptWitness::operation_rows`],
/// so a receipt outside this list is compared value for value too.
const OBSERVED_OPERATION_IDS: &[&str] = &[
    "authority.conflict.1",
    "authority.conflict.2",
    "authority.replay.1",
    "probe.op.1",
    "probe.op.2",
    "probe.op.3",
    "probe.op.4",
    "probe.op.5",
    "probe.left.op",
    "probe.left.op.2",
    "probe.right.op",
    "receipt.op.1",
    "receipt.op.2",
    "receipt.op.3",
    "receipt.op.3b",
    "receipt.other.op",
];

/// Everything one operator's commits can change, plus the journal: the fixture tenant's stream
/// and the whole journal's totals.
#[derive(Debug, PartialEq)]
pub struct AuthorityObservation {
    pub head: Option<StoredServiceSnapshot>,
    pub entities: Vec<EntityRow>,
    pub entity_page_revisions: Vec<Option<SnapshotRevision>>,
    pub tokens: Vec<TokenRow>,
    pub token_page_revisions: Vec<Option<SnapshotRevision>>,
    /// The retained receipts among [`OBSERVED_OPERATION_IDS`], in that order.
    pub operations: Vec<OperationRecord>,
    /// Every stored receipt of every operator with every stored field (the adapter's
    /// [`ReceiptWitness::operation_rows`]): a stray, removed or rewritten receipt is seen
    /// whatever its identifier, operator or revision.
    pub all_operations: Vec<OperationRowForTest>,
    pub probe: AuthorityStartProbe,
    pub records: Vec<StoredContributionRecord>,
    pub history: Vec<BusinessHistoryEvent>,
    /// The fixture tenant's stream and the whole journal's totals.
    pub journal: (Vec<TenantJournalRecord>, JournalTotals),
}

pub async fn observe_authority<S: Store + ReceiptWitness>(
    store: &S,
    principal: &OperatorPrincipal,
) -> Result<AuthorityObservation, String> {
    let head = store.get_service_snapshot(principal).await.ctx("head")?;
    let (entities, entity_page_revisions) =
        all_entities(store, principal, MAX_AUTHORITY_PAGE_ROWS).await?;
    let (tokens, token_page_revisions) =
        all_tokens(store, principal, MAX_AUTHORITY_PAGE_ROWS).await?;
    let mut operations = Vec::new();
    for operation_id in OBSERVED_OPERATION_IDS {
        if let Some(found) = store
            .get_operation_by_id(principal, operation_id)
            .await
            .ctx("operation by id")?
        {
            operations.push(found);
        }
    }
    let probe = store
        .authority_start_probe(principal)
        .await
        .ctx("start probe")?;
    let records = store
        .list_contribution_records(principal)
        .await
        .ctx("ledger")?;
    let mut history = Vec::new();
    let mut query = BusinessHistoryQuery {
        scope: super::support::tenant(FIXTURE_TENANT),
        cursor_position: None,
        upper_revision: None,
        limit: MAX_BUSINESS_HISTORY_PAGE,
        kind: None,
        state: None,
        from_unix_seconds: None,
        to_unix_seconds: None,
        identifier: None,
        retention_before_unix_seconds: 0,
    };
    loop {
        let page = store
            .business_history(principal, &query)
            .await
            .ctx("history page")?;
        history.extend(page.events);
        let Some(cursor) = page.next_cursor_position else {
            break;
        };
        query.cursor_position = Some(cursor);
        query.upper_revision = Some(page.upper_revision);
    }
    let snapshot = store
        .authority_snapshot(
            principal,
            AuthoritySnapshotLimits {
                max_entity_rows: entities.len() as u64,
                max_token_rows: tokens.len() as u64,
            },
        )
        .await
        .ctx("authority snapshot")?;
    ensure_eq!(
        snapshot,
        AuthoritySnapshotRead::Complete(AuthoritySnapshot {
            head: head.clone(),
            entities: entities.clone(),
            tokens: tokens.clone(),
        }),
        "the one-snapshot read agrees with the head and every page"
    );
    Ok(AuthorityObservation {
        head,
        entities,
        entity_page_revisions,
        tokens,
        token_page_revisions,
        operations,
        all_operations: store.operation_rows().await?,
        probe,
        records,
        history,
        journal: journal_witness(store).await?,
    })
}

async fn all_entities<S: Store>(
    store: &S,
    principal: &OperatorPrincipal,
    limit: usize,
) -> Result<(Vec<EntityRow>, Vec<Option<SnapshotRevision>>), String> {
    let (mut rows, mut revisions) = (Vec::new(), Vec::new());
    loop {
        let after = rows.last().map(EntityRow::key);
        let page = store
            .authority_entities_page(principal, after.as_ref(), limit)
            .await
            .ctx("entity page")?;
        revisions.push(page.revision);
        let short = page.rows.len() < limit;
        rows.extend(page.rows);
        if short {
            return Ok((rows, revisions));
        }
    }
}

async fn all_tokens<S: Store>(
    store: &S,
    principal: &OperatorPrincipal,
    limit: usize,
) -> Result<(Vec<TokenRow>, Vec<Option<SnapshotRevision>>), String> {
    let (mut rows, mut revisions) = (Vec::<TokenRow>::new(), Vec::new());
    loop {
        let after = rows.last().map(|row| row.verifier.clone());
        let page = store
            .authority_tokens_page(principal, after.as_deref(), limit)
            .await
            .ctx("token page")?;
        revisions.push(page.revision);
        let short = page.rows.len() < limit;
        rows.extend(page.rows);
        if short {
            return Ok((rows, revisions));
        }
    }
}

fn mac(seed: &[u8]) -> [u8; 32] {
    Sha256::digest(seed).into()
}

pub fn entity(collection: &str, key: &str, revision: u64, value: &[u8]) -> EntityRow {
    EntityRow {
        collection: collection.to_owned(),
        entity_key: key.to_owned(),
        tenant_id: None,
        schema_version: 1,
        written_revision: SnapshotRevision(revision),
        value_bytes: value.to_vec(),
        row_mac: mac(value),
    }
}

fn replace<'a>(row: &'a EntityRow, previous: &EntityRow) -> EntityWrite<'a> {
    EntityWrite::Replace {
        row,
        expected_row_mac: previous.row_mac,
    }
}

fn delete<'a>(key: &'a EntityKey, previous: &EntityRow) -> EntityWrite<'a> {
    EntityWrite::Delete {
        key,
        expected_row_mac: previous.row_mac,
    }
}

fn entity_key(collection: &str, key: &str) -> EntityKey {
    EntityKey {
        collection: collection.to_owned(),
        entity_key: key.to_owned(),
    }
}

pub fn verifier(ordinal: u64) -> String {
    format!("{ordinal:064x}")
}

pub fn token(ordinal: u64, client_id: &str, expires_at: u64, revision: u64) -> TokenRow {
    let value = format!("token-{ordinal}-{client_id}-{expires_at}").into_bytes();
    TokenRow {
        verifier: verifier(ordinal),
        client_id: client_id.to_owned(),
        expires_at_unix_seconds: expires_at,
        issued_revision: SnapshotRevision(revision),
        row_mac: mac(&value),
        value_bytes: value,
    }
}

fn commit<'a>(
    head: &'a SealedServiceSnapshot,
    expected: Option<u64>,
    entities: &'a [EntityWrite<'a>],
    token_inserts: &'a [TokenRow],
) -> AuthorityCommit<'a> {
    AuthorityCommit {
        head,
        expected: expected.map(SnapshotRevision),
        entities,
        token_inserts,
        token_deletes: &[],
        operation: None,
    }
}

fn committed(
    outcome: Result<AtomicServiceOperationOutcome, StoreError>,
    revision: u64,
    what: &str,
) -> Outcome {
    match outcome {
        Ok(AtomicServiceOperationOutcome::Committed { revision: found }) if found.0 == revision => {
            Ok(())
        }
        other => Err(format!(
            "{what}: expected Committed at {revision}, got {other:?}"
        )),
    }
}

fn refused_record(outcome: &Result<AtomicServiceOperationOutcome, StoreError>) -> bool {
    matches!(outcome, Err(StoreError::RecordRefused { .. }))
}

fn history_for(event_id: &str) -> BusinessHistoryWrite {
    BusinessHistoryWrite {
        events: vec![history_event(
            event_id,
            workload("client.one", "application.one", FIXTURE_TENANT),
            200,
            BusinessEventKind::ClaimSubmitted,
        )],
        retention_before_unix_seconds: 0,
        registration_archive: None,
    }
}

fn claim(key: &str) -> ContributionRecordWrite {
    record(
        ContributionRecordKind::Claim,
        &format!("tenant\u{1f}application\u{1f}{key}"),
        "tenant\u{1f}application\u{1f}subject",
        format!("{key}-bytes").as_bytes(),
    )
}

/// `Insert` creates, `Replace` and `Delete` find exactly one row, and every written row carries
/// the commit's revision. Any miss refuses the whole commit with `RecordRefused`: no other write
/// of the batch, no head and no revision lands, and the next valid commit takes the revision
/// the refused one would have.
pub async fn check_authority_entity_writes_are_exact_or_refuse_whole<S: Store + ReceiptWitness>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-authority-exact")?;
    const PERSON: &str = "identity/person";
    let (a1, b1) = (entity(PERSON, "a", 1, b"a1"), entity(PERSON, "b", 1, b"b1"));
    let journal = journal_witness(store).await?;
    committed(
        store
            .commit_authority(
                &principal,
                commit(
                    &sealed(b"head-1"),
                    None,
                    &[EntityWrite::Insert(&a1), EntityWrite::Insert(&b1)],
                    &[],
                ),
            )
            .await,
        1,
        "genesis",
    )?;
    let first = observe_authority(store, &principal).await?;
    ensure_eq!(first.entities, vec![a1.clone(), b1.clone()], "genesis rows");
    ensure_eq!(
        first.entity_page_revisions,
        vec![Some(SnapshotRevision(1))],
        "page revision"
    );
    ensure_eq!(
        first.head.as_ref().map(|head| head.snapshot.clone()),
        Some(sealed(b"head-1")),
        "the head row holds the commit's head"
    );
    ensure_eq!(first.journal, journal, "commit_authority journals nothing");

    let (a2, c2) = (entity(PERSON, "a", 2, b"a2"), entity(PERSON, "c", 2, b"c2"));
    let delete_b = entity_key(PERSON, "b");
    committed(
        store
            .commit_authority(
                &principal,
                commit(
                    &sealed(b"head-2"),
                    Some(1),
                    &[
                        replace(&a2, &a1),
                        delete(&delete_b, &b1),
                        EntityWrite::Insert(&c2),
                    ],
                    &[],
                ),
            )
            .await,
        2,
        "replace, delete and insert",
    )?;
    let before = observe_authority(store, &principal).await?;
    ensure_eq!(before.entities, vec![a2.clone(), c2.clone()], "rows at 2");
    ensure_eq!(before.journal, journal, "commit_authority journals nothing");

    let (a3, b3, d3) = (
        entity(PERSON, "a", 3, b"a3"),
        entity(PERSON, "b", 3, b"b3"),
        entity(PERSON, "d", 3, b"d3"),
    );
    let d_stale = entity(PERSON, "d", 2, b"d-stale");
    let d_future = entity(PERSON, "d", 4, b"d-future");
    let (delete_a, delete_c) = (entity_key(PERSON, "a"), entity_key(PERSON, "c"));
    let forged = entity(PERSON, "forged", 2, b"not-the-stored-value");
    let cases: Vec<(&str, Vec<EntityWrite<'_>>)> = vec![
        (
            "insert of an existing key",
            vec![EntityWrite::Insert(&d3), EntityWrite::Insert(&a3)],
        ),
        (
            "replace of a missing key",
            vec![replace(&a3, &a2), replace(&b3, &b1)],
        ),
        (
            "delete of a missing key",
            vec![delete(&delete_c, &c2), delete(&delete_b, &b1)],
        ),
        (
            "replace expecting a superseded row MAC",
            vec![EntityWrite::Insert(&d3), replace(&a3, &a1)],
        ),
        (
            "replace expecting another row's MAC",
            vec![delete(&delete_c, &c2), replace(&a3, &forged)],
        ),
        (
            "delete expecting a wrong row MAC",
            vec![replace(&a3, &a2), delete(&delete_c, &forged)],
        ),
        (
            "a row written at an older revision",
            vec![EntityWrite::Insert(&d3), EntityWrite::Insert(&d_stale)],
        ),
        (
            "a row written at a future revision",
            vec![EntityWrite::Insert(&d_future)],
        ),
        (
            "two writes of one key",
            vec![delete(&delete_a, &a2), EntityWrite::Insert(&a3)],
        ),
    ];
    for (name, writes) in &cases {
        let outcome = store
            .commit_authority(
                &principal,
                commit(&sealed(b"head-refused"), Some(2), writes, &[]),
            )
            .await;
        ensure!(refused_record(&outcome), "{name}: {outcome:?}");
        ensure_eq!(
            observe_authority(store, &principal).await?,
            before,
            "{name} writes nothing"
        );
    }
    committed(
        store
            .commit_authority(
                &principal,
                commit(
                    &sealed(b"head-3"),
                    Some(2),
                    &[EntityWrite::Insert(&d3)],
                    &[],
                ),
            )
            .await,
        3,
        "the refusals consumed no revision",
    )?;
    ensure_eq!(
        observe_authority(store, &principal).await?.entities,
        vec![a2, c2, d3],
        "rows at 3"
    );
    Ok(())
}

/// A stale, absent or present-when-`None` head expectation, and a stale ledger count, each
/// refuse with `RevisionConflict` and write no head, entity row, token insert or delete,
/// operation, ledger row or history. A successful commit carries its operation, ledger rows,
/// projection and history in the same effect and journals nothing.
pub async fn check_authority_conflict_writes_no_rows_tokens_or_operation<
    S: Store + ReceiptWitness,
>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-authority-conflict")?;
    let a1 = entity("client/registration", "a", 1, b"a1");
    let t1 = token(1, "client.one", 500, 1);
    committed(
        store
            .commit_authority(
                &principal,
                commit(
                    &sealed(b"head-1"),
                    None,
                    &[EntityWrite::Insert(&a1)],
                    std::slice::from_ref(&t1),
                ),
            )
            .await,
        1,
        "genesis",
    )?;
    let journal = journal_witness(store).await?;
    let first = operation("authority-conflict-1", "authority.conflict.1", 'a', 100);
    let records = [claim("claim-1")];
    let history = history_for("authority-conflict-event-1");
    let b2 = entity("client/registration", "b", 2, b"b2");
    let t2 = token(2, "client.one", 600, 2);
    committed(
        store
            .commit_authority(
                &principal,
                AuthorityCommit {
                    operation: Some(OperationCommit {
                        operation: &first,
                        prune_before_unix_seconds: 0,
                        records: &records,
                        expected_record_count: 0,
                        history: &history,
                    }),
                    ..commit(
                        &sealed(b"head-2"),
                        Some(1),
                        &[EntityWrite::Insert(&b2)],
                        std::slice::from_ref(&t2),
                    )
                },
            )
            .await,
        2,
        "commit with an operation",
    )?;
    let before = observe_authority(store, &principal).await?;
    ensure_eq!(
        before.operations,
        vec![first.clone()],
        "the receipt rides with the commit"
    );
    ensure_eq!(
        before.records.len(),
        1,
        "the ledger row rides with the commit"
    );
    ensure_eq!(
        before
            .history
            .iter()
            .map(|event| event.service_revision)
            .collect::<Vec<_>>(),
        vec![2],
        "history carries the committed revision"
    );
    ensure_eq!(before.journal, journal, "commit_authority journals nothing");
    let projection = store
        .contribution_projection(
            &principal,
            &projection_query("tenant\u{1f}application\u{1f}subject"),
        )
        .await
        .ctx("projection")?;
    ensure_eq!(
        projection
            .records
            .iter()
            .map(|row| row.record_key.clone())
            .collect::<Vec<_>>(),
        vec![records[0].record_key.clone()],
        "the projection update rides with the commit"
    );

    let second = operation("authority-conflict-2", "authority.conflict.2", 'b', 100);
    let more = [claim("claim-2")];
    let history2 = history_for("authority-conflict-event-2");
    let c = entity("client/registration", "c", 2, b"c2");
    let a_replaced = entity("client/registration", "a", 2, b"a2");
    let t3 = token(3, "client.one", 700, 2);
    let stale_writes = [EntityWrite::Insert(&c), replace(&a_replaced, &a1)];
    let operation_two = |expected_record_count| OperationCommit {
        operation: &second,
        prune_before_unix_seconds: 0,
        records: &more,
        expected_record_count,
        history: &history2,
    };
    let refused_head = sealed(b"head-refused");
    let delete_t1 = [t1.verifier.clone()];
    let full = |expected: Option<u64>, expected_record_count| AuthorityCommit {
        token_deletes: &delete_t1,
        operation: Some(operation_two(expected_record_count)),
        ..commit(
            &refused_head,
            expected,
            &stale_writes,
            std::slice::from_ref(&t3),
        )
    };
    for (name, candidate, conflict) in [
        (
            "stale expectation",
            full(Some(1), 1),
            StoreError::RevisionConflict {
                expected: Some(1),
                found: Some(2),
            },
        ),
        (
            "fresh writer against a present head",
            full(None, 1),
            StoreError::RevisionConflict {
                expected: None,
                found: Some(2),
            },
        ),
        (
            "stale ledger count",
            AuthorityCommit {
                operation: Some(operation_two(0)),
                ..full(Some(2), 0)
            },
            StoreError::RevisionConflict {
                expected: Some(0),
                found: Some(1),
            },
        ),
    ] {
        ensure_eq!(
            store.commit_authority(&principal, candidate).await,
            Err(conflict),
            "{name}"
        );
        ensure_eq!(
            observe_authority(store, &principal).await?,
            before,
            "{name} writes nothing"
        );
        ensure!(
            store
                .get_operation(&principal, &second.key)
                .await
                .ctx("refused receipt")?
                .is_none(),
            "{name} binds no operation"
        );
    }

    let other = operator("operator-authority-conflict-absent")?;
    ensure_eq!(
        store.commit_authority(&other, full(Some(4), 0)).await,
        Err(StoreError::RevisionConflict {
            expected: Some(4),
            found: None,
        }),
        "a stale writer may not invent the head"
    );
    let absent = observe_authority(store, &other).await?;
    ensure!(
        absent.head.is_none()
            && absent.entities.is_empty()
            && absent.tokens.is_empty()
            && absent.operations.is_empty()
            && absent.probe == AuthorityStartProbe::default()
            && absent.records.is_empty()
            && absent.history.is_empty(),
        "nothing was invented for the absent operator: {absent:?}"
    );
    ensure_eq!(
        absent.entity_page_revisions,
        vec![None],
        "an absent head reads as no revision"
    );
    ensure_eq!(absent.journal, journal, "nothing journalled");
    Ok(())
}

/// An exact retained operation replays `Existing` with the current revision before the fence,
/// whatever head, entity writes, token inserts and deletes and history the retry carries, and writes
/// none of them. A different meaning under the key is an idempotency conflict, also writing
/// nothing.
pub async fn check_authority_replay_writes_no_entity_rows<S: Store + ReceiptWitness>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-authority-replay")?;
    const GRANT: &str = "grants/grant";
    let a1 = entity(GRANT, "a", 1, b"a1");
    committed(
        store
            .commit_authority(
                &principal,
                commit(&sealed(b"head-1"), None, &[EntityWrite::Insert(&a1)], &[]),
            )
            .await,
        1,
        "genesis",
    )?;
    let first = operation("authority-replay-1", "authority.replay.1", 'a', 100);
    let records = [claim("replay-claim")];
    let history = history_for("authority-replay-event");
    let b2 = entity(GRANT, "b", 2, b"b2");
    let t1 = token(1, "client.one", 900, 2);
    let original = OperationCommit {
        operation: &first,
        prune_before_unix_seconds: 0,
        records: &records,
        expected_record_count: 0,
        history: &history,
    };
    committed(
        store
            .commit_authority(
                &principal,
                AuthorityCommit {
                    operation: Some(original),
                    ..commit(
                        &sealed(b"head-2"),
                        Some(1),
                        &[EntityWrite::Insert(&b2)],
                        std::slice::from_ref(&t1),
                    )
                },
            )
            .await,
        2,
        "operation commit",
    )?;
    let a3 = entity(GRANT, "a", 3, b"a3");
    committed(
        store
            .commit_authority(
                &principal,
                commit(&sealed(b"head-3"), Some(2), &[replace(&a3, &a1)], &[]),
            )
            .await,
        3,
        "a later commit without an operation",
    )?;
    let before = observe_authority(store, &principal).await?;

    let z = entity(GRANT, "z", 2, b"z2");
    let b_replaced = entity(GRANT, "b", 2, b"b-replaced");
    let delete_a = entity_key(GRANT, "a");
    let retry_writes = [
        EntityWrite::Insert(&z),
        replace(&b_replaced, &b2),
        delete(&delete_a, &a3),
    ];
    let t9 = token(9, "client.one", 950, 2);
    let delete_t1 = [t1.verifier.clone()];
    let other_records = [claim("replay-other")];
    for (name, expected, records) in [
        ("stale replay", Some(1), &records[..]),
        ("fresh-expectation replay", None, &records[..]),
        (
            "replay carrying other ledger rows",
            Some(3),
            &other_records[..],
        ),
    ] {
        let replay = store
            .commit_authority(
                &principal,
                AuthorityCommit {
                    token_deletes: &delete_t1,
                    operation: Some(OperationCommit {
                        records,
                        expected_record_count: 7,
                        ..original
                    }),
                    ..commit(
                        &sealed(b"head-replayed"),
                        expected,
                        &retry_writes,
                        std::slice::from_ref(&t9),
                    )
                },
            )
            .await
            .ctx(name)?;
        ensure!(
            matches!(&replay, AtomicServiceOperationOutcome::Existing { revision: SnapshotRevision(3), operation } if **operation == first),
            "{name} is Existing at the current revision: {replay:?}"
        );
        ensure_eq!(
            observe_authority(store, &principal).await?,
            before,
            "{name} writes nothing"
        );
    }
    let mut conflict = first.clone();
    conflict.semantic_fingerprint_sha256 = super::support::digest('c');
    let refused = store
        .commit_authority(
            &principal,
            AuthorityCommit {
                operation: Some(OperationCommit {
                    operation: &conflict,
                    ..original
                }),
                ..commit(&sealed(b"head-conflict"), Some(3), &retry_writes, &[])
            },
        )
        .await;
    ensure!(
        matches!(refused, Err(StoreError::IdempotencyConflict { .. })),
        "different meaning under one key: {refused:?}"
    );
    ensure_eq!(
        observe_authority(store, &principal).await?,
        before,
        "the conflict writes nothing"
    );
    Ok(())
}

/// Entity pages are keyset-ordered by `(collection, entity_key)` in byte order (not locale
/// order), token pages by verifier; every page reports the head revision; no row was written
/// after it; page sizes outside 1..=`MAX_AUTHORITY_PAGE_ROWS` and malformed cursors refuse.
pub async fn check_authority_pages_are_ordered_bounded_and_report_one_revision<
    S: Store + ReceiptWitness,
>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-authority-pages")?;
    ensure_eq!(
        store
            .authority_entities_page(&principal, None, 10)
            .await
            .ctx("empty entity page")?,
        crate::AuthorityEntityPage::default(),
        "an operator without a head has no rows and no revision"
    );
    ensure_eq!(
        store
            .authority_tokens_page(&principal, None, 10)
            .await
            .ctx("empty token page")?,
        crate::AuthorityTokenPage::default(),
        "an operator without a head has no tokens and no revision"
    );
    let keys = [
        ("identity/person", "a"),
        ("identity/person", "B"),
        ("identity/person", "Z"),
        ("identity/person", "a b"),
        ("identity/person", "a-b"),
        ("identity/person", "a/b"),
        ("identity/person", "a\u{1f}b"),
        ("identity/person", "aa"),
        ("identity/person", "\u{e9}"),
        ("identity/person", "z"),
        ("identity/person", "10"),
        ("identity/person", "9"),
        ("identity/person", "~"),
        ("identity/person-x", "a"),
        ("identity/personZ", "a"),
        ("identity/membership", "m"),
        ("Tenancy/tenant", "t"),
        ("tenancy/tenant", "t"),
    ];
    let first_rows = keys
        .iter()
        .step_by(2)
        .map(|(collection, key)| {
            entity(collection, key, 1, format!("{collection}|{key}").as_bytes())
        })
        .collect::<Vec<_>>();
    let second_rows = keys
        .iter()
        .skip(1)
        .step_by(2)
        .map(|(collection, key)| {
            entity(collection, key, 2, format!("{collection}|{key}").as_bytes())
        })
        .collect::<Vec<_>>();
    let tokens_first = [token(40, "client.a", 10, 1), token(3, "client.a", 10, 1)];
    let tokens_second = [
        token(0xff, "client.b", 10, 2),
        token(17, "client.b", 10, 2),
        token(0x1000, "client.b", 10, 2),
    ];
    let writes = first_rows
        .iter()
        .rev()
        .map(EntityWrite::Insert)
        .collect::<Vec<_>>();
    committed(
        store
            .commit_authority(
                &principal,
                commit(&sealed(b"head-1"), None, &writes, &tokens_first),
            )
            .await,
        1,
        "first half",
    )?;
    let writes = second_rows
        .iter()
        .rev()
        .map(EntityWrite::Insert)
        .collect::<Vec<_>>();
    committed(
        store
            .commit_authority(
                &principal,
                commit(&sealed(b"head-2"), Some(1), &writes, &tokens_second),
            )
            .await,
        2,
        "second half",
    )?;
    let mut expected = first_rows
        .iter()
        .chain(&second_rows)
        .cloned()
        .collect::<Vec<_>>();
    expected.sort_by(|left, right| {
        (left.collection.as_bytes(), left.entity_key.as_bytes())
            .cmp(&(right.collection.as_bytes(), right.entity_key.as_bytes()))
    });
    let (rows, revisions) = all_entities(store, &principal, 3).await?;
    ensure_eq!(rows, expected, "keyset pages in byte order");
    ensure_eq!(revisions.len(), expected.len() / 3 + 1, "pages of three");
    ensure!(
        revisions
            .iter()
            .all(|revision| *revision == Some(SnapshotRevision(2))),
        "every page reports the head revision: {revisions:?}"
    );
    ensure!(
        rows.iter()
            .all(|row| row.written_revision <= SnapshotRevision(2)),
        "no row was written after the reported revision"
    );
    let gap = entity_key("identity/person", "a.");
    let after_gap = store
        .authority_entities_page(&principal, Some(&gap), 2)
        .await
        .ctx("page after an absent key")?;
    ensure_eq!(
        after_gap.rows,
        expected
            .iter()
            .filter(|row| (row.collection.as_str(), row.entity_key.as_str())
                > ("identity/person", "a."))
            .take(2)
            .cloned()
            .collect::<Vec<_>>(),
        "a cursor between keys resumes at the next greater key"
    );
    let last = expected.last().ctx("rows")?.key();
    ensure_eq!(
        store
            .authority_entities_page(&principal, Some(&last), 5)
            .await
            .ctx("page after the last key")?,
        crate::AuthorityEntityPage {
            rows: Vec::new(),
            revision: Some(SnapshotRevision(2)),
        },
        "past the last key: empty, still reporting the revision"
    );
    ensure_eq!(
        store
            .authority_entities_page(&principal, None, MAX_AUTHORITY_PAGE_ROWS)
            .await
            .ctx("maximum page")?
            .rows,
        expected,
        "the maximum page size is served"
    );
    for (name, limit) in [
        ("zero", 0),
        ("over the maximum", MAX_AUTHORITY_PAGE_ROWS + 1),
    ] {
        let entities = store.authority_entities_page(&principal, None, limit).await;
        ensure!(
            matches!(entities, Err(StoreError::RecordRefused { .. })),
            "entity page size {name}: {entities:?}"
        );
        let tokens = store.authority_tokens_page(&principal, None, limit).await;
        ensure!(
            matches!(tokens, Err(StoreError::RecordRefused { .. })),
            "token page size {name}: {tokens:?}"
        );
    }
    let malformed = entity_key("", "a");
    let page = store
        .authority_entities_page(&principal, Some(&malformed), 5)
        .await;
    ensure!(
        matches!(page, Err(StoreError::RecordRefused { .. })),
        "a malformed entity cursor: {page:?}"
    );
    let page = store
        .authority_tokens_page(&principal, Some("NOT-HEX"), 5)
        .await;
    ensure!(
        matches!(page, Err(StoreError::RecordRefused { .. })),
        "a malformed token cursor: {page:?}"
    );

    let mut expected_tokens = tokens_first
        .iter()
        .chain(&tokens_second)
        .cloned()
        .collect::<Vec<_>>();
    expected_tokens.sort_by(|left, right| left.verifier.cmp(&right.verifier));
    let (tokens, revisions) = all_tokens(store, &principal, 2).await?;
    ensure_eq!(tokens, expected_tokens, "token pages in verifier order");
    ensure!(
        revisions
            .iter()
            .all(|revision| *revision == Some(SnapshotRevision(2))),
        "every token page reports the head revision: {revisions:?}"
    );
    Ok(())
}

/// Token rows round-trip in verifier order. Deletes are exact: each named verifier removes
/// exactly its stored row, before the commit's inserts; a delete of an absent verifier, an
/// insert of a stored verifier or an insert at another revision refuses the whole commit, the
/// other deletes and inserts included. A batch at the count bound deletes every row it names.
pub async fn check_authority_tokens_insert_delete_and_page<S: Store + ReceiptWitness>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-authority-tokens")?;
    let initial = [
        token(3, "client.one", 100, 1),
        token(1, "client.one", 50, 1),
        token(4, "client.two", 200, 1),
        token(2, "client.two", 50, 1),
    ];
    committed(
        store
            .commit_authority(&principal, commit(&sealed(b"head-1"), None, &[], &initial))
            .await,
        1,
        "genesis tokens",
    )?;
    let mut sorted = initial.to_vec();
    sorted.sort_by(|left, right| left.verifier.cmp(&right.verifier));
    ensure_eq!(
        observe_authority(store, &principal).await?.tokens,
        sorted,
        "tokens round trip in verifier order"
    );
    let late = token(5, "client.one", 40, 2);
    let first_deletes = [verifier(1), verifier(3)];
    committed(
        store
            .commit_authority(
                &principal,
                AuthorityCommit {
                    token_deletes: &first_deletes,
                    ..commit(
                        &sealed(b"head-2"),
                        Some(1),
                        &[],
                        std::slice::from_ref(&late),
                    )
                },
            )
            .await,
        2,
        "exact deletes",
    )?;
    let before = observe_authority(store, &principal).await?;
    ensure_eq!(
        before.tokens,
        vec![initial[3].clone(), initial[2].clone(), late.clone()],
        "the named verifiers are deleted whatever their expiry; an earlier-expiring token that \
         was not named survives"
    );
    let duplicate = TokenRow {
        value_bytes: b"other".to_vec(),
        ..token(4, "client.two", 300, 3)
    };
    let wrong_revision = token(6, "client.one", 300, 2);
    let absent_delete = [verifier(2), verifier(1)];
    let present_delete = [verifier(2)];
    for (name, inserts, deletes) in [
        (
            "a stored verifier",
            vec![token(7, "client.one", 300, 3), duplicate],
            &present_delete[..],
        ),
        (
            "a token issued at another revision",
            vec![wrong_revision],
            &present_delete[..],
        ),
        (
            "a delete of a verifier no longer stored",
            vec![token(8, "client.one", 300, 3)],
            &absent_delete[..],
        ),
    ] {
        let outcome = store
            .commit_authority(
                &principal,
                AuthorityCommit {
                    token_deletes: deletes,
                    ..commit(&sealed(b"head-refused"), Some(2), &[], &inserts)
                },
            )
            .await;
        ensure!(refused_record(&outcome), "{name}: {outcome:?}");
        ensure_eq!(
            observe_authority(store, &principal).await?,
            before,
            "{name} writes nothing, the other deletes included"
        );
    }

    let bulk_count = MAX_ENTITY_WRITES_PER_COMMIT as u64 - 3;
    let bulk = (0..bulk_count)
        .map(|index| token((index * 7_919) % 100_003 + 1_000, "client.bulk", 1_000, 3))
        .collect::<Vec<_>>();
    committed(
        store
            .commit_authority(&principal, commit(&sealed(b"head-3"), Some(2), &[], &bulk))
            .await,
        3,
        "bulk insert",
    )?;
    let every = observe_authority(store, &principal)
        .await?
        .tokens
        .iter()
        .map(|row| row.verifier.clone())
        .collect::<Vec<_>>();
    ensure_eq!(
        every.len(),
        MAX_ENTITY_WRITES_PER_COMMIT,
        "bulk tokens and survivors"
    );
    let delete_head = sealed(b"head-delete");
    committed(
        store
            .commit_authority(
                &principal,
                AuthorityCommit {
                    token_deletes: &every,
                    ..commit(&delete_head, Some(3), &[], &[])
                },
            )
            .await,
        4,
        "a delete batch at the count bound",
    )?;
    ensure!(
        observe_authority(store, &principal)
            .await?
            .tokens
            .is_empty(),
        "one commit deletes every named row"
    );
    Ok(())
}

/// Two operators may hold the same entity key and token verifier. Writes, misses, token deletes and
/// revisions of one never touch, block or satisfy the other.
pub async fn check_authority_rows_are_operator_partitioned<S: Store + ReceiptWitness>(
    store: &S,
) -> Outcome {
    let (left, right) = (
        operator("operator-authority-left")?,
        operator("operator-authority-right")?,
    );
    const COLLECTION: &str = "tenancy/application";
    let left_x = entity(COLLECTION, "x", 1, b"left-x");
    let left_token = token(1, "client.left", 10, 1);
    committed(
        store
            .commit_authority(
                &left,
                commit(
                    &sealed(b"left-1"),
                    None,
                    &[EntityWrite::Insert(&left_x)],
                    std::slice::from_ref(&left_token),
                ),
            )
            .await,
        1,
        "left genesis",
    )?;
    let (right_x, right_y): (EntityRow, EntityRow) = (
        entity(COLLECTION, "x", 1, b"right-x"),
        entity(COLLECTION, "y", 1, b"right-y"),
    );
    let right_tokens = [
        token(1, "client.right", 10, 1),
        token(2, "client.right", 20, 1),
    ];
    committed(
        store
            .commit_authority(
                &right,
                commit(
                    &sealed(b"right-1"),
                    None,
                    &[EntityWrite::Insert(&right_x), EntityWrite::Insert(&right_y)],
                    &right_tokens,
                ),
            )
            .await,
        1,
        "the same key and verifier under another operator",
    )?;
    let right_before = observe_authority(store, &right).await?;
    ensure_eq!(
        right_before.entities,
        vec![right_x.clone(), right_y.clone()],
        "right rows"
    );
    ensure_eq!(right_before.tokens, right_tokens.to_vec(), "right tokens");
    let left_now = observe_authority(store, &left).await?;
    ensure_eq!(left_now.entities, vec![left_x.clone()], "left rows");
    ensure_eq!(left_now.tokens, vec![left_token.clone()], "left tokens");

    let left_x2 = entity(COLLECTION, "x", 2, b"left-x2");
    let delete_left_token = [left_token.verifier.clone()];
    committed(
        store
            .commit_authority(
                &left,
                AuthorityCommit {
                    token_deletes: &delete_left_token,
                    ..commit(
                        &sealed(b"left-2"),
                        Some(1),
                        &[replace(&left_x2, &left_x)],
                        &[],
                    )
                },
            )
            .await,
        2,
        "left replace and token delete",
    )?;
    let delete_y = entity_key(COLLECTION, "y");
    let left_before = observe_authority(store, &left).await?;
    let outcome = store
        .commit_authority(
            &left,
            commit(
                &sealed(b"left-refused"),
                Some(2),
                &[delete(&delete_y, &right_y)],
                &[],
            ),
        )
        .await;
    ensure!(
        refused_record(&outcome),
        "another operator's row does not satisfy a delete: {outcome:?}"
    );
    ensure_eq!(
        observe_authority(store, &left).await?,
        left_before,
        "left unchanged"
    );
    let left_y = entity(COLLECTION, "y", 3, b"left-y");
    let left_token_two = token(2, "client.left", 30, 3);
    committed(
        store
            .commit_authority(
                &left,
                commit(
                    &sealed(b"left-3"),
                    Some(2),
                    &[EntityWrite::Insert(&left_y)],
                    std::slice::from_ref(&left_token_two),
                ),
            )
            .await,
        3,
        "another operator's key and verifier do not block an insert",
    )?;
    let left_after = observe_authority(store, &left).await?;
    ensure_eq!(left_after.entities, vec![left_x2, left_y], "left rows at 3");
    ensure_eq!(left_after.tokens, vec![left_token_two], "left tokens at 3");
    ensure!(
        left_after
            .entity_page_revisions
            .iter()
            .all(|revision| *revision == Some(SnapshotRevision(3))),
        "left pages report left's revision"
    );
    let right_after = observe_authority(store, &right).await?;
    ensure_eq!(
        (
            &right_after.head,
            &right_after.entities,
            &right_after.entity_page_revisions,
            &right_after.tokens,
            &right_after.token_page_revisions,
        ),
        (
            &right_before.head,
            &right_before.entities,
            &right_before.entity_page_revisions,
            &right_before.tokens,
            &right_before.token_page_revisions,
        ),
        "left's commits leave right's head, rows, tokens and revision alone"
    );
    Ok(())
}

/// Over-bound and malformed commits refuse with `RecordRefused` before any write: count,
/// total value bytes, per-field sizes, NUL, shapes, revisions and token deletes. Commits exactly at
/// each bound are accepted.
pub async fn check_authority_commit_bounds_are_refused<S: Store + ReceiptWitness>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-authority-bounds")?;
    const COLLECTION: &str = "identity/binding";
    let seed = entity(COLLECTION, "seed", 1, b"seed");
    committed(
        store
            .commit_authority(
                &principal,
                commit(&sealed(b"head-1"), None, &[EntityWrite::Insert(&seed)], &[]),
            )
            .await,
        1,
        "genesis",
    )?;
    let before = observe_authority(store, &principal).await?;
    let small = |index: usize| entity(COLLECTION, &format!("k{index:05}"), 2, b"v");
    let over_count = (0..=MAX_ENTITY_WRITES_PER_COMMIT)
        .map(small)
        .collect::<Vec<_>>();
    let at_count = (0..MAX_ENTITY_WRITES_PER_COMMIT - 1)
        .map(small)
        .collect::<Vec<_>>();
    let mebibyte = |index: usize| {
        entity(
            "identity/large",
            &format!("m{index:02}"),
            2,
            &vec![index as u8 + 1; MAX_ENTITY_VALUE_BYTES],
        )
    };
    let over_bytes = (0..=MAX_AUTHORITY_COMMIT_VALUE_BYTES / MAX_ENTITY_VALUE_BYTES)
        .map(mebibyte)
        .collect::<Vec<_>>();
    let at_bytes = (0..MAX_AUTHORITY_COMMIT_VALUE_BYTES / MAX_ENTITY_VALUE_BYTES)
        .map(mebibyte)
        .collect::<Vec<_>>();
    let one_token = [token(1, "client.one", 10, 2)];
    let with = |mutate: &dyn Fn(&mut EntityRow)| {
        let mut row = entity(COLLECTION, "shape", 2, b"shape");
        mutate(&mut row);
        row
    };
    let shape_rows = [
        (
            "value over its maximum",
            with(&|row| row.value_bytes = vec![1; MAX_ENTITY_VALUE_BYTES + 1]),
        ),
        ("empty value", with(&|row| row.value_bytes.clear())),
        ("empty key", with(&|row| row.entity_key.clear())),
        (
            "key over its maximum",
            with(&|row| row.entity_key = "k".repeat(MAX_ENTITY_KEY_BYTES + 1)),
        ),
        (
            "key with NUL",
            with(&|row| row.entity_key = "k\0".to_owned()),
        ),
        ("empty collection", with(&|row| row.collection.clear())),
        (
            "collection over its maximum",
            with(&|row| row.collection = "c".repeat(MAX_AUTHORITY_COLLECTION_BYTES + 1)),
        ),
        (
            "collection with NUL",
            with(&|row| row.collection = "c\0".to_owned()),
        ),
        (
            "empty tenant",
            with(&|row| row.tenant_id = Some(String::new())),
        ),
        (
            "tenant over its maximum",
            with(&|row| row.tenant_id = Some("t".repeat(MAX_AUTHORITY_IDENTIFIER_BYTES + 1))),
        ),
        ("schema version zero", with(&|row| row.schema_version = 0)),
        (
            "schema version over SMALLINT",
            with(&|row| row.schema_version = MAX_ENTITY_SCHEMA_VERSION + 1),
        ),
        (
            "written revision zero",
            with(&|row| row.written_revision = SnapshotRevision(0)),
        ),
    ];
    let token_with = |mutate: &dyn Fn(&mut TokenRow)| {
        let mut row = token(2, "client.one", 10, 2);
        mutate(&mut row);
        row
    };
    let shape_tokens = [
        (
            "uppercase verifier",
            token_with(&|row| row.verifier = "A".repeat(64)),
        ),
        (
            "short verifier",
            token_with(&|row| row.verifier = "a".repeat(63)),
        ),
        (
            "non-hex verifier",
            token_with(&|row| row.verifier = "g".repeat(64)),
        ),
        ("empty client", token_with(&|row| row.client_id.clear())),
        (
            "client over its maximum",
            token_with(&|row| row.client_id = "c".repeat(MAX_AUTHORITY_IDENTIFIER_BYTES + 1)),
        ),
        (
            "expiry beyond BIGINT",
            token_with(&|row| row.expires_at_unix_seconds = i64::MAX as u64 + 1),
        ),
        (
            "empty token value",
            token_with(&|row| row.value_bytes.clear()),
        ),
        (
            "token value over its maximum",
            token_with(&|row| row.value_bytes = vec![1; MAX_TOKEN_VALUE_BYTES + 1]),
        ),
        (
            "issued revision zero",
            token_with(&|row| row.issued_revision = SnapshotRevision(0)),
        ),
    ];
    let head = sealed(b"head-refused");
    let empty_head = sealed(b"");
    let over_head = sealed(&vec![b'h'; MAX_AUTHORITY_HEAD_BYTES + 1]);
    let widest_head = sealed(&vec![b'h'; MAX_AUTHORITY_HEAD_BYTES]);
    let malformed_delete = entity_key("", "k");
    let malformed_delete_writes = [delete(&malformed_delete, &seed)];
    let duplicate_tokens = [token(3, "client.one", 10, 2), token(3, "client.two", 20, 2)];
    let malformed_token_delete = ["A".repeat(64)];
    let twice_deleted = [verifier(8), verifier(8)];
    let inserted_and_deleted = [one_token[0].verifier.clone()];
    let over_count_writes = over_count
        .iter()
        .map(EntityWrite::Insert)
        .collect::<Vec<_>>();
    let at_count_writes = at_count.iter().map(EntityWrite::Insert).collect::<Vec<_>>();
    let over_bytes_writes = over_bytes
        .iter()
        .map(EntityWrite::Insert)
        .collect::<Vec<_>>();
    let at_bytes_writes = at_bytes.iter().map(EntityWrite::Insert).collect::<Vec<_>>();
    let shape_writes = shape_rows
        .iter()
        .map(|(name, row)| (*name, [EntityWrite::Insert(row)]))
        .collect::<Vec<_>>();
    let mut cases: Vec<(&str, AuthorityCommit<'_>)> = vec![
        (
            "one write over the count bound",
            commit(&head, Some(1), &over_count_writes, &[]),
        ),
        (
            "entity writes and token inserts over the count bound together",
            commit(
                &head,
                Some(1),
                &over_count_writes[..MAX_ENTITY_WRITES_PER_COMMIT],
                &one_token,
            ),
        ),
        (
            "values over the byte bound",
            commit(&head, Some(1), &over_bytes_writes, &[]),
        ),
        (
            "entity and token values over the byte bound together",
            commit(&head, Some(1), &at_bytes_writes, &one_token),
        ),
        (
            "a malformed delete key",
            commit(&head, Some(1), &malformed_delete_writes, &[]),
        ),
        (
            "two inserts of one verifier",
            commit(&head, Some(1), &[], &duplicate_tokens),
        ),
        ("an empty head", commit(&empty_head, Some(1), &[], &[])),
        (
            "a head over MAX_AUTHORITY_HEAD_BYTES",
            commit(&over_head, Some(1), &[], &[]),
        ),
        (
            "a malformed token delete",
            AuthorityCommit {
                token_deletes: &malformed_token_delete,
                ..commit(&head, Some(1), &[], &[])
            },
        ),
        (
            "two deletes of one verifier",
            AuthorityCommit {
                token_deletes: &twice_deleted,
                ..commit(&head, Some(1), &[], &[])
            },
        ),
        (
            "one verifier inserted and deleted",
            AuthorityCommit {
                token_deletes: &inserted_and_deleted,
                ..commit(&head, Some(1), &[], &one_token)
            },
        ),
        (
            "token deletes over the count bound with entity writes",
            AuthorityCommit {
                token_deletes: &inserted_and_deleted,
                ..commit(
                    &head,
                    Some(1),
                    &over_count_writes[..MAX_ENTITY_WRITES_PER_COMMIT],
                    &[],
                )
            },
        ),
    ];
    for (name, writes) in &shape_writes {
        cases.push((name, commit(&head, Some(1), writes, &[])));
    }
    for (name, row) in &shape_tokens {
        cases.push((name, commit(&head, Some(1), &[], std::slice::from_ref(row))));
    }
    for (name, candidate) in cases {
        let outcome = store.commit_authority(&principal, candidate).await;
        ensure!(refused_record(&outcome), "{name}: {outcome:?}");
        ensure_eq!(
            observe_authority(store, &principal).await?,
            before,
            "{name} writes nothing"
        );
    }

    committed(
        store
            .commit_authority(
                &principal,
                commit(&sealed(b"head-2"), Some(1), &at_count_writes, &one_token),
            )
            .await,
        2,
        "exactly MAX_ENTITY_WRITES_PER_COMMIT writes",
    )?;
    let at_bytes_writes = at_bytes
        .iter()
        .map(|row| EntityRow {
            written_revision: SnapshotRevision(3),
            ..row.clone()
        })
        .collect::<Vec<_>>();
    let at_bytes_writes = at_bytes_writes
        .iter()
        .map(EntityWrite::Insert)
        .collect::<Vec<_>>();
    committed(
        store
            .commit_authority(
                &principal,
                commit(&sealed(b"head-3"), Some(2), &at_bytes_writes, &[]),
            )
            .await,
        3,
        "exactly MAX_AUTHORITY_COMMIT_VALUE_BYTES of values",
    )?;
    let widest = EntityRow {
        collection: "c".repeat(MAX_AUTHORITY_COLLECTION_BYTES),
        entity_key: "k".repeat(MAX_ENTITY_KEY_BYTES),
        tenant_id: Some("t".repeat(MAX_AUTHORITY_IDENTIFIER_BYTES)),
        schema_version: MAX_ENTITY_SCHEMA_VERSION,
        ..entity(COLLECTION, "unused", 4, b"widest")
    };
    let widest_token = TokenRow {
        client_id: "c".repeat(MAX_AUTHORITY_IDENTIFIER_BYTES),
        expires_at_unix_seconds: i64::MAX as u64,
        value_bytes: vec![7; MAX_TOKEN_VALUE_BYTES],
        ..token(4, "client.one", 10, 4)
    };
    committed(
        store
            .commit_authority(
                &principal,
                AuthorityCommit {
                    token_deletes: &inserted_and_deleted,
                    ..commit(
                        &widest_head,
                        Some(3),
                        &[EntityWrite::Insert(&widest)],
                        std::slice::from_ref(&widest_token),
                    )
                },
            )
            .await,
        4,
        "every field at its maximum",
    )?;
    let after = observe_authority(store, &principal).await?;
    ensure_eq!(
        after.entities.len(),
        1 + at_count.len() + at_bytes.len() + 1,
        "every accepted row is stored"
    );
    ensure!(
        after.entities.contains(&widest) && after.tokens.contains(&widest_token),
        "the widest row and token round trip"
    );
    ensure_eq!(
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("widest head")?
            .ctx("stored head")?
            .snapshot,
        widest_head,
        "a head of exactly MAX_AUTHORITY_HEAD_BYTES round trips"
    );
    ensure_eq!(
        after.tokens.len(),
        1,
        "the widest token is inserted while the earlier one is deleted"
    );
    Ok(())
}

/// The one-snapshot read returns the head with exactly the rows of its revision, in page order;
/// an absent operator reads as no head and no rows; a ceiling equal to the stored count is
/// complete, one below it reports the exceeded kind without rows, entities judged first.
pub async fn check_authority_snapshot_reads_one_revision_and_stops_early<
    S: Store + ReceiptWitness,
>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-authority-snapshot")?;
    let unlimited = AuthoritySnapshotLimits {
        max_entity_rows: u64::MAX,
        max_token_rows: u64::MAX,
    };
    ensure_eq!(
        store
            .authority_snapshot(&principal, unlimited)
            .await
            .ctx("absent snapshot")?,
        AuthoritySnapshotRead::Complete(AuthoritySnapshot::default()),
        "an operator without a head"
    );
    const COLLECTION: &str = "client/assertion-replay";
    let rows = (0..5)
        .map(|index| {
            entity(
                COLLECTION,
                &format!("r{index}"),
                1,
                format!("v{index}").as_bytes(),
            )
        })
        .collect::<Vec<_>>();
    let tokens = [token(2, "client.one", 10, 1), token(1, "client.one", 10, 1)];
    let writes = rows
        .iter()
        .rev()
        .map(EntityWrite::Insert)
        .collect::<Vec<_>>();
    committed(
        store
            .commit_authority(
                &principal,
                commit(&sealed(b"head-1"), None, &writes, &tokens),
            )
            .await,
        1,
        "genesis",
    )?;
    let replaced = entity(COLLECTION, "r4", 2, b"v4-2");
    let gone = rows[0].key();
    committed(
        store
            .commit_authority(
                &principal,
                commit(
                    &sealed(b"head-2"),
                    Some(1),
                    &[replace(&replaced, &rows[4]), delete(&gone, &rows[0])],
                    &[],
                ),
            )
            .await,
        2,
        "second revision",
    )?;
    let mut sorted_tokens = tokens.to_vec();
    sorted_tokens.sort_by(|left, right| left.verifier.cmp(&right.verifier));
    let expected = AuthoritySnapshot {
        head: store.get_service_snapshot(&principal).await.ctx("head")?,
        entities: vec![
            rows[1].clone(),
            rows[2].clone(),
            rows[3].clone(),
            replaced.clone(),
        ],
        tokens: sorted_tokens,
    };
    ensure_eq!(
        expected.head.as_ref().map(|head| head.revision),
        Some(SnapshotRevision(2)),
        "head revision"
    );
    ensure_eq!(
        store
            .authority_snapshot(&principal, unlimited)
            .await
            .ctx("unlimited snapshot")?,
        AuthoritySnapshotRead::Complete(expected.clone()),
        "head and rows of revision 2"
    );
    let exact = AuthoritySnapshotLimits {
        max_entity_rows: 4,
        max_token_rows: 2,
    };
    ensure_eq!(
        store
            .authority_snapshot(&principal, exact)
            .await
            .ctx("exact snapshot")?,
        AuthoritySnapshotRead::Complete(expected),
        "ceilings equal to the stored counts"
    );
    for (name, limits, outcome) in [
        (
            "one entity row too many",
            AuthoritySnapshotLimits {
                max_entity_rows: 3,
                ..exact
            },
            AuthoritySnapshotRead::EntityRowsExceedLimit,
        ),
        (
            "one token row too many",
            AuthoritySnapshotLimits {
                max_token_rows: 1,
                ..exact
            },
            AuthoritySnapshotRead::TokenRowsExceedLimit,
        ),
        (
            "both exceeded",
            AuthoritySnapshotLimits {
                max_entity_rows: 0,
                max_token_rows: 0,
            },
            AuthoritySnapshotRead::EntityRowsExceedLimit,
        ),
    ] {
        ensure_eq!(
            store
                .authority_snapshot(&principal, limits)
                .await
                .ctx(name)?,
            outcome,
            "{name}"
        );
    }
    Ok(())
}

async fn start_probe<S: Store>(
    store: &S,
    principal: &OperatorPrincipal,
    what: &str,
) -> Result<AuthorityStartProbe, String> {
    store.authority_start_probe(principal).await.ctx(what)
}

/// The expected probe from the highest history revision and the highest receipt revision.
fn probe(max_revision: Option<u64>, operation_revision: Option<u64>) -> AuthorityStartProbe {
    AuthorityStartProbe {
        business_history_max_revision: max_revision.map(SnapshotRevision),
        operation_max_revision: operation_revision.map(SnapshotRevision),
        has_operations: operation_revision.is_some(),
        has_business_history: max_revision.is_some(),
    }
}

fn probe_history(event_ids: &[&str]) -> BusinessHistoryWrite {
    BusinessHistoryWrite {
        events: event_ids
            .iter()
            .map(|event_id| {
                history_event(
                    event_id,
                    workload("client.one", "application.one", FIXTURE_TENANT),
                    200,
                    BusinessEventKind::ClaimSubmitted,
                )
            })
            .collect(),
        retention_before_unix_seconds: 0,
        registration_archive: None,
    }
}

/// An operator the store has never seen probes as no history revision, no receipt and no
/// history row. History stored before genesis (no head) carries revision 0 and is reported,
/// so the pre-genesis start can refuse it.
///
/// No commit can store history without a head (every commit that carries history publishes
/// one), so `append_without_head(operator, events)` is the adapter's own test seam: it stores
/// the rows at revision 0 with no head, no receipt and no journal row, as a tamperer or an
/// earlier build could have left them.
pub async fn check_authority_start_probe_reports_empty_and_pre_genesis_history<S, F, Fut>(
    store: &S,
    append_without_head: F,
) -> Outcome
where
    S: Store + ReceiptWitness,
    F: Fn(OperatorPrincipal, Vec<BusinessHistoryEvent>) -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    let empty = operator("operator-probe-empty")?;
    ensure_eq!(
        start_probe(store, &empty, "empty probe").await?,
        probe(None, None),
        "an empty store reports nothing"
    );
    let early = operator("operator-probe-pre-genesis")?;
    append_without_head(early.clone(), probe_history(&["probe-early-1"]).events).await?;
    ensure!(
        store
            .get_service_snapshot(&early)
            .await
            .ctx("head")?
            .is_none(),
        "the history append created no head"
    );
    ensure_eq!(
        start_probe(store, &early, "pre-genesis probe").await?,
        probe(Some(0), None),
        "history without a head reports revision 0 and a history row"
    );
    ensure_eq!(
        start_probe(store, &empty, "empty probe again").await?,
        probe(None, None),
        "another operator's history is not reported"
    );
    Ok(())
}

/// Receipts alone report `has_operations` with no history; a history row committed at
/// revision r reports r; a receipt-only commit moves the receipt maximum and leaves the history
/// maximum; with several rows over several revisions the report is the highest revision, not
/// the first or a count.
pub async fn check_authority_start_probe_reports_receipts_and_highest_history_revision<
    S: Store + ReceiptWitness,
>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-probe-revisions")?;
    publish_head(store, &principal, &sealed(b"probe-1"), None)
        .await
        .ctx("genesis")?;
    ensure_eq!(
        start_probe(store, &principal, "head only").await?,
        probe(None, None),
        "a head alone reports no receipt and no history"
    );
    let first = operation("probe-op-1", "probe.op.1", 'a', 100);
    commit_operation(
        store,
        &principal,
        write(&sealed(b"probe-2"), 1, &first, 0, &[], 0),
    )
    .await
    .ctx("receipt without history")?;
    ensure_eq!(
        start_probe(store, &principal, "receipts only").await?,
        probe(None, Some(2)),
        "receipts only, the receipt stamped with its commit's revision 2"
    );
    let second = operation("probe-op-2", "probe.op.2", 'b', 101);
    commit_operation_with_history(
        store,
        &principal,
        write(&sealed(b"probe-3"), 2, &second, 0, &[], 0),
        &probe_history(&["probe-r3-a", "probe-r3-b"]),
    )
    .await
    .ctx("history at revision 3")?;
    ensure_eq!(
        start_probe(store, &principal, "history at 3").await?,
        probe(Some(3), Some(3)),
        "history and the receipt committed at revision 3 report 3"
    );
    publish_head(
        store,
        &principal,
        &sealed(b"probe-4"),
        Some(SnapshotRevision(3)),
    )
    .await
    .ctx("advance the head to 4")?;
    let third = operation("probe-op-3", "probe.op.3", 'c', 102);
    commit_operation_with_history(
        store,
        &principal,
        write(&sealed(b"probe-5"), 4, &third, 0, &[], 0),
        &probe_history(&["probe-r5"]),
    )
    .await
    .ctx("history at revision 5")?;
    ensure_eq!(
        start_probe(store, &principal, "history at 3 and 5").await?,
        probe(Some(5), Some(5)),
        "the later history row is the highest"
    );
    publish_head(
        store,
        &principal,
        &sealed(b"probe-6"),
        Some(SnapshotRevision(5)),
    )
    .await
    .ctx("advance the head to 6")?;
    let fourth = operation("probe-op-4", "probe.op.4", 'd', 103);
    commit_operation(
        store,
        &principal,
        write(&sealed(b"probe-7"), 6, &fourth, 0, &[], 0),
    )
    .await
    .ctx("receipt without history at revision 7")?;
    ensure_eq!(
        start_probe(store, &principal, "receipt at 7, history at 5").await?,
        probe(Some(5), Some(7)),
        "a receipt-only commit moves the receipt maximum and leaves the history maximum"
    );
    let fifth = operation("probe-op-5", "probe.op.5", 'e', 104);
    commit_operation_with_history(
        store,
        &principal,
        write(&sealed(b"probe-8"), 7, &fifth, 0, &[], 0),
        &probe_history(&["probe-r8"]),
    )
    .await
    .ctx("history at revision 8")?;
    let report = start_probe(store, &principal, "history at 3, 5 and 8").await?;
    ensure_eq!(
        report,
        probe(Some(8), Some(8)),
        "the highest of several revisions"
    );
    let revisions: Vec<u64> = observe_authority(store, &principal)
        .await?
        .history
        .iter()
        .map(|event| event.service_revision)
        .collect();
    ensure_eq!(revisions, vec![3, 3, 5, 8], "the stored history revisions");
    ensure_eq!(
        report.business_history_max_revision,
        revisions.iter().copied().max().map(SnapshotRevision),
        "the report equals the maximum over every stored row"
    );
    Ok(())
}

/// Two operators' receipts and history are probed apart: one's rows never reach the other's
/// report, and a write under one leaves the other's report unchanged.
pub async fn check_authority_start_probe_is_operator_partitioned<S: Store + ReceiptWitness>(
    store: &S,
) -> Outcome {
    let (left, right) = (
        operator("operator-probe-left")?,
        operator("operator-probe-right")?,
    );
    let left_operation = operation("probe-left-op", "probe.left.op", 'a', 100);
    publish_head(store, &left, &sealed(b"left-1"), None)
        .await
        .ctx("left genesis")?;
    commit_operation(
        store,
        &left,
        write(&sealed(b"left-2"), 1, &left_operation, 0, &[], 0),
    )
    .await
    .ctx("left receipt")?;
    ensure_eq!(
        start_probe(store, &right, "right before").await?,
        probe(None, None),
        "left's receipt is not right's"
    );
    for (expected, bytes) in [
        (None, b"right-1"),
        (Some(1), b"right-2"),
        (Some(2), b"right-3"),
    ] {
        publish_head(
            store,
            &right,
            &sealed(bytes),
            expected.map(SnapshotRevision),
        )
        .await
        .ctx("right head")?;
    }
    let right_operation = operation("probe-right-op", "probe.right.op", 'c', 100);
    commit_operation_with_history(
        store,
        &right,
        write(&sealed(b"right-4"), 3, &right_operation, 0, &[], 0),
        &probe_history(&["probe-right-r4"]),
    )
    .await
    .ctx("right history at 4")?;
    ensure_eq!(
        start_probe(store, &left, "left after right's history").await?,
        probe(None, Some(2)),
        "right's history and receipt are not left's"
    );
    ensure_eq!(
        start_probe(store, &right, "right").await?,
        probe(Some(4), Some(4)),
        "right reports its own history and receipt"
    );
    let left_second = operation("probe-left-op-2", "probe.left.op.2", 'b', 101);
    commit_operation_with_history(
        store,
        &left,
        write(&sealed(b"left-3"), 2, &left_second, 0, &[], 0),
        &probe_history(&["probe-left-r3"]),
    )
    .await
    .ctx("left history at 3")?;
    ensure_eq!(
        start_probe(store, &left, "left").await?,
        probe(Some(3), Some(3)),
        "left reports its own history"
    );
    ensure_eq!(
        start_probe(store, &right, "right after left's history").await?,
        probe(Some(4), Some(4)),
        "left's writes leave right's report alone"
    );
    Ok(())
}

/// Every receipt carries the revision of the commit that wrote it, and the probe reports the
/// highest one the operator still holds: head-only commits stamp nothing; a pruning commit
/// leaves exactly the retained receipts, so the report is its own receipt's revision and no
/// pruned receipt's; an expired key that re-binds fresh moves to the new revision; another
/// operator's receipts never reach the report. A pruning commit always adds its own receipt
/// at the new highest revision, so the report never falls below a retained receipt.
pub async fn check_authority_start_probe_reports_the_highest_retained_receipt_revision<
    S: Store + ReceiptWitness,
>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-probe-receipts")?;
    let other = operator("operator-probe-receipts-other")?;
    publish_head(store, &principal, &sealed(b"receipts-1"), None)
        .await
        .ctx("genesis")?;
    let first = operation("receipt-op-1", "receipt.op.1", 'a', 100);
    commit_operation(
        store,
        &principal,
        write(&sealed(b"receipts-2"), 1, &first, 0, &[], 0),
    )
    .await
    .ctx("receipt at 2")?;
    let second = operation("receipt-op-2", "receipt.op.2", 'b', 101);
    commit_operation(
        store,
        &principal,
        write(&sealed(b"receipts-3"), 2, &second, 0, &[], 0),
    )
    .await
    .ctx("receipt at 3")?;
    ensure_eq!(
        start_probe(store, &principal, "receipts at 2 and 3").await?,
        probe(None, Some(3)),
        "the highest of two receipt revisions"
    );
    publish_head(
        store,
        &principal,
        &sealed(b"receipts-4"),
        Some(SnapshotRevision(3)),
    )
    .await
    .ctx("head-only commit at 4")?;
    ensure_eq!(
        start_probe(store, &principal, "after a head-only commit").await?,
        probe(None, Some(3)),
        "a commit without an operation stamps no receipt"
    );
    let replayed = commit_operation(
        store,
        &principal,
        write(&sealed(b"receipts-replay"), 4, &second, 0, &[], 0),
    )
    .await
    .ctx("exact replay")?;
    ensure!(
        matches!(replayed, AtomicServiceOperationOutcome::Existing { .. }),
        "an exact retained operation replays: {replayed:?}"
    );
    ensure_eq!(
        start_probe(store, &principal, "after a replay").await?,
        probe(None, Some(3)),
        "a replay writes nothing and moves no receipt revision"
    );
    publish_head(store, &other, &sealed(b"receipts-other-1"), None)
        .await
        .ctx("other genesis")?;
    let foreign = operation("receipt-other-op", "receipt.other.op", 'c', 300);
    commit_operation(
        store,
        &other,
        write(&sealed(b"receipts-other-2"), 1, &foreign, 0, &[], 0),
    )
    .await
    .ctx("other receipt at 2")?;
    let third = operation("receipt-op-3", "receipt.op.3", 'd', 200);
    commit_operation(
        store,
        &principal,
        write(&sealed(b"receipts-5"), 4, &third, 150, &[], 0),
    )
    .await
    .ctx("pruning commit at 5")?;
    for (pruned, what) in [(&first, "first"), (&second, "second")] {
        ensure!(
            store
                .get_operation(&principal, &pruned.key)
                .await
                .ctx("pruned receipt read")?
                .is_none(),
            "the {what} receipt was pruned"
        );
    }
    ensure_eq!(
        start_probe(store, &principal, "after pruning").await?,
        probe(None, Some(5)),
        "only the pruning commit's receipt remains"
    );
    ensure_eq!(
        start_probe(store, &other, "other operator").await?,
        probe(None, Some(2)),
        "another operator's receipts are reported apart and its old receipt is not pruned"
    );
    // The same key after its receipt expired binds fresh at the new revision.
    let rebound = operation("receipt-op-3", "receipt.op.3b", 'e', 400);
    commit_operation(
        store,
        &principal,
        write(&sealed(b"receipts-6"), 5, &rebound, 300, &[], 0),
    )
    .await
    .ctx("expired key re-binds at 6")?;
    ensure_eq!(
        start_probe(store, &principal, "after re-binding").await?,
        probe(None, Some(6)),
        "the re-bound key reports its new revision"
    );
    Ok(())
}

/// A stored head over [`MAX_AUTHORITY_HEAD_BYTES`] (a row an earlier build wrote) is refused on
/// read by kind, from its length and a bounded prefix, and the read writes nothing. A realistic
/// format-10 composite is [`StoreError::LegacyCompositeHead`] carrying its stored length; any
/// other oversized value, including one that only resembles the composite's first bytes, is
/// `RecordRefused`. A composite within the bound is returned verbatim: the store never judges
/// a transferable head, the service's format check does.
///
/// Commits cannot write such a head, so `overwrite(operator, bytes)` is the adapter's own
/// test seam: it replaces the stored head bytes in place, keeping the revision and journalling
/// nothing.
pub async fn check_oversized_stored_heads_are_refused_by_kind<S, F, Fut>(
    store: &S,
    overwrite: F,
) -> Result<(), String>
where
    S: Store + ReceiptWitness,
    F: Fn(OperatorPrincipal, Vec<u8>) -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    let principal = operator("oversized-stored-head")?;
    let revision = publish_head(store, &principal, &sealed(b"small"), None)
        .await
        .ctx("seed head")?;
    let journal = journal_witness(store).await?;

    let composite = super::support::legacy_format_10_composite(16 * 1024);
    ensure!(
        composite.len() > 4 * MAX_AUTHORITY_HEAD_BYTES,
        "the composite fixture must be realistic: {} bytes",
        composite.len()
    );
    overwrite(principal.clone(), composite.clone()).await?;
    let read = store.get_service_snapshot(&principal).await;
    ensure_eq!(
        read,
        Err(StoreError::LegacyCompositeHead {
            stored_bytes: composite.len() as u64
        }),
        "an oversized format-10 composite"
    );

    let mut resembling = composite.clone();
    // `"format_version":11` in place of `10`: same length, same shape, not a composite.
    resembling[19] = b'1';
    let not_composite = [
        (
            "a value of 0xaa bytes",
            vec![0xaa; MAX_AUTHORITY_HEAD_BYTES + 1],
        ),
        ("a format-11-looking value", resembling),
        (
            "the composite prefix alone, padded",
            [
                crate::LEGACY_COMPOSITE_PREFIX[..crate::LEGACY_COMPOSITE_PREFIX.len() - 1].to_vec(),
                vec![b' '; MAX_AUTHORITY_HEAD_BYTES],
            ]
            .concat(),
        ),
    ];
    for (name, bytes) in not_composite {
        overwrite(principal.clone(), bytes).await?;
        let read = store.get_service_snapshot(&principal).await;
        ensure!(
            matches!(read, Err(StoreError::RecordRefused { .. })),
            "{name} over the head bound must be RecordRefused, got {read:?}"
        );
    }

    let small = super::support::legacy_format_10_composite(3);
    ensure!(
        small.len() <= MAX_AUTHORITY_HEAD_BYTES,
        "small composite fixture is {} bytes",
        small.len()
    );
    overwrite(principal.clone(), small.clone()).await?;
    let read = store
        .get_service_snapshot(&principal)
        .await
        .ctx("a composite within the bound")?
        .ok_or("a composite within the bound read as absent")?;
    ensure_eq!(read.snapshot.snapshot_bytes, small, "small composite bytes");
    ensure_eq!(read.revision, revision, "small composite revision");
    ensure_eq!(
        journal_witness(store).await?,
        journal,
        "refused head reads journal nothing"
    );
    Ok(())
}

/// The revision ceiling: a commit may assign at most [`crate::MAX_AUTHORITY_REVISION`], one
/// below the reserved pre-0011 receipt stamp [`crate::UNVERSIONED_OPERATION_REVISION`]. A head at
/// one below the ceiling still advances to it; a head at the ceiling refuses the next commit as
/// exhausted numbering and writes nothing, with or without an operation.
///
/// Commits cannot climb that far, so `set_revision(operator, revision)` is the adapter's own
/// test seam: it moves the stored head's revision in place, keeping its bytes.
pub async fn check_authority_revision_ceiling_is_refused<S, F, Fut>(
    store: &S,
    set_revision: F,
) -> Outcome
where
    S: Store + ReceiptWitness,
    F: Fn(OperatorPrincipal, u64) -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    let ceiling = crate::MAX_AUTHORITY_REVISION;
    ensure_eq!(
        ceiling + 1,
        crate::UNVERSIONED_OPERATION_REVISION,
        "the ceiling is one below the reserved stamp"
    );
    let principal = operator("operator-revision-ceiling")?;
    publish_head(store, &principal, &sealed(b"ceiling-1"), None)
        .await
        .ctx("genesis")?;
    set_revision(principal.clone(), ceiling - 1).await?;
    ensure_eq!(
        publish_head(
            store,
            &principal,
            &sealed(b"ceiling-reached"),
            Some(SnapshotRevision(ceiling - 1))
        )
        .await
        .ctx("the last admissible commit")?,
        SnapshotRevision(ceiling),
        "a head one below the ceiling advances to it"
    );
    let before = observe_authority(store, &principal).await?;
    ensure!(
        matches!(
            publish_head(
                store,
                &principal,
                &sealed(b"ceiling-passed"),
                Some(SnapshotRevision(ceiling))
            )
            .await,
            Err(StoreError::Backend { ref reason }) if reason.contains("exhausted")
        ),
        "a head at the ceiling refuses the next commit"
    );
    let receipt = operation("probe-op-ceiling", "probe.op.1", 'a', 100);
    let refused = commit_operation(
        store,
        &principal,
        write(&sealed(b"ceiling-passed"), ceiling, &receipt, 0, &[], 0),
    )
    .await;
    ensure!(
        matches!(refused, Err(StoreError::Backend { ref reason }) if reason.contains("exhausted")),
        "a commit with an operation past the ceiling refuses: {refused:?}"
    );
    ensure_eq!(
        observe_authority(store, &principal).await?,
        before,
        "the refused commits wrote nothing"
    );
    Ok(())
}
