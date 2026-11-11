//! PERSIST-06: the shared continuity-signature shape, CAS and conflict suite against
//! PostgreSQL. The validator table and the in-memory run live in `ratahq-store`. Like
//! `postgres_semantics`, this needs `RATAHQ_TEST_DATABASE_URL` and fails without it.

#![allow(clippy::unwrap_used)]

use std::{
    env,
    str::FromStr,
    sync::atomic::{AtomicU32, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use ratahq_store::conformance::{
    check_continuity_signature_store_conformance,
    support::{JournalTotals, JournalWitness},
};
use ratahq_store_postgres::PostgresStore;
use sqlx::{
    AssertSqlSafe,
    postgres::{PgConnectOptions, PgPool},
};

struct Harness {
    admin: PgPool,
    schema: String,
    store: PostgresStore,
}

impl Harness {
    async fn teardown(self) {
        self.store.close().await;
        sqlx::query(AssertSqlSafe(format!(
            "DROP SCHEMA \"{}\" CASCADE",
            self.schema
        )))
        .execute(&self.admin)
        .await
        .unwrap();
        self.admin.close().await;
    }
}

/// The whole journal of the harness schema, read through the administrative connection: the
/// store contract has no whole-journal read, and the suite must see a row journalled under any
/// tenant, not only its own.
struct AdminJournalWitness<'a> {
    admin: &'a PgPool,
    schema: &'a str,
}

impl JournalWitness for AdminJournalWitness<'_> {
    async fn journal_totals(&self) -> Result<JournalTotals, String> {
        let (rows, highest): (i64, i64) = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT count(*), COALESCE(max(\"sequence\"), 0) FROM \"{}\".journal",
            self.schema
        )))
        .fetch_one(self.admin)
        .await
        .map_err(|error| error.to_string())?;
        Ok(JournalTotals {
            rows: u64::try_from(rows).map_err(|error| error.to_string())?,
            max_sequence: u64::try_from(highest).map_err(|error| error.to_string())?,
        })
    }
}

static SCHEMA_COUNTER: AtomicU32 = AtomicU32::new(0);

fn unique_schema_name() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    let counter = SCHEMA_COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = format!("ratahq_p06_{}_{}_{}", std::process::id(), nanos, counter);
    assert!(
        name.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
        "generated schema name must be a safe identifier: {name}"
    );
    name
}

async fn required_harness() -> Harness {
    let Ok(url) = env::var("RATAHQ_TEST_DATABASE_URL") else {
        panic!("RATAHQ_TEST_DATABASE_URL is required for PERSIST-06 PostgreSQL evidence");
    };
    let admin = PgPool::connect(&url).await.unwrap();
    let schema = unique_schema_name();
    sqlx::query(AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .unwrap();
    let options = PgConnectOptions::from_str(&url)
        .unwrap()
        .options([("search_path", schema.as_str())]);
    let store = PostgresStore::connect_with_options(options).await.unwrap();
    Harness {
        admin,
        schema,
        store,
    }
}

#[tokio::test]
async fn remediation_persist_06_postgres_adapter_shape_cas_and_conflict() {
    let harness = required_harness().await;
    let witness = AdminJournalWitness {
        admin: &harness.admin,
        schema: &harness.schema,
    };
    check_continuity_signature_store_conformance(&harness.store, &witness)
        .await
        .unwrap();
    harness.teardown().await;
}
