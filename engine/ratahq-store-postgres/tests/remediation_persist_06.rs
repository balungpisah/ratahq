//! PERSIST-06: shared continuity-signature shape against both adapters.
//!
//! This crate does not use testcontainers; PostgreSQL evidence uses the existing
//! `RATAHQ_TEST_DATABASE_URL` schema-isolation harness. When that variable is unset,
//! adapter writes against PostgreSQL are not executed, but the shared validator table
//! and the in-memory adapter still run. Tests are never ignored.

#![allow(clippy::unwrap_used)]

use std::{
    env,
    str::FromStr,
    sync::atomic::{AtomicU32, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use ratahq_store::{InMemoryStore, conformance::check_continuity_signature_store_conformance};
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

async fn harness() -> Option<Harness> {
    let Ok(url) = env::var("RATAHQ_TEST_DATABASE_URL") else {
        return None;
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
    Some(Harness {
        admin,
        schema,
        store,
    })
}

#[test]
fn remediation_persist_06_validator_shape_table() {
    ratahq_store::conformance::check_continuity_signature_shape_cases().unwrap();
}

#[tokio::test]
async fn remediation_persist_06_memory_adapter_shape_cas_and_conflict() {
    check_continuity_signature_store_conformance(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn remediation_persist_06_postgres_adapter_shape_cas_and_conflict() {
    let Some(harness) = harness().await else {
        // No database: still execute the shared validator so this test is neither
        // ignored nor vacuous. Adapter write coverage runs when the URL is set.
        ratahq_store::conformance::check_continuity_signature_shape_cases().unwrap();
        eprintln!(
            "RATAHQ_TEST_DATABASE_URL unset: postgres adapter writes not executed; \
             shared validator table still ran"
        );
        return;
    };
    check_continuity_signature_store_conformance(&harness.store)
        .await
        .unwrap();
    harness.teardown().await;
}
