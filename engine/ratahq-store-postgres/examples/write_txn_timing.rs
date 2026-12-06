//! Store-level timing of the durable typed-claim write, not an HTTP benchmark.
//! Each run owns a fresh schema. Requires RATAHQ_BENCH_DATABASE_URL.
//! `write_txn_timing [writes] [head_bytes]` (defaults 300, 700: the worst-case size of the
//! format-11 authority head). Writes go through `commit_authority` with no entity or token rows,
//! so a head over `MAX_AUTHORITY_HEAD_BYTES` refuses.

use ratahq_engine::OperatorPrincipal;
use ratahq_store::{
    AtomicServiceOperationOutcome, AuthorityCommit, BusinessHistoryWrite, ContributionLedgerStore,
    ContributionProjectionFields, ContributionProjectionState, ContributionRecordKind,
    ContributionRecordWrite, OperationCommit, OperationKey, OperationRecord, SealedServiceSnapshot,
    ServiceStateStore, SnapshotRevision, bytes_sha256,
};
use ratahq_store_postgres::PostgresStore;
use sqlx::{
    AssertSqlSafe,
    postgres::{PgConnectOptions, PgPool},
};
use std::{
    env,
    error::Error,
    str::FromStr,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type Result<T, E = Box<dyn Error + Send + Sync>> = std::result::Result<T, E>;
const SCOPE: &str = "tenant\u{1f}application\u{1f}subject";

fn snapshot(index: u64, size: usize) -> SealedServiceSnapshot {
    // A real signed head when RATAHQ_BENCH_SNAPSHOT_FILE names one (its tail varied per
    // write), otherwise a printable payload with the compressibility of a hex-heavy head.
    if let Ok(path) = env::var("RATAHQ_BENCH_SNAPSHOT_FILE") {
        let mut snapshot_bytes = std::fs::read(path).unwrap_or_default();
        let tail = snapshot_bytes.len().saturating_sub(24);
        let stamp = format!("{index:016x}");
        snapshot_bytes[tail..tail + 16].copy_from_slice(stamp.as_bytes());
        return SealedServiceSnapshot { snapshot_bytes };
    }
    let mut random = index.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let snapshot_bytes = (0..size)
        .map(|_| {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            b"0123456789abcdef"[usize::try_from(random % 16).unwrap_or(0)]
        })
        .collect();
    SealedServiceSnapshot { snapshot_bytes }
}

fn operation(index: u64) -> OperationRecord {
    let id = format!("timing-{index:012}");
    OperationRecord {
        key: OperationKey {
            client_id: "client".to_owned(),
            application_id: "application".to_owned(),
            tenant_id: "tenant".to_owned(),
            api_major: "v1".to_owned(),
            operation_kind: "typed-claim".to_owned(),
            idempotency_key: id.clone(),
        },
        operation_id: id.clone(),
        semantic_fingerprint_sha256: bytes_sha256(id.as_bytes()),
        created_at_unix_seconds: 2_000,
        result_bytes: vec![b'r'; 256],
        receipt_mac: None,
    }
}

fn claim(index: u64) -> ContributionRecordWrite {
    ContributionRecordWrite {
        kind: ContributionRecordKind::Claim,
        record_key: format!("tenant\u{1f}application\u{1f}claim-{index:012}"),
        scope_key: SCOPE.to_owned(),
        record_bytes: vec![b'c'; 1_792],
        projection: Some(ContributionProjectionFields {
            grant_id: "grant".to_owned(),
            purpose: "living_record".to_owned(),
            recipient: "recipient".to_owned(),
            consent_start: 1_900,
            consent_end: 2_100,
            activity_at: 1_990,
            confidential: false,
            signal_type: "test:affirmation/v1".to_owned(),
            state: ContributionProjectionState::Active,
        }),
    }
}

fn summary(label: &str, mut samples: Vec<Duration>) {
    samples.sort();
    let at = |fraction: f64| {
        let index = ((samples.len() as f64) * fraction).ceil() as usize;
        samples[index.saturating_sub(1).min(samples.len() - 1)].as_secs_f64() * 1e3
    };
    println!(
        "{label:<44} n={:<4} p50 {:>7.3} ms  p95 {:>7.3} ms  p99 {:>7.3} ms",
        samples.len(),
        at(0.5),
        at(0.95),
        at(0.99)
    );
}

async fn run(store: &PostgresStore, admin: &PgPool, writes: u64, size: usize) -> Result<()> {
    let operator = OperatorPrincipal::new("operator-timing")?;
    let genesis = store
        .commit_authority(
            &operator,
            AuthorityCommit {
                head: &snapshot(0, size),
                expected: None,
                entities: &[],
                token_inserts: &[],
                token_deletes: &[],
                operation: None,
            },
        )
        .await?;
    let AtomicServiceOperationOutcome::Committed { mut revision } = genesis else {
        return Err("genesis head publication replayed".into());
    };
    let no_history = BusinessHistoryWrite {
        events: Vec::new(),
        retention_before_unix_seconds: 0,
        registration_archive: None,
    };
    let mut records = 0_u64;

    let mut round_trip = Vec::new();
    for _ in 0..200 {
        let started = Instant::now();
        sqlx::query("SELECT 1").execute(admin).await?;
        round_trip.push(started.elapsed());
    }

    let (mut writes_timed, mut reads_timed) = (Vec::new(), Vec::new());
    for index in 1..=writes {
        let operation = operation(index);
        let record = claim(index);
        let started = Instant::now();
        store.get_operation(&operator, &operation.key).await?;
        store
            .latest_contribution_record(
                &operator,
                ContributionRecordKind::Claim,
                &record.record_key,
            )
            .await?;
        store
            .first_contribution_record_in_scope(&operator, ContributionRecordKind::Claim, SCOPE)
            .await?;
        reads_timed.push(started.elapsed());

        let started = Instant::now();
        let outcome = store
            .commit_authority(
                &operator,
                AuthorityCommit {
                    head: &snapshot(index, size),
                    expected: Some(revision),
                    entities: &[],
                    token_inserts: &[],
                    token_deletes: &[],
                    operation: Some(OperationCommit {
                        operation: &operation,
                        prune_before_unix_seconds: 1_000,
                        records: std::slice::from_ref(&record),
                        expected_record_count: records,
                        history: &no_history,
                    }),
                },
            )
            .await?;
        writes_timed.push(started.elapsed());
        let AtomicServiceOperationOutcome::Committed { revision: next } = outcome else {
            return Err("fresh timing operation was replayed".into());
        };
        if next != SnapshotRevision(revision.0 + 1) {
            return Err("publication revision is not consecutive".into());
        }
        revision = next;
        records += 1;
    }
    println!(
        "head_bytes={} writes={writes}",
        snapshot(0, size).snapshot_bytes.len()
    );
    summary("SELECT 1 round trip (admin pool)", round_trip);
    summary("pre-write reads (3 sequential SELECTs)", reads_timed);
    summary("commit_authority (operation, no rows)", writes_timed);
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let writes: u64 = args.next().map_or(Ok(300), |value| value.parse())?;
    let size: usize = args.next().map_or(Ok(700), |value| value.parse())?;
    let url = env::var("RATAHQ_BENCH_DATABASE_URL")?;
    let schema = format!(
        "write_timing_{}_{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    );
    let admin = PgPool::connect(&url).await?;
    // The identifier contains only a fixed prefix and decimal numbers generated above.
    sqlx::query(AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await?;
    let connection = PgConnectOptions::from_str(&url)?.options([("search_path", schema.as_str())]);
    let store = PostgresStore::connect_with_options(connection).await?;
    let result = run(&store, &admin, writes, size).await;
    store.close().await;
    sqlx::query(AssertSqlSafe(format!("DROP SCHEMA \"{schema}\" CASCADE")))
        .execute(&admin)
        .await?;
    admin.close().await;
    result
}
