//! Store-level scaling benchmark, not an HTTP or whole-service admission benchmark.
//! Populate opaque payload fixtures through production atomic Store writes; never seed derived
//! tables directly. Each run owns a fresh schema. Requires RATAHQ_BENCH_DATABASE_URL.

use ratahq_engine::OperatorPrincipal;
use ratahq_store::{
    AtomicServiceOperationOutcome, AuthorityCommit, BusinessHistoryWrite, ContributionLedgerStore,
    ContributionProjectionCounts, ContributionProjectionFields, ContributionProjectionPage,
    ContributionProjectionQuery, ContributionProjectionState, ContributionRecordKind,
    ContributionRecordWrite, OperationCommit, OperationKey, OperationRecord, SealedServiceSnapshot,
    ServiceStateStore, SnapshotRevision, bytes_sha256,
};
use ratahq_store_postgres::PostgresStore;
use serde_json::{Value, json};
use sqlx::{
    AssertSqlSafe, Row,
    postgres::{PgConnectOptions, PgPool},
};
use std::{
    collections::BTreeMap,
    env,
    error::Error,
    str::FromStr,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::task::JoinSet;

type Failure = Box<dyn Error + Send + Sync>;
type Result<T, E = Failure> = std::result::Result<T, E>;
const BASE_TIME: u64 = 1_700_000_000;
const SPREAD_SECONDS: u64 = 1_000_000;
const RECORD_PREFIX: &str = "tenant\u{1f}application\u{1f}claim-";
const SCOPE: &str = "tenant\u{1f}application\u{1f}subject";
const SIGNALS: [&str; 2] = ["work:review", "work:build"];

fn failure(message: impl Into<String>) -> Failure {
    std::io::Error::other(message.into()).into()
}

struct Options {
    rows: Vec<u64>,
    workers: usize,
    read_seconds: u64,
    churn_seconds: u64,
    batch_size: usize,
    payload_bytes: usize,
    min_read_rps: f64,
    max_read_p95_ms: f64,
    keep_schema: bool,
}

impl Options {
    fn parse() -> Result<Self> {
        let mut result = Self {
            rows: vec![100_000, 1_000_000],
            workers: 32,
            read_seconds: 10,
            churn_seconds: 20,
            batch_size: 1_000,
            payload_bytes: 1_792,
            min_read_rps: 32.0,
            max_read_p95_ms: 1_000.0,
            keep_schema: false,
        };
        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            if arg == "--keep-schema" {
                result.keep_schema = true;
                continue;
            }
            if arg == "--help" {
                println!(
                    "passport_scaling [--rows 100000,1000000] [--workers 32] [--read-seconds 10] [--churn-seconds 20] [--batch-size 1000] [--payload-bytes 1792] [--min-read-rps 32] [--max-read-p95-ms 1000] [--keep-schema]\nRequires RATAHQ_BENCH_DATABASE_URL; creates only a fresh owned schema. Reports table/index bytes and WAL volume."
                );
                std::process::exit(0);
            }
            let value = args
                .next()
                .ok_or_else(|| failure(format!("missing value for {arg}")))?;
            match arg.as_str() {
                "--rows" => {
                    result.rows = value
                        .split(',')
                        .map(str::parse)
                        .collect::<std::result::Result<_, _>>()?
                }
                "--workers" => result.workers = value.parse()?,
                "--read-seconds" => result.read_seconds = value.parse()?,
                "--churn-seconds" => result.churn_seconds = value.parse()?,
                "--batch-size" => result.batch_size = value.parse()?,
                "--payload-bytes" => result.payload_bytes = value.parse()?,
                "--min-read-rps" => result.min_read_rps = value.parse()?,
                "--max-read-p95-ms" => result.max_read_p95_ms = value.parse()?,
                _ => return Err(failure(format!("unknown option {arg}"))),
            }
        }
        if result.rows.is_empty()
            || result.rows[0] == 0
            || result.rows.windows(2).any(|pair| pair[0] >= pair[1])
            || !(1..=128).contains(&result.workers)
            || result.read_seconds == 0
            || result.churn_seconds == 0
            || !(1..=10_000).contains(&result.batch_size)
            || !(16..=1_048_576).contains(&result.payload_bytes)
            || !result.min_read_rps.is_finite()
            || result.min_read_rps <= 0.0
            || !result.max_read_p95_ms.is_finite()
            || result.max_read_p95_ms <= 0.0
        {
            return Err(failure("invalid benchmark bounds"));
        }
        Ok(result)
    }
}

#[derive(Clone, Copy)]
struct Fixture {
    activity: u64,
    safety: bool,
    rare: bool,
    confidential: bool,
    signal: usize,
    state: ContributionProjectionState,
}

fn fixture(index: u64) -> Fixture {
    use ContributionProjectionState::{Active, Disputed, Ineligible};
    if index == 0 {
        return Fixture {
            activity: BASE_TIME,
            safety: false,
            rare: false,
            confidential: false,
            signal: 0,
            state: Active,
        };
    }
    Fixture {
        activity: BASE_TIME
            + if index.is_multiple_of(2) {
                0
            } else {
                index % SPREAD_SECONDS
            },
        safety: index.is_multiple_of(29),
        rare: index.is_multiple_of(1_000),
        confidential: index.is_multiple_of(23),
        signal: usize::from(index.is_multiple_of(3)),
        state: if index.is_multiple_of(19) {
            Ineligible
        } else if index.is_multiple_of(17) {
            Disputed
        } else {
            Active
        },
    }
}

fn fields(value: Fixture) -> ContributionProjectionFields {
    ContributionProjectionFields {
        grant_id: if value.rare { "rare" } else { "common" }.to_owned(),
        purpose: if value.safety {
            "safety"
        } else {
            "living_record"
        }
        .to_owned(),
        recipient: "recipient".to_owned(),
        consent_start: 0,
        consent_end: u64::MAX,
        activity_at: value.activity,
        confidential: value.confidential,
        signal_type: SIGNALS[value.signal].to_owned(),
        state: value.state,
    }
}

fn record_key(index: u64) -> String {
    format!("{RECORD_PREFIX}{index:020}")
}

fn state_byte(state: ContributionProjectionState) -> u8 {
    match state {
        ContributionProjectionState::Active => b'A',
        ContributionProjectionState::Disputed => b'D',
        ContributionProjectionState::Ineligible => b'I',
    }
}

fn claim(
    index: u64,
    payload_bytes: usize,
    state: Option<ContributionProjectionState>,
) -> ContributionRecordWrite {
    let mut value = fixture(index);
    if let Some(state) = state {
        value.state = state;
    }
    let mut bytes = vec![0; payload_bytes];
    // Deterministic high-entropy fixture bytes avoid making the payload storage benchmark a
    // compressible-padding benchmark. The first word binds the returned payload to its claim.
    let mut random = index.wrapping_add(0x9e37_79b9_7f4a_7c15);
    for byte in &mut bytes[8..] {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        *byte = random.to_le_bytes()[0];
    }
    bytes[..8].copy_from_slice(&index.to_be_bytes());
    bytes[8] = state_byte(value.state);
    ContributionRecordWrite {
        kind: ContributionRecordKind::Claim,
        record_key: record_key(index),
        scope_key: SCOPE.to_owned(),
        record_bytes: bytes,
        projection: Some(fields(value)),
    }
}

/// An opaque head: the store does not interpret it, and authority commits carry no rows here.
fn benchmark_head() -> SealedServiceSnapshot {
    SealedServiceSnapshot {
        snapshot_bytes: b"opaque-store-benchmark-snapshot".to_vec(),
    }
}

struct Writer {
    store: PostgresStore,
    operator: OperatorPrincipal,
    revision: SnapshotRevision,
    records: u64,
    operation: u64,
    rows: u64,
}

impl Writer {
    async fn append(&mut self, records: &[ContributionRecordWrite]) -> Result<()> {
        self.operation += 1;
        let id = format!("benchmark-{}", self.operation);
        let operation = OperationRecord {
            key: OperationKey {
                client_id: "client".to_owned(),
                application_id: "application".to_owned(),
                tenant_id: "tenant".to_owned(),
                api_major: "v1".to_owned(),
                operation_kind: "submission".to_owned(),
                idempotency_key: id.clone(),
            },
            operation_id: id.clone(),
            semantic_fingerprint_sha256: bytes_sha256(id.as_bytes()),
            created_at_unix_seconds: 1,
            result_bytes: id.into_bytes(),
            receipt_mac: None,
        };
        let result = self
            .store
            .commit_authority(
                &self.operator,
                AuthorityCommit {
                    head: &benchmark_head(),
                    expected: Some(self.revision),
                    entities: &[],
                    token_inserts: &[],
                    token_deletes: &[],
                    operation: Some(OperationCommit {
                        operation: &operation,
                        prune_before_unix_seconds: 0,
                        records,
                        expected_record_count: self.records,
                        history: &BusinessHistoryWrite {
                            events: Vec::new(),
                            retention_before_unix_seconds: 0,
                            registration_archive: None,
                        },
                    }),
                },
            )
            .await?;
        let AtomicServiceOperationOutcome::Committed { revision } = result else {
            return Err(failure("fresh benchmark operation was replayed"));
        };
        if revision.0 != self.revision.0 + 1 {
            return Err(failure("publication revision is not consecutive"));
        }
        self.revision = revision;
        self.records += u64::try_from(records.len())?;
        Ok(())
    }

    async fn populate(&mut self, target: u64, options: &Options) -> Result<Value> {
        let start_rows = self.rows;
        let started = Instant::now();
        while self.rows < target {
            let end = target.min(self.rows + u64::try_from(options.batch_size)?);
            let records: Vec<_> = (self.rows..end)
                .map(|index| claim(index, options.payload_bytes, None))
                .collect();
            self.append(&records).await?;
            self.rows = end;
            if self.rows.is_multiple_of(10_000) || self.rows == target {
                eprintln!(
                    "SCALING_POPULATED rows={} revision={} historical_rows={}",
                    self.rows, self.revision.0, self.records
                );
            }
        }
        let seconds = started.elapsed().as_secs_f64();
        Ok(
            json!({"new_claims": target-start_rows, "seconds": seconds, "claims_per_second": (target-start_rows) as f64 / seconds, "batch_size": options.batch_size, "surface": "production Store atomic batch writes; not individual HTTP admissions"}),
        )
    }

    async fn transition(
        &mut self,
        state: ContributionProjectionState,
        payload_bytes: usize,
    ) -> Result<()> {
        let event = ContributionRecordWrite {
            kind: ContributionRecordKind::Event,
            record_key: format!("event-{}", self.operation + 1),
            scope_key: record_key(0),
            record_bytes: format!("anchor transition to {state:?}").into_bytes(),
            projection: None,
        };
        self.append(&[event, claim(0, payload_bytes, Some(state))])
            .await
    }
}

struct Scenario {
    name: &'static str,
    query: ContributionProjectionQuery,
    after: Option<u64>,
}

fn scenarios(rows: u64) -> Vec<Scenario> {
    let query = ContributionProjectionQuery {
        scope_keys: vec![SCOPE.to_owned()],
        grant_id: "common".to_owned(),
        purpose: "living_record".to_owned(),
        recipient: "recipient".to_owned(),
        period_start: 0,
        period_end: u64::MAX,
        after_record_key: None,
        limit: 200,
    };
    vec![
        Scenario {
            name: "full-range",
            query: query.clone(),
            after: None,
        },
        Scenario {
            name: "maximal-range-cover",
            query: ContributionProjectionQuery {
                period_start: 1,
                period_end: u64::MAX - 1,
                ..query.clone()
            },
            after: None,
        },
        Scenario {
            name: "concentrated-second",
            query: ContributionProjectionQuery {
                period_start: BASE_TIME,
                period_end: BASE_TIME,
                ..query.clone()
            },
            after: None,
        },
        Scenario {
            name: "nonaligned-spread-period",
            query: ContributionProjectionQuery {
                period_start: BASE_TIME + 17,
                period_end: BASE_TIME + SPREAD_SECONDS - 19,
                ..query.clone()
            },
            after: None,
        },
        Scenario {
            name: "sparse-grant",
            query: ContributionProjectionQuery {
                grant_id: "rare".to_owned(),
                ..query.clone()
            },
            after: None,
        },
        Scenario {
            name: "sparse-time-window",
            query: ContributionProjectionQuery {
                period_start: BASE_TIME + 63,
                period_end: BASE_TIME + 80,
                ..query.clone()
            },
            after: None,
        },
        Scenario {
            name: "late-cursor",
            query: ContributionProjectionQuery {
                after_record_key: Some(record_key(rows - rows / 100)),
                ..query.clone()
            },
            after: Some(rows - rows / 100),
        },
        Scenario {
            name: "exhausted-cursor",
            query: ContributionProjectionQuery {
                after_record_key: Some(record_key(rows)),
                ..query.clone()
            },
            after: Some(rows),
        },
        Scenario {
            name: "empty-period",
            query: ContributionProjectionQuery {
                period_start: BASE_TIME + SPREAD_SECONDS + 1,
                period_end: BASE_TIME + SPREAD_SECONDS + 2,
                ..query.clone()
            },
            after: None,
        },
        Scenario {
            name: "missing-grant",
            query: ContributionProjectionQuery {
                grant_id: "missing".to_owned(),
                ..query.clone()
            },
            after: None,
        },
        Scenario {
            name: "safety-confidential",
            query: ContributionProjectionQuery {
                purpose: "safety".to_owned(),
                ..query
            },
            after: None,
        },
    ]
}

struct Oracle {
    matched: bool,
    counts: [ContributionProjectionCounts; 2],
    first_ids: Vec<u64>,
}

fn oracle(rows: u64, scenario: &Scenario) -> Oracle {
    let mut expected = Oracle {
        matched: false,
        counts: std::array::from_fn(|_| ContributionProjectionCounts::default()),
        first_ids: Vec::new(),
    };
    for index in 0..rows {
        let value = fixture(index);
        if scenario.query.grant_id != if value.rare { "rare" } else { "common" }
            || scenario.query.purpose
                != if value.safety {
                    "safety"
                } else {
                    "living_record"
                }
        {
            continue;
        }
        expected.matched = true;
        if value.state == ContributionProjectionState::Ineligible
            || (value.confidential && !value.safety)
            || value.activity < scenario.query.period_start
            || value.activity > scenario.query.period_end
        {
            continue;
        }
        let counts = &mut expected.counts[value.signal];
        match value.state {
            ContributionProjectionState::Active => counts.active += 1,
            ContributionProjectionState::Disputed => counts.disputed += 1,
            ContributionProjectionState::Ineligible => {}
        }
        if scenario.after.is_none_or(|after| index > after)
            && expected.first_ids.len() < usize::from(scenario.query.limit) + 2
        {
            expected.first_ids.push(index);
        }
    }
    expected
}

fn churn_state(delta: u64) -> ContributionProjectionState {
    match delta % 3 {
        0 => ContributionProjectionState::Active,
        1 => ContributionProjectionState::Disputed,
        _ => ContributionProjectionState::Ineligible,
    }
}

fn validate_page(
    page: &ContributionProjectionPage,
    expected: &Oracle,
    revision: SnapshotRevision,
    churn: bool,
) -> Result<()> {
    let observed = page
        .snapshot_revision
        .ok_or_else(|| failure("projection omitted its snapshot revision"))?;
    if observed.0 < revision.0 || (!churn && observed != revision) {
        return Err(failure("unexpected projection snapshot revision"));
    }
    let anchor = if churn {
        churn_state(observed.0 - revision.0)
    } else {
        ContributionProjectionState::Active
    };
    if page.matched_grant != expected.matched {
        return Err(failure(
            "grant existence disagrees with reference selection",
        ));
    }
    let mut groups = 0;
    for (index, signal) in SIGNALS.iter().enumerate() {
        let mut active = expected.counts[index].active;
        let mut disputed = expected.counts[index].disputed;
        if churn && index == 0 {
            active -= 1;
            match anchor {
                ContributionProjectionState::Active => active += 1,
                ContributionProjectionState::Disputed => disputed += 1,
                ContributionProjectionState::Ineligible => {}
            }
        }
        if active + disputed != 0 {
            groups += 1;
            if page.counts_by_type.get(*signal)
                != Some(&ContributionProjectionCounts { active, disputed })
            {
                return Err(failure(
                    "exact counts disagree with reference/snapshot revision",
                ));
            }
        } else if page.counts_by_type.contains_key(*signal) {
            return Err(failure("zero-only count group was returned"));
        }
    }
    if page.counts_by_type.len() != groups {
        return Err(failure("unexpected signal type in counts"));
    }
    let ids: Vec<_> = expected
        .first_ids
        .iter()
        .copied()
        .filter(|id| !churn || *id != 0 || anchor != ContributionProjectionState::Ineligible)
        .take(201)
        .collect();
    if page.records.len() != ids.len() {
        return Err(failure("bounded page cardinality disagrees with reference"));
    }
    for (row, id) in page.records.iter().zip(ids) {
        let actual = row
            .record_key
            .strip_prefix(RECORD_PREFIX)
            .ok_or_else(|| failure("foreign key returned"))?
            .parse::<u64>()?;
        let state = if churn && id == 0 {
            anchor
        } else {
            fixture(id).state
        };
        if actual != id
            || row.record_bytes.get(..8) != Some(id.to_be_bytes().as_slice())
            || row.record_bytes.get(8).copied() != Some(state_byte(state))
            || row.projection.as_ref().map(|fields| fields.state) != Some(state)
        {
            return Err(failure(
                "page order, payload binding or lifecycle disagrees with reference snapshot",
            ));
        }
    }
    Ok(())
}

async fn read_phase(
    store: &PostgresStore,
    operator: &OperatorPrincipal,
    scenario: Scenario,
    expected: Oracle,
    revision: SnapshotRevision,
    options: &Options,
    churn: bool,
) -> Result<Value> {
    let seconds = if churn {
        options.churn_seconds
    } else {
        options.read_seconds
    };
    let duration = Duration::from_secs(seconds);
    let started = Instant::now();
    let expected = Arc::new(expected);
    let mut readers = JoinSet::new();
    for _ in 0..options.workers {
        let store = store.clone();
        let operator = operator.clone();
        let query = scenario.query.clone();
        let expected = Arc::clone(&expected);
        readers.spawn(async move {
            let mut latency = Vec::new();
            let mut failure = None;
            while started.elapsed() < duration {
                let request = Instant::now();
                let result = store.contribution_projection(&operator, &query).await;
                latency.push(request.elapsed().as_secs_f64() * 1_000.0);
                let checked = match result {
                    Ok(page) => validate_page(&page, &expected, revision, churn),
                    Err(error) => Err(error.into()),
                };
                if let Err(error) = checked {
                    failure = Some(error.to_string());
                    break;
                }
            }
            (latency, failure)
        });
    }
    let mut latencies = Vec::new();
    let mut errors = Vec::new();
    while let Some(result) = readers.join_next().await {
        let (mut samples, error) = result?;
        latencies.append(&mut samples);
        if let Some(error) = error {
            errors.push(error);
        }
    }
    let elapsed = started.elapsed().as_secs_f64();
    latencies.sort_by(f64::total_cmp);
    let percentile = |fraction: f64| {
        latencies
            .get(((latencies.len().saturating_sub(1)) as f64 * fraction).round() as usize)
            .copied()
    };
    let throughput = latencies.len() as f64 / elapsed;
    let passed = !latencies.is_empty()
        && errors.is_empty()
        && throughput >= options.min_read_rps
        && percentile(0.95).is_some_and(|p95| p95 <= options.max_read_p95_ms);
    eprintln!(
        "SCALING_PHASE name={} requests={} rps={throughput:.1} p95_ms={:?} passed={passed}",
        scenario.name,
        latencies.len(),
        percentile(0.95)
    );
    Ok(
        json!({"name":scenario.name,"query":{"grant":scenario.query.grant_id,"purpose":scenario.query.purpose,"period_start":scenario.query.period_start,"period_end":scenario.query.period_end,"after":scenario.query.after_record_key},"workers":options.workers,"seconds":elapsed,"requests":latencies.len(),"throughput_rps":throughput,"latency":{"p50_ms":percentile(0.5),"p95_ms":percentile(0.95),"p99_ms":percentile(0.99)},"errors":errors,"passed":passed}),
    )
}

async fn analyze_and_sizes(admin: &PgPool, schema: &str) -> Result<Value> {
    let statements: Vec<String> = sqlx::query_scalar("SELECT format('ANALYZE %I.%I', schemaname, tablename) FROM pg_tables WHERE schemaname = $1").bind(schema).fetch_all(admin).await?;
    for statement in statements {
        sqlx::query(AssertSqlSafe(statement)).execute(admin).await?;
    }
    let rows = sqlx::query("SELECT c.relname, pg_relation_size(c.oid) AS heap_bytes, pg_indexes_size(c.oid) AS index_bytes, pg_total_relation_size(c.oid) AS total_bytes FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname=$1 AND c.relkind='r' ORDER BY c.relname").bind(schema).fetch_all(admin).await?;
    let mut tables = BTreeMap::new();
    for row in rows {
        tables.insert(row.try_get::<String, _>("relname")?, json!({"heap_bytes":row.try_get::<i64,_>("heap_bytes")?,"index_bytes":row.try_get::<i64,_>("index_bytes")?,"total_bytes":row.try_get::<i64,_>("total_bytes")?}));
    }
    Ok(json!(tables))
}

const PROJECTION_TABLES: [&str; 4] = [
    "contribution_projection_partitions",
    "contribution_projection_current",
    "contribution_projection_counts",
    "contribution_projection_members",
];

fn table_total_bytes(tables: &Value, name: &str) -> i64 {
    tables[name]["total_bytes"].as_i64().unwrap_or(0)
}

fn projection_total_bytes(tables: &Value) -> i64 {
    PROJECTION_TABLES
        .iter()
        .map(|name| table_total_bytes(tables, name))
        .sum()
}

async fn wal_snapshot(admin: &PgPool) -> Result<Value> {
    let row = sqlx::query(
        "SELECT pg_current_wal_lsn()::text AS lsn, \
         (SELECT wal_bytes::bigint FROM pg_stat_wal) AS wal_bytes, \
         (SELECT wal_records::bigint FROM pg_stat_wal) AS wal_records, \
         (SELECT coalesce(sum(size), 0)::bigint FROM pg_ls_waldir()) AS wal_dir_bytes",
    )
    .fetch_one(admin)
    .await?;
    Ok(json!({
        "lsn": row.try_get::<String, _>("lsn")?,
        "wal_bytes": row.try_get::<i64, _>("wal_bytes")?,
        "wal_records": row.try_get::<i64, _>("wal_records")?,
        "wal_dir_bytes": row.try_get::<i64, _>("wal_dir_bytes")?,
    }))
}

async fn wal_since(admin: &PgPool, start: &Value) -> Result<Value> {
    let start_lsn = start["lsn"]
        .as_str()
        .ok_or_else(|| failure("wal snapshot missing lsn"))?;
    let bytes: i64 =
        sqlx::query_scalar("SELECT pg_wal_lsn_diff(pg_current_wal_lsn(), $1::pg_lsn)::bigint")
            .bind(start_lsn)
            .fetch_one(admin)
            .await?;
    let now = wal_snapshot(admin).await?;
    Ok(json!({
        "lsn": now["lsn"],
        "wal_bytes": now["wal_bytes"],
        "wal_records": now["wal_records"],
        "wal_dir_bytes": now["wal_dir_bytes"],
        "bytes_since": bytes,
        "wal_bytes_delta": now["wal_bytes"].as_i64().unwrap_or(0) - start["wal_bytes"].as_i64().unwrap_or(0),
        "wal_records_delta": now["wal_records"].as_i64().unwrap_or(0) - start["wal_records"].as_i64().unwrap_or(0),
    }))
}

async fn catalog_counts(admin: &PgPool, schema: &str) -> Result<Value> {
    let row = sqlx::query(AssertSqlSafe(format!(
        "SELECT \
            (SELECT count(*) FROM \"{schema}\".contribution_projection_current)::bigint AS current_claims, \
            (SELECT count(*) FROM \"{schema}\".contribution_records)::bigint AS historical_rows, \
            (SELECT count(*) FROM \"{schema}\".contribution_projection_members)::bigint AS membership_rows, \
            (SELECT coalesce(sum(active + disputed), 0) FROM \"{schema}\".contribution_projection_counts \
                WHERE node_level = 16)::bigint AS eligible_root_count, \
            (SELECT count(*) FROM \"{schema}\".contribution_projection_partitions)::bigint AS partitions"
    )))
    .fetch_one(admin)
    .await?;
    Ok(json!({
        "current_claims": row.try_get::<i64, _>("current_claims")?,
        "historical_rows": row.try_get::<i64, _>("historical_rows")?,
        "membership_rows": row.try_get::<i64, _>("membership_rows")?,
        "eligible_root_count": row.try_get::<i64, _>("eligible_root_count")?,
        "partitions": row.try_get::<i64, _>("partitions")?,
    }))
}

async fn postgres_identity(admin: &PgPool) -> Result<Value> {
    let version: String = sqlx::query_scalar("SELECT current_setting('server_version')")
        .fetch_one(admin)
        .await?;
    Ok(json!({"server_version": version}))
}

async fn run(
    store: PostgresStore,
    admin: &PgPool,
    schema: &str,
    options: &Options,
) -> Result<Value> {
    let operator = OperatorPrincipal::new("operator-passport-scaling")?;
    let genesis = store
        .commit_authority(
            &operator,
            AuthorityCommit {
                head: &benchmark_head(),
                expected: None,
                entities: &[],
                token_inserts: &[],
                token_deletes: &[],
                operation: None,
            },
        )
        .await?;
    let AtomicServiceOperationOutcome::Committed { revision } = genesis else {
        return Err(failure("genesis head publication replayed"));
    };
    let mut writer = Writer {
        store,
        operator,
        revision,
        records: 0,
        operation: 0,
        rows: 0,
    };
    let mut stages = Vec::new();
    for target in &options.rows {
        let wal_before_population = wal_snapshot(admin).await?;
        let population = writer.populate(*target, options).await?;
        let wal_after_population = wal_since(admin, &wal_before_population).await?;
        let sizes = analyze_and_sizes(admin, schema).await?;
        let catalog = catalog_counts(admin, schema).await?;
        let mut phases = Vec::new();
        for scenario in scenarios(*target) {
            let expected = oracle(*target, &scenario);
            phases.push(
                read_phase(
                    &writer.store,
                    &writer.operator,
                    scenario,
                    expected,
                    writer.revision,
                    options,
                    false,
                )
                .await?,
            );
        }
        let mut scenario = scenarios(*target).remove(0);
        scenario.name = "concurrent-lifecycle-churn";
        let expected = oracle(*target, &scenario);
        let reader_store = writer.store.clone();
        let reader_operator = writer.operator.clone();
        let reader_revision = writer.revision;
        let started = Instant::now();
        let writing = async {
            let mut transitions = 0_u64;
            let mut latencies = Vec::new();
            while started.elapsed() < Duration::from_secs(options.churn_seconds) {
                let begin = Instant::now();
                writer
                    .transition(churn_state(transitions + 1), options.payload_bytes)
                    .await?;
                transitions += 1;
                latencies.push(begin.elapsed().as_secs_f64() * 1_000.0);
            }
            let seconds = started.elapsed().as_secs_f64();
            latencies.sort_by(f64::total_cmp);
            let p95 = latencies
                .get(((latencies.len().saturating_sub(1)) as f64 * 0.95).round() as usize)
                .copied();
            Ok::<_, Failure>(
                json!({"committed_lifecycle_transitions":transitions,"seconds":seconds,"transitions_per_second":transitions as f64 / seconds,"p95_ms":p95}),
            )
        };
        let reading = read_phase(
            &reader_store,
            &reader_operator,
            scenario,
            expected,
            reader_revision,
            options,
            true,
        );
        let (writes, reads) = tokio::join!(writing, reading);
        let writes = writes?;
        phases.push(reads?);
        if writes["committed_lifecycle_transitions"]
            .as_u64()
            .is_none_or(|count| count == 0)
        {
            return Err(failure(
                "no lifecycle write progressed during concurrent reads",
            ));
        }
        writer
            .transition(ContributionProjectionState::Active, options.payload_bytes)
            .await?;
        let wal_after_churn = wal_since(admin, &wal_before_population).await?;
        stages.push(json!({
            "current_claims":target,
            "historical_rows_after_churn":writer.records,
            "publication_revision_after_churn":writer.revision.0,
            "population":population,
            "catalog_after_population":catalog,
            "projection_total_bytes":projection_total_bytes(&sizes),
            "immutable_records_total_bytes":table_total_bytes(&sizes, "contribution_records"),
            "tables_after_population":sizes,
            "wal":{
                "before_population":wal_before_population,
                "after_population":wal_after_population,
                "after_churn":wal_after_churn
            },
            "phases":phases,
            "concurrent_writes":writes
        }));
    }
    let passed = stages.iter().all(|stage| {
        stage["phases"]
            .as_array()
            .is_some_and(|phases| phases.iter().all(|phase| phase["passed"] == true))
    });
    Ok(json!({
        "surface":"postgres-store",
        "payloads":"deterministic opaque 1792-byte default fixtures; no HTTP/domain admission claim",
        "schema":schema,
        "kept_schema":options.keep_schema,
        "postgres":postgres_identity(admin).await?,
        "thresholds":{"min_read_rps":options.min_read_rps,"max_read_p95_ms":options.max_read_p95_ms},
        "payload_bytes":options.payload_bytes,
        "stages":stages,
        "passed":passed
    }))
}

#[tokio::main]
async fn main() -> Result<()> {
    let options = Options::parse()?;
    let url = env::var("RATAHQ_BENCH_DATABASE_URL")
        .map_err(|_| failure("RATAHQ_BENCH_DATABASE_URL is required"))?;
    let schema = format!(
        "passport_scaling_{}_{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    );
    let admin = PgPool::connect(&url).await?;
    // The identifier contains only a fixed prefix and decimal numbers generated above.
    sqlx::query(AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await?;
    eprintln!("SCALING_SCHEMA {schema}");
    let connection = PgConnectOptions::from_str(&url)?.options([("search_path", schema.as_str())]);
    let result = match PostgresStore::connect_with_options(connection).await {
        Ok(store) => {
            let result = run(store.clone(), &admin, &schema, &options).await;
            store.close().await;
            result
        }
        Err(error) => Err(error.into()),
    };
    if !options.keep_schema {
        sqlx::query(AssertSqlSafe(format!("DROP SCHEMA \"{schema}\" CASCADE")))
            .execute(&admin)
            .await?;
    }
    admin.close().await;
    let report = result?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    if report["passed"] != true {
        return Err(failure("scaling performance or semantic gate failed"));
    }
    eprintln!("SCALING_BENCHMARK_OK");
    Ok(())
}
