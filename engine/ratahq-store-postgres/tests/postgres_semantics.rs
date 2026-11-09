//! The in-memory reference suite, run against real PostgreSQL.
//!
//! These are the same semantic cases `ratahq_store::memory` proves, plus the cases only a
//! database adapter can get wrong. They are the parity evidence: the adapter is admitted
//! against the reference's semantics, not against its own idea of them.
//!
//! # Gating
//!
//! The dated-evaluation tests skip — passing, not failing — when `RATAHQ_TEST_DATABASE_URL`
//! is unset. A skip is printed, and a skipped run is **not** evidence of anything: read the
//! printed lines before believing this file proved something. Tests that are production
//! admission evidence (the production-consumer state tests and every Contextual Passport v2
//! evidence parity test) use `required_harness` instead and FAIL by name without the variable:
//! an absent database is never turned into a green result for them. When the variable is set,
//! each test creates a uniquely named schema in that database, runs the adapter's own
//! migrations into it, and drops it after.
//!
//! `#[sqlx::test]` and `testcontainers` are the preferred future harness recorded in the
//! persistence decision. They are deliberately not used in this increment: `#[sqlx::test]`
//! needs privileged per-test database creation, and `testcontainers` adds a Docker runtime
//! dependency. Both remain the target once the adapter is a production admission candidate
//! rather than a dated evaluation.

#![allow(clippy::unwrap_used)]

use serde::Deserialize;
use std::{
    env,
    str::FromStr,
    sync::atomic::{AtomicU32, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use ratahq_engine::{
    AnchorDesignation, ConsumerId, ControlDisposition, ControllerId, DependencyId,
    EXECUTION_ARTIFACT_SCHEMA_VERSION, ExecutionArtifact, FirstPartyControlRoster,
    MechanismManifest, NodeTerminal, Observation, ObservationSnapshot, OperatorPrincipal, Rational,
    SnapshotEpoch, SourceHopReceipt, SubjectId, TraceAtom,
};
use ratahq_store::{
    AtomicServiceOperationOutcome, BusinessEventKind, BusinessEventSummary, BusinessHistoryEvent,
    BusinessHistoryQuery, BusinessHistoryWrite, ContributionLedgerStore,
    ContributionProjectionCounts, ContributionProjectionFields, ContributionProjectionQuery,
    ContributionProjectionState, ContributionRecordKind, ContributionRecordWrite,
    EngineArtifactStore, EvidenceDeliveryKey, EvidenceErasureRequest, EvidencePayload,
    EvidencePutOutcome, EvidenceRecordEnvelope, EvidenceTransitionEnvelope, EvidenceV2Store,
    HistoryScope, HistoryTarget, MAX_OPERATION_PURGE_PER_COMMIT, OperationKey, OperationRecord,
    RegistrationArchiveDecision, RegistrationArchiveRecord, SealedContinuityRoster,
    SealedServiceSnapshot, ServiceOperationWrite, ServiceStateStore, SnapshotRevision, StoreError,
    StoreEvent, StoredContinuityRoster, StoredEvidenceRecordCoordinate,
    StoredEvidenceTransitionCoordinate, bytes_sha256,
};
use ratahq_store_postgres::PostgresStore;
use sqlx::{
    AssertSqlSafe, Row,
    postgres::{PgConnectOptions, PgPool},
};

// --------------------------------------------------------------------------
// Harness
// --------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct CapabilityManifest {
    tables: Vec<TableCapability>,
    functions: Vec<FunctionCapability>,
    migration_ledger: MigrationLedgerCapability,
}

#[derive(Debug, Deserialize)]
struct TableCapability {
    name: String,
    privileges: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct FunctionCapability {
    name: String,
    signature: String,
    privilege: String,
}

#[derive(Debug, Deserialize)]
struct MigrationLedgerCapability {
    name: String,
    privileges: Vec<String>,
}

fn capability_manifest() -> CapabilityManifest {
    serde_json::from_str(include_str!("../permissions.json")).unwrap()
}

fn least_privilege_grants(schema: &str, role: &str) -> Vec<String> {
    let manifest = capability_manifest();
    let mut grants = vec![format!("GRANT USAGE ON SCHEMA \"{schema}\" TO \"{role}\"")];
    for table in manifest.tables {
        grants.push(format!(
            "GRANT {} ON \"{schema}\".{} TO \"{role}\"",
            table.privileges.join(", "),
            table.name,
            role = role,
        ));
    }
    grants.push(format!(
        "GRANT {} ON \"{schema}\".{} TO \"{role}\"",
        manifest.migration_ledger.privileges.join(", "),
        manifest.migration_ledger.name,
        role = role,
    ));
    for function in manifest.functions {
        assert_eq!(function.privilege, "EXECUTE");
        grants.push(format!(
            "GRANT EXECUTE ON FUNCTION \"{schema}\".{}({}) TO \"{role}\"",
            function.name,
            function.signature,
            role = role,
        ));
    }
    grants
}

const SKIP_NOTICE: &str = "skipped: RATAHQ_TEST_DATABASE_URL unset";

struct Harness {
    admin: PgPool,
    schema: String,
    store: PostgresStore,
}

impl Harness {
    /// Drop the per-run schema. Called explicitly at the end of each test rather than from
    /// `Drop`, because teardown is async and a silent teardown failure should be loud.
    async fn teardown(self) {
        self.store.close().await;
        // Audited: `schema` is generated by `unique_schema_name`, which asserts the name
        // contains only lowercase ASCII, digits, and underscores. No caller-supplied text
        // reaches this statement, and DDL cannot take an identifier as a bind parameter.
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

/// A schema name unique per run and per test within a run. Built only from digits and
/// underscores after a fixed prefix, so it is safe to interpolate into DDL, which cannot
/// take an identifier as a bind parameter.
fn unique_schema_name() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    let counter = SCHEMA_COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = format!("ratahq_test_{}_{}_{}", std::process::id(), nanos, counter);
    assert!(
        name.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
        "generated schema name must be a safe identifier: {name}"
    );
    name
}

/// `None` means "no database configured, skip". Anything else failing is a real failure:
/// once the operator points the suite at a database, a broken database is not a skip.
async fn harness() -> Option<Harness> {
    let Ok(url) = env::var("RATAHQ_TEST_DATABASE_URL") else {
        eprintln!("{SKIP_NOTICE}");
        return None;
    };
    let admin = PgPool::connect(&url).await.unwrap();
    let schema = unique_schema_name();
    // Audited: see the note in `teardown`; the identifier is generated, not supplied.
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

/// Production-consumer persistence is a real PostgreSQL admission boundary. New coverage must
/// never turn an absent database into a green result: callers either configure the database or
/// receive an explicit failing test with the required variable in its message.
async fn required_harness() -> Harness {
    let Some(harness) = harness().await else {
        panic!("RATAHQ_TEST_DATABASE_URL is required for production-consumer PostgreSQL evidence");
    };
    harness
}

#[tokio::test]
async fn explicit_migration_and_runtime_verification_are_separated() {
    let Ok(url) = env::var("RATAHQ_TEST_DATABASE_URL") else {
        panic!("RATAHQ_TEST_DATABASE_URL is required for production-consumer PostgreSQL evidence");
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

    assert!(
        PostgresStore::connect_runtime_with_options(options.clone())
            .await
            .is_err(),
        "the runtime role must not create an absent migration table"
    );
    PostgresStore::migrate_with_options(options.clone())
        .await
        .unwrap();
    PostgresStore::connect_runtime_with_options(options.clone())
        .await
        .unwrap()
        .close()
        .await;

    sqlx::query(AssertSqlSafe(format!(
        "CREATE TABLE \"{schema}\".migration_backup AS SELECT * FROM \
         \"{schema}\"._sqlx_migrations WHERE version = 1"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "DELETE FROM \"{schema}\"._sqlx_migrations WHERE version = 1"
    )))
    .execute(&admin)
    .await
    .unwrap();
    assert!(
        PostgresStore::connect_runtime_with_options(options.clone())
            .await
            .is_err(),
        "an outdated migration set must refuse runtime startup"
    );
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO \"{schema}\"._sqlx_migrations SELECT * FROM \
         \"{schema}\".migration_backup"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "DROP TABLE \"{schema}\".migration_backup"
    )))
    .execute(&admin)
    .await
    .unwrap();

    sqlx::query(AssertSqlSafe(format!(
        "UPDATE \"{schema}\"._sqlx_migrations SET checksum = decode(repeat('00', 48), 'hex') \
         WHERE version = 1"
    )))
    .execute(&admin)
    .await
    .unwrap();
    assert!(
        PostgresStore::connect_runtime_with_options(options)
            .await
            .is_err(),
        "a modified applied migration must refuse runtime startup"
    );

    sqlx::query(AssertSqlSafe(format!("DROP SCHEMA \"{schema}\" CASCADE")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

#[tokio::test]
async fn runtime_readiness_requires_primary_writable_and_least_privilege_dml() {
    let Ok(url) = env::var("RATAHQ_TEST_DATABASE_URL") else {
        panic!("RATAHQ_TEST_DATABASE_URL is required for production-consumer PostgreSQL evidence");
    };
    let admin = PgPool::connect(&url).await.unwrap();
    let schema = unique_schema_name();
    let role = format!(
        "ratahq_runtime_{}_{}",
        std::process::id(),
        SCHEMA_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let password = "ratahq_readiness_test_only";
    sqlx::query(AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .unwrap();
    let admin_options = PgConnectOptions::from_str(&url)
        .unwrap()
        .options([("search_path", schema.as_str())]);
    PostgresStore::migrate_with_options(admin_options.clone())
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "CREATE ROLE \"{role}\" LOGIN PASSWORD '{password}'"
    )))
    .execute(&admin)
    .await
    .unwrap();
    for statement in least_privilege_grants(&schema, &role) {
        sqlx::query(AssertSqlSafe(statement))
            .execute(&admin)
            .await
            .unwrap();
    }
    let runtime_options = PgConnectOptions::from_str(&url)
        .unwrap()
        .username(&role)
        .password(password)
        .options([("search_path", schema.as_str())]);
    let store = PostgresStore::connect_runtime_with_options(runtime_options.clone())
        .await
        .unwrap();
    store.check_runtime_readiness().await.unwrap();
    let readiness_operator = OperatorPrincipal::new("operator-readiness-control").unwrap();
    let service_revision = store
        .put_service_snapshot(
            &readiness_operator,
            &service_snapshot(b"readiness-service-one"),
            None,
        )
        .await
        .unwrap();
    let readiness_records = [ContributionRecordWrite {
        kind: ContributionRecordKind::Claim,
        record_key: "tenant\u{1f}application\u{1f}readiness".to_owned(),
        scope_key: "tenant\u{1f}application\u{1f}subject".to_owned(),
        record_bytes: b"readiness-claim".to_vec(),
        projection: Some(projection_fields()),
    }];
    store
        .put_service_snapshot_and_operation(
            &readiness_operator,
            ServiceOperationWrite {
                snapshot: &service_snapshot(b"readiness-service-two"),
                expected: service_revision,
                operation: &operation(),
                prune_before_unix_seconds: 0,
                records: &readiness_records,
                expected_record_count: 0,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .list_contribution_records(&readiness_operator)
            .await
            .unwrap()[0]
            .record_bytes,
        readiness_records[0].record_bytes,
    );
    assert_eq!(
        store
            .contribution_projection(
                &readiness_operator,
                &projection_query(&readiness_records[0].scope_key),
            )
            .await
            .unwrap()
            .records[0]
            .record_bytes,
        readiness_records[0].record_bytes,
    );
    for (offset, state) in [
        ContributionProjectionState::Disputed,
        ContributionProjectionState::Ineligible,
    ]
    .into_iter()
    .enumerate()
    {
        let mut next = readiness_records[0].clone();
        next.projection.as_mut().unwrap().state = state;
        append_projection_batch(
            &store,
            &readiness_operator,
            2 + offset as u64,
            1 + offset as u64,
            &[next],
        )
        .await;
        let page = store
            .contribution_projection(
                &readiness_operator,
                &projection_query(&readiness_records[0].scope_key),
            )
            .await
            .unwrap();
        assert!(page.matched_grant);
        if state == ContributionProjectionState::Ineligible {
            assert!(page.records.is_empty());
            assert!(page.counts_by_type.is_empty());
        } else {
            assert_eq!(
                page.counts_by_type["signal"],
                ContributionProjectionCounts {
                    active: 0,
                    disputed: 1
                }
            );
        }
    }
    let runtime = PgPool::connect_with(runtime_options.clone()).await.unwrap();
    for statement in [
        "UPDATE contribution_records SET record_bytes = record_bytes",
        "DELETE FROM contribution_records",
    ] {
        let error = sqlx::query(AssertSqlSafe(statement))
            .execute(&runtime)
            .await
            .unwrap_err();
        assert_eq!(
            error.as_database_error().unwrap().code().as_deref(),
            Some("42501")
        );
    }
    runtime.close().await;
    // The v2 evidence path under the least-privilege role: every statement the adapter
    // issues against the evidence tables must succeed with exactly the granted privileges,
    // so the grant list above is proven against actual usage rather than asserted.
    assert!(matches!(
        store
            .put_evidence_record(&evidence_envelope(
                "readiness-event",
                "readiness-idem",
                b"readiness-wire",
            ))
            .await
            .unwrap(),
        EvidencePutOutcome::Stored { .. }
    ));
    assert!(matches!(
        store
            .put_evidence_transition(&evidence_transition_envelope(
                "readiness-erase",
                "readiness-idem-t",
                "readiness-event",
                0,
                b"readiness-erasure",
            ))
            .await
            .unwrap(),
        EvidencePutOutcome::Stored { .. }
    ));
    store
        .erase_evidence_record(&EvidenceErasureRequest {
            tenant_id: "tenant-1".to_owned(),
            record_kind: "typed-interaction-event".to_owned(),
            record_id: "readiness-event".to_owned(),
            erasure_transition_id: "readiness-erase".to_owned(),
            tombstone_bytes: b"readiness-tombstone".to_vec(),
        })
        .await
        .unwrap();
    assert_eq!(
        store.list_evidence_records("tenant-1").await.unwrap().len(),
        1
    );
    assert_eq!(
        store
            .list_evidence_transitions("tenant-1")
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(
        store
            .get_evidence_delivery(&evidence_delivery_key("readiness-idem"))
            .await
            .unwrap()
            .is_some()
    );
    let roster_revision = store
        .put_continuity_roster(
            "readiness-tenant",
            &SealedContinuityRoster {
                roster_bytes: b"readiness-roster-one".to_vec(),
                signature_hex: "a".repeat(128),
            },
            None,
        )
        .await
        .unwrap();
    store
        .put_continuity_roster(
            "readiness-tenant",
            &SealedContinuityRoster {
                roster_bytes: b"readiness-roster-two".to_vec(),
                signature_hex: "b".repeat(128),
            },
            Some(roster_revision),
        )
        .await
        .unwrap();
    assert!(
        store
            .get_continuity_roster("readiness-tenant")
            .await
            .unwrap()
            .is_some()
    );
    store.close().await;

    for (table, privilege) in [
        ("journal", "SELECT"),
        ("journal", "INSERT"),
        ("rosters", "SELECT"),
        ("rosters", "INSERT"),
        ("rosters", "DELETE"),
        ("snapshots", "SELECT"),
        ("snapshots", "INSERT"),
        ("manifests", "SELECT"),
        ("manifests", "INSERT"),
        ("artifacts", "SELECT"),
        ("artifacts", "INSERT"),
        ("service_snapshots", "SELECT"),
        ("service_snapshots", "INSERT"),
        ("service_snapshots", "UPDATE"),
        ("service_snapshots", "DELETE"),
        ("operations", "SELECT"),
        ("operations", "INSERT"),
        ("operations", "UPDATE"),
        ("operations", "DELETE"),
        ("contribution_records", "SELECT"),
        ("contribution_records", "INSERT"),
        ("contribution_projection_current", "SELECT"),
        ("contribution_projection_current", "INSERT"),
        ("contribution_projection_current", "UPDATE"),
        ("contribution_projection_partitions", "SELECT"),
        ("contribution_projection_partitions", "INSERT"),
        ("contribution_projection_counts", "SELECT"),
        ("contribution_projection_counts", "INSERT"),
        ("contribution_projection_counts", "UPDATE"),
        ("contribution_projection_counts", "DELETE"),
        ("contribution_projection_members", "SELECT"),
        ("contribution_projection_members", "INSERT"),
        ("contribution_projection_members", "DELETE"),
        ("evidence_records", "SELECT"),
        ("evidence_records", "INSERT"),
        ("evidence_records", "UPDATE"),
        ("evidence_transitions", "SELECT"),
        ("evidence_transitions", "INSERT"),
        ("evidence_deliveries", "SELECT"),
        ("evidence_deliveries", "INSERT"),
        ("continuity_rosters", "SELECT"),
        ("continuity_rosters", "INSERT"),
        ("continuity_rosters", "UPDATE"),
        ("continuity_rosters", "DELETE"),
        ("business_history", "SELECT"),
        ("business_history", "INSERT"),
        ("business_history", "DELETE"),
        ("business_history_high_water", "SELECT"),
        ("business_history_high_water", "INSERT"),
        ("business_history_high_water", "UPDATE"),
        ("registration_archives", "SELECT"),
        ("registration_archives", "INSERT"),
        ("registration_archives", "UPDATE"),
        ("registration_archives", "DELETE"),
        ("status_challenges", "SELECT"),
        ("status_challenges", "INSERT"),
        ("status_challenges", "DELETE"),
        ("subject_sessions", "SELECT"),
        ("subject_sessions", "INSERT"),
        ("subject_sessions", "UPDATE"),
        ("subject_sessions", "DELETE"),
    ] {
        sqlx::query(AssertSqlSafe(format!(
            "REVOKE {privilege} ON \"{schema}\".{table} FROM \"{role}\""
        )))
        .execute(&admin)
        .await
        .unwrap();
        let store = PostgresStore::connect_runtime_with_options(runtime_options.clone())
            .await
            .unwrap();
        assert!(
            store.check_runtime_readiness().await.is_err(),
            "revoking {privilege} on {table} must refuse readiness"
        );
        store.close().await;
        sqlx::query(AssertSqlSafe(format!(
            "GRANT {privilege} ON \"{schema}\".{table} TO \"{role}\""
        )))
        .execute(&admin)
        .await
        .unwrap();
    }

    for (table, privilege) in [
        ("journal", "UPDATE"),
        ("journal", "DELETE"),
        ("rosters", "UPDATE"),
        ("snapshots", "UPDATE"),
        ("snapshots", "DELETE"),
        ("manifests", "UPDATE"),
        ("manifests", "DELETE"),
        ("artifacts", "UPDATE"),
        ("artifacts", "DELETE"),
        ("contribution_records", "UPDATE"),
        ("contribution_records", "DELETE"),
        ("contribution_projection_current", "DELETE"),
        ("contribution_projection_partitions", "UPDATE"),
        ("contribution_projection_partitions", "DELETE"),
        ("contribution_projection_members", "UPDATE"),
        // Evidence rows are never deleted (erasure is an UPDATE to a tombstone); transitions
        // and delivery bindings are append-only.
        ("evidence_records", "DELETE"),
        ("evidence_transitions", "UPDATE"),
        ("evidence_transitions", "DELETE"),
        ("evidence_deliveries", "UPDATE"),
        ("evidence_deliveries", "DELETE"),
    ]
    .into_iter()
    .chain(
        [
            "journal",
            "rosters",
            "snapshots",
            "manifests",
            "artifacts",
            "service_snapshots",
            "operations",
            "contribution_records",
            "contribution_projection_current",
            "contribution_projection_partitions",
            "contribution_projection_counts",
            "contribution_projection_members",
            "evidence_records",
            "evidence_transitions",
            "evidence_deliveries",
            "continuity_rosters",
            "business_history",
            "business_history_high_water",
            "registration_archives",
            "status_challenges",
            "subject_sessions",
        ]
        .into_iter()
        .flat_map(|table| {
            ["TRUNCATE", "REFERENCES", "TRIGGER"]
                .into_iter()
                .map(move |privilege| (table, privilege))
        }),
    ) {
        sqlx::query(AssertSqlSafe(format!(
            "GRANT {privilege} ON \"{schema}\".{table} TO \"{role}\""
        )))
        .execute(&admin)
        .await
        .unwrap();
        let store = PostgresStore::connect_runtime_with_options(runtime_options.clone())
            .await
            .unwrap();
        assert!(
            store.check_runtime_readiness().await.is_err(),
            "granting forbidden {privilege} on {table} must refuse readiness"
        );
        store.close().await;
        sqlx::query(AssertSqlSafe(format!(
            "REVOKE {privilege} ON \"{schema}\".{table} FROM \"{role}\""
        )))
        .execute(&admin)
        .await
        .unwrap();
    }
    for function in &capability_manifest().functions {
        assert_eq!(function.privilege, "EXECUTE");
        let signature = format!("{}({})", function.name, function.signature);
        sqlx::query(AssertSqlSafe(format!(
            "REVOKE EXECUTE ON FUNCTION \"{schema}\".{signature} FROM \"{role}\""
        )))
        .execute(&admin)
        .await
        .unwrap();
        let store = PostgresStore::connect_runtime_with_options(runtime_options.clone())
            .await
            .unwrap();
        assert!(store.check_runtime_readiness().await.is_err());
        store.close().await;
        sqlx::query(AssertSqlSafe(format!(
            "GRANT EXECUTE ON FUNCTION \"{schema}\".{signature} TO \"{role}\""
        )))
        .execute(&admin)
        .await
        .unwrap();
    }

    sqlx::query(AssertSqlSafe(format!(
        "GRANT CREATE ON SCHEMA \"{schema}\" TO \"{role}\""
    )))
    .execute(&admin)
    .await
    .unwrap();
    let store = PostgresStore::connect_runtime_with_options(runtime_options.clone())
        .await
        .unwrap();
    assert!(store.check_runtime_readiness().await.is_err());
    store.close().await;
    sqlx::query(AssertSqlSafe(format!(
        "REVOKE CREATE ON SCHEMA \"{schema}\" FROM \"{role}\""
    )))
    .execute(&admin)
    .await
    .unwrap();

    for (granted, revoked) in [
        ("CREATEDB", "NOCREATEDB"),
        ("CREATEROLE", "NOCREATEROLE"),
        ("REPLICATION", "NOREPLICATION"),
        ("BYPASSRLS", "NOBYPASSRLS"),
        ("SUPERUSER", "NOSUPERUSER"),
    ] {
        sqlx::query(AssertSqlSafe(format!(
            "ALTER ROLE \"{role}\" WITH {granted}"
        )))
        .execute(&admin)
        .await
        .unwrap();
        let store = PostgresStore::connect_runtime_with_options(runtime_options.clone())
            .await
            .unwrap();
        assert!(
            store.check_runtime_readiness().await.is_err(),
            "granting forbidden role attribute {granted} must refuse readiness"
        );
        store.close().await;
        sqlx::query(AssertSqlSafe(format!(
            "ALTER ROLE \"{role}\" WITH {revoked}"
        )))
        .execute(&admin)
        .await
        .unwrap();
    }

    for privilege in [
        "INSERT",
        "UPDATE",
        "DELETE",
        "TRUNCATE",
        "REFERENCES",
        "TRIGGER",
    ] {
        sqlx::query(AssertSqlSafe(format!(
            "GRANT {privilege} ON \"{schema}\"._sqlx_migrations TO \"{role}\""
        )))
        .execute(&admin)
        .await
        .unwrap();
        let store = PostgresStore::connect_runtime_with_options(runtime_options.clone())
            .await
            .unwrap();
        assert!(store.check_runtime_readiness().await.is_err());
        store.close().await;
        sqlx::query(AssertSqlSafe(format!(
            "REVOKE {privilege} ON \"{schema}\"._sqlx_migrations FROM \"{role}\""
        )))
        .execute(&admin)
        .await
        .unwrap();
    }
    let read_only_options = PgConnectOptions::from_str(&url)
        .unwrap()
        .username(&role)
        .password(password)
        .options([
            ("search_path", schema.as_str()),
            ("default_transaction_read_only", "on"),
        ]);
    let store = PostgresStore::connect_runtime_with_options(read_only_options)
        .await
        .unwrap();
    assert!(store.check_runtime_readiness().await.is_err());
    store.close().await;

    sqlx::query(AssertSqlSafe(format!("DROP SCHEMA \"{schema}\" CASCADE")))
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(format!("DROP ROLE \"{role}\"")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

/// Table-level `has_table_privilege` misses three authorities a runtime login can hold: a
/// column-level grant (`UPDATE (record_bytes)` rewrites immutable ledger rows), membership in
/// another role (`SET ROLE` then acts with that role's privileges), and database-level `CREATE`
/// (new schemas). Each must refuse readiness on its own. The login is NOINHERIT, as the
/// development compose creates it, so a granted role's privileges are reachable only via
/// `SET ROLE` and are invisible to the table-privilege functions.
#[tokio::test]
async fn runtime_readiness_refuses_column_grants_role_membership_and_database_create() {
    let Ok(url) = env::var("RATAHQ_TEST_DATABASE_URL") else {
        panic!("RATAHQ_TEST_DATABASE_URL is required for production-consumer PostgreSQL evidence");
    };
    let admin = PgPool::connect(&url).await.unwrap();
    let schema = unique_schema_name();
    let suffix = format!(
        "{}_{}",
        std::process::id(),
        SCHEMA_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let role = format!("ratahq_runtime_{suffix}");
    let granted_role = format!("ratahq_escalation_{suffix}");
    let password = "ratahq_readiness_test_only";
    sqlx::query(AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .unwrap();
    PostgresStore::migrate_with_options(
        PgConnectOptions::from_str(&url)
            .unwrap()
            .options([("search_path", schema.as_str())]),
    )
    .await
    .unwrap();
    let mut exact_grants = vec![
        format!("CREATE ROLE \"{role}\" LOGIN NOINHERIT PASSWORD '{password}'"),
        format!("CREATE ROLE \"{granted_role}\" NOLOGIN"),
    ];
    exact_grants.extend(least_privilege_grants(&schema, &role));
    exact_grants.push(format!(
        "GRANT DELETE ON \"{schema}\".contribution_records TO \"{granted_role}\""
    ));
    for statement in exact_grants {
        sqlx::query(AssertSqlSafe(statement))
            .execute(&admin)
            .await
            .unwrap();
    }
    let runtime_options = PgConnectOptions::from_str(&url)
        .unwrap()
        .username(&role)
        .password(password)
        .options([("search_path", schema.as_str())]);
    let ready = |expect_ready: bool, label: String| {
        let options = runtime_options.clone();
        async move {
            let store = PostgresStore::connect_runtime_with_options(options)
                .await
                .unwrap();
            let outcome = store.check_runtime_readiness().await;
            store.close().await;
            assert_eq!(outcome.is_ok(), expect_ready, "{label}: {outcome:?}");
        }
    };
    ready(true, "exact least-privilege grants".to_owned()).await;

    let column_grants = [
        ("contribution_records", "UPDATE", "record_bytes"),
        ("contribution_records", "REFERENCES", "sequence"),
        ("journal", "UPDATE", "event"),
        ("snapshots", "UPDATE", "content"),
        ("manifests", "UPDATE", "content"),
        ("artifacts", "UPDATE", "content"),
        ("rosters", "UPDATE", "content"),
        (
            "contribution_projection_partitions",
            "UPDATE",
            "partition_no",
        ),
        ("contribution_projection_members", "UPDATE", "record_key"),
        ("evidence_transitions", "UPDATE", "transition_bytes"),
        ("evidence_deliveries", "UPDATE", "bound_sha256"),
        ("service_snapshots", "REFERENCES", "operator_principal"),
        ("_sqlx_migrations", "UPDATE", "checksum"),
        ("_sqlx_migrations", "INSERT", "version"),
        ("_sqlx_migrations", "REFERENCES", "version"),
    ];
    for (table, privilege, column) in column_grants {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM information_schema.columns \
             WHERE table_schema = $1 AND table_name = $2 AND column_name = $3)",
        )
        .bind(&schema)
        .bind(table)
        .bind(column)
        .fetch_one(&admin)
        .await
        .unwrap();
        assert!(exists, "fixture column {table}.{column} must exist");
        sqlx::query(AssertSqlSafe(format!(
            "GRANT {privilege} ({column}) ON \"{schema}\".{table} TO \"{role}\""
        )))
        .execute(&admin)
        .await
        .unwrap();
        ready(false, format!("column {privilege} ({column}) on {table}")).await;
        sqlx::query(AssertSqlSafe(format!(
            "REVOKE {privilege} ({column}) ON \"{schema}\".{table} FROM \"{role}\""
        )))
        .execute(&admin)
        .await
        .unwrap();
    }
    ready(true, "column grants revoked".to_owned()).await;

    sqlx::query(AssertSqlSafe(format!(
        "GRANT \"{granted_role}\" TO \"{role}\""
    )))
    .execute(&admin)
    .await
    .unwrap();
    ready(false, format!("membership in {granted_role}")).await;
    sqlx::query(AssertSqlSafe(format!(
        "REVOKE \"{granted_role}\" FROM \"{role}\""
    )))
    .execute(&admin)
    .await
    .unwrap();
    ready(true, "membership revoked".to_owned()).await;

    sqlx::query(AssertSqlSafe(format!(
        "GRANT CREATE ON DATABASE \"{}\" TO \"{role}\"",
        PgConnectOptions::from_str(&url)
            .unwrap()
            .get_database()
            .unwrap()
    )))
    .execute(&admin)
    .await
    .unwrap();
    ready(false, "database-level CREATE".to_owned()).await;
    sqlx::query(AssertSqlSafe(format!(
        "REVOKE CREATE ON DATABASE \"{}\" FROM \"{role}\"",
        PgConnectOptions::from_str(&url)
            .unwrap()
            .get_database()
            .unwrap()
    )))
    .execute(&admin)
    .await
    .unwrap();
    ready(true, "database-level CREATE revoked".to_owned()).await;

    sqlx::query(AssertSqlSafe(format!("DROP SCHEMA \"{schema}\" CASCADE")))
        .execute(&admin)
        .await
        .unwrap();
    for dropped in [&role, &granted_role] {
        sqlx::query(AssertSqlSafe(format!("DROP ROLE \"{dropped}\"")))
            .execute(&admin)
            .await
            .unwrap();
    }
    admin.close().await;
}

/// Privilege functions do not see authority a runtime login gains indirectly. It can execute a
/// SECURITY DEFINER function (EXECUTE defaults to PUBLIC) that deletes ledger rows as its
/// owner, or any extra function in the deployment schema; as owner of a function or schema it
/// holds every privilege on it; PostgreSQL 17 adds the
/// MAINTAIN table privilege. Each must refuse readiness on its own.
#[tokio::test]
async fn runtime_readiness_refuses_definer_functions_ownership_and_maintain() {
    let Ok(url) = env::var("RATAHQ_TEST_DATABASE_URL") else {
        panic!("RATAHQ_TEST_DATABASE_URL is required for production-consumer PostgreSQL evidence");
    };
    let admin = PgPool::connect(&url).await.unwrap();
    let schema = unique_schema_name();
    let other_schema = format!("{schema}_other");
    let owned_schema = format!("{schema}_owned");
    let role = format!(
        "ratahq_runtime_{}_{}",
        std::process::id(),
        SCHEMA_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let password = "ratahq_readiness_test_only";
    sqlx::query(AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .unwrap();
    PostgresStore::migrate_with_options(
        PgConnectOptions::from_str(&url)
            .unwrap()
            .options([("search_path", schema.as_str())]),
    )
    .await
    .unwrap();
    let mut exact_grants = vec![format!(
        "CREATE ROLE \"{role}\" LOGIN NOINHERIT PASSWORD '{password}'"
    )];
    exact_grants.extend(least_privilege_grants(&schema, &role));
    for statement in exact_grants {
        sqlx::query(AssertSqlSafe(statement))
            .execute(&admin)
            .await
            .unwrap();
    }
    let runtime_options = PgConnectOptions::from_str(&url)
        .unwrap()
        .username(&role)
        .password(password)
        .options([("search_path", schema.as_str())]);
    let ready = |expect_ready: bool, label: &'static str| {
        let options = runtime_options.clone();
        async move {
            let store = PostgresStore::connect_runtime_with_options(options)
                .await
                .unwrap();
            let outcome = store.check_runtime_readiness().await;
            store.close().await;
            assert_eq!(outcome.is_ok(), expect_ready, "{label}: {outcome:?}");
        }
    };
    let run = |statements: Vec<String>| {
        let admin = admin.clone();
        async move {
            for statement in statements {
                sqlx::query(AssertSqlSafe(statement))
                    .execute(&admin)
                    .await
                    .unwrap();
            }
        }
    };
    ready(true, "exact least-privilege grants").await;

    let cases: Vec<(&'static str, Vec<String>, Vec<String>)> = vec![
        // The definer functions are executable by this test's runtime role only, never PUBLIC:
        // readiness checks every function in the database, so a PUBLIC-executable one would
        // refuse readiness in unrelated tests running concurrently against the same database.
        (
            "runtime-executable SECURITY DEFINER function in the schema",
            vec![
                format!(
                    "CREATE FUNCTION \"{schema}\".wipe() RETURNS void LANGUAGE sql \
                     SECURITY DEFINER AS 'DELETE FROM \"{schema}\".journal'"
                ),
                format!("REVOKE ALL ON FUNCTION \"{schema}\".wipe() FROM PUBLIC"),
                format!("GRANT EXECUTE ON FUNCTION \"{schema}\".wipe() TO \"{role}\""),
            ],
            vec![format!("DROP FUNCTION \"{schema}\".wipe()")],
        ),
        (
            "SECURITY DEFINER function in another usable schema",
            vec![
                format!("CREATE SCHEMA \"{other_schema}\""),
                format!("GRANT USAGE ON SCHEMA \"{other_schema}\" TO \"{role}\""),
                format!(
                    "CREATE FUNCTION \"{other_schema}\".wipe() RETURNS void LANGUAGE sql \
                     SECURITY DEFINER AS 'DELETE FROM \"{schema}\".journal'"
                ),
                format!("REVOKE ALL ON FUNCTION \"{other_schema}\".wipe() FROM PUBLIC"),
                format!("GRANT EXECUTE ON FUNCTION \"{other_schema}\".wipe() TO \"{role}\""),
            ],
            vec![format!("DROP SCHEMA \"{other_schema}\" CASCADE")],
        ),
        (
            "extra executable invoker function in the schema",
            vec![format!(
                "CREATE FUNCTION \"{schema}\".extra() RETURNS integer LANGUAGE sql AS 'SELECT 1'"
            )],
            vec![format!("DROP FUNCTION \"{schema}\".extra()")],
        ),
        (
            "runtime owns a migration function",
            vec![format!(
                "ALTER FUNCTION \"{schema}\".contribution_projection_apply(operator_key TEXT, first_sequence BIGINT, last_sequence BIGINT) \
                 OWNER TO \"{role}\""
            )],
            // The owner change rewrites the ACL, so the exact EXECUTE grant is restored too.
            vec![
                format!(
                    "ALTER FUNCTION \"{schema}\".contribution_projection_apply(operator_key TEXT, first_sequence BIGINT, last_sequence BIGINT) \
                     OWNER TO CURRENT_USER"
                ),
                format!(
                    "REVOKE ALL ON FUNCTION \
                     \"{schema}\".contribution_projection_apply(TEXT, BIGINT, BIGINT) FROM PUBLIC"
                ),
                format!(
                    "GRANT EXECUTE ON FUNCTION \
                     \"{schema}\".contribution_projection_apply(TEXT, BIGINT, BIGINT) TO \"{role}\""
                ),
            ],
        ),
        (
            "runtime owns a schema",
            vec![format!(
                "CREATE SCHEMA \"{owned_schema}\" AUTHORIZATION \"{role}\""
            )],
            vec![format!("DROP SCHEMA \"{owned_schema}\" CASCADE")],
        ),
    ];
    let maintain_cases: Vec<(&'static str, Vec<String>, Vec<String>)> = vec![
        (
            "MAINTAIN on a ledger table",
            vec![format!(
                "GRANT MAINTAIN ON \"{schema}\".journal TO \"{role}\""
            )],
            vec![format!(
                "REVOKE MAINTAIN ON \"{schema}\".journal FROM \"{role}\""
            )],
        ),
        (
            "MAINTAIN on the migration ledger",
            vec![format!(
                "GRANT MAINTAIN ON \"{schema}\"._sqlx_migrations TO \"{role}\""
            )],
            vec![format!(
                "REVOKE MAINTAIN ON \"{schema}\"._sqlx_migrations FROM \"{role}\""
            )],
        ),
    ];
    let mut accepted = Vec::new();
    for (label, apply, revert) in cases.into_iter().chain(maintain_cases) {
        run(apply).await;
        let store = PostgresStore::connect_runtime_with_options(runtime_options.clone())
            .await
            .unwrap();
        if store.check_runtime_readiness().await.is_ok() {
            accepted.push(label);
        }
        store.close().await;
        run(revert).await;
        ready(true, "misconfiguration reverted").await;
    }
    assert!(
        accepted.is_empty(),
        "readiness accepted misconfigurations: {accepted:?}"
    );

    sqlx::query(AssertSqlSafe(format!("DROP SCHEMA \"{schema}\" CASCADE")))
        .execute(&admin)
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(format!("DROP ROLE \"{role}\"")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

// --------------------------------------------------------------------------
// Fixtures — the same shapes the in-memory reference tests use.
// --------------------------------------------------------------------------

fn subject(value: &str) -> SubjectId {
    SubjectId::new(value).unwrap()
}

fn roster() -> FirstPartyControlRoster {
    FirstPartyControlRoster {
        operator_principal: OperatorPrincipal::new("operator-principal").unwrap(),
        entries: [(subject("alice"), ControllerId::new("carol").unwrap())].into(),
    }
}

fn roster_with_bob() -> FirstPartyControlRoster {
    let mut value = roster();
    value
        .entries
        .insert(subject("bob"), ControllerId::new("dave").unwrap());
    value
}

fn snapshot(epoch: &str, affirmative: u32) -> ObservationSnapshot {
    ObservationSnapshot {
        consumer_id: ConsumerId::new("consumer.makeup").unwrap(),
        snapshot_epoch: SnapshotEpoch::new(epoch).unwrap(),
        subjects: vec![subject("alice"), subject("bob")],
        anchors: vec![AnchorDesignation {
            subject: subject("alice"),
            raw_weight: Rational::one(),
        }],
        observations: vec![Observation {
            source: subject("alice"),
            target: subject("bob"),
            dependency: DependencyId::new("review.a.b").unwrap(),
            affirmative,
            adverse: 0,
        }],
        display: Default::default(),
    }
}

fn manifest() -> MechanismManifest {
    snapshot("epoch.1", 2)
        .to_mechanism_manifest(&roster_with_bob())
        .unwrap()
}

/// A structurally valid artifact bound to `manifest_sha256`, with one anchor group carrying
/// the whole restart weight and one traced terminal.
fn artifact(manifest_sha256: &str, mass: Rational) -> ExecutionArtifact {
    ExecutionArtifact {
        schema_version: EXECUTION_ARTIFACT_SCHEMA_VERSION.to_owned(),
        manifest_sha256: manifest_sha256.to_owned(),
        publication_state: "quarantined-internal-experiment".to_owned(),
        production_authorized: false,
        anchor_vector: [("anchor-group:alice".to_owned(), Rational::one())].into(),
        nodes: vec![NodeTerminal {
            subject: subject("bob"),
            value: mass.clone(),
            atoms: vec![TraceAtom {
                mass,
                anchor_group: "anchor-group:alice".to_owned(),
                hops: vec![SourceHopReceipt {
                    source: subject("alice"),
                    target: subject("bob"),
                    influence_principal: "principal:alice".to_owned(),
                    control_disposition: ControlDisposition::KnownIndependent,
                    budget_key: "principal:alice".to_owned(),
                    source_participation_epoch: "participation.alice".to_owned(),
                    source_person_provenance_epoch: "provenance.alice".to_owned(),
                    dependency: DependencyId::new("review.a.b").unwrap(),
                }],
            }],
        }],
        sinks: Vec::new(),
        principal_budget_sinks: Vec::new(),
    }
}

// --------------------------------------------------------------------------
// The suite
// --------------------------------------------------------------------------

#[tokio::test]
async fn rosters_replace_and_journal() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;

    store.put_roster(&roster()).await.unwrap();
    let second = roster_with_bob();
    store.put_roster(&second).await.unwrap();

    let read = store
        .get_roster(&OperatorPrincipal::new("operator-principal").unwrap())
        .await
        .unwrap()
        .unwrap();
    // Replaced whole, not merged: the second roster is exactly what comes back.
    assert_eq!(read, second);

    let journal = store.journal(0, 10).await.unwrap();
    assert_eq!(journal.len(), 2);
    assert_eq!(journal[0].sequence, 1);
    assert_eq!(journal[1].sequence, 2);
    assert!(matches!(
        journal[1].event,
        StoreEvent::RosterReplaced { .. }
    ));

    harness.teardown().await;
}

fn service_snapshot(bytes: &[u8]) -> SealedServiceSnapshot {
    SealedServiceSnapshot {
        snapshot_bytes: bytes.to_vec(),
    }
}

fn digest(letter: char) -> String {
    format!("sha256:{}", letter.to_string().repeat(64))
}

fn operation() -> OperationRecord {
    OperationRecord {
        key: OperationKey {
            client_id: "client.one".to_owned(),
            application_id: "application.one".to_owned(),
            tenant_id: "tenant.one".to_owned(),
            api_major: "v1".to_owned(),
            operation_kind: "consumer-submission".to_owned(),
            idempotency_key: "idem-1".to_owned(),
        },
        operation_id: "operation.1".to_owned(),
        semantic_fingerprint_sha256: digest('b'),
        created_at_unix_seconds: 100,
        result_bytes: b"exact-result-v1".to_vec(),
    }
}

fn history_event(
    event_id: &str,
    tenant_id: &str,
    recorded_at_unix_seconds: u64,
    operation_id: &str,
    kind: BusinessEventKind,
) -> BusinessHistoryEvent {
    BusinessHistoryEvent {
        event_id: event_id.to_owned(),
        schema_version: 1,
        scope: HistoryScope::Tenant {
            tenant_id: tenant_id.to_owned(),
        },
        actor_client_id: "client.one".to_owned(),
        kind,
        target: HistoryTarget {
            resource_type: "registration".to_owned(),
            resource_id: event_id.to_owned(),
            secondary_id: None,
        },
        operation_id: Some(operation_id.to_owned()),
        recorded_at_unix_seconds,
        result_state: "committed".to_owned(),
        summary: BusinessEventSummary {
            label: Some("registration event".to_owned()),
            state: Some("committed".to_owned()),
            idempotency_key: Some(format!("idem-{event_id}")),
            ..BusinessEventSummary::default()
        },
        provenance: "atomic-operation".to_owned(),
        coverage_revision: 0,
        service_revision: 0,
        event_position: 0,
    }
}

/// A filing archive is written with JSON `decision: null`, then the approval transaction must
/// update that same row. PostgreSQL's JSON operators distinguish SQL NULL from JSON null;
/// keeping this as an adapter regression prevents the approval path from turning a valid
/// pending archive into a poisoned service when that predicate is changed accidentally.
#[tokio::test]
async fn registration_archive_pending_row_transitions_to_decision() {
    let harness = required_harness().await;
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-archive-pending-decision").unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let verifying_key = [7_u8; 32];
    let filing_archive = RegistrationArchiveRecord {
        operator_principal: operator.to_string(),
        scope_tenant_id: Some("tenant.one".to_owned()),
        request_id: "request.archive".to_owned(),
        application_id: "application.one".to_owned(),
        key_id: "key.one".to_owned(),
        verifying_key,
        contact: "applicant@example.test".to_owned(),
        subjects: vec!["subject.one".to_owned()],
        filed_at_unix_seconds: now,
        pending_expires_at_unix_seconds: now + 120,
        retention_deadline_unix_seconds: now + 86_400,
        provenance: "atomic-operation".to_owned(),
        coverage_revision: 0,
        decision: None,
    };
    let history_for = |archive, events| BusinessHistoryWrite {
        events,
        retention_before_unix_seconds: 0,
        registration_archive: Some(archive),
    };
    let filing_event = history_event(
        "archive-history-filing",
        "tenant.one",
        now,
        "operation.filing",
        BusinessEventKind::RegistrationFiled,
    );

    store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    let mut filing_operation = operation();
    filing_operation.key.idempotency_key = "idem-filing".to_owned();
    filing_operation.operation_id = "operation.filing".to_owned();
    filing_operation.created_at_unix_seconds = now;
    assert_eq!(
        store
            .put_service_snapshot_and_operation_with_history(
                &operator,
                ServiceOperationWrite {
                    snapshot: &service_snapshot(b"filed"),
                    expected: SnapshotRevision(1),
                    operation: &filing_operation,
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
                &history_for(filing_archive.clone(), vec![filing_event.clone()]),
            )
            .await
            .unwrap(),
        AtomicServiceOperationOutcome::Committed {
            revision: SnapshotRevision(2)
        }
    );

    let decision_is_json_null: bool = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT archive->'decision' = 'null'::jsonb FROM \"{}\".registration_archives \
         WHERE operator_principal = $1 AND request_id = $2",
        harness.schema
    )))
    .bind(operator.as_str())
    .bind("request.archive")
    .fetch_one(&harness.admin)
    .await
    .unwrap();
    assert!(
        decision_is_json_null,
        "filing must persist JSON null decision"
    );

    let decided_archive = RegistrationArchiveRecord {
        retention_deadline_unix_seconds: now + 86_401,
        decision: Some(RegistrationArchiveDecision {
            status: "approved".to_owned(),
            decided_by_client_id: "manager.one".to_owned(),
            decided_at_unix_seconds: now + 1,
            operation_id: "operation.approval".to_owned(),
            reason: None,
            approved_client_id: Some("client.one".to_owned()),
            approved_workload_id: Some("workload.one".to_owned()),
            tenant_id: Some("tenant.one".to_owned()),
        }),
        ..filing_archive.clone()
    };
    let mut rollback_operation = operation();
    rollback_operation.key.idempotency_key = "idem-approval-rollback".to_owned();
    rollback_operation.operation_id = "operation.approval-rollback".to_owned();
    rollback_operation.semantic_fingerprint_sha256 = digest('d');
    rollback_operation.created_at_unix_seconds = now + 1;
    assert!(matches!(
        store
            .put_service_snapshot_and_operation_with_history(
                &operator,
                ServiceOperationWrite {
                    snapshot: &service_snapshot(b"approval-rollback"),
                    expected: SnapshotRevision(2),
                    operation: &rollback_operation,
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
                &history_for(decided_archive.clone(), vec![filing_event.clone()],),
            )
            .await,
        Err(StoreError::IdempotencyConflict { .. })
    ));
    assert_eq!(
        store
            .get_operation(&operator, &rollback_operation.key)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap()
            .revision,
        SnapshotRevision(2)
    );
    let pending_after_rollback = store
        .registration_archives(&operator, "application.one", "key.one", &verifying_key)
        .await
        .unwrap();
    assert_eq!(pending_after_rollback.len(), 1);
    assert_eq!(pending_after_rollback[0], filing_archive);
    let decision_is_still_json_null: bool = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT archive->'decision' = 'null'::jsonb FROM \"{}\".registration_archives \
         WHERE operator_principal = $1 AND request_id = $2",
        harness.schema
    )))
    .bind(operator.as_str())
    .bind("request.archive")
    .fetch_one(&harness.admin)
    .await
    .unwrap();
    assert!(decision_is_still_json_null);

    let mut approval_operation = operation();
    approval_operation.key.idempotency_key = "idem-approval".to_owned();
    approval_operation.operation_id = "operation.approval".to_owned();
    approval_operation.semantic_fingerprint_sha256 = digest('c');
    approval_operation.created_at_unix_seconds = now + 1;
    assert_eq!(
        store
            .put_service_snapshot_and_operation_with_history(
                &operator,
                ServiceOperationWrite {
                    snapshot: &service_snapshot(b"approved"),
                    expected: SnapshotRevision(2),
                    operation: &approval_operation,
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
                &history_for(
                    decided_archive.clone(),
                    vec![history_event(
                        "archive-history-approved",
                        "tenant.one",
                        now + 1,
                        "operation.approval",
                        BusinessEventKind::RegistrationApproved,
                    )],
                ),
            )
            .await
            .unwrap(),
        AtomicServiceOperationOutcome::Committed {
            revision: SnapshotRevision(3)
        }
    );

    let archives = store
        .registration_archives(&operator, "application.one", "key.one", &verifying_key)
        .await
        .unwrap();
    assert_eq!(archives.len(), 1);
    assert_eq!(
        archives[0]
            .decision
            .as_ref()
            .map(|decision| decision.status.as_str()),
        Some("approved")
    );
    assert_eq!(archives[0], decided_archive);

    assert_eq!(
        store
            .get_registration_archive(&operator, "request.archive")
            .await
            .unwrap(),
        Some(decided_archive.clone())
    );
    assert!(
        store
            .get_registration_archive(&operator, "request.missing")
            .await
            .unwrap()
            .is_none()
    );
    let other = OperatorPrincipal::new("operator-archive-other").unwrap();
    assert!(
        store
            .get_registration_archive(&other, "request.archive")
            .await
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        store.get_registration_archive(&operator, "").await,
        Err(StoreError::RecordRefused { .. })
    ));
    // JSON metadata must agree with both lookup identity and the indexed tenant scope.
    for (field, value) in [
        ("operator_principal", "operator-other"),
        ("request_id", "request-other"),
        ("scope_tenant_id", "tenant-other"),
    ] {
        let mut corrupt = serde_json::to_value(&decided_archive).unwrap();
        corrupt[field] = serde_json::json!(value);
        sqlx::query(AssertSqlSafe(format!(
            "UPDATE \"{}\".registration_archives SET archive = $1 WHERE operator_principal = $2 AND request_id = $3",
            harness.schema,
        )))
        .bind(corrupt).bind(operator.as_str()).bind("request.archive")
        .execute(&harness.admin).await.unwrap();
        assert!(
            matches!(
                store
                    .get_registration_archive(&operator, "request.archive")
                    .await,
                Err(StoreError::Backend { .. })
            ),
            "{field}"
        );
    }

    harness.teardown().await;
}

/// Identity adjudication writes (Phase A) commit three new business-history kinds. They must
/// persist and filter in PostgreSQL exactly as in the reference adapter.
#[tokio::test]
async fn identity_adjudication_history_kinds_persist_and_filter_like_memory() {
    let harness = required_harness().await;
    let postgres = &harness.store;
    let memory = ratahq_store::InMemoryStore::new();
    let operator = OperatorPrincipal::new("operator-identity-history").unwrap();
    let kinds = [
        (
            BusinessEventKind::IdentityCaseOpened,
            "identity-resolution-case-open",
        ),
        (
            BusinessEventKind::IdentityCaseClosed,
            "identity-resolution-case-close",
        ),
        (
            BusinessEventKind::IdentityPersonCanonicalized,
            "identity-person-canonicalize",
        ),
        (
            BusinessEventKind::IdentityPersonCompromised,
            "identity-person-compromise",
        ),
        (
            BusinessEventKind::IdentityProposalFiled,
            "identity-proposal-file",
        ),
        (
            BusinessEventKind::IdentityProposalApproved,
            "identity-proposal-approve",
        ),
        (
            BusinessEventKind::IdentityProposalWithdrawn,
            "identity-proposal-withdraw",
        ),
        (
            BusinessEventKind::IdentityProposalRefused,
            "identity-proposal-refuse",
        ),
        (
            BusinessEventKind::IdentityProviderRouteRegistered,
            "identity-provider-route-register",
        ),
        (
            BusinessEventKind::IdentityProviderRouteKeysRotated,
            "identity-provider-route-rotate-keys",
        ),
        (
            BusinessEventKind::IdentityProviderRouteWithdrawn,
            "identity-provider-route-withdraw",
        ),
        (
            BusinessEventKind::IdentityInvitationRedeemed,
            "identity-invitation-redeem",
        ),
        (
            BusinessEventKind::IdentityInvitationIssued,
            "identity-invitation-issue",
        ),
        (BusinessEventKind::SubjectLeft, "subject-leave"),
        (
            BusinessEventKind::SubjectBindingLinked,
            "subject-binding-link",
        ),
        (
            BusinessEventKind::SubjectBindingUnlinked,
            "subject-binding-unlink",
        ),
        (
            BusinessEventKind::SubjectRecoveryCodesEnrolled,
            "subject-recovery-codes-enroll",
        ),
        (
            BusinessEventKind::SubjectRecoveryBegun,
            "subject-recovery-begin",
        ),
        (
            BusinessEventKind::SubjectRecoveryContested,
            "subject-recovery-contest",
        ),
        (
            BusinessEventKind::IdentityRecoveryCompleted,
            "identity-recovery-complete",
        ),
    ];
    let events = kinds
        .iter()
        .enumerate()
        .map(|(index, (kind, operation_kind))| {
            let mut event = history_event(
                &format!("identity-history-{index}"),
                "tenant.one",
                200 + index as u64,
                &format!("operation.identity.{index}"),
                *kind,
            );
            event.target = HistoryTarget {
                resource_type: (*operation_kind).to_owned(),
                resource_id: "subject.one".to_owned(),
                secondary_id: Some("case.one".to_owned()),
            };
            event
        })
        .collect::<Vec<_>>();
    let snapshot = service_snapshot(b"identity-history-snapshot");
    postgres
        .put_service_snapshot(&operator, &snapshot, None)
        .await
        .unwrap();
    memory
        .put_service_snapshot(&operator, &snapshot, None)
        .await
        .unwrap();
    postgres
        .append_business_history(&operator, &events, 0)
        .await
        .unwrap();
    memory
        .append_business_history(&operator, &events, 0)
        .await
        .unwrap();
    for (kind, _) in kinds {
        let query = BusinessHistoryQuery {
            scope: HistoryScope::Tenant {
                tenant_id: "tenant.one".to_owned(),
            },
            cursor_position: None,
            upper_revision: None,
            limit: 10,
            kind: Some(kind),
            state: None,
            from_unix_seconds: None,
            to_unix_seconds: None,
            identifier: None,
            retention_before_unix_seconds: 0,
        };
        let page = postgres.business_history(&operator, &query).await.unwrap();
        assert_eq!(
            page,
            memory.business_history(&operator, &query).await.unwrap()
        );
        assert_eq!(page.events.len(), 1, "{kind:?}");
        assert_eq!(page.events[0].kind, kind);
        assert_eq!(
            page.events[0].target.secondary_id.as_deref(),
            Some("case.one")
        );
    }
    harness.teardown().await;
}

#[tokio::test]
async fn business_history_identifier_search_is_literal_across_adapters_and_pages() {
    let harness = required_harness().await;
    let postgres = &harness.store;
    let memory = ratahq_store::InMemoryStore::new();
    let operator = OperatorPrincipal::new("operator-history-literal").unwrap();
    let other = OperatorPrincipal::new("operator-history-other").unwrap();
    let samples = [
        ("under_1", "underX1"),
        ("percent%2", "percentX2"),
        (r"slash\_3", "slash_3"),
        ("名前_猫4", "名前X猫4"),
    ];
    let mut events = Vec::new();
    for (field, _) in ["event", "primary", "secondary", "idempotency"]
        .iter()
        .enumerate()
    {
        for (case, (needle, decoy)) in samples.iter().enumerate() {
            for (label, value) in [("match", needle), ("decoy", decoy)] {
                let mut event = history_event(
                    &format!("history-{field}-{case}-{label}"),
                    "tenant.one",
                    200,
                    "operation.literal",
                    BusinessEventKind::RegistrationFiled,
                );
                event.scope = HistoryScope::Workload {
                    client_id: "client.one".to_owned(),
                    application_id: "application.one".to_owned(),
                    tenant_id: "tenant.one".to_owned(),
                };
                event.target.resource_id = "resource-unrelated".to_owned();
                event.summary.idempotency_key = None;
                match field {
                    0 => event.event_id.push_str(&format!("-{value}")),
                    1 => event.target.resource_id = (*value).to_owned(),
                    2 => event.target.secondary_id = Some((*value).to_owned()),
                    _ => event.summary.idempotency_key = Some((*value).to_owned()),
                }
                events.push(event);
            }
        }
    }
    let mut foreign = events[0].clone();
    foreign.event_id = "foreign-history-under_1".to_owned();
    foreign.scope = HistoryScope::Tenant {
        tenant_id: "tenant.other".to_owned(),
    };
    events.push(foreign);
    let mut expired = events[0].clone();
    expired.event_id = "expired-history-under_1".to_owned();
    expired.recorded_at_unix_seconds = 100;
    events.push(expired);
    let mut other_workload = events[0].clone();
    other_workload.event_id = "other-workload-under_1".to_owned();
    other_workload.scope = HistoryScope::Workload {
        client_id: "client.other".to_owned(),
        application_id: "application.other".to_owned(),
        tenant_id: "tenant.one".to_owned(),
    };
    events.push(other_workload);
    for principal in [&operator, &other] {
        let snapshot = service_snapshot(b"literal-history-snapshot");
        postgres
            .put_service_snapshot(principal, &snapshot, None)
            .await
            .unwrap();
        memory
            .put_service_snapshot(principal, &snapshot, None)
            .await
            .unwrap();
    }
    postgres
        .append_business_history(&operator, &events, 0)
        .await
        .unwrap();
    memory
        .append_business_history(&operator, &events, 0)
        .await
        .unwrap();
    postgres
        .append_business_history(&other, &events[..1], 0)
        .await
        .unwrap();
    memory
        .append_business_history(&other, &events[..1], 0)
        .await
        .unwrap();
    let base = BusinessHistoryQuery {
        scope: HistoryScope::Workload {
            client_id: "client.one".to_owned(),
            application_id: "application.one".to_owned(),
            tenant_id: "tenant.one".to_owned(),
        },
        cursor_position: None,
        upper_revision: None,
        limit: 1,
        kind: Some(BusinessEventKind::RegistrationFiled),
        state: Some("committed".to_owned()),
        from_unix_seconds: Some(150),
        to_unix_seconds: Some(250),
        identifier: None,
        retention_before_unix_seconds: 150,
    };
    for needle in [
        "",
        "under_1",
        "percent%2",
        r"slash\_3",
        "名前_猫4",
        "%",
        "\\",
        "UNDER_1",
        "no-such-identifier",
    ] {
        let mut query = BusinessHistoryQuery {
            identifier: Some(needle.to_owned()),
            ..base.clone()
        };
        let expected = events
            .iter()
            .filter(|event| {
                event.event_id.starts_with("history-")
                    && (event.event_id.contains(needle)
                        || event.target.resource_id.contains(needle)
                        || event
                            .target
                            .secondary_id
                            .as_ref()
                            .is_some_and(|value| value.contains(needle))
                        || event
                            .summary
                            .idempotency_key
                            .as_ref()
                            .is_some_and(|value| value.contains(needle)))
            })
            .map(|event| event.event_id.clone())
            .collect::<Vec<_>>();
        let mut actual = Vec::new();
        loop {
            let reference = memory.business_history(&operator, &query).await.unwrap();
            let page = postgres.business_history(&operator, &query).await.unwrap();
            assert_eq!(
                page, reference,
                "needle {needle:?}, cursor {:?}",
                query.cursor_position
            );
            actual.extend(page.events.iter().map(|event| event.event_id.clone()));
            let Some(cursor) = page.next_cursor_position else {
                break;
            };
            assert!(cursor > query.cursor_position.unwrap_or(0));
            query.cursor_position = Some(cursor);
            query.upper_revision = Some(page.upper_revision);
        }
        assert_eq!(actual, expected, "{needle:?}");
        assert_eq!(
            actual.len(),
            match needle {
                "" => 32,
                "UNDER_1" | "no-such-identifier" => 0,
                _ => 4,
            }
        );
    }
    // Null identifier includes rows with null secondary/idempotency fields. Tenant lists
    // include the other local workload, while revision/kind/state/retention filters persist.
    let tenant_query = BusinessHistoryQuery {
        scope: HistoryScope::Tenant {
            tenant_id: "tenant.one".to_owned(),
        },
        limit: 100,
        ..base.clone()
    };
    let page = postgres
        .business_history(&operator, &tenant_query)
        .await
        .unwrap();
    assert_eq!(
        page,
        memory
            .business_history(&operator, &tenant_query)
            .await
            .unwrap()
    );
    assert_eq!(page.events.len(), 33);
    for query in [
        BusinessHistoryQuery {
            upper_revision: Some(0),
            ..base.clone()
        },
        BusinessHistoryQuery {
            kind: Some(BusinessEventKind::RegistrationApproved),
            ..base.clone()
        },
        BusinessHistoryQuery {
            state: Some("refused".to_owned()),
            ..base
        },
    ] {
        let page = postgres.business_history(&operator, &query).await.unwrap();
        assert_eq!(
            page,
            memory.business_history(&operator, &query).await.unwrap()
        );
        assert!(page.events.is_empty());
    }
    harness.teardown().await;
}

/// A selective filter must not make one page walk the whole tenant history: each page examines
/// at most `MAX_BUSINESS_HISTORY_SCAN_WINDOW` tenant rows, may come back short or empty with a
/// continuation cursor, and the concatenated pages still equal the reference adapter's matches.
#[tokio::test]
async fn business_history_selective_filters_page_through_bounded_scan_windows() {
    let harness = required_harness().await;
    let postgres = &harness.store;
    let memory = ratahq_store::InMemoryStore::new();
    let operator = OperatorPrincipal::new("operator-history-scan-window").unwrap();
    let window = ratahq_store::MAX_BUSINESS_HISTORY_SCAN_WINDOW;
    let mut events = Vec::new();
    for index in 0..(2 * window + 50) {
        let foreign = index % 7 == 3;
        let mut event = history_event(
            &format!("window-{index}"),
            if foreign {
                "tenant.window.other"
            } else {
                "tenant.window"
            },
            200,
            "operation.window",
            if index % 500 == 499 {
                BusinessEventKind::LifecycleChanged
            } else {
                BusinessEventKind::ClaimSubmitted
            },
        );
        if index == 1_234 || index == 2 * window + 10 {
            event.summary.idempotency_key = Some(format!("needle-{index}"));
        }
        events.push(event);
    }
    let snapshot = service_snapshot(b"history-scan-window-snapshot");
    postgres
        .put_service_snapshot(&operator, &snapshot, None)
        .await
        .unwrap();
    memory
        .put_service_snapshot(&operator, &snapshot, None)
        .await
        .unwrap();
    for chunk in events.chunks(400) {
        postgres
            .append_business_history(&operator, chunk, 0)
            .await
            .unwrap();
        memory
            .append_business_history(&operator, chunk, 0)
            .await
            .unwrap();
    }
    let base = BusinessHistoryQuery {
        scope: HistoryScope::Tenant {
            tenant_id: "tenant.window".to_owned(),
        },
        cursor_position: None,
        upper_revision: None,
        limit: 20,
        kind: None,
        state: None,
        from_unix_seconds: None,
        to_unix_seconds: None,
        identifier: None,
        retention_before_unix_seconds: 0,
    };
    let tenant_rows = events
        .iter()
        .filter(|event| event.scope.tenant_id() == "tenant.window")
        .count();
    for (query, expected) in [
        (
            BusinessHistoryQuery {
                identifier: Some("needle".to_owned()),
                ..base.clone()
            },
            vec![
                "window-1234".to_owned(),
                format!("window-{}", 2 * window + 10),
            ],
        ),
        (
            BusinessHistoryQuery {
                identifier: Some("no-such-identifier".to_owned()),
                ..base.clone()
            },
            Vec::new(),
        ),
        (
            BusinessHistoryQuery {
                kind: Some(BusinessEventKind::LifecycleChanged),
                ..base.clone()
            },
            events
                .iter()
                .filter(|event| {
                    event.scope.tenant_id() == "tenant.window"
                        && event.kind == BusinessEventKind::LifecycleChanged
                })
                .map(|event| event.event_id.clone())
                .collect(),
        ),
    ] {
        let mut query = query;
        let mut actual = Vec::new();
        let mut pages = 0;
        loop {
            let reference = memory.business_history(&operator, &query).await.unwrap();
            let page = postgres.business_history(&operator, &query).await.unwrap();
            assert_eq!(page, reference, "cursor {:?}", query.cursor_position);
            pages += 1;
            actual.extend(page.events.iter().map(|event| event.event_id.clone()));
            let Some(cursor) = page.next_cursor_position else {
                break;
            };
            assert!(cursor > query.cursor_position.unwrap_or(0));
            query.cursor_position = Some(cursor);
            query.upper_revision = Some(page.upper_revision);
        }
        assert_eq!(actual, expected, "{:?}", query.identifier);
        assert!(pages <= tenant_rows.div_ceil(window) + 1, "{pages} pages");
    }
    let first = postgres
        .business_history(
            &operator,
            &BusinessHistoryQuery {
                identifier: Some("no-such-identifier".to_owned()),
                ..base.clone()
            },
        )
        .await
        .unwrap();
    assert!(first.events.is_empty());
    assert!(first.next_cursor_position.is_some());
    harness.teardown().await;
}

#[tokio::test]
async fn operation_history_backfill_pages_by_stable_cursor_against_postgres() {
    let harness = required_harness().await;
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-history-backfill-pg").unwrap();
    store
        .put_service_snapshot(&operator, &service_snapshot(b"backfill-genesis"), None)
        .await
        .unwrap();
    let make_operation = |suffix: &str, created_at_unix_seconds: u64| {
        let mut value = operation();
        value.key.client_id = "client-history-backfill".to_owned();
        value.key.application_id = "application-history-backfill".to_owned();
        value.key.tenant_id = "tenant-history-backfill".to_owned();
        value.key.operation_kind = "backfill-test".to_owned();
        value.key.idempotency_key = format!("idem-backfill-{suffix}");
        value.operation_id = format!("operation-backfill-{suffix}");
        value.created_at_unix_seconds = created_at_unix_seconds;
        value.result_bytes = format!("result-backfill-{suffix}").into_bytes();
        value
    };
    let operations = [
        make_operation("a", 100),
        make_operation("b", 100),
        make_operation("c", 101),
    ];
    for (index, value) in operations.iter().enumerate() {
        store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &service_snapshot(format!("backfill-state-{}", index + 2).as_bytes()),
                    expected: SnapshotRevision(index as u64 + 1),
                    operation: value,
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
            )
            .await
            .unwrap();
    }
    let first = store
        .list_operations_for_history_backfill(&operator, None, None, 2)
        .await
        .unwrap();
    assert_eq!(
        first
            .iter()
            .map(|value| value.operation_id.as_str())
            .collect::<Vec<_>>(),
        ["operation-backfill-a", "operation-backfill-b"]
    );
    let second = store
        .list_operations_for_history_backfill(
            &operator,
            Some(first[1].created_at_unix_seconds),
            Some(&first[1].operation_id),
            2,
        )
        .await
        .unwrap();
    assert_eq!(
        second
            .iter()
            .map(|value| value.operation_id.as_str())
            .collect::<Vec<_>>(),
        ["operation-backfill-c"]
    );
    assert!(matches!(
        store
            .list_operations_for_history_backfill(
                &operator,
                None,
                None,
                ratahq_store::MAX_OPERATION_HISTORY_BACKFILL_PAGE + 1,
            )
            .await,
        Err(StoreError::RecordRefused { .. })
    ));
    assert!(matches!(
        store
            .list_operations_for_history_backfill(&operator, None, Some("operation-backfill-a"), 2)
            .await,
        Err(StoreError::RecordRefused { .. })
    ));
    harness.teardown().await;
}

#[tokio::test]
async fn business_history_reads_apply_retention_cutoff_against_postgres() {
    let harness = required_harness().await;
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-history-retention-pg").unwrap();
    let old = history_event(
        "history-retention-old",
        "tenant-history-retention-pg",
        100,
        "operation-history-old",
        BusinessEventKind::ClaimSubmitted,
    );
    let current = history_event(
        "history-retention-current",
        "tenant-history-retention-pg",
        200,
        "operation-history-current",
        BusinessEventKind::LifecycleChanged,
    );
    store
        .put_service_snapshot(&operator, &service_snapshot(b"history-revision"), None)
        .await
        .unwrap();
    store
        .append_business_history(&operator, &[old.clone(), current.clone()], 0)
        .await
        .unwrap();
    let query = BusinessHistoryQuery {
        scope: HistoryScope::Tenant {
            tenant_id: "tenant-history-retention-pg".to_owned(),
        },
        cursor_position: None,
        upper_revision: None,
        limit: 50,
        kind: None,
        state: None,
        from_unix_seconds: None,
        to_unix_seconds: None,
        identifier: None,
        retention_before_unix_seconds: 150,
    };
    let page = store.business_history(&operator, &query).await.unwrap();
    assert_eq!(page.retention_before_unix_seconds, 150);
    assert_eq!(page.events.len(), 1);
    assert_eq!(page.events[0].event_id, current.event_id);
    assert_eq!(page.events[0].event_position, 2);
    assert_eq!(page.events[0].coverage_revision, 1);
    assert!(
        store
            .business_history_detail(&operator, &query.scope, &old.event_id, 150)
            .await
            .unwrap()
            .is_none()
    );
    let detail = match store
        .business_history_detail(&operator, &query.scope, &current.event_id, 150)
        .await
        .unwrap()
    {
        Some(detail) => detail,
        None => panic!("retained PostgreSQL history detail is missing"),
    };
    assert_eq!(detail.event_id, current.event_id);
    assert_eq!(detail.event_position, 2);
    let purging = history_event(
        "history-retention-purging",
        "tenant-history-retention-pg",
        300,
        "operation-history-purging",
        BusinessEventKind::LifecycleChanged,
    );
    store
        .append_business_history(&operator, std::slice::from_ref(&purging), 250)
        .await
        .unwrap();
    assert!(
        store
            .business_history_detail(&operator, &query.scope, &old.event_id, 0)
            .await
            .unwrap()
            .is_none()
    );
    let after_purge = history_event(
        "history-retention-after-purge",
        "tenant-history-retention-pg",
        400,
        "operation-history-after-purge",
        BusinessEventKind::LifecycleChanged,
    );
    store
        .append_business_history(&operator, std::slice::from_ref(&after_purge), 0)
        .await
        .unwrap();
    let resumed = store
        .business_history(
            &operator,
            &BusinessHistoryQuery {
                cursor_position: Some(3),
                retention_before_unix_seconds: 0,
                ..query.clone()
            },
        )
        .await
        .unwrap();
    assert_eq!(resumed.events.len(), 1);
    assert_eq!(resumed.events[0].event_id, after_purge.event_id);
    assert_eq!(resumed.events[0].event_position, 4);
    harness.teardown().await;
}

#[tokio::test]
async fn history_batch_conflict_rolls_back_events_and_cursor_reservation() {
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("history-reservation-rollback").unwrap();
    let event = history_event(
        "history-reserved-event",
        "tenant-history-reservation",
        100,
        "operation-history-reservation",
        BusinessEventKind::ClaimSubmitted,
    );
    let result = harness
        .store
        .append_business_history(&operator, &[event.clone(), event.clone()], 0)
        .await;
    assert!(
        matches!(result, Err(StoreError::IdempotencyConflict { key }) if key == event.event_id)
    );
    let scope = HistoryScope::Tenant {
        tenant_id: "tenant-history-reservation".to_owned(),
    };
    assert!(
        harness
            .store
            .business_history_detail(&operator, &scope, &event.event_id, 0)
            .await
            .unwrap()
            .is_none()
    );
    harness
        .store
        .append_business_history(&operator, std::slice::from_ref(&event), 0)
        .await
        .unwrap();
    let stored = harness
        .store
        .business_history_detail(&operator, &scope, &event.event_id, 0)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        stored.event_position, 1,
        "failed batch must not consume positions"
    );
    let mut fresh = event.clone();
    fresh.event_id = "fresh-around-conflict".to_owned();
    let mut later = event.clone();
    later.event_id = "later-around-conflict".to_owned();
    let result = harness
        .store
        .append_business_history(&operator, &[fresh.clone(), event.clone(), later.clone()], 0)
        .await;
    assert!(
        matches!(result, Err(StoreError::IdempotencyConflict { key }) if key == event.event_id)
    );
    for item in [&fresh, &later] {
        assert!(
            harness
                .store
                .business_history_detail(&operator, &scope, &item.event_id, 0)
                .await
                .unwrap()
                .is_none()
        );
    }
    harness
        .store
        .append_business_history(&operator, &[fresh.clone(), later.clone()], 0)
        .await
        .unwrap();
    for (item, position) in [(&fresh, 2), (&later, 3)] {
        assert_eq!(
            harness
                .store
                .business_history_detail(&operator, &scope, &item.event_id, 0)
                .await
                .unwrap()
                .unwrap()
                .event_position,
            position
        );
    }
    harness.teardown().await;
}

#[tokio::test]
async fn atomic_history_retention_sees_new_rows_in_every_projection_path() {
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("history-retention-paths").unwrap();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    let scope = HistoryScope::Tenant {
        tenant_id: "history-retention-tenant".to_owned(),
    };
    let mut previous_records = 0;
    // Missing partition, fresh claim, existing claim, and no contribution.
    for (index, key) in [Some("seed"), Some("fresh"), Some("seed"), None]
        .into_iter()
        .enumerate()
    {
        let revision = index as u64 + 1;
        let records = key
            .map(|key| vec![projection_claim(key, "scope", 100)])
            .unwrap_or_default();
        let mut next = operation();
        next.key.idempotency_key = format!("history-retention-{index}");
        next.operation_id = next.key.idempotency_key.clone();
        let events: Vec<_> = [50, 200, 200]
            .into_iter()
            .enumerate()
            .map(|(offset, time)| {
                history_event(
                    &format!("history-{index}-{offset}"),
                    "history-retention-tenant",
                    time,
                    &next.operation_id,
                    BusinessEventKind::ClaimSubmitted,
                )
            })
            .collect();
        harness
            .store
            .put_service_snapshot_and_operation_with_history(
                &operator,
                ServiceOperationWrite {
                    snapshot: &service_snapshot(b"committed"),
                    expected: SnapshotRevision(revision),
                    operation: &next,
                    prune_before_unix_seconds: 0,
                    records: &records,
                    expected_record_count: previous_records,
                },
                &BusinessHistoryWrite {
                    events: events.clone(),
                    retention_before_unix_seconds: 100,
                    registration_archive: None,
                },
            )
            .await
            .unwrap();
        previous_records += records.len() as u64;
        assert!(
            harness
                .store
                .business_history_detail(&operator, &scope, &events[0].event_id, 0)
                .await
                .unwrap()
                .is_none(),
            "newly inserted expired row must already be physically purged"
        );
        for (offset, source) in events.iter().enumerate().skip(1) {
            let mut expected = source.clone();
            expected.event_position = index as u64 * 3 + offset as u64 + 1;
            expected.service_revision = revision + 1;
            expected.coverage_revision = revision + 1;
            assert_eq!(
                harness
                    .store
                    .business_history_detail(&operator, &scope, &source.event_id, 0)
                    .await
                    .unwrap(),
                Some(expected)
            );
        }
        let high_water: i64 = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT event_position FROM \"{}\".business_history_high_water WHERE operator_principal = $1",
            harness.schema))).bind(operator.as_str()).fetch_one(&harness.admin).await.unwrap();
        assert_eq!(high_water, (index as i64 + 1) * 3);
    }
    harness.teardown().await;
}

#[tokio::test]
async fn history_cursor_exhaustion_refuses_without_partial_append() {
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("history-reservation-exhaustion").unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO \"{}\".business_history_high_water VALUES ($1, $2)",
        harness.schema
    )))
    .bind(operator.to_string())
    .bind(i64::MAX - 1)
    .execute(&harness.admin)
    .await
    .unwrap();
    let first = history_event(
        "history-final-position",
        "tenant-history-exhaustion",
        100,
        "operation-history-final",
        BusinessEventKind::ClaimSubmitted,
    );
    let second = history_event(
        "history-past-final-position",
        "tenant-history-exhaustion",
        100,
        "operation-history-past-final",
        BusinessEventKind::ClaimSubmitted,
    );
    let result = harness
        .store
        .append_business_history(&operator, &[first.clone(), second.clone()], 0)
        .await;
    assert!(
        matches!(result, Err(StoreError::Backend { reason }) if reason.contains("numbering is exhausted"))
    );
    harness
        .store
        .append_business_history(&operator, std::slice::from_ref(&first), 0)
        .await
        .unwrap();
    let scope = HistoryScope::Tenant {
        tenant_id: "tenant-history-exhaustion".to_owned(),
    };
    let stored = harness
        .store
        .business_history_detail(&operator, &scope, &first.event_id, 0)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.event_position, i64::MAX as u64);
    harness
        .store
        .append_business_history(&operator, &[], 0)
        .await
        .unwrap();
    let result = harness
        .store
        .append_business_history(&operator, std::slice::from_ref(&second), 0)
        .await;
    assert!(
        matches!(result, Err(StoreError::Backend { reason }) if reason.contains("numbering is exhausted"))
    );
    assert!(
        harness
            .store
            .business_history_detail(&operator, &scope, &second.event_id, 0)
            .await
            .unwrap()
            .is_none()
    );
    harness.teardown().await;
}

#[tokio::test]
async fn concurrent_history_appends_recover_legacy_fence_without_reusing_positions() {
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("history-reservation-concurrency").unwrap();
    let events: Vec<_> = (0..3)
        .map(|index| {
            history_event(
                &format!("history-concurrent-{index}"),
                "tenant-history-concurrency",
                100,
                &format!("operation-history-concurrent-{index}"),
                BusinessEventKind::ClaimSubmitted,
            )
        })
        .collect();
    harness
        .store
        .append_business_history(&operator, &events[..1], 0)
        .await
        .unwrap();
    // Model a pre-fence operator; initialization must start after its retained history.
    sqlx::query(AssertSqlSafe(format!(
        "DELETE FROM \"{}\".business_history_high_water WHERE operator_principal = $1",
        harness.schema
    )))
    .bind(operator.to_string())
    .execute(&harness.admin)
    .await
    .unwrap();
    let (left, right) = tokio::join!(
        harness
            .store
            .append_business_history(&operator, &events[1..2], 0),
        harness
            .store
            .append_business_history(&operator, &events[2..3], 0),
    );
    left.unwrap();
    right.unwrap();
    let scope = HistoryScope::Tenant {
        tenant_id: "tenant-history-concurrency".to_owned(),
    };
    let mut positions = Vec::new();
    for event in &events {
        positions.push(
            harness
                .store
                .business_history_detail(&operator, &scope, &event.event_id, 0)
                .await
                .unwrap()
                .unwrap()
                .event_position,
        );
    }
    positions.sort_unstable();
    assert_eq!(positions, [1, 2, 3]);
    harness.teardown().await;
}

/// The atomic write path row-locks the operator's service snapshot with `SELECT ... FOR UPDATE`
/// while the owning service holds its mutex. A lock held by another session must fail that
/// write closed within the pool's `lock_timeout` (SQLSTATE 55P03, not retried), not wait
/// forever; once the other session releases it the same store writes normally.
#[tokio::test]
async fn service_snapshot_row_lock_wait_is_bounded_and_fails_closed() {
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("lock-wait-bound").unwrap();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();

    let mut blocker = harness.admin.begin().await.unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "SELECT revision FROM \"{}\".service_snapshots WHERE operator_principal = $1 FOR UPDATE",
        harness.schema
    )))
    .bind(operator.to_string())
    .fetch_one(&mut *blocker)
    .await
    .unwrap();

    let started = std::time::Instant::now();
    let blocked = tokio::time::timeout(
        std::time::Duration::from_secs(20),
        harness.store.put_service_snapshot_and_operation(
            &operator,
            ServiceOperationWrite {
                snapshot: &service_snapshot(b"blocked-write"),
                expected: SnapshotRevision(1),
                operation: &operation(),
                prune_before_unix_seconds: 0,
                records: &[],
                expected_record_count: 0,
            },
        ),
    )
    .await
    .unwrap_or_else(|_| {
        panic!("a row-lock wait must be bounded by lock_timeout, not wait indefinitely")
    });
    let elapsed = started.elapsed();
    // The lock wait fails inside the transaction, before COMMIT is sent: proven not committed.
    match blocked {
        Err(StoreError::NotCommitted { reason }) => assert!(
            reason.contains("55P03") && !reason.contains("retryable"),
            "lock timeout must fail closed without retry: {reason}"
        ),
        other => panic!("expected a lock-timeout pre-commit refusal, got {other:?}"),
    }
    assert!(
        elapsed < std::time::Duration::from_secs(10),
        "lock wait took {elapsed:?}"
    );
    blocker.rollback().await.unwrap();

    assert_eq!(
        harness
            .store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &service_snapshot(b"released-write"),
                    expected: SnapshotRevision(1),
                    operation: &operation(),
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
            )
            .await
            .unwrap(),
        AtomicServiceOperationOutcome::Committed {
            revision: SnapshotRevision(2)
        },
    );

    harness.teardown().await;
}

/// The serving pool's session bounds must be in force on the connections the store actually
/// uses. Admin-installed triggers on `journal` run inside the store's own write: one records
/// the session's settings, the other sleeps past `statement_timeout`, which must fail the write
/// closed with SQLSTATE 57014 after exactly one attempt.
#[tokio::test]
async fn serving_sessions_apply_bounds_and_statement_timeout_fails_closed_without_retry() {
    let harness = required_harness().await;
    let schema = harness.schema.clone();
    let operator = OperatorPrincipal::new("session-bounds").unwrap();
    for statement in [
        format!(
            "CREATE TABLE \"{schema}\".observed_settings (name TEXT NOT NULL, value TEXT NOT NULL)"
        ),
        format!(
            "CREATE FUNCTION \"{schema}\".observe_session() RETURNS trigger LANGUAGE plpgsql AS $$ \
             BEGIN \
               INSERT INTO \"{schema}\".observed_settings \
               SELECT name, current_setting(name) FROM unnest(ARRAY['statement_timeout', \
                 'lock_timeout', 'idle_in_transaction_session_timeout']) AS name; \
               RETURN NEW; \
             END $$"
        ),
        format!(
            "CREATE TRIGGER observe_session BEFORE INSERT ON \"{schema}\".journal \
             FOR EACH ROW EXECUTE FUNCTION \"{schema}\".observe_session()"
        ),
    ] {
        sqlx::query(AssertSqlSafe(statement))
            .execute(&harness.admin)
            .await
            .unwrap();
    }
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    let observed: Vec<(String, String)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT DISTINCT name, value FROM \"{schema}\".observed_settings ORDER BY name"
    )))
    .fetch_all(&harness.admin)
    .await
    .unwrap();
    assert_eq!(
        observed,
        [
            (
                "idle_in_transaction_session_timeout".to_owned(),
                "10s".to_owned()
            ),
            ("lock_timeout".to_owned(), "2s".to_owned()),
            ("statement_timeout".to_owned(), "15s".to_owned()),
        ],
        "pooled serving sessions must carry the configured bounds"
    );

    for statement in [
        format!("DROP TRIGGER observe_session ON \"{schema}\".journal"),
        format!(
            "CREATE FUNCTION \"{schema}\".stall_session() RETURNS trigger LANGUAGE plpgsql AS $$ \
             BEGIN PERFORM pg_sleep(16); RETURN NEW; END $$"
        ),
        format!(
            "CREATE TRIGGER stall_session BEFORE INSERT ON \"{schema}\".journal \
             FOR EACH ROW EXECUTE FUNCTION \"{schema}\".stall_session()"
        ),
    ] {
        sqlx::query(AssertSqlSafe(statement))
            .execute(&harness.admin)
            .await
            .unwrap();
    }
    let started = std::time::Instant::now();
    let stalled = tokio::time::timeout(
        std::time::Duration::from_secs(60),
        harness.store.put_service_snapshot(
            &operator,
            &service_snapshot(b"stalled-write"),
            Some(SnapshotRevision(1)),
        ),
    )
    .await
    .unwrap_or_else(|_| panic!("a stalled statement must be bounded by statement_timeout"));
    let elapsed = started.elapsed();
    // The stalled statement is cancelled before COMMIT is sent: proven not committed.
    match stalled {
        Err(StoreError::NotCommitted { reason }) => assert!(
            reason.contains("57014") && !reason.contains("retryable"),
            "statement timeout must fail closed without retry: {reason}"
        ),
        other => panic!("expected a statement-timeout pre-commit refusal, got {other:?}"),
    }
    // One attempt: at least one full bound, and well short of a second.
    assert!(
        elapsed >= std::time::Duration::from_secs(14)
            && elapsed < std::time::Duration::from_secs(28),
        "statement timeout took {elapsed:?}"
    );

    sqlx::query(AssertSqlSafe(format!(
        "DROP TRIGGER stall_session ON \"{schema}\".journal"
    )))
    .execute(&harness.admin)
    .await
    .unwrap();
    assert_eq!(
        harness
            .store
            .put_service_snapshot(
                &operator,
                &service_snapshot(b"after-timeout"),
                Some(SnapshotRevision(1))
            )
            .await
            .unwrap(),
        SnapshotRevision(2),
        "the timed-out write must have left no partial state"
    );

    harness.teardown().await;
}

#[tokio::test]
async fn service_snapshot_is_the_only_revision_authority() {
    let harness = required_harness().await;
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-principal").unwrap();
    assert!(
        store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .is_none()
    );
    let first = service_snapshot(b"complete\x00service\xffone");
    assert_eq!(
        store
            .put_service_snapshot(&operator, &first, None)
            .await
            .unwrap(),
        SnapshotRevision(1)
    );
    let stored = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.snapshot, first);
    assert_eq!(stored.revision, SnapshotRevision(1));
    let second = service_snapshot(b"complete-service-two");
    assert_eq!(
        store
            .put_service_snapshot(&operator, &second, Some(SnapshotRevision(1)))
            .await
            .unwrap(),
        SnapshotRevision(2)
    );
    let journal = store.journal(0, 100).await.unwrap();
    assert_eq!(
        store
            .put_service_snapshot(&operator, &first, Some(SnapshotRevision(1)))
            .await,
        Err(StoreError::RevisionConflict {
            expected: Some(1),
            found: Some(2)
        })
    );
    assert_eq!(
        store.put_service_snapshot(&operator, &first, None).await,
        Err(StoreError::RevisionConflict {
            expected: None,
            found: Some(2)
        })
    );
    let stored = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.snapshot, second);
    assert_eq!(stored.revision, SnapshotRevision(2));
    assert_eq!(store.journal(0, 100).await.unwrap(), journal);
    harness.teardown().await;
}

fn projection_fields() -> ContributionProjectionFields {
    ContributionProjectionFields {
        grant_id: "grant".to_owned(),
        purpose: "living_record".to_owned(),
        recipient: "recipient".to_owned(),
        consent_start: 0,
        consent_end: u64::MAX,
        activity_at: 100,
        confidential: false,
        signal_type: "signal".to_owned(),
        state: ContributionProjectionState::Active,
    }
}

fn projection_query(scope_key: &str) -> ContributionProjectionQuery {
    ContributionProjectionQuery {
        scope_keys: vec![scope_key.to_owned()],
        grant_id: "grant".to_owned(),
        purpose: "living_record".to_owned(),
        recipient: "recipient".to_owned(),
        period_start: 0,
        period_end: u64::MAX,
        after_record_key: None,
        limit: 200,
    }
}

async fn append_projection_batch<S: ServiceStateStore>(
    store: &S,
    operator: &OperatorPrincipal,
    revision: u64,
    previous_records: u64,
    records: &[ContributionRecordWrite],
) {
    let mut next = operation();
    next.key.idempotency_key = format!("projection-{revision}");
    next.operation_id = format!("operation.projection-{revision}");
    assert_eq!(
        store
            .put_service_snapshot_and_operation(
                operator,
                ServiceOperationWrite {
                    snapshot: &service_snapshot(b"projection-state"),
                    expected: SnapshotRevision(revision),
                    operation: &next,
                    prune_before_unix_seconds: 0,
                    records,
                    expected_record_count: previous_records,
                },
            )
            .await
            .unwrap(),
        AtomicServiceOperationOutcome::Committed {
            revision: SnapshotRevision(revision + 1)
        },
    );
}

fn projection_claim(key: &str, scope: &str, activity: u64) -> ContributionRecordWrite {
    ContributionRecordWrite {
        kind: ContributionRecordKind::Claim,
        record_key: key.to_owned(),
        scope_key: scope.to_owned(),
        record_bytes: key.as_bytes().to_vec(),
        projection: Some(ContributionProjectionFields {
            activity_at: activity,
            ..projection_fields()
        }),
    }
}

#[tokio::test]
async fn fresh_projection_path_matches_reference_without_general_update() {
    let harness = required_harness().await;
    let memory = ratahq_store::InMemoryStore::new();
    let operator = OperatorPrincipal::new("fresh-projection-parity").unwrap();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    memory
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    let mut count = 0;
    // Each first claim must use the general path to create its partition.
    for purpose in ["living_record", "standing_evidence", "safety"] {
        let mut record = projection_claim(&format!("seed-{purpose}"), "scope", 100);
        record.projection.as_mut().unwrap().purpose = purpose.to_owned();
        append_projection_batch(
            &harness.store,
            &operator,
            count + 1,
            count,
            &[record.clone()],
        )
        .await;
        append_projection_batch(&memory, &operator, count + 1, count, &[record]).await;
        count += 1;
    }
    let install_sentinel = || async {
        sqlx::query(AssertSqlSafe(format!(
            "CREATE OR REPLACE FUNCTION \"{}\".contribution_projection_apply(operator_key TEXT, first_sequence BIGINT, last_sequence BIGINT) \
             RETURNS VOID LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'general updater sentinel'; END $$",
            harness.schema,
        ))).execute(&harness.admin).await.unwrap();
    };
    // Ordinary debug/release builds must not call the general updater for fresh claims.
    #[cfg(not(ratahq_test_projection_parity))]
    install_sentinel().await;
    for purpose in ["living_record", "standing_evidence", "safety"] {
        for state in [
            ContributionProjectionState::Active,
            ContributionProjectionState::Disputed,
            ContributionProjectionState::Ineligible,
        ] {
            for confidential in [false, true] {
                for activity in [0, u64::MAX] {
                    let mut record = projection_claim(&format!("fresh-{count}"), "scope", activity);
                    let fields = record.projection.as_mut().unwrap();
                    fields.purpose = purpose.to_owned();
                    fields.state = state;
                    fields.confidential = confidential;
                    append_projection_batch(
                        &harness.store,
                        &operator,
                        count + 1,
                        count,
                        &[record.clone()],
                    )
                    .await;
                    append_projection_batch(&memory, &operator, count + 1, count, &[record]).await;
                    count += 1;
                    let mut query = projection_query("scope");
                    query.purpose = purpose.to_owned();
                    for (start, end) in [(0, u64::MAX), (0, 0), (u64::MAX, u64::MAX)] {
                        query.period_start = start;
                        query.period_end = end;
                        assert_eq!(
                            harness
                                .store
                                .contribution_projection(&operator, &query)
                                .await
                                .unwrap(),
                            memory
                                .contribution_projection(&operator, &query)
                                .await
                                .unwrap()
                        );
                    }
                }
            }
        }
    }
    let snapshot = harness.store.get_service_snapshot(&operator).await.unwrap();
    let ledger = harness
        .store
        .list_contribution_records(&operator)
        .await
        .unwrap();
    let journal = harness.store.journal(0, 1000).await.unwrap();
    install_sentinel().await;
    // Existing keys and missing partitions must reach the sentinel and roll back.
    for record in [
        projection_claim("seed-living_record", "scope", 200),
        projection_claim("missing-partition", "other-scope", 200),
    ] {
        let mut next = operation();
        next.key.idempotency_key = format!("fallback-{}", record.record_key);
        next.operation_id = next.key.idempotency_key.clone();
        assert!(matches!(
            harness
                .store
                .put_service_snapshot_and_operation(
                    &operator,
                    ServiceOperationWrite {
                        snapshot: &service_snapshot(b"rejected"),
                        expected: SnapshotRevision(count + 1),
                        operation: &next,
                        prune_before_unix_seconds: 0,
                        records: &[record],
                        expected_record_count: count,
                    }
                )
                .await,
            Err(StoreError::NotCommitted { .. })
        ));
        assert_eq!(
            harness
                .store
                .get_operation(&operator, &next.key)
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            harness.store.get_service_snapshot(&operator).await.unwrap(),
            snapshot
        );
        assert_eq!(
            harness
                .store
                .list_contribution_records(&operator)
                .await
                .unwrap(),
            ledger
        );
        assert_eq!(harness.store.journal(0, 1000).await.unwrap(), journal);
    }
    harness.teardown().await;
}

#[cfg(ratahq_test_projection_parity)]
#[tokio::test]
async fn fresh_projection_guard_detects_counts_members_and_journal_drift() {
    for mutation in [
        "UPDATE contribution_projection_counts SET active = active + 1",
        "DELETE FROM contribution_projection_members WHERE record_key = 'candidate'",
        "DELETE FROM journal WHERE sequence = (SELECT MAX(sequence) FROM journal)",
    ] {
        let harness = required_harness().await;
        let operator = OperatorPrincipal::new("fresh-projection-drift").unwrap();
        harness
            .store
            .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
            .await
            .unwrap();
        append_projection_batch(
            &harness.store,
            &operator,
            1,
            0,
            &[projection_claim("seed", "scope", 100)],
        )
        .await;
        let snapshot = harness.store.get_service_snapshot(&operator).await.unwrap();
        let ledger = harness
            .store
            .list_contribution_records(&operator)
            .await
            .unwrap();
        let journal = harness.store.journal(0, 100).await.unwrap();
        let projection = harness
            .store
            .contribution_projection(&operator, &projection_query("scope"))
            .await
            .unwrap();
        // The oracle still succeeds, but its deliberately wrong logical state must refuse commit.
        sqlx::query(AssertSqlSafe(format!(
            "ALTER FUNCTION \"{}\".contribution_projection_apply(TEXT, BIGINT, BIGINT)
             RENAME TO projection_reference",
            harness.schema
        )))
        .execute(&harness.admin)
        .await
        .unwrap();
        sqlx::query(AssertSqlSafe(format!(
            "CREATE FUNCTION \"{}\".contribution_projection_apply(operator_key TEXT, first_sequence BIGINT, last_sequence BIGINT)
             RETURNS VOID LANGUAGE plpgsql AS $$ BEGIN
                 PERFORM projection_reference(operator_key, first_sequence, last_sequence);
                 {mutation};
             END $$", harness.schema
        ))).execute(&harness.admin).await.unwrap();
        let next = operation();
        let result = harness
            .store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &service_snapshot(b"refused"),
                    expected: SnapshotRevision(2),
                    operation: &next,
                    prune_before_unix_seconds: 0,
                    records: &[projection_claim("candidate", "scope", 100)],
                    expected_record_count: 1,
                },
            )
            .await;
        assert!(
            matches!(result, Err(StoreError::Backend { reason })
            if reason == "fresh projection drift: fast and general updater state differ"),
            "{mutation}"
        );
        assert_eq!(
            harness
                .store
                .get_operation(&operator, &next.key)
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            harness.store.get_service_snapshot(&operator).await.unwrap(),
            snapshot
        );
        assert_eq!(
            harness
                .store
                .list_contribution_records(&operator)
                .await
                .unwrap(),
            ledger
        );
        assert_eq!(harness.store.journal(0, 100).await.unwrap(), journal);
        assert_eq!(
            harness
                .store
                .contribution_projection(&operator, &projection_query("scope"))
                .await
                .unwrap(),
            projection
        );
        let members: Vec<String> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT DISTINCT record_key FROM \"{}\".contribution_projection_members ORDER BY record_key",
            harness.schema))).fetch_all(&harness.admin).await.unwrap();
        assert_eq!(members, ["seed"]);
        let counts: Vec<(i64, i64)> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT active, disputed FROM \"{}\".contribution_projection_counts",
            harness.schema
        )))
        .fetch_all(&harness.admin)
        .await
        .unwrap();
        assert_eq!(counts.len(), 17);
        assert!(counts.iter().all(|count| *count == (1, 0)));
        harness.teardown().await;
    }
}

#[tokio::test]
async fn fresh_projection_failure_rolls_back_counts_members_receipt_and_journal() {
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("fresh-projection-rollback").unwrap();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    append_projection_batch(
        &harness.store,
        &operator,
        1,
        0,
        &[projection_claim("seed", "scope", 100)],
    )
    .await;
    let query = projection_query("scope");
    let projection = harness
        .store
        .contribution_projection(&operator, &query)
        .await
        .unwrap();
    let snapshot = harness.store.get_service_snapshot(&operator).await.unwrap();
    let ledger = harness
        .store
        .list_contribution_records(&operator)
        .await
        .unwrap();
    let journal = harness.store.journal(0, 100).await.unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "ALTER TABLE \"{}\".contribution_projection_current ADD CONSTRAINT reject_fresh \
         CHECK (record_key <> 'rejected')",
        harness.schema,
    )))
    .execute(&harness.admin)
    .await
    .unwrap();
    let next = operation();
    assert!(matches!(
        harness
            .store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &service_snapshot(b"rejected"),
                    expected: SnapshotRevision(2),
                    operation: &next,
                    prune_before_unix_seconds: 0,
                    records: &[projection_claim("rejected", "scope", 100)],
                    expected_record_count: 1,
                }
            )
            .await,
        Err(StoreError::NotCommitted { .. })
    ));
    assert_eq!(
        harness
            .store
            .get_operation(&operator, &next.key)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        harness.store.get_service_snapshot(&operator).await.unwrap(),
        snapshot
    );
    assert_eq!(
        harness
            .store
            .list_contribution_records(&operator)
            .await
            .unwrap(),
        ledger
    );
    assert_eq!(harness.store.journal(0, 100).await.unwrap(), journal);
    assert_eq!(
        harness
            .store
            .contribution_projection(&operator, &query)
            .await
            .unwrap(),
        projection
    );
    // A subsequent successful fresh append shares all radix count nodes with
    // the rejected write: exact reference parity detects leaked positive deltas.
    append_projection_batch(
        &harness.store,
        &operator,
        2,
        1,
        &[projection_claim("accepted", "scope", 100)],
    )
    .await;
    let after = harness
        .store
        .contribution_projection(&operator, &query)
        .await
        .unwrap();
    assert_eq!(after.records.len(), 2);
    let member_keys: Vec<String> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT DISTINCT record_key FROM \"{}\".contribution_projection_members ORDER BY record_key",
        harness.schema,
    ))).fetch_all(&harness.admin).await.unwrap();
    assert_eq!(member_keys, ["accepted", "seed"]);
    let totals: Vec<(i64, i64)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT active, disputed FROM \"{}\".contribution_projection_counts",
        harness.schema,
    )))
    .fetch_all(&harness.admin)
    .await
    .unwrap();
    assert_eq!(totals.len(), 17);
    assert!(totals.iter().all(|total| *total == (2, 0)));
    harness.teardown().await;
}

#[tokio::test]
async fn temporal_projection_matches_memory_for_arbitrary_ranges_and_sparse_pages() {
    let harness = required_harness().await;
    let memory = ratahq_store::InMemoryStore::new();
    let operator = OperatorPrincipal::new("temporal-ranges").unwrap();
    let scope = "scope";
    let mut records = Vec::new();
    let mut boundaries = vec![0, 1, u64::MAX - 1, u64::MAX];
    for level in 1..16 {
        let boundary = 1_u64 << (level * 4);
        boundaries.extend([boundary - 1, boundary, boundary + 1]);
    }
    for (index, activity) in boundaries.iter().copied().enumerate() {
        records.push(projection_claim(&format!("z-{index:03}"), scope, activity));
    }
    // Rejected rows precede and separate valid pages; none may consume the payload budget.
    for index in 0..512 {
        let mut record = projection_claim(&format!("a-{index:03}"), scope, 16);
        let fields = record.projection.as_mut().unwrap();
        match index % 4 {
            0 => fields.state = ContributionProjectionState::Ineligible,
            1 => fields.confidential = true,
            2 => fields.grant_id = "other-grant".to_owned(),
            _ => fields.recipient = "other-recipient".to_owned(),
        }
        records.push(record);
    }
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    memory
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    append_projection_batch(&harness.store, &operator, 1, 0, &records).await;
    append_projection_batch(&memory, &operator, 1, 0, &records).await;
    let mut ranges = vec![(0, u64::MAX), (1, u64::MAX - 1), (u64::MAX, u64::MAX)];
    ranges.extend(
        boundaries
            .iter()
            .map(|&time| (time.saturating_sub(1), time)),
    );
    for (start, end) in ranges {
        let mut query = projection_query(scope);
        query.period_start = start;
        query.period_end = end;
        query.limit = 3;
        loop {
            let expected = memory
                .contribution_projection(&operator, &query)
                .await
                .unwrap();
            let actual = harness
                .store
                .contribution_projection(&operator, &query)
                .await
                .unwrap();
            assert_eq!(
                actual, expected,
                "range {start}..={end}, cursor {:?}",
                query.after_record_key
            );
            assert!(actual.records.len() <= 4);
            if actual.records.len() <= 3 {
                break;
            }
            query.after_record_key = Some(actual.records[2].record_key.clone());
        }
    }
    harness.teardown().await;
}

#[tokio::test]
async fn temporal_projection_batches_cancel_deltas_and_remove_old_partitions() {
    let harness = required_harness().await;
    let memory = ratahq_store::InMemoryStore::new();
    let operator = OperatorPrincipal::new("temporal-transitions").unwrap();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    memory
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    let initial = vec![
        projection_claim("a", "scope", 1),
        projection_claim("b", "scope", 17),
    ];
    append_projection_batch(&harness.store, &operator, 1, 0, &initial).await;
    append_projection_batch(&memory, &operator, 1, 0, &initial).await;
    let mut disputed = initial[0].clone();
    disputed.projection.as_mut().unwrap().state = ContributionProjectionState::Disputed;
    let mut moved = disputed.clone();
    moved.record_bytes = b"final-moved-version".to_vec();
    let fields = moved.projection.as_mut().unwrap();
    fields.activity_at = u64::MAX;
    fields.grant_id = "moved".to_owned();
    fields.signal_type = "new-type".to_owned();
    let mut removed = initial[1].clone();
    removed.projection.as_mut().unwrap().state = ContributionProjectionState::Ineligible;
    let batches = [
        vec![
            disputed.clone(),
            initial[0].clone(),
            disputed,
            moved.clone(),
            moved,
        ],
        vec![removed],
    ];
    let mut previous = 2;
    for (index, batch) in batches.iter().enumerate() {
        let revision = 2 + index as u64;
        append_projection_batch(&harness.store, &operator, revision, previous, batch).await;
        append_projection_batch(&memory, &operator, revision, previous, batch).await;
        for grant in ["grant", "moved", "absent"] {
            for (start, end) in [(0, u64::MAX), (0, 16), (17, 17), (u64::MAX, u64::MAX)] {
                let mut query = projection_query("scope");
                query.grant_id = grant.to_owned();
                query.period_start = start;
                query.period_end = end;
                assert_eq!(
                    harness
                        .store
                        .contribution_projection(&operator, &query)
                        .await
                        .unwrap(),
                    memory
                        .contribution_projection(&operator, &query)
                        .await
                        .unwrap(),
                );
            }
        }
        // An exact replay after the commit cannot re-apply any counter or membership delta.
        let mut replay = operation();
        replay.key.idempotency_key = format!("projection-{revision}");
        replay.operation_id = format!("operation.projection-{revision}");
        let mut moved_query = projection_query("scope");
        moved_query.grant_id = "moved".to_owned();
        let before_replay = harness
            .store
            .contribution_projection(&operator, &moved_query)
            .await
            .unwrap();
        assert!(matches!(
            harness
                .store
                .put_service_snapshot_and_operation(
                    &operator,
                    ServiceOperationWrite {
                        snapshot: &service_snapshot(b"projection-state"),
                        expected: SnapshotRevision(revision),
                        operation: &replay,
                        prune_before_unix_seconds: 0,
                        records: batch,
                        expected_record_count: previous,
                    },
                )
                .await
                .unwrap(),
            AtomicServiceOperationOutcome::Existing { .. },
        ));
        assert_eq!(
            harness
                .store
                .contribution_projection(&operator, &moved_query)
                .await
                .unwrap(),
            before_replay,
        );
        previous += batch.len() as u64;
    }
    assert_eq!(
        harness
            .store
            .list_contribution_records(&operator)
            .await
            .unwrap(),
        memory.list_contribution_records(&operator).await.unwrap(),
    );
    let before = harness
        .store
        .contribution_projection(&operator, &projection_query("scope"))
        .await
        .unwrap();
    assert!(before.matched_grant);
    assert!(before.counts_by_type.is_empty());
    // The journal is appended AFTER the derived function completes: this is a genuinely
    // late failure, not an input rejection before counters and memberships were touched.
    sqlx::query(AssertSqlSafe(format!(
        "ALTER TABLE \"{}\".journal ADD CONSTRAINT refuse_late_append CHECK (false) NOT VALID",
        harness.schema,
    )))
    .execute(&harness.admin)
    .await
    .unwrap();
    let mut failed = operation();
    failed.key.idempotency_key = "late-failure".to_owned();
    failed.operation_id = "operation.late-failure".to_owned();
    assert!(
        harness
            .store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &service_snapshot(b"refused"),
                    expected: SnapshotRevision(4),
                    operation: &failed,
                    prune_before_unix_seconds: 0,
                    records: &initial,
                    expected_record_count: previous,
                },
            )
            .await
            .is_err()
    );
    assert_eq!(
        harness
            .store
            .contribution_projection(&operator, &projection_query("scope"))
            .await
            .unwrap(),
        before
    );
    assert_eq!(
        harness
            .store
            .get_operation(&operator, &failed.key)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        harness
            .store
            .list_contribution_records(&operator)
            .await
            .unwrap(),
        memory.list_contribution_records(&operator).await.unwrap(),
    );
    harness.teardown().await;
}

async fn membership_columns(admin: &PgPool, schema: &str) -> Vec<String> {
    sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT column_name FROM information_schema.columns \
         WHERE table_schema = '{schema}' AND table_name = 'contribution_projection_members' \
         ORDER BY ordinal_position"
    )))
    .fetch_all(admin)
    .await
    .unwrap()
}

async fn membership_rows(admin: &PgPool, schema: &str) -> Vec<(String, String, i16, String)> {
    sqlx::query(AssertSqlSafe(format!(
        "SELECT xmin::text AS xmin, ctid::text AS ctid, node_level, record_key \
         FROM \"{schema}\".contribution_projection_members \
         ORDER BY node_level, record_key"
    )))
    .fetch_all(admin)
    .await
    .unwrap()
    .into_iter()
    .map(|row| {
        (
            row.get("xmin"),
            row.get("ctid"),
            row.get("node_level"),
            row.get("record_key"),
        )
    })
    .collect()
}

#[tokio::test]
async fn membership_index_skips_stable_eligibility_and_reads_sequence_from_current() {
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("membership-skip").unwrap();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    let mut active = projection_claim("claim-stable", "scope", 100);
    append_projection_batch(&harness.store, &operator, 1, 0, &[active.clone()]).await;

    let columns = membership_columns(&harness.admin, &harness.schema).await;
    let before_members = membership_rows(&harness.admin, &harness.schema).await;
    let tuple_bytes: i32 = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT pg_column_size(members) FROM \"{}\".contribution_projection_members AS members LIMIT 1",
        harness.schema
    )))
    .fetch_one(&harness.admin)
    .await
    .unwrap();
    assert!(
        tuple_bytes > 0 && tuple_bytes < 80,
        "packed member tuple was {tuple_bytes} bytes"
    );
    assert!(!columns.iter().any(|column| column == "sequence"));
    assert!(!columns.iter().any(|column| column == "partition_id"));
    assert_eq!(
        columns.iter().map(String::as_str).collect::<Vec<_>>(),
        ["partition_no", "node_level", "node_prefix", "record_key"]
    );
    assert_eq!(before_members.len(), 17);

    let first_page = harness
        .store
        .contribution_projection(&operator, &projection_query("scope"))
        .await
        .unwrap();
    assert_eq!(
        first_page.counts_by_type["signal"],
        ContributionProjectionCounts {
            active: 1,
            disputed: 0
        }
    );
    assert_eq!(first_page.records[0].record_bytes, b"claim-stable");
    assert_eq!(first_page.records[0].sequence, 1);

    active.projection.as_mut().unwrap().state = ContributionProjectionState::Disputed;
    active.record_bytes = b"claim-disputed-payload".to_vec();
    append_projection_batch(&harness.store, &operator, 2, 1, &[active.clone()]).await;
    let after_disputed = membership_rows(&harness.admin, &harness.schema).await;
    assert_eq!(after_disputed, before_members);

    let disputed_page = harness
        .store
        .contribution_projection(&operator, &projection_query("scope"))
        .await
        .unwrap();
    assert_eq!(
        disputed_page.counts_by_type["signal"],
        ContributionProjectionCounts {
            active: 0,
            disputed: 1
        }
    );
    assert_eq!(
        disputed_page.records[0].record_bytes,
        b"claim-disputed-payload"
    );
    assert_eq!(disputed_page.records[0].sequence, 2);

    active.projection.as_mut().unwrap().state = ContributionProjectionState::Ineligible;
    append_projection_batch(&harness.store, &operator, 3, 2, &[active.clone()]).await;
    let after_ineligible = membership_rows(&harness.admin, &harness.schema).await;
    assert!(after_ineligible.is_empty());
    let ineligible_page = harness
        .store
        .contribution_projection(&operator, &projection_query("scope"))
        .await
        .unwrap();
    assert!(ineligible_page.counts_by_type.is_empty());
    assert!(ineligible_page.records.is_empty());

    active.projection.as_mut().unwrap().state = ContributionProjectionState::Active;
    active.projection.as_mut().unwrap().activity_at = 200;
    active.record_bytes = b"claim-moved-time".to_vec();
    append_projection_batch(&harness.store, &operator, 4, 3, &[active]).await;
    let after_move = membership_rows(&harness.admin, &harness.schema).await;
    assert_eq!(after_move.len(), 17);
    assert_ne!(after_move, before_members);
    let moved_page = harness
        .store
        .contribution_projection(&operator, &projection_query("scope"))
        .await
        .unwrap();
    assert_eq!(moved_page.records[0].record_bytes, b"claim-moved-time");
    assert_eq!(moved_page.records[0].sequence, 4);
    assert_eq!(
        moved_page.records[0]
            .projection
            .as_ref()
            .unwrap()
            .activity_at,
        200
    );

    harness.teardown().await;
}

/// Every claim append resolves its authorization partitions. Resolving them by the five identity
/// columns has no covering index, so each append seq-scanned every partition and, under
/// SERIALIZABLE, took a relation-level SIRead lock on the whole table. Resolution must probe the
/// `partition_id` primary key instead. Sequential scans are disabled so a small test table cannot
/// hide a missing index path behind a cheap seq scan.
#[tokio::test]
async fn projection_apply_resolves_partitions_by_primary_key_without_relation_predicate_lock() {
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("partition-pkey-probe").unwrap();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    append_projection_batch(
        &harness.store,
        &operator,
        1,
        0,
        &[projection_claim("claim-probe", "scope", 100)],
    )
    .await;

    let mut transaction = harness.admin.begin().await.unwrap();
    sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
        .execute(&mut *transaction)
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "SET LOCAL search_path = \"{}\"",
        harness.schema
    )))
    .execute(&mut *transaction)
    .await
    .unwrap();
    sqlx::query("SET LOCAL enable_seqscan = off")
        .execute(&mut *transaction)
        .await
        .unwrap();
    // Re-applying the committed batch is a no-op delta; only the lookups and their locks matter.
    sqlx::query("SELECT contribution_projection_apply($1, 1, 1)")
        .bind(operator.to_string())
        .execute(&mut *transaction)
        .await
        .unwrap();
    let relation_locks: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_locks \
         WHERE pid = pg_backend_pid() AND mode = 'SIReadLock' AND locktype = 'relation' \
           AND relation = 'contribution_projection_partitions'::regclass",
    )
    .fetch_one(&mut *transaction)
    .await
    .unwrap();
    transaction.rollback().await.unwrap();
    assert_eq!(
        relation_locks, 0,
        "claim append must not predicate-lock the whole partition table"
    );

    harness.teardown().await;
}

async fn partition_rows(admin: &PgPool, schema: &str) -> Vec<(i32, String, String)> {
    sqlx::query(AssertSqlSafe(format!(
        "SELECT partition_no, projection_grant_id, operator_principal \
         FROM \"{schema}\".contribution_projection_partitions \
         ORDER BY partition_no, projection_grant_id"
    )))
    .fetch_all(admin)
    .await
    .unwrap()
    .into_iter()
    .map(|row| {
        (
            row.get("partition_no"),
            row.get("projection_grant_id"),
            row.get("operator_principal"),
        )
    })
    .collect()
}

#[tokio::test]
async fn partition_numbers_are_unique_exhausted_and_restored() {
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("partition-identity").unwrap();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    let first = projection_claim("one", "scope", 100);
    let mut second = projection_claim("two", "scope", 101);
    second.projection.as_mut().unwrap().grant_id =
        first.projection.as_ref().unwrap().grant_id.clone();
    append_projection_batch(&harness.store, &operator, 1, 0, &[first.clone(), second]).await;
    let after_same = partition_rows(&harness.admin, &harness.schema).await;
    assert_eq!(after_same.len(), 1);
    assert_eq!(after_same[0].0, 1);
    assert_eq!(after_same[0].1, "grant");

    let mut other_grant = projection_claim("three", "scope", 102);
    other_grant.projection.as_mut().unwrap().grant_id = "other".to_owned();
    append_projection_batch(&harness.store, &operator, 2, 2, &[other_grant]).await;
    let after_other = partition_rows(&harness.admin, &harness.schema).await;
    assert_eq!(after_other.len(), 2);
    assert_eq!(after_other[0].0, 1);
    assert_eq!(after_other[1].0, 2);
    assert_ne!(after_other[0].1, after_other[1].1);

    let mut reuse = projection_claim("four", "scope", 103);
    reuse.projection.as_mut().unwrap().grant_id = "grant".to_owned();
    append_projection_batch(&harness.store, &operator, 3, 3, &[reuse]).await;
    let after_reuse = partition_rows(&harness.admin, &harness.schema).await;
    assert_eq!(after_reuse, after_other);
    let sequence: Option<String> = sqlx::query_scalar(
        "SELECT pg_get_serial_sequence(quote_ident($1) || '.' || quote_ident('contribution_projection_partitions'), 'partition_no')",
    )
    .bind(&harness.schema)
    .fetch_one(&harness.admin)
    .await
    .unwrap();
    assert!(sequence.is_none());

    let original_page = harness
        .store
        .contribution_projection(&operator, &projection_query("scope"))
        .await
        .unwrap();
    assert_eq!(original_page.records.len(), 3);

    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO \"{schema}\".contribution_projection_partitions (\
            partition_no, partition_id, operator_principal, scope_key, \
            projection_grant_id, projection_purpose, projection_recipient) \
         SELECT 2147483647, \
            \"{schema}\".contribution_partition_id($1, 'scope', 'exhaust-sentinel', \
                'living_record', 'recipient'), \
            $1, 'scope', 'exhaust-sentinel', 'living_record', 'recipient'",
        schema = harness.schema
    )))
    .bind(operator.as_str())
    .execute(&harness.admin)
    .await
    .unwrap();
    let before_exhaust = partition_rows(&harness.admin, &harness.schema).await;
    let mut exhausted = projection_claim("five", "scope", 104);
    exhausted.projection.as_mut().unwrap().grant_id = "overflow".to_owned();
    let mut overflow_op = operation();
    overflow_op.key.idempotency_key = "projection-4".to_owned();
    overflow_op.operation_id = "operation.projection-4".to_owned();
    let overflow = harness
        .store
        .put_service_snapshot_and_operation(
            &operator,
            ServiceOperationWrite {
                snapshot: &service_snapshot(b"projection-state"),
                expected: SnapshotRevision(4),
                operation: &overflow_op,
                prune_before_unix_seconds: 0,
                records: &[exhausted],
                expected_record_count: 4,
            },
        )
        .await
        .unwrap_err();
    let after_exhaust = partition_rows(&harness.admin, &harness.schema).await;
    match overflow {
        StoreError::NotCommitted { reason } => {
            assert!(
                reason.contains("out of range") || reason.contains("22003"),
                "{reason}"
            );
        }
        other => panic!("expected pre-commit overflow, got {other:?}"),
    }
    assert_eq!(after_exhaust, before_exhaust);

    let dest = unique_schema_name();
    sqlx::query(AssertSqlSafe(format!("CREATE SCHEMA \"{dest}\"")))
        .execute(&harness.admin)
        .await
        .unwrap();
    let dest_options = PgConnectOptions::from_str(&env::var("RATAHQ_TEST_DATABASE_URL").unwrap())
        .unwrap()
        .options([("search_path", dest.as_str())]);
    PostgresStore::migrate_with_options(dest_options.clone())
        .await
        .unwrap();
    let mut copy = harness.admin.begin().await.unwrap();
    sqlx::query("SELECT set_config('session_replication_role', 'replica', true)")
        .execute(&mut *copy)
        .await
        .unwrap();
    for table in [
        "journal",
        "rosters",
        "snapshots",
        "manifests",
        "artifacts",
        "service_snapshots",
        "contribution_records",
        "contribution_projection_partitions",
        "contribution_projection_current",
        "contribution_projection_counts",
        "contribution_projection_members",
        "operations",
        "evidence_records",
        "evidence_transitions",
        "evidence_deliveries",
        "continuity_rosters",
    ] {
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO \"{dest}\".{table} SELECT * FROM \"{src}\".{table}",
            src = harness.schema
        )))
        .execute(&mut *copy)
        .await
        .unwrap();
    }
    copy.commit().await.unwrap();
    let restored = PostgresStore::connect_runtime_with_options(dest_options)
        .await
        .unwrap();
    let restored_partitions = partition_rows(&harness.admin, &dest).await;
    let restored_page = restored
        .contribution_projection(&operator, &projection_query("scope"))
        .await
        .unwrap();
    assert_eq!(restored_partitions, after_exhaust);
    assert_eq!(restored_page.records, original_page.records);
    assert_eq!(restored_page.counts_by_type, original_page.counts_by_type);
    restored.close().await;
    sqlx::query(AssertSqlSafe(format!("DROP SCHEMA \"{dest}\" CASCADE")))
        .execute(&harness.admin)
        .await
        .unwrap();
    harness.teardown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_partition_numbers_stay_unique() {
    let harness = required_harness().await;
    const WORKERS: usize = 4;
    let mut operators = Vec::new();
    for index in 0..WORKERS {
        let operator = OperatorPrincipal::new(format!("partition-op-{index}")).unwrap();
        harness
            .store
            .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
            .await
            .unwrap();
        operators.push(operator);
    }
    let mut first = Vec::new();
    for (index, operator) in operators.iter().enumerate() {
        let store = harness.store.clone();
        let operator = operator.clone();
        first.push(tokio::spawn(async move {
            let mut claim = projection_claim(&format!("key-{index}"), "scope", 100);
            claim.projection.as_mut().unwrap().grant_id = format!("grant-{index}");
            append_projection_batch(&store, &operator, 1, 0, &[claim]).await;
        }));
    }
    for task in first {
        task.await.unwrap();
    }
    let after_first = partition_rows(&harness.admin, &harness.schema).await;
    let mut second = Vec::new();
    for (index, operator) in operators.iter().enumerate() {
        let store = harness.store.clone();
        let operator = operator.clone();
        second.push(tokio::spawn(async move {
            let mut claim = projection_claim(&format!("key-{index}-b"), "scope", 101);
            claim.projection.as_mut().unwrap().grant_id = format!("grant-{index}");
            append_projection_batch(&store, &operator, 2, 1, &[claim]).await;
        }));
    }
    for task in second {
        task.await.unwrap();
    }
    let rows = partition_rows(&harness.admin, &harness.schema).await;
    let mut numbers: Vec<i32> = rows.iter().map(|row| row.0).collect();
    numbers.sort_unstable();
    let mut unique = numbers.clone();
    unique.dedup();
    assert_eq!(after_first, rows);
    assert_eq!(rows.len(), WORKERS);
    assert_eq!(unique.len(), WORKERS);
    assert!(unique.iter().all(|number| *number > 0));
    harness.teardown().await;
}

#[tokio::test]
async fn grant_overlap_is_independent_of_eligibility_and_preserves_wide_identities() {
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("o".repeat(128)).unwrap();
    let scope = "s".repeat(1024);
    let mut record = projection_claim(&"k".repeat(1024), &scope, u64::MAX);
    let fields = record.projection.as_mut().unwrap();
    fields.grant_id = "g".repeat(512);
    fields.recipient = "r".repeat(512);
    fields.consent_start = u64::MAX - 16;
    fields.confidential = true;
    fields.state = ContributionProjectionState::Ineligible;
    let mut query = projection_query(&scope);
    query.grant_id = fields.grant_id.clone();
    query.recipient = fields.recipient.clone();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    append_projection_batch(&harness.store, &operator, 1, 0, &[record]).await;
    for (end, matched) in [
        (u64::MAX - 17, false),
        (u64::MAX - 16, true),
        (u64::MAX, true),
    ] {
        query.period_start = end;
        query.period_end = end;
        let page = harness
            .store
            .contribution_projection(&operator, &query)
            .await
            .unwrap();
        assert_eq!(page.snapshot_revision, Some(SnapshotRevision(2)));
        assert_eq!(page.matched_grant, matched);
        assert!(page.records.is_empty());
        assert!(page.counts_by_type.is_empty());
    }
    // Privileged constraint probes are rejected; no fixture writes bypass production upkeep.
    for table in ["contribution_records", "contribution_projection_current"] {
        let error = sqlx::query(AssertSqlSafe(format!(
            "UPDATE \"{}\".{table} SET projection_activity_at = $1::text::numeric WHERE operator_principal = $2",
            harness.schema,
        )))
        .bind((u64::MAX - 17).to_string())
        .bind(operator.as_str())
        .execute(&harness.admin)
        .await
        .unwrap_err();
        assert_eq!(
            error.as_database_error().unwrap().code().as_deref(),
            Some("23514")
        );
    }
    query.recipient.replace_range(..1, "x");
    assert!(
        !harness
            .store
            .contribution_projection(&operator, &query)
            .await
            .unwrap()
            .matched_grant
    );
    let unseen = OperatorPrincipal::new("unseen").unwrap();
    assert_eq!(
        harness
            .store
            .contribution_projection(&unseen, &query)
            .await
            .unwrap()
            .snapshot_revision,
        None,
    );
    let mut framed_a = projection_claim("framed-one", "a", 16);
    framed_a.projection.as_mut().unwrap().grant_id = "bc".to_owned();
    let mut framed_b = projection_claim("framed-two", "ab", 16);
    framed_b.projection.as_mut().unwrap().grant_id = "c".to_owned();
    append_projection_batch(&harness.store, &operator, 2, 1, &[framed_a, framed_b]).await;
    for (scope, grant, key) in [("a", "bc", "framed-one"), ("ab", "c", "framed-two")] {
        let mut query = projection_query(scope);
        query.grant_id = grant.to_owned();
        let page = harness
            .store
            .contribution_projection(&operator, &query)
            .await
            .unwrap();
        assert_eq!(
            page.records
                .iter()
                .map(|record| record.record_key.as_str())
                .collect::<Vec<_>>(),
            [key]
        );
        assert_eq!(
            page.counts_by_type["signal"],
            ContributionProjectionCounts {
                active: 1,
                disputed: 0
            }
        );
        assert_eq!(page.snapshot_revision, Some(SnapshotRevision(3)));
    }
    harness.teardown().await;
}

#[tokio::test]
async fn projection_revision_counts_and_payload_share_one_snapshot_under_writes() {
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("coherent-projection").unwrap();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    let writer = harness.store.clone();
    let writer_operator = operator.clone();
    let task = tokio::spawn(async move {
        for revision in 1..=32_u64 {
            let mut record = projection_claim("only", "scope", 16);
            record.record_bytes = (revision + 1).to_be_bytes().to_vec();
            if (revision + 1) % 2 == 1 {
                record.projection.as_mut().unwrap().state = ContributionProjectionState::Disputed;
            }
            append_projection_batch(&writer, &writer_operator, revision, revision - 1, &[record])
                .await;
            tokio::task::yield_now().await;
        }
    });
    let mut reads = 0;
    while reads < 64 || !task.is_finished() {
        let page = harness
            .store
            .contribution_projection(&operator, &projection_query("scope"))
            .await
            .unwrap();
        let revision = page.snapshot_revision.unwrap().0;
        if revision == 1 {
            assert!(!page.matched_grant);
            assert!(page.records.is_empty());
            assert!(page.counts_by_type.is_empty());
        } else {
            assert!(page.matched_grant);
            assert_eq!(page.records.len(), 1);
            assert_eq!(page.records[0].record_bytes, revision.to_be_bytes());
            assert_eq!(
                page.counts_by_type["signal"],
                ContributionProjectionCounts {
                    active: u64::from(revision % 2 == 0),
                    disputed: u64::from(revision % 2 == 1),
                }
            );
        }
        reads += 1;
        tokio::task::yield_now().await;
    }
    task.await.unwrap();
    harness.teardown().await;
}

#[tokio::test]
async fn contribution_projection_matches_reference_contract() {
    let harness = required_harness().await;
    ratahq_store::conformance::check_contribution_projection_store_conformance(&harness.store)
        .await
        .unwrap();
    harness.teardown().await;
}

#[tokio::test]
async fn contribution_scope_claims_match_reference_contract() {
    let harness = required_harness().await;
    ratahq_store::conformance::check_contribution_scope_claims_conformance(&harness.store)
        .await
        .unwrap();
    harness.teardown().await;
}

#[tokio::test]
async fn contribution_projection_pages_are_bounded_by_stored_bytes() {
    let harness = required_harness().await;
    ratahq_store::conformance::check_contribution_projection_byte_budget_conformance(
        &harness.store,
    )
    .await
    .unwrap();
    harness.teardown().await;
}

#[tokio::test]
async fn contribution_records_are_atomic_fenced_replay_safe_and_digest_checked() {
    let harness = required_harness().await;
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-contributions").unwrap();
    let initial = service_snapshot(b"initial");
    store
        .put_service_snapshot(&operator, &initial, None)
        .await
        .unwrap();
    let operation = operation();
    let candidate = service_snapshot(b"with-contributions");
    let records = [
        ContributionRecordWrite {
            kind: ContributionRecordKind::Claim,
            record_key: "tenant\u{1f}application\u{1f}claim-1".to_owned(),
            scope_key: "tenant\u{1f}application\u{1f}subject".to_owned(),
            record_bytes: b"claim-bytes".to_vec(),
            projection: Some(projection_fields()),
        },
        ContributionRecordWrite {
            kind: ContributionRecordKind::Event,
            record_key: "tenant\u{1f}application\u{1f}event-1".to_owned(),
            scope_key: "tenant\u{1f}application\u{1f}claim-1".to_owned(),
            record_bytes: b"event-bytes".to_vec(),
            projection: None,
        },
    ];
    assert_eq!(
        store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &candidate,
                    expected: SnapshotRevision(1),
                    operation: &operation,
                    prune_before_unix_seconds: 0,
                    records: &records,
                    expected_record_count: 0,
                },
            )
            .await
            .unwrap(),
        AtomicServiceOperationOutcome::Committed {
            revision: SnapshotRevision(2)
        },
    );
    let rows = store.list_contribution_records(&operator).await.unwrap();
    assert_eq!(
        rows.iter().map(|row| row.sequence).collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(rows[0].kind, ContributionRecordKind::Claim);
    assert_eq!(rows[1].kind, ContributionRecordKind::Event);
    assert_eq!(rows[0].record_key, records[0].record_key);
    assert_eq!(rows[1].record_key, records[1].record_key);
    assert_eq!(rows[0].record_bytes, records[0].record_bytes);
    assert_eq!(rows[1].record_bytes, records[1].record_bytes);
    let committed = store.get_service_snapshot(&operator).await.unwrap();
    let journal = store.journal(0, 100).await.unwrap();
    let mut stale = operation.clone();
    stale.key.idempotency_key = "stale-count".to_owned();
    stale.operation_id = "operation.claim-update".to_owned();
    assert_eq!(
        store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &initial,
                    expected: SnapshotRevision(2),
                    operation: &stale,
                    prune_before_unix_seconds: 100,
                    records: &records,
                    expected_record_count: 0,
                },
            )
            .await,
        Err(StoreError::RevisionConflict {
            expected: Some(0),
            found: Some(2)
        }),
    );
    assert_eq!(
        store.get_service_snapshot(&operator).await.unwrap(),
        committed
    );
    assert_eq!(
        store.get_operation(&operator, &stale.key).await.unwrap(),
        None
    );
    assert_eq!(
        store
            .get_operation(&operator, &operation.key)
            .await
            .unwrap(),
        Some(operation.clone())
    );
    assert_eq!(
        store.list_contribution_records(&operator).await.unwrap(),
        rows
    );
    assert_eq!(store.journal(0, 100).await.unwrap(), journal);
    assert!(matches!(
        store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &initial,
                    expected: SnapshotRevision(1),
                    operation: &operation,
                    prune_before_unix_seconds: 100,
                    records: &records,
                    expected_record_count: 0,
                },
            )
            .await
            .unwrap(),
        AtomicServiceOperationOutcome::Existing { .. },
    ));
    assert_eq!(
        store.get_service_snapshot(&operator).await.unwrap(),
        committed
    );
    assert_eq!(
        store
            .get_operation(&operator, &operation.key)
            .await
            .unwrap(),
        Some(operation.clone())
    );
    assert_eq!(
        store.list_contribution_records(&operator).await.unwrap(),
        rows
    );
    assert_eq!(store.journal(0, 100).await.unwrap(), journal);
    // Repeated claim keys append rather than replace; indexed reads choose the latest.
    let updated = [ContributionRecordWrite {
        record_bytes: b"claim-updated".to_vec(),
        ..records[0].clone()
    }];
    store
        .put_service_snapshot_and_operation(
            &operator,
            ServiceOperationWrite {
                snapshot: &candidate,
                expected: SnapshotRevision(2),
                operation: &stale,
                prune_before_unix_seconds: 0,
                records: &updated,
                expected_record_count: 2,
            },
        )
        .await
        .unwrap();
    let updated_rows = store.list_contribution_records(&operator).await.unwrap();
    assert_eq!(&updated_rows[..2], rows.as_slice());
    assert_eq!(updated_rows[2].sequence, 3);
    assert_eq!(updated_rows[2].record_bytes, updated[0].record_bytes);
    // A later row's database failure must also roll back an earlier current-index update.
    let query = projection_query(&records[0].scope_key);
    let projection_before = store
        .contribution_projection(&operator, &query)
        .await
        .unwrap();
    let snapshot_before = store.get_service_snapshot(&operator).await.unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "ALTER TABLE \"{}\".contribution_projection_current ADD CONSTRAINT reject_dispute CHECK (projection_state <> 'disputed')",
        harness.schema,
    )))
    .execute(&harness.admin)
    .await
    .unwrap();
    let mut rejected_operation = stale.clone();
    rejected_operation.key.idempotency_key = "projection-rollback".to_owned();
    rejected_operation.operation_id = "operation.projection-rollback".to_owned();
    let mut rejected = updated[0].clone();
    rejected.record_key.push_str("-rejected");
    rejected.projection.as_mut().unwrap().state = ContributionProjectionState::Disputed;
    let rollback_rows = [
        ContributionRecordWrite {
            record_bytes: b"must-not-be-visible".to_vec(),
            ..updated[0].clone()
        },
        rejected,
    ];
    assert!(matches!(
        store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &candidate,
                    expected: SnapshotRevision(3),
                    operation: &rejected_operation,
                    prune_before_unix_seconds: 0,
                    records: &rollback_rows,
                    expected_record_count: 3,
                },
            )
            .await,
        // The constraint rejects a statement inside the transaction, before COMMIT is sent.
        Err(StoreError::NotCommitted { .. }),
    ));
    assert_eq!(
        store
            .contribution_projection(&operator, &query)
            .await
            .unwrap(),
        projection_before
    );
    assert_eq!(
        store.list_contribution_records(&operator).await.unwrap(),
        updated_rows
    );
    assert_eq!(
        store.get_service_snapshot(&operator).await.unwrap(),
        snapshot_before
    );
    assert_eq!(
        store
            .get_operation(&operator, &rejected_operation.key)
            .await
            .unwrap(),
        None
    );
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE \"{}\".contribution_records SET record_bytes = $1 WHERE operator_principal = $2 AND sequence = 1",
        harness.schema,
    )))
    .bind(b"tampered".as_slice())
    .bind(operator.as_str())
    .execute(&harness.admin)
    .await
    .unwrap();
    assert!(matches!(
        store.list_contribution_records(&operator).await,
        Err(StoreError::Backend { .. }),
    ));
    harness.teardown().await;
}

#[tokio::test]
async fn contribution_indexed_reads_select_scope_versions_and_refuse_corruption() {
    let harness = required_harness().await;
    let store = &harness.store;
    let principal = OperatorPrincipal::new("read-scopes").unwrap();
    let snapshot = service_snapshot(b"sealed");
    store
        .put_service_snapshot(&principal, &snapshot, None)
        .await
        .unwrap();
    assert_eq!(
        store.contribution_chain_head(&principal).await.unwrap(),
        None
    );
    let mut operation = operation();
    let make_record = |kind, key: &str, scope: &str, bytes: &[u8]| ContributionRecordWrite {
        kind,
        record_key: key.to_owned(),
        scope_key: scope.to_owned(),
        record_bytes: bytes.to_vec(),
        projection: (kind == ContributionRecordKind::Claim).then(projection_fields),
    };
    let records = [
        make_record(ContributionRecordKind::Claim, "zeta", "subject", b"zeta-v1"),
        make_record(
            ContributionRecordKind::Claim,
            "alpha",
            "subject",
            b"alpha-v1",
        ),
        make_record(ContributionRecordKind::Event, "event", "subject", b"event"),
        make_record(
            ContributionRecordKind::Claim,
            "beta",
            "other-subject",
            b"beta",
        ),
    ];
    store
        .put_service_snapshot_and_operation(
            &principal,
            ServiceOperationWrite {
                snapshot: &snapshot,
                expected: SnapshotRevision(1),
                operation: &operation,
                prune_before_unix_seconds: 0,
                records: &records,
                expected_record_count: 0,
            },
        )
        .await
        .unwrap();
    operation.operation_id = "second".to_owned();
    operation.key.idempotency_key = "second".to_owned();
    let update = [make_record(
        ContributionRecordKind::Claim,
        "zeta",
        "subject",
        b"zeta-v2",
    )];
    store
        .put_service_snapshot_and_operation(
            &principal,
            ServiceOperationWrite {
                snapshot: &snapshot,
                expected: SnapshotRevision(2),
                operation: &operation,
                prune_before_unix_seconds: 0,
                records: &update,
                expected_record_count: 4,
            },
        )
        .await
        .unwrap();
    let rows = store.list_contribution_records(&principal).await.unwrap();
    let expected_head = records.iter().chain(update.iter()).fold(
        ratahq_store::contribution_chain_genesis_sha256(),
        |head, row| {
            ratahq_store::contribution_chain_step_sha256(
                &head,
                row.kind,
                &row.record_key,
                &ratahq_store::contribution_record_sha256(&row.record_bytes),
            )
        },
    );
    assert_eq!(
        store.contribution_chain_head(&principal).await.unwrap(),
        Some(ratahq_store::ContributionChainHead {
            sequence: 5,
            chain_sha256: expected_head
        })
    );
    assert_eq!(
        store
            .latest_contribution_record(&principal, ContributionRecordKind::Claim, "zeta")
            .await
            .unwrap(),
        Some(rows[4].clone())
    );
    assert_eq!(
        store
            .first_contribution_record_in_scope(
                &principal,
                ContributionRecordKind::Claim,
                "subject"
            )
            .await
            .unwrap(),
        Some(rows[0].clone())
    );
    assert_eq!(
        store
            .contribution_projection(&principal, &projection_query("subject"))
            .await
            .unwrap()
            .records,
        vec![rows[1].clone(), rows[4].clone()]
    );
    assert_eq!(
        store
            .latest_contribution_record(&principal, ContributionRecordKind::Claim, "missing")
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .first_contribution_record_in_scope(
                &principal,
                ContributionRecordKind::Claim,
                "missing"
            )
            .await
            .unwrap(),
        None
    );
    assert!(
        store
            .contribution_projection(&principal, &projection_query("missing"))
            .await
            .unwrap()
            .records
            .is_empty()
    );
    assert_eq!(
        store
            .latest_contribution_record(
                &OperatorPrincipal::new("other-operator").unwrap(),
                ContributionRecordKind::Claim,
                "zeta"
            )
            .await
            .unwrap(),
        None
    );
    let damaged = OperatorPrincipal::new("damaged").unwrap();
    store
        .put_service_snapshot(&damaged, &snapshot, None)
        .await
        .unwrap();
    store
        .put_service_snapshot_and_operation(
            &damaged,
            ServiceOperationWrite {
                snapshot: &snapshot,
                expected: SnapshotRevision(1),
                operation: &operation,
                prune_before_unix_seconds: 0,
                records: &update,
                expected_record_count: 0,
            },
        )
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE \"{}\".contribution_records SET record_bytes = $1 WHERE operator_principal = $2",
        harness.schema,
    )))
    .bind(b"tampered".as_slice())
    .bind(damaged.as_str())
    .execute(&harness.admin)
    .await
    .unwrap();
    assert!(matches!(
        store.contribution_chain_head(&damaged).await,
        Err(StoreError::Backend { .. })
    ));
    assert!(matches!(
        store
            .latest_contribution_record(&damaged, ContributionRecordKind::Claim, "zeta")
            .await,
        Err(StoreError::Backend { .. })
    ));
    assert!(matches!(
        store
            .first_contribution_record_in_scope(&damaged, ContributionRecordKind::Claim, "subject")
            .await,
        Err(StoreError::Backend { .. })
    ));
    assert!(matches!(
        store
            .contribution_projection(&damaged, &projection_query("subject"))
            .await,
        Err(StoreError::Backend { .. })
    ));
    assert!(matches!(
        store.list_contribution_records(&damaged).await,
        Err(StoreError::Backend { .. })
    ));
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE \"{}\".contribution_records SET record_bytes = $1, chain_sha256 = $2 WHERE operator_principal = $3", harness.schema,
    ))).bind(&update[0].record_bytes).bind(ratahq_store::contribution_chain_genesis_sha256()).bind(damaged.as_str()).execute(&harness.admin).await.unwrap();
    assert!(matches!(
        store.list_contribution_records(&damaged).await,
        Err(StoreError::Backend { .. })
    ));
    let invalid_scope = [make_record(
        ContributionRecordKind::Claim,
        "valid",
        "bad\nscope",
        b"bytes",
    )];
    operation.operation_id = "invalid-scope".to_owned();
    operation.key.idempotency_key = "invalid-scope".to_owned();
    assert!(matches!(
        store
            .put_service_snapshot_and_operation(
                &principal,
                ServiceOperationWrite {
                    snapshot: &snapshot,
                    expected: SnapshotRevision(3),
                    operation: &operation,
                    prune_before_unix_seconds: 0,
                    records: &invalid_scope,
                    expected_record_count: 5,
                },
            )
            .await,
        Err(StoreError::RecordRefused { .. })
    ));
    harness.teardown().await;
}

#[tokio::test]
async fn contribution_projection_fetches_and_checks_only_bounded_payloads() {
    let harness = required_harness().await;
    let store = &harness.store;
    let principal = OperatorPrincipal::new("bounded-projection").unwrap();
    let snapshot = service_snapshot(b"bounded");
    let revision = store
        .put_service_snapshot(&principal, &snapshot, None)
        .await
        .unwrap();
    let records: Vec<_> = ["alpha", "bravo", "charlie", "delta"]
        .into_iter()
        .map(|key| ContributionRecordWrite {
            kind: ContributionRecordKind::Claim,
            record_key: key.to_owned(),
            scope_key: "subject".to_owned(),
            record_bytes: key.as_bytes().to_vec(),
            projection: Some(projection_fields()),
        })
        .collect();
    store
        .put_service_snapshot_and_operation(
            &principal,
            ServiceOperationWrite {
                snapshot: &snapshot,
                expected: revision,
                operation: &operation(),
                prune_before_unix_seconds: 0,
                records: &records,
                expected_record_count: 0,
            },
        )
        .await
        .unwrap();
    // A corrupted payload beyond the page cannot poison a metadata-only count.
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE \"{}\".contribution_records SET record_bytes = $1 \
         WHERE operator_principal = $2 AND record_key = 'charlie'",
        harness.schema,
    )))
    .bind(b"tampered".as_slice())
    .bind(principal.as_str())
    .execute(&harness.admin)
    .await
    .unwrap();
    let mut query = projection_query("subject");
    query.limit = 1;
    let page = store
        .contribution_projection(&principal, &query)
        .await
        .unwrap();
    assert!(page.matched_grant);
    assert_eq!(
        page.counts_by_type["signal"],
        ContributionProjectionCounts {
            active: 4,
            disputed: 0
        }
    );
    assert_eq!(
        page.records
            .iter()
            .map(|record| record.record_bytes.as_slice())
            .collect::<Vec<_>>(),
        vec![b"alpha".as_slice(), b"bravo".as_slice()],
    );
    query.after_record_key = Some("bravo".to_owned());
    assert!(matches!(
        store.contribution_projection(&principal, &query).await,
        Err(StoreError::Backend { .. }),
    ));
    harness.teardown().await;
}

#[tokio::test]
async fn contribution_projection_count_and_page_share_snapshot_during_lifecycle_commit() {
    let harness = required_harness().await;
    let principal = OperatorPrincipal::new("snapshot-projection").unwrap();
    let snapshot = service_snapshot(b"lifecycle");
    let revision = harness
        .store
        .put_service_snapshot(&principal, &snapshot, None)
        .await
        .unwrap();
    let mut record = ContributionRecordWrite {
        kind: ContributionRecordKind::Claim,
        record_key: "tenant\u{1f}application\u{1f}claim".to_owned(),
        scope_key: "tenant\u{1f}application\u{1f}subject".to_owned(),
        record_bytes: b"active".to_vec(),
        projection: Some(projection_fields()),
    };
    let mut operation = operation();
    harness
        .store
        .put_service_snapshot_and_operation(
            &principal,
            ServiceOperationWrite {
                snapshot: &snapshot,
                expected: revision,
                operation: &operation,
                prune_before_unix_seconds: 0,
                records: &[record.clone()],
                expected_record_count: 0,
            },
        )
        .await
        .unwrap();
    let query = projection_query(&record.scope_key);
    let before = harness
        .store
        .contribution_projection(&principal, &query)
        .await
        .unwrap();
    assert_eq!(
        before.counts_by_type["signal"],
        ContributionProjectionCounts {
            active: 1,
            disputed: 0
        }
    );
    assert_eq!(before.records[0].record_bytes, b"active");

    // A SELECT-only reader's RLS predicate parks the first read after PostgreSQL has
    // acquired its statement snapshot. The real append API commits an ineligible version
    // before this read continues. A split count/page implementation would mix snapshots.
    // The administrator writer bypasses this test-only policy; production has no RLS hook.
    let gate_id = i32::try_from(SCHEMA_COUNTER.fetch_add(1, Ordering::Relaxed)).unwrap();
    let gate_namespace = i32::try_from(std::process::id()).unwrap();
    let role = format!("ratahq_projection_{}_{}", std::process::id(), gate_id);
    let password = "ratahq_projection_test_only";
    let schema = &harness.schema;
    for statement in [
        format!("CREATE ROLE \"{role}\" LOGIN PASSWORD '{password}'"),
        format!("GRANT USAGE ON SCHEMA \"{schema}\" TO \"{role}\""),
        format!(
            "GRANT SELECT ON \"{schema}\"._sqlx_migrations, \"{schema}\".service_snapshots, \"{schema}\".contribution_records, \"{schema}\".contribution_projection_current, \"{schema}\".contribution_projection_partitions, \"{schema}\".contribution_projection_counts, \"{schema}\".contribution_projection_members TO \"{role}\""
        ),
        format!(
            "GRANT EXECUTE ON FUNCTION \"{schema}\".contribution_partition_id(TEXT, TEXT, TEXT, TEXT, TEXT) TO \"{role}\""
        ),
        format!(
            "CREATE FUNCTION \"{schema}\".projection_snapshot_gate() RETURNS boolean \
                 LANGUAGE plpgsql VOLATILE AS $$ BEGIN \
                 PERFORM pg_advisory_xact_lock({gate_namespace}, {gate_id}); RETURN true; END $$"
        ),
        format!(
            "ALTER TABLE \"{schema}\".contribution_projection_current ENABLE ROW LEVEL SECURITY"
        ),
        format!(
            "CREATE POLICY projection_snapshot_reader ON \"{schema}\".contribution_projection_current \
                 FOR SELECT TO \"{role}\" USING (\"{schema}\".projection_snapshot_gate())"
        ),
    ] {
        sqlx::query(AssertSqlSafe(statement))
            .execute(&harness.admin)
            .await
            .unwrap();
    }
    let url = env::var("RATAHQ_TEST_DATABASE_URL").unwrap();
    let reader = PostgresStore::connect_runtime_with_options(
        PgConnectOptions::from_str(&url)
            .unwrap()
            .username(&role)
            .password(password)
            .application_name(&role)
            .options([("search_path", schema.as_str())]),
    )
    .await
    .unwrap();
    let mut gate = harness.admin.acquire().await.unwrap();
    sqlx::query("SELECT pg_advisory_lock($1, $2)")
        .bind(gate_namespace)
        .bind(gate_id)
        .execute(&mut *gate)
        .await
        .unwrap();
    let reading = {
        let reader = reader.clone();
        let principal = principal.clone();
        let query = query.clone();
        tokio::spawn(async move { reader.contribution_projection(&principal, &query).await })
    };
    // Poll server-observed lock waiting, not timing or a task-start barrier: the query's
    // snapshot is known to exist before the writer is allowed to commit.
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM pg_locks AS lock \
                 JOIN pg_stat_activity AS activity USING (pid) \
                 WHERE activity.application_name = $1 AND lock.locktype = 'advisory' \
                 AND NOT lock.granted)",
            )
            .bind(&role)
            .fetch_one(&harness.admin)
            .await
            .unwrap();
            if waiting {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    record.record_bytes = b"ineligible".to_vec();
    record.projection.as_mut().unwrap().state = ContributionProjectionState::Ineligible;
    operation.operation_id = "projection-ineligible".to_owned();
    operation.key.idempotency_key = "projection-ineligible".to_owned();
    harness
        .store
        .put_service_snapshot_and_operation(
            &principal,
            ServiceOperationWrite {
                snapshot: &snapshot,
                expected: SnapshotRevision(2),
                operation: &operation,
                prune_before_unix_seconds: 0,
                records: &[record],
                expected_record_count: 1,
            },
        )
        .await
        .unwrap();
    let unlocked: bool = sqlx::query_scalar("SELECT pg_advisory_unlock($1, $2)")
        .bind(gate_namespace)
        .bind(gate_id)
        .fetch_one(&mut *gate)
        .await
        .unwrap();
    assert!(unlocked);
    assert_eq!(
        tokio::time::timeout(std::time::Duration::from_secs(10), reading)
            .await
            .unwrap()
            .unwrap()
            .unwrap(),
        before,
    );
    let after = reader
        .contribution_projection(&principal, &query)
        .await
        .unwrap();
    assert!(after.matched_grant);
    assert!(after.counts_by_type.is_empty());
    assert!(after.records.is_empty());

    reader.close().await;
    drop(gate);
    for statement in [
        format!(
            "DROP POLICY projection_snapshot_reader ON \"{schema}\".contribution_projection_current"
        ),
        format!("DROP OWNED BY \"{role}\""),
        format!("DROP ROLE \"{role}\""),
    ] {
        sqlx::query(AssertSqlSafe(statement))
            .execute(&harness.admin)
            .await
            .unwrap();
    }
    harness.teardown().await;
}

#[tokio::test]
async fn operation_id_lookup_is_exact_partitioned_pruned_and_unique() {
    let harness = required_harness().await;
    let store = &harness.store;
    let operator_a = OperatorPrincipal::new("operation-id-a").unwrap();
    let operator_b = OperatorPrincipal::new("operation-id-b").unwrap();
    let initial = service_snapshot(b"initial");
    for operator in [&operator_a, &operator_b] {
        store
            .put_service_snapshot(operator, &initial, None)
            .await
            .unwrap();
    }
    let operation_a = OperationRecord {
        result_bytes: b"exact-result\0bytes".to_vec(),
        ..operation()
    };
    let operation_b = OperationRecord {
        result_bytes: b"other-operator".to_vec(),
        ..operation_a.clone()
    };
    for (operator, record) in [(&operator_a, &operation_a), (&operator_b, &operation_b)] {
        store
            .put_service_snapshot_and_operation(
                operator,
                ServiceOperationWrite {
                    snapshot: &initial,
                    expected: SnapshotRevision(1),
                    operation: record,
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
            )
            .await
            .unwrap();
        assert_eq!(
            store
                .get_operation_by_id(operator, &record.operation_id)
                .await
                .unwrap(),
            Some(record.clone()),
        );
    }
    assert_eq!(
        store
            .get_operation_by_id(&operator_a, "unknown")
            .await
            .unwrap(),
        None
    );
    for invalid in [
        "",
        "bad\0id",
        &"x".repeat(ratahq_store::MAX_STORE_KEY_BYTES + 1),
    ] {
        assert!(matches!(
            store.get_operation_by_id(&operator_a, invalid).await,
            Err(StoreError::RecordRefused { .. }),
        ));
    }
    let duplicate = OperationRecord {
        key: OperationKey {
            idempotency_key: "different-key-same-id".to_owned(),
            ..operation_a.key.clone()
        },
        ..operation_a.clone()
    };
    let snapshot_before = store.get_service_snapshot(&operator_a).await.unwrap();
    let journal_before = store.journal(0, 100).await.unwrap();
    assert!(matches!(
        store
            .put_service_snapshot_and_operation(
                &operator_a,
                ServiceOperationWrite {
                    snapshot: &service_snapshot(b"must-not-commit"),
                    expected: SnapshotRevision(2),
                    operation: &duplicate,
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
            )
            .await,
        Err(StoreError::RecordRefused { .. }),
    ));
    assert_eq!(
        store.get_service_snapshot(&operator_a).await.unwrap(),
        snapshot_before
    );
    assert_eq!(
        store
            .get_operation(&operator_a, &duplicate.key)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .get_operation_by_id(&operator_a, &operation_a.operation_id)
            .await
            .unwrap(),
        Some(operation_a.clone()),
    );
    assert_eq!(store.journal(0, 100).await.unwrap(), journal_before);
    let newer = OperationRecord {
        operation_id: "operation.new".to_owned(),
        created_at_unix_seconds: operation_a.created_at_unix_seconds + 1,
        ..duplicate
    };
    store
        .put_service_snapshot_and_operation(
            &operator_a,
            ServiceOperationWrite {
                snapshot: &initial,
                expected: SnapshotRevision(2),
                operation: &newer,
                prune_before_unix_seconds: newer.created_at_unix_seconds,
                records: &[],
                expected_record_count: 0,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .get_operation_by_id(&operator_a, &operation_a.operation_id)
            .await
            .unwrap(),
        None,
    );
    assert_eq!(
        store
            .get_operation_by_id(&operator_b, &operation_b.operation_id)
            .await
            .unwrap(),
        Some(operation_b),
    );
    assert_eq!(
        store
            .get_operation_by_id(&operator_a, &newer.operation_id)
            .await
            .unwrap(),
        Some(newer.clone()),
    );
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE \"{}\".operations SET result_bytes = $1 WHERE operator_principal = $2 AND operation_id = $3",
        harness.schema,
    )))
    .bind(b"tampered".as_slice())
    .bind(operator_a.as_str())
    .bind(&newer.operation_id)
    .execute(&harness.admin)
    .await
    .unwrap();
    assert!(matches!(
        store
            .get_operation_by_id(&operator_a, &newer.operation_id)
            .await,
        Err(StoreError::Backend { .. }),
    ));
    assert!(matches!(
        store.get_operation(&operator_a, &newer.key).await,
        Err(StoreError::Backend { .. }),
    ));
    harness.teardown().await;
}

#[tokio::test]
async fn operation_purge_is_capped_oldest_first_and_releases_ids_eagerly() {
    let harness = required_harness().await;
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-purge-cap").unwrap();
    let initial = service_snapshot(b"initial");
    store
        .put_service_snapshot(&operator, &initial, None)
        .await
        .unwrap();
    let operation_at = |index: usize, created_at: u64| {
        let mut record = operation();
        record.key.idempotency_key = format!("key-{index}");
        record.operation_id = format!("operation-{index}");
        record.created_at_unix_seconds = created_at;
        record
    };
    let backlog = MAX_OPERATION_PURGE_PER_COMMIT + 5;
    let mut revision = SnapshotRevision(1);
    for index in 0..backlog {
        let committed = store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &initial,
                    expected: revision,
                    operation: &operation_at(index, 100 + index as u64),
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
            )
            .await
            .unwrap();
        revision = match committed {
            AtomicServiceOperationOutcome::Committed { revision } => revision,
            AtomicServiceOperationOutcome::Existing { .. } => {
                panic!("fresh operation key replayed as existing");
            }
        };
    }
    let drain = operation_at(backlog, 10_000);
    store
        .put_service_snapshot_and_operation(
            &operator,
            ServiceOperationWrite {
                snapshot: &initial,
                expected: revision,
                operation: &drain,
                prune_before_unix_seconds: 5_000,
                records: &[],
                expected_record_count: 0,
            },
        )
        .await
        .unwrap();
    revision = SnapshotRevision(revision.0 + 1);
    for index in 0..MAX_OPERATION_PURGE_PER_COMMIT {
        assert_eq!(
            store
                .get_operation(&operator, &operation_at(index, 0).key)
                .await
                .unwrap(),
            None,
            "expired row {index} below the purge cap must be gone"
        );
    }
    for index in MAX_OPERATION_PURGE_PER_COMMIT..backlog {
        assert!(
            store
                .get_operation(&operator, &operation_at(index, 0).key)
                .await
                .unwrap()
                .is_some(),
            "expired row {index} above the purge cap must stay readable"
        );
    }
    // Expiry releases the identifier immediately even while the row lingers: rebind
    // the newest lingering id to a fresh key on the very next commit.
    let lingering = backlog - 1;
    let mut rebound = operation_at(lingering, 10_000);
    rebound.key.idempotency_key = "key-rebound".to_owned();
    rebound.result_bytes = b"rebound".to_vec();
    store
        .put_service_snapshot_and_operation(
            &operator,
            ServiceOperationWrite {
                snapshot: &initial,
                expected: revision,
                operation: &rebound,
                prune_before_unix_seconds: 5_000,
                records: &[],
                expected_record_count: 0,
            },
        )
        .await
        .unwrap();
    revision = SnapshotRevision(revision.0 + 1);
    assert_eq!(
        store
            .get_operation(&operator, &operation_at(lingering, 0).key)
            .await
            .unwrap(),
        None,
        "rebinding an expired id releases its lingering row"
    );
    assert_eq!(
        store
            .get_operation_by_id(&operator, &rebound.operation_id)
            .await
            .unwrap(),
        Some(rebound.clone()),
    );
    // The next commit drains the four rows the capped purge left behind.
    let last = operation_at(backlog + 1, 10_000);
    store
        .put_service_snapshot_and_operation(
            &operator,
            ServiceOperationWrite {
                snapshot: &initial,
                expected: revision,
                operation: &last,
                prune_before_unix_seconds: 5_000,
                records: &[],
                expected_record_count: 0,
            },
        )
        .await
        .unwrap();
    for index in MAX_OPERATION_PURGE_PER_COMMIT..lingering {
        assert_eq!(
            store
                .get_operation(&operator, &operation_at(index, 0).key)
                .await
                .unwrap(),
            None,
            "expired row {index} must drain on a later commit"
        );
    }
    assert_eq!(
        store.get_operation(&operator, &rebound.key).await.unwrap(),
        Some(rebound)
    );
    assert_eq!(
        store.get_operation(&operator, &last.key).await.unwrap(),
        Some(last)
    );
    harness.teardown().await;
}

#[tokio::test]
async fn atomic_service_operation_is_concurrent_partitioned_and_restart_durable() {
    let harness = required_harness().await;
    let store = &harness.store;
    let operator_a = OperatorPrincipal::new("operator-a").unwrap();
    let operator_b = OperatorPrincipal::new("operator-b").unwrap();
    let initial = service_snapshot(b"initial-service");
    for operator in [&operator_a, &operator_b] {
        assert_eq!(
            store
                .put_service_snapshot(operator, &initial, None)
                .await
                .unwrap(),
            SnapshotRevision(1)
        );
    }

    let operation_a = operation();
    let candidate_a = service_snapshot(b"operator-a-candidate");
    let (first, second) = tokio::join!(
        store.put_service_snapshot_and_operation(
            &operator_a,
            ServiceOperationWrite {
                snapshot: &candidate_a,
                expected: SnapshotRevision(1),
                operation: &operation_a,
                prune_before_unix_seconds: 0,
                records: &[],
                expected_record_count: 0,
            },
        ),
        store.put_service_snapshot_and_operation(
            &operator_a,
            ServiceOperationWrite {
                snapshot: &candidate_a,
                expected: SnapshotRevision(1),
                operation: &operation_a,
                prune_before_unix_seconds: 0,
                records: &[],
                expected_record_count: 0,
            },
        ),
    );
    let outcomes = [first.unwrap(), second.unwrap()];
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| matches!(
                outcome,
                AtomicServiceOperationOutcome::Committed {
                    revision: SnapshotRevision(2)
                }
            ))
            .count(),
        1
    );
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| matches!(outcome, AtomicServiceOperationOutcome::Existing { revision: SnapshotRevision(2), operation: existing } if **existing == operation_a))
            .count(),
        1
    );

    let mut changed_replay = operation_a.clone();
    changed_replay.semantic_fingerprint_sha256 = digest('c');
    changed_replay.result_bytes = b"changed-result".to_vec();
    assert!(matches!(
        store
            .put_service_snapshot_and_operation(
                &operator_a,
                ServiceOperationWrite {
                    snapshot: &candidate_a,
                    expected: SnapshotRevision(1),
                    operation: &changed_replay,
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
            )
            .await,
        Err(StoreError::IdempotencyConflict { .. })
    ));

    let operation_b = OperationRecord {
        operation_id: "operation.b".to_owned(),
        semantic_fingerprint_sha256: digest('d'),
        created_at_unix_seconds: 200,
        result_bytes: b"operator-b-result".to_vec(),
        ..operation_a.clone()
    };
    assert_eq!(
        store
            .put_service_snapshot_and_operation(
                &operator_b,
                ServiceOperationWrite {
                    snapshot: &service_snapshot(b"operator-b-candidate"),
                    expected: SnapshotRevision(1),
                    operation: &operation_b,
                    prune_before_unix_seconds: 1_000,
                    records: &[],
                    expected_record_count: 0,
                },
            )
            .await
            .unwrap(),
        AtomicServiceOperationOutcome::Committed {
            revision: SnapshotRevision(2)
        }
    );
    assert_eq!(
        store
            .get_operation(&operator_a, &operation_a.key)
            .await
            .unwrap(),
        Some(operation_a.clone())
    );
    assert_eq!(
        store
            .get_operation(&operator_b, &operation_b.key)
            .await
            .unwrap(),
        Some(operation_b.clone())
    );

    for invalid in [0, i64::MAX as u64 + 1] {
        let invalid_operation = OperationRecord {
            key: OperationKey {
                idempotency_key: format!("invalid-{invalid}"),
                ..operation_a.key.clone()
            },
            created_at_unix_seconds: invalid,
            ..operation_a.clone()
        };
        assert!(matches!(
            store
                .put_service_snapshot_and_operation(
                    &operator_a,
                    ServiceOperationWrite {
                        snapshot: &service_snapshot(b"must-not-commit"),
                        expected: SnapshotRevision(2),
                        operation: &invalid_operation,
                        prune_before_unix_seconds: 0,
                        records: &[],
                        expected_record_count: 0,
                    },
                )
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
    }
    let uppercase_digest = OperationRecord {
        key: OperationKey {
            idempotency_key: "invalid-uppercase-digest".to_owned(),
            ..operation_a.key.clone()
        },
        semantic_fingerprint_sha256: format!("sha256:{}", "A".repeat(64)),
        ..operation_a.clone()
    };
    assert!(matches!(
        store
            .put_service_snapshot_and_operation(
                &operator_a,
                ServiceOperationWrite {
                    snapshot: &service_snapshot(b"must-not-commit"),
                    expected: SnapshotRevision(2),
                    operation: &uppercase_digest,
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
            )
            .await,
        Err(StoreError::RecordRefused { .. })
    ));
    assert_eq!(
        store
            .get_service_snapshot(&operator_a)
            .await
            .unwrap()
            .unwrap()
            .revision,
        SnapshotRevision(2)
    );

    let url = env::var("RATAHQ_TEST_DATABASE_URL").unwrap();
    let options = PgConnectOptions::from_str(&url)
        .unwrap()
        .options([("search_path", harness.schema.as_str())]);
    let restarted = PostgresStore::connect_with_options(options).await.unwrap();
    assert_eq!(
        restarted
            .get_operation(&operator_a, &operation_a.key)
            .await
            .unwrap(),
        Some(operation_a)
    );
    assert_eq!(
        restarted
            .get_operation(&operator_b, &operation_b.key)
            .await
            .unwrap(),
        Some(operation_b)
    );
    restarted.close().await;
    harness.teardown().await;
}

#[tokio::test]
async fn service_snapshots_replace_whole_and_journal() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-principal").unwrap();

    assert!(
        store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .is_none()
    );

    // Sealed bytes are binary and byte-transparent: NUL and high bytes must round trip
    // through `bytea` unchanged, unlike the jsonb-backed records which refuse U+0000.
    let first = service_snapshot(b"sealed\x00service\xffv1");
    store
        .put_service_snapshot(&operator, &first, None)
        .await
        .unwrap();
    assert_eq!(
        store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap()
            .snapshot,
        first
    );

    // Replaced whole, the newest sealed snapshot wins.
    let second = service_snapshot(b"sealed-service-v2");
    store
        .put_service_snapshot(&operator, &second, Some(SnapshotRevision(1)))
        .await
        .unwrap();
    let read = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap()
        .snapshot;
    assert_eq!(read, second);

    let journal = store.journal(0, 10).await.unwrap();
    assert_eq!(journal.len(), 2);
    assert_eq!(journal[0].sequence, 1);
    assert_eq!(journal[1].sequence, 2);
    assert!(matches!(
        &journal[1].event,
        StoreEvent::ServiceSnapshotReplaced {
            operator_principal,
            service_snapshot_sha256,
        } if operator_principal == "operator-principal"
            && service_snapshot_sha256 == &bytes_sha256(b"sealed-service-v2")
    ));

    // Two operators do not see each other's snapshot.
    let other = OperatorPrincipal::new("other-operator").unwrap();
    assert!(store.get_service_snapshot(&other).await.unwrap().is_none());
    store
        .put_service_snapshot(&other, &service_snapshot(b"theirs"), None)
        .await
        .unwrap();
    assert_eq!(
        store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap()
            .snapshot,
        second
    );
    assert_eq!(
        store
            .get_service_snapshot(&other)
            .await
            .unwrap()
            .unwrap()
            .snapshot,
        service_snapshot(b"theirs")
    );

    harness.teardown().await;
}

#[tokio::test]
async fn empty_service_snapshots_are_refused_before_storage() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-principal").unwrap();

    assert!(matches!(
        store
            .put_service_snapshot(&operator, &service_snapshot(b""), None)
            .await,
        Err(StoreError::RecordRefused { .. })
    ));
    // No row, and nothing refused into the journal.
    assert!(
        store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .is_none()
    );
    assert!(store.journal(0, 10).await.unwrap().is_empty());

    harness.teardown().await;
}

// --------------------------------------------------------------------------
// Optimistic-concurrency fencing on service snapshots.
//
// The fence is the whole reason the revision exists: a blind replace-whole let a second
// writer discard a first writer's state with no signal at all. These cases prove both halves
// — that a correct expectation advances, and that a wrong one refuses *and writes nothing*.
// --------------------------------------------------------------------------

#[tokio::test]
async fn service_snapshot_revisions_start_at_one_and_advance() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-principal").unwrap();

    // First write believes there is no row, and the row it creates is revision 1.
    let first = service_snapshot(b"sealed-v1");
    let revision = store
        .put_service_snapshot(&operator, &first, None)
        .await
        .unwrap();
    assert_eq!(revision, SnapshotRevision(1));
    let read = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.snapshot, first);
    assert_eq!(read.revision, SnapshotRevision(1));

    // A correct expectation advances by exactly one, 1 -> 2 -> 3, and the read agrees each
    // time. The returned revision is the one a caller must carry into its next write.
    let second = service_snapshot(b"sealed-v2");
    assert_eq!(
        store
            .put_service_snapshot(&operator, &second, Some(SnapshotRevision(1)))
            .await
            .unwrap(),
        SnapshotRevision(2)
    );
    let read = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.snapshot, second);
    assert_eq!(read.revision, SnapshotRevision(2));

    let third = service_snapshot(b"sealed-v3");
    assert_eq!(
        store
            .put_service_snapshot(&operator, &third, Some(SnapshotRevision(2)))
            .await
            .unwrap(),
        SnapshotRevision(3)
    );
    let read = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.snapshot, third);
    assert_eq!(read.revision, SnapshotRevision(3));

    // Three accepted writes, three journal events, gapless.
    let journal = store.journal(0, 10).await.unwrap();
    assert_eq!(journal.len(), 3);
    assert_eq!(
        journal
            .iter()
            .map(|record| record.sequence)
            .collect::<Vec<u64>>(),
        vec![1, 2, 3]
    );

    harness.teardown().await;
}

#[tokio::test]
async fn identical_service_snapshot_bytes_still_advance_the_revision() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-principal").unwrap();

    // The revision is the row's version, not the content's: what is fenced is "did anyone
    // else write since I read", never "did the content change". Byte-identical writes must
    // therefore advance it, and must journal each time.
    let same = service_snapshot(b"sealed-identical");
    assert_eq!(
        store
            .put_service_snapshot(&operator, &same, None)
            .await
            .unwrap(),
        SnapshotRevision(1)
    );
    assert_eq!(
        store
            .put_service_snapshot(&operator, &same, Some(SnapshotRevision(1)))
            .await
            .unwrap(),
        SnapshotRevision(2)
    );
    let read = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.snapshot, same);
    assert_eq!(read.revision, SnapshotRevision(2));
    assert_eq!(store.journal(0, 10).await.unwrap().len(), 2);

    // And the now-stale revision 1 is refused even though the bytes would not have changed.
    assert!(matches!(
        store
            .put_service_snapshot(&operator, &same, Some(SnapshotRevision(1)))
            .await,
        Err(StoreError::RevisionConflict {
            expected: Some(1),
            found: Some(2),
        })
    ));

    harness.teardown().await;
}

#[tokio::test]
async fn a_stale_expectation_refuses_and_writes_nothing() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-principal").unwrap();

    let first = service_snapshot(b"sealed-v1");
    store
        .put_service_snapshot(&operator, &first, None)
        .await
        .unwrap();
    let second = service_snapshot(b"sealed-v2");
    store
        .put_service_snapshot(&operator, &second, Some(SnapshotRevision(1)))
        .await
        .unwrap();
    let journal_before = store.journal(0, 100).await.unwrap();
    assert_eq!(journal_before.len(), 2);

    // A writer that read at revision 1 and is now two behind. The refusal names both sides.
    let clobber = service_snapshot(b"sealed-clobber");
    assert!(matches!(
        store
            .put_service_snapshot(&operator, &clobber, Some(SnapshotRevision(1)))
            .await,
        Err(StoreError::RevisionConflict {
            expected: Some(1),
            found: Some(2),
        })
    ));

    // The stored row is exactly what it was: bytes and revision all unchanged.
    let read = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.snapshot, second);
    assert_eq!(read.revision, SnapshotRevision(2));

    // And nothing was journalled. A conflict that still appended would be a silent
    // half-write: history claiming a replacement that never happened.
    assert_eq!(store.journal(0, 100).await.unwrap(), journal_before);

    harness.teardown().await;
}

#[tokio::test]
async fn expectations_that_disagree_about_the_row_existing_refuse() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-principal").unwrap();

    // `Some(r)` against an absent row: the caller believes in a row that is not there.
    assert!(matches!(
        store
            .put_service_snapshot(
                &operator,
                &service_snapshot(b"sealed-v1"),
                Some(SnapshotRevision(1))
            )
            .await,
        Err(StoreError::RevisionConflict {
            expected: Some(1),
            found: None,
        })
    ));
    assert!(
        store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .is_none()
    );
    assert!(store.journal(0, 100).await.unwrap().is_empty());

    // `None` against an existing row: a fresh writer that never read must not clobber.
    let stored = service_snapshot(b"sealed-v1");
    store
        .put_service_snapshot(&operator, &stored, None)
        .await
        .unwrap();
    assert!(matches!(
        store
            .put_service_snapshot(&operator, &service_snapshot(b"sealed-clobber"), None)
            .await,
        Err(StoreError::RevisionConflict {
            expected: None,
            found: Some(1),
        })
    ));
    let read = store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.snapshot, stored);
    assert_eq!(read.revision, SnapshotRevision(1));
    // Exactly the one accepted write is in the journal.
    assert_eq!(store.journal(0, 100).await.unwrap().len(), 1);

    harness.teardown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_service_snapshot_writers_leave_exactly_one_winner() {
    let Some(harness) = harness().await else {
        return;
    };
    let operator = OperatorPrincipal::new("operator-principal").unwrap();

    // The race the fence exists for, driven through the real database rather than reasoned
    // about: two writers read the same revision and both write. The compare-and-set decides,
    // not arrival order, so exactly one may commit.
    //
    // Rounds, because a single pair could in principle be scheduled end to end and prove
    // nothing about contention. Each round starts both tasks against a shared deadline so
    // they enter the transaction together, and every round must still produce one winner and
    // one `RevisionConflict` — never two winners, never two losers.
    const ROUNDS: u64 = 8;

    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"sealed-seed"), None)
        .await
        .unwrap();

    for round in 1..=ROUNDS {
        let expected = Some(SnapshotRevision(round));
        // Far enough ahead that both tasks are spawned and parked before either fires.
        let start = tokio::time::Instant::now() + std::time::Duration::from_millis(50);
        let mut tasks = Vec::new();
        for writer in 0..2u8 {
            let store = harness.store.clone();
            let operator = operator.clone();
            let payload =
                service_snapshot(format!("sealed-round-{round}-writer-{writer}").as_bytes());
            tasks.push(tokio::spawn(async move {
                tokio::time::sleep_until(start).await;
                store
                    .put_service_snapshot(&operator, &payload, expected)
                    .await
            }));
        }

        let mut winners = 0usize;
        let mut conflicts = 0usize;
        for task in tasks {
            match task.await.unwrap() {
                Ok(revision) => {
                    assert_eq!(revision, SnapshotRevision(round + 1));
                    winners += 1;
                }
                Err(StoreError::RevisionConflict { expected, found }) => {
                    assert_eq!(expected, Some(round));
                    assert_eq!(found, Some(round + 1));
                    conflicts += 1;
                }
                Err(other) => panic!("round {round}: unexpected outcome {other}"),
            }
        }
        assert_eq!(winners, 1, "round {round}: expected exactly one winner");
        assert_eq!(conflicts, 1, "round {round}: expected exactly one conflict");

        // One winner means one row advance and one journal append per round: the loser wrote
        // nothing at all, which is the property a lost update would violate.
        let read = harness
            .store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read.revision, SnapshotRevision(round + 1));
        assert_eq!(
            harness.store.journal(0, 1000).await.unwrap().len() as u64,
            round + 1
        );
    }

    harness.teardown().await;
}

#[tokio::test]
async fn immutable_records_are_idempotent_and_conflict_refused() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;

    store.put_snapshot(&snapshot("epoch.1", 2)).await.unwrap();
    // Identical content: idempotent, and it must not journal a second time.
    store.put_snapshot(&snapshot("epoch.1", 2)).await.unwrap();
    assert!(matches!(
        store.put_snapshot(&snapshot("epoch.1", 3)).await,
        Err(StoreError::ImmutableConflict { .. })
    ));
    assert_eq!(store.journal(0, 10).await.unwrap().len(), 1);
    assert_eq!(
        store
            .get_snapshot("consumer.makeup", "epoch.1")
            .await
            .unwrap()
            .unwrap(),
        snapshot("epoch.1", 2)
    );

    let manifest = manifest();
    store.put_manifest(&manifest).await.unwrap();
    store.put_manifest(&manifest).await.unwrap();
    assert_eq!(
        store
            .get_manifest(&manifest.mechanism_sha256)
            .await
            .unwrap()
            .unwrap(),
        manifest
    );
    // One snapshot event and one manifest event: the idempotent repeats added nothing.
    assert_eq!(store.journal(0, 10).await.unwrap().len(), 2);

    harness.teardown().await;
}

#[tokio::test]
async fn artifacts_are_keyed_by_their_own_digest_and_conflict() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;

    let manifest = manifest();
    store.put_manifest(&manifest).await.unwrap();
    let first = artifact(&manifest.mechanism_sha256, Rational::new(1, 8));
    let digest = store.put_artifact(&first).await.unwrap();
    // Same content, same digest, no second row and no second journal event.
    assert_eq!(store.put_artifact(&first).await.unwrap(), digest);
    assert_eq!(store.get_artifact(&digest).await.unwrap().unwrap(), first);

    // Different content is a different digest, so it is a different immutable record, not a
    // conflict. The conflict case is a digest key holding different content, which the
    // adapter can only reach by comparing what it read.
    let second = artifact(&manifest.mechanism_sha256, Rational::new(1, 4));
    let second_digest = store.put_artifact(&second).await.unwrap();
    assert_ne!(second_digest, digest);

    let journal = store.journal(0, 10).await.unwrap();
    assert_eq!(journal.len(), 3);
    assert!(matches!(
        journal[2].event,
        StoreEvent::ArtifactStored { .. }
    ));

    harness.teardown().await;
}

#[tokio::test]
async fn invalid_records_are_refused_before_storage() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;

    // A manifest whose declared digest does not re-derive is refused, never stored.
    let mut tampered = manifest();
    tampered.mechanism_sha256 = format!("sha256:{}", "0".repeat(64));
    assert!(matches!(
        store.put_manifest(&tampered).await,
        Err(StoreError::RecordRefused { .. })
    ));
    assert!(
        store
            .get_manifest(&tampered.mechanism_sha256)
            .await
            .unwrap()
            .is_none()
    );

    // An artifact claiming production authority fails its own `validate`, so it is refused.
    let mut claiming_production = artifact(&manifest().mechanism_sha256, Rational::new(1, 8));
    claiming_production.production_authorized = true;
    assert!(matches!(
        store.put_artifact(&claiming_production).await,
        Err(StoreError::RecordRefused { .. })
    ));

    // An artifact whose anchor weights do not sum to one is refused too.
    let mut unnormalized = artifact(&manifest().mechanism_sha256, Rational::new(1, 8));
    unnormalized
        .anchor_vector
        .insert("anchor-group:bob".to_owned(), Rational::new(1, 2));
    assert!(matches!(
        store.put_artifact(&unnormalized).await,
        Err(StoreError::RecordRefused { .. })
    ));

    // Nothing was refused into the journal.
    assert!(store.journal(0, 10).await.unwrap().is_empty());

    harness.teardown().await;
}

#[tokio::test]
async fn remediation_math_01_postgres_adapter_put_artifact_matrix() {
    let harness = required_harness().await;
    ratahq_store::conformance::check_artifact_binding_store_conformance(&harness.store)
        .await
        .unwrap();
    harness.teardown().await;
}

#[tokio::test]
async fn journal_pages_by_sequence() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;

    store.put_roster(&roster()).await.unwrap();
    store.put_roster(&roster()).await.unwrap();
    store.put_roster(&roster()).await.unwrap();

    let page = store.journal(1, 1).await.unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].sequence, 2);
    assert!(store.journal(3, 10).await.unwrap().is_empty());

    // Gapless from 1, in order, with no holes left by a PostgreSQL sequence.
    let all = store.journal(0, 100).await.unwrap();
    let sequences: Vec<u64> = all.iter().map(|record| record.sequence).collect();
    assert_eq!(sequences, vec![1, 2, 3]);
    // A zero limit is an empty page, not an unbounded read.
    assert!(store.journal(0, 0).await.unwrap().is_empty());
    // The high-water probe agrees with the paged journal without loading it.
    assert_eq!(store.journal_high_water().await.unwrap(), 3);
    assert!(
        store
            .journal(store.journal_high_water().await.unwrap(), 10)
            .await
            .unwrap()
            .is_empty()
    );

    harness.teardown().await;
}

#[tokio::test]
async fn journal_high_water_refuses_a_holed_journal() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;

    store.put_roster(&roster()).await.unwrap();
    store.put_roster(&roster()).await.unwrap();
    store.put_roster(&roster()).await.unwrap();
    assert_eq!(store.journal_high_water().await.unwrap(), 3);
    sqlx::query(AssertSqlSafe(format!(
        "DELETE FROM \"{}\".journal WHERE \"sequence\" = 2",
        harness.schema,
    )))
    .execute(&harness.admin)
    .await
    .unwrap();
    assert!(matches!(
        store.journal_high_water().await,
        Err(StoreError::JournalNotGapless {
            rows: 2,
            high_water: 3
        })
    ));

    harness.teardown().await;
}

#[tokio::test]
async fn expired_operation_key_neither_replays_nor_conflicts() {
    let harness = required_harness().await;
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-expired-key").unwrap();
    let snapshot = service_snapshot(b"candidate");
    store
        .put_service_snapshot(&operator, &snapshot, None)
        .await
        .unwrap();
    let original = operation();
    store
        .put_service_snapshot_and_operation(
            &operator,
            ServiceOperationWrite {
                snapshot: &snapshot,
                expected: SnapshotRevision(1),
                operation: &original,
                prune_before_unix_seconds: 0,
                records: &[],
                expected_record_count: 0,
            },
        )
        .await
        .unwrap();
    let reused = OperationRecord {
        operation_id: "operation.reused".to_owned(),
        semantic_fingerprint_sha256: digest('c'),
        created_at_unix_seconds: 10_000,
        result_bytes: b"reused".to_vec(),
        ..original.clone()
    };
    // Same key, new meaning, past the horizon: commits fresh, no idempotency conflict.
    assert!(matches!(
        store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &snapshot,
                    expected: SnapshotRevision(2),
                    operation: &reused,
                    prune_before_unix_seconds: 5_000,
                    records: &[],
                    expected_record_count: 0,
                },
            )
            .await
            .unwrap(),
        AtomicServiceOperationOutcome::Committed {
            revision: SnapshotRevision(3)
        }
    ));
    assert_eq!(
        store.get_operation(&operator, &original.key).await.unwrap(),
        Some(reused.clone())
    );
    assert_eq!(
        store
            .get_operation_by_id(&operator, &original.operation_id)
            .await
            .unwrap(),
        None
    );
    // Same key and exact meaning, past the horizon: no Existing replay; the write meets
    // the revision fence like any new operation.
    assert!(matches!(
        store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &snapshot,
                    expected: SnapshotRevision(1),
                    operation: &reused,
                    prune_before_unix_seconds: 20_000,
                    records: &[],
                    expected_record_count: 0,
                },
            )
            .await,
        Err(StoreError::RevisionConflict { .. })
    ));

    harness.teardown().await;
}

#[tokio::test]
async fn replay_does_not_release_an_unrelated_expired_operation_id() {
    let harness = required_harness().await;
    let store = &harness.store;
    let operator = OperatorPrincipal::new("operator-replay-retention").unwrap();
    let snapshot = service_snapshot(b"candidate");
    store
        .put_service_snapshot(&operator, &snapshot, None)
        .await
        .unwrap();
    let expired = operation();
    let active = OperationRecord {
        key: OperationKey {
            idempotency_key: "active-key".to_owned(),
            ..expired.key.clone()
        },
        operation_id: "operation.active".to_owned(),
        created_at_unix_seconds: 10_000,
        ..expired.clone()
    };
    for (index, record) in [&expired, &active].into_iter().enumerate() {
        store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &snapshot,
                    expected: SnapshotRevision(index as u64 + 1),
                    operation: record,
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
            )
            .await
            .unwrap();
    }
    let journal_before = store.journal_head().await.unwrap();
    // Exact replay is resolved from the committed key and semantic fingerprint. The incoming
    // operation id and stale fences cannot change its outcome or trigger unrelated retention.
    let replay = OperationRecord {
        operation_id: expired.operation_id.clone(),
        ..active.clone()
    };
    let outcome = store
        .put_service_snapshot_and_operation(
            &operator,
            ServiceOperationWrite {
                snapshot: &snapshot,
                expected: SnapshotRevision(99),
                operation: &replay,
                prune_before_unix_seconds: 5_000,
                records: &[],
                expected_record_count: 99,
            },
        )
        .await
        .unwrap();
    assert!(
        matches!(outcome, AtomicServiceOperationOutcome::Existing { revision: SnapshotRevision(3), operation } if *operation == active)
    );
    assert_eq!(
        store
            .get_operation_by_id(&operator, &expired.operation_id)
            .await
            .unwrap(),
        Some(expired.clone())
    );
    assert_eq!(store.journal_head().await.unwrap(), journal_before);
    // A fresh key may subsequently reclaim that expired identifier inside its atomic commit.
    let fresh = OperationRecord {
        key: OperationKey {
            idempotency_key: "fresh-key".to_owned(),
            ..active.key.clone()
        },
        operation_id: expired.operation_id.clone(),
        ..active.clone()
    };
    assert!(matches!(
        store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &snapshot,
                    expected: SnapshotRevision(3),
                    operation: &fresh,
                    prune_before_unix_seconds: 5_000,
                    records: &[],
                    expected_record_count: 0,
                }
            )
            .await
            .unwrap(),
        AtomicServiceOperationOutcome::Committed {
            revision: SnapshotRevision(4)
        }
    ));
    assert_eq!(
        store.get_operation(&operator, &expired.key).await.unwrap(),
        None
    );
    assert_eq!(
        store
            .get_operation_by_id(&operator, &fresh.operation_id)
            .await
            .unwrap(),
        Some(fresh)
    );
    assert_eq!(
        store
            .get_operation_by_id(&operator, &active.operation_id)
            .await
            .unwrap(),
        Some(active)
    );
    harness.teardown().await;
}

#[tokio::test]
async fn journal_head_reports_the_last_sequence_without_gap_verification() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;

    assert_eq!(store.journal_head().await.unwrap(), 0);
    store.put_roster(&roster()).await.unwrap();
    store.put_roster(&roster()).await.unwrap();
    store.put_roster(&roster()).await.unwrap();
    assert_eq!(store.journal_head().await.unwrap(), 3);
    sqlx::query(AssertSqlSafe(format!(
        "DELETE FROM \"{}\".journal WHERE \"sequence\" = 2",
        harness.schema,
    )))
    .execute(&harness.admin)
    .await
    .unwrap();
    // The cheap probe still answers; the verified probe is the one that refuses.
    assert_eq!(store.journal_head().await.unwrap(), 3);
    assert!(matches!(
        store.journal_high_water().await,
        Err(StoreError::JournalNotGapless { .. })
    ));

    harness.teardown().await;
}

#[tokio::test]
async fn absent_records_read_as_none() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;

    assert!(
        store
            .get_roster(&OperatorPrincipal::new("nobody").unwrap())
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .get_snapshot("consumer.makeup", "epoch.absent")
            .await
            .unwrap()
            .is_none()
    );
    let absent = format!("sha256:{}", "0".repeat(64));
    assert!(store.get_manifest(&absent).await.unwrap().is_none());
    assert!(store.get_artifact(&absent).await.unwrap().is_none());
    assert!(store.journal(0, 10).await.unwrap().is_empty());

    harness.teardown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_appends_keep_the_sequence_gapless() {
    let Some(harness) = harness().await else {
        return;
    };

    // The gapless sequence is the one property a database cannot give for free: it is
    // produced by `MAX(sequence) + 1` under SERIALIZABLE plus the adapter's bounded retry.
    // This drives real contention through that path rather than trusting the reasoning.
    const CONCURRENT_APPENDS: usize = 4;
    let mut tasks = Vec::new();
    for _ in 0..CONCURRENT_APPENDS {
        let store = harness.store.clone();
        tasks.push(tokio::spawn(
            async move { store.put_roster(&roster()).await },
        ));
    }
    for task in tasks {
        task.await.unwrap().unwrap();
    }

    let sequences: Vec<u64> = harness
        .store
        .journal(0, 100)
        .await
        .unwrap()
        .iter()
        .map(|record| record.sequence)
        .collect();
    let expected: Vec<u64> = (1..=CONCURRENT_APPENDS as u64).collect();
    // No duplicates, no holes, and every append landed exactly once.
    assert_eq!(sequences, expected);

    harness.teardown().await;
}

// --------------------------------------------------------------------------
// Contextual Passport v2 evidence parity
// --------------------------------------------------------------------------
//
// The same cases the in-memory reference proves for v2 evidence, run against real
// PostgreSQL: delivery identity first, digest-keyed immutability, grounded transitions
// and erasure, tombstone-survives-identity, and whole-replacement rosters.

fn evidence_delivery_key_for(tenant: &str, key: &str) -> EvidenceDeliveryKey {
    EvidenceDeliveryKey {
        tenant_id: tenant.to_owned(),
        key_epoch: 1,
        idempotency_key: key.to_owned(),
    }
}

fn evidence_delivery_key(key: &str) -> EvidenceDeliveryKey {
    evidence_delivery_key_for("tenant-1", key)
}

fn evidence_envelope_in(tenant: &str, id: &str, key: &str, bytes: &[u8]) -> EvidenceRecordEnvelope {
    EvidenceRecordEnvelope {
        record_kind: "typed-interaction-event".to_owned(),
        record_id: id.to_owned(),
        delivery: evidence_delivery_key_for(tenant, key),
        record_bytes: bytes.to_vec(),
    }
}

fn evidence_envelope(id: &str, key: &str, bytes: &[u8]) -> EvidenceRecordEnvelope {
    evidence_envelope_in("tenant-1", id, key, bytes)
}

fn evidence_transition_envelope_in(
    tenant: &str,
    id: &str,
    key: &str,
    target_id: &str,
    expected_lifecycle_revision: u64,
    bytes: &[u8],
) -> EvidenceTransitionEnvelope {
    EvidenceTransitionEnvelope {
        transition_id: id.to_owned(),
        target_kind: "typed-interaction-event".to_owned(),
        target_id: target_id.to_owned(),
        delivery: evidence_delivery_key_for(tenant, key),
        expected_lifecycle_revision,
        transition_bytes: bytes.to_vec(),
    }
}

fn evidence_transition_envelope(
    id: &str,
    key: &str,
    target_id: &str,
    expected_lifecycle_revision: u64,
    bytes: &[u8],
) -> EvidenceTransitionEnvelope {
    evidence_transition_envelope_in(
        "tenant-1",
        id,
        key,
        target_id,
        expected_lifecycle_revision,
        bytes,
    )
}

#[tokio::test]
async fn evidence_records_are_immutable_and_deliveries_are_idempotent_against_postgres() {
    let harness = required_harness().await;
    let store = &harness.store;

    let first = store
        .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
        .await
        .unwrap();
    assert!(matches!(first, EvidencePutOutcome::Stored { .. }));

    // Byte-identical redelivery under the same identity: an idempotent no-op.
    assert_eq!(
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
            .await
            .unwrap(),
        EvidencePutOutcome::DuplicateDelivery
    );
    // Same delivery identity, different content: the key is already bound to meaning.
    assert!(matches!(
        store
            .put_evidence_record(&evidence_envelope("event-2", "idem-1", b"other"))
            .await,
        Err(StoreError::IdempotencyConflict { .. })
    ));
    // Same record identity, different bytes: immutable records are never overwritten.
    assert!(matches!(
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-2", b"tampered"))
            .await,
        Err(StoreError::ImmutableConflict { .. })
    ));
    // Same record identity, same bytes, NEW delivery identity: a record is admitted once.
    assert!(matches!(
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-3", b"wire-bytes"))
            .await,
        Err(StoreError::RecordRefused { .. })
    ));
    // Every refusal wrote nothing and journalled nothing.
    assert_eq!(
        store.list_evidence_records("tenant-1").await.unwrap().len(),
        1
    );
    assert_eq!(store.journal(0, 100).await.unwrap().len(), 1);

    let read = store
        .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.record_sha256, bytes_sha256(b"wire-bytes"));
    assert_eq!(
        read.payload,
        EvidencePayload::Available {
            record_bytes: b"wire-bytes".to_vec()
        }
    );
    assert_eq!(
        store
            .get_evidence_delivery(&evidence_delivery_key("idem-1"))
            .await
            .unwrap(),
        Some(bytes_sha256(b"wire-bytes"))
    );

    harness.teardown().await;
}

#[tokio::test]
async fn evidence_gates_refuse_invalid_input_before_storage_against_postgres() {
    let harness = required_harness().await;
    let store = &harness.store;

    // Empty bytes are nothing to store.
    assert!(matches!(
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-1", b""))
            .await,
        Err(StoreError::RecordRefused { .. })
    ));
    // An empty record identity is refused.
    let no_id = evidence_envelope("", "idem-1", b"wire-bytes");
    assert!(matches!(
        store.put_evidence_record(&no_id).await,
        Err(StoreError::RecordRefused { .. })
    ));
    assert!(
        store
            .list_evidence_records("tenant-1")
            .await
            .unwrap()
            .is_empty()
    );
    assert!(store.journal(0, 100).await.unwrap().is_empty());

    harness.teardown().await;
}

#[tokio::test]
async fn transitions_require_their_stored_target_and_are_immutable_against_postgres() {
    let harness = required_harness().await;
    let store = &harness.store;

    // A transition about a record the store has never seen is refused, not archived.
    assert!(matches!(
        store
            .put_evidence_transition(&evidence_transition_envelope(
                "transition-1",
                "idem-t1",
                "event-1",
                0,
                b"transition-bytes"
            ))
            .await,
        Err(StoreError::RecordRefused { .. })
    ));
    store
        .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
        .await
        .unwrap();
    assert!(matches!(
        store
            .put_evidence_transition(&evidence_transition_envelope(
                "transition-1",
                "idem-t1",
                "event-1",
                0,
                b"transition-bytes"
            ))
            .await
            .unwrap(),
        EvidencePutOutcome::Stored { .. }
    ));
    // Delivery idempotency and identity immutability mirror the record rules.
    assert_eq!(
        store
            .put_evidence_transition(&evidence_transition_envelope(
                "transition-1",
                "idem-t1",
                "event-1",
                ratahq_store::MAX_EVIDENCE_LIFECYCLE_REVISION,
                b"transition-bytes"
            ))
            .await
            .unwrap(),
        EvidencePutOutcome::DuplicateDelivery
    );
    assert!(matches!(
        store
            .put_evidence_transition(&evidence_transition_envelope(
                "transition-1",
                "idem-t2",
                "event-1",
                1,
                b"other-bytes"
            ))
            .await,
        Err(StoreError::ImmutableConflict { .. })
    ));
    assert!(matches!(
        store
            .put_evidence_transition(&evidence_transition_envelope(
                "transition-1",
                "idem-t3",
                "event-1",
                1,
                b"transition-bytes"
            ))
            .await,
        Err(StoreError::RecordRefused { .. })
    ));
    let read = store
        .get_evidence_transition("tenant-1", "transition-1")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.transition_sha256, bytes_sha256(b"transition-bytes"));
    assert_eq!(read.target_id, "event-1");
    assert_eq!(
        store
            .list_evidence_transitions("tenant-1")
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        store
            .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap()
            .lifecycle_revision,
        1
    );
    assert_eq!(store.journal(0, 100).await.unwrap().len(), 2);

    harness.teardown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remediation_persist_03_transition_cas_is_atomic_against_postgres() {
    let harness = required_harness().await;
    harness
        .store
        .put_evidence_record(&evidence_envelope("event-cas", "idem-record", b"wire"))
        .await
        .unwrap();
    let left =
        evidence_transition_envelope("transition-left", "idem-left", "event-cas", 0, b"left");
    let right =
        evidence_transition_envelope("transition-right", "idem-right", "event-cas", 0, b"right");

    let (left_result, right_result) = tokio::join!(
        harness.store.put_evidence_transition(&left),
        harness.store.put_evidence_transition(&right)
    );
    let (winner, loser_delivery) = match (&left_result, &right_result) {
        (
            Ok(EvidencePutOutcome::Stored { .. }),
            Err(StoreError::RevisionConflict {
                expected: Some(0),
                found: Some(1),
            }),
        ) => (&left, &right.delivery),
        (
            Err(StoreError::RevisionConflict {
                expected: Some(0),
                found: Some(1),
            }),
            Ok(EvidencePutOutcome::Stored { .. }),
        ) => (&right, &left.delivery),
        unexpected => panic!("expected one CAS winner and one stale loser, got {unexpected:?}"),
    };

    assert_eq!(
        harness
            .store
            .get_evidence_record("tenant-1", "typed-interaction-event", "event-cas")
            .await
            .unwrap()
            .unwrap()
            .lifecycle_revision,
        1
    );
    assert_eq!(
        harness
            .store
            .list_evidence_transitions("tenant-1")
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(harness.store.journal(0, 100).await.unwrap().len(), 2);
    assert_eq!(
        harness
            .store
            .get_evidence_delivery(loser_delivery)
            .await
            .unwrap(),
        None
    );

    let duplicate = EvidenceTransitionEnvelope {
        expected_lifecycle_revision: ratahq_store::MAX_EVIDENCE_LIFECYCLE_REVISION,
        ..winner.clone()
    };
    assert_eq!(
        harness
            .store
            .put_evidence_transition(&duplicate)
            .await
            .unwrap(),
        EvidencePutOutcome::DuplicateDelivery
    );
    let stale =
        evidence_transition_envelope("transition-stale", "idem-stale", "event-cas", 0, b"stale");
    assert!(matches!(
        harness.store.put_evidence_transition(&stale).await,
        Err(StoreError::RevisionConflict {
            expected: Some(0),
            found: Some(1),
        })
    ));
    assert_eq!(
        harness
            .store
            .get_evidence_delivery(&stale.delivery)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        harness
            .store
            .list_evidence_transitions("tenant-1")
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(harness.store.journal(0, 100).await.unwrap().len(), 2);

    sqlx::query(AssertSqlSafe(format!(
        "UPDATE \"{}\".evidence_records SET lifecycle_revision = 9223372036854775807 \
         WHERE tenant_id = $1 AND record_kind = $2 AND record_id = $3",
        harness.schema
    )))
    .bind("tenant-1")
    .bind("typed-interaction-event")
    .bind("event-cas")
    .execute(&harness.admin)
    .await
    .unwrap();
    let exhausted = evidence_transition_envelope(
        "transition-exhausted",
        "idem-exhausted",
        "event-cas",
        ratahq_store::MAX_EVIDENCE_LIFECYCLE_REVISION,
        b"exhausted",
    );
    assert!(matches!(
        harness.store.put_evidence_transition(&exhausted).await,
        Err(StoreError::Backend { .. })
    ));
    assert_eq!(
        harness
            .store
            .get_evidence_delivery(&exhausted.delivery)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        harness
            .store
            .list_evidence_transitions("tenant-1")
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(harness.store.journal(0, 100).await.unwrap().len(), 2);

    harness.teardown().await;
}

#[tokio::test]
async fn evidence_coordinate_listings_match_full_listings_and_fail_closed_against_postgres() {
    let harness = required_harness().await;
    let store = &harness.store;

    for (id, key, bytes) in [
        ("event-1", "idem-1", b"wire-1".as_slice()),
        ("event-2", "idem-2", b"wire-2".as_slice()),
    ] {
        store
            .put_evidence_record(&evidence_envelope(id, key, bytes))
            .await
            .unwrap();
    }
    store
        .put_evidence_transition(&evidence_transition_envelope(
            "transition-erase",
            "idem-t1",
            "event-1",
            0,
            b"erasure-wire",
        ))
        .await
        .unwrap();
    store
        .erase_evidence_record(&EvidenceErasureRequest {
            tenant_id: "tenant-1".to_owned(),
            record_kind: "typed-interaction-event".to_owned(),
            record_id: "event-1".to_owned(),
            erasure_transition_id: "transition-erase".to_owned(),
            tombstone_bytes: b"tombstone-coordinates".to_vec(),
        })
        .await
        .unwrap();

    // Payload-free coordinates are exactly the full listing without the bytes, for
    // available and erased records alike.
    let records = store.list_evidence_records("tenant-1").await.unwrap();
    let record_coordinates = store
        .list_evidence_record_coordinates("tenant-1")
        .await
        .unwrap();
    assert_eq!(record_coordinates.len(), 2);
    assert!(record_coordinates[0].erased && !record_coordinates[1].erased);
    assert_eq!(
        record_coordinates,
        records
            .iter()
            .map(StoredEvidenceRecordCoordinate::from)
            .collect::<Vec<_>>()
    );
    let transitions = store.list_evidence_transitions("tenant-1").await.unwrap();
    assert_eq!(
        store
            .list_evidence_transition_coordinates("tenant-1")
            .await
            .unwrap(),
        transitions
            .iter()
            .map(StoredEvidenceTransitionCoordinate::from)
            .collect::<Vec<_>>()
    );
    assert!(
        store
            .list_evidence_record_coordinates("tenant-2")
            .await
            .unwrap()
            .is_empty()
    );

    // Corrupting available content, tombstone, or transition bytes behind the witness is
    // refused by the coordinate listings exactly like the full listings.
    for statement in [
        "UPDATE \"{}\".evidence_records SET record_bytes = 'tampered-wire' \
         WHERE record_id = 'event-2'",
        "UPDATE \"{}\".evidence_records SET record_bytes = 'wire-2' \
         WHERE record_id = 'event-2'",
        "UPDATE \"{}\".evidence_records SET tombstone_bytes = 'tampered-tombstone' \
         WHERE record_id = 'event-1'",
    ] {
        sqlx::query(AssertSqlSafe(statement.replace("{}", &harness.schema)))
            .execute(&harness.admin)
            .await
            .unwrap();
        let healthy = statement.contains("'wire-2'");
        assert_eq!(
            store.list_evidence_records("tenant-1").await.is_ok(),
            healthy
        );
        let coordinates = store.list_evidence_record_coordinates("tenant-1").await;
        if healthy {
            assert_eq!(coordinates.unwrap(), record_coordinates);
        } else {
            assert!(matches!(coordinates, Err(StoreError::Backend { .. })));
        }
    }
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE \"{}\".evidence_transitions SET transition_bytes = 'tampered-transition'",
        harness.schema
    )))
    .execute(&harness.admin)
    .await
    .unwrap();
    assert!(matches!(
        store.list_evidence_transitions("tenant-1").await,
        Err(StoreError::Backend { .. })
    ));
    assert!(matches!(
        store.list_evidence_transition_coordinates("tenant-1").await,
        Err(StoreError::Backend { .. })
    ));

    harness.teardown().await;
}

#[tokio::test]
async fn erasure_requires_its_stored_transition_and_tombstones_against_postgres() {
    let harness = required_harness().await;
    let store = &harness.store;

    store
        .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
        .await
        .unwrap();
    let erasure = EvidenceErasureRequest {
        tenant_id: "tenant-1".to_owned(),
        record_kind: "typed-interaction-event".to_owned(),
        record_id: "event-1".to_owned(),
        erasure_transition_id: "transition-erase".to_owned(),
        tombstone_bytes: b"tombstone-coordinates".to_vec(),
    };
    // No stored erasure transition: erasure is refused, content survives.
    assert!(matches!(
        store.erase_evidence_record(&erasure).await,
        Err(StoreError::RecordRefused { .. })
    ));
    // A stored transition targeting a DIFFERENT record does not authorize this erasure.
    store
        .put_evidence_record(&evidence_envelope("event-2", "idem-2", b"other-wire"))
        .await
        .unwrap();
    store
        .put_evidence_transition(&evidence_transition_envelope(
            "transition-erase",
            "idem-t1",
            "event-2",
            0,
            b"erasure-wire",
        ))
        .await
        .unwrap();
    assert!(matches!(
        store.erase_evidence_record(&erasure).await,
        Err(StoreError::RecordRefused { .. })
    ));
    // The authoritative erasure transition, stored and targeting exactly this record.
    store
        .put_evidence_transition(&evidence_transition_envelope(
            "transition-erase-1",
            "idem-t2",
            "event-1",
            0,
            b"erasure-wire-1",
        ))
        .await
        .unwrap();
    let erasure = EvidenceErasureRequest {
        erasure_transition_id: "transition-erase-1".to_owned(),
        ..erasure
    };
    store.erase_evidence_record(&erasure).await.unwrap();
    // Re-erasure with the same tombstone is an idempotent no-op; a different tombstone
    // conflicts. The tombstone is terminal in both cases.
    store.erase_evidence_record(&erasure).await.unwrap();
    let mut different = erasure.clone();
    different.tombstone_bytes = b"other-tombstone".to_vec();
    assert!(matches!(
        store.erase_evidence_record(&different).await,
        Err(StoreError::ImmutableConflict { .. })
    ));

    let erased = store
        .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
        .await
        .unwrap()
        .unwrap();
    // Identity, delivery binding, and the original content witness survive; content
    // does not, and the tombstone cannot reconstruct it.
    assert_eq!(erased.record_sha256, bytes_sha256(b"wire-bytes"));
    assert_eq!(erased.delivery, evidence_delivery_key("idem-1"));
    assert_eq!(
        erased.payload,
        EvidencePayload::Erased {
            tombstone_bytes: b"tombstone-coordinates".to_vec()
        }
    );
    // The delivery binding survives erasure: a byte-identical redelivery is still a
    // duplicate delivery, never a resurrection.
    assert_eq!(
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
            .await
            .unwrap(),
        EvidencePutOutcome::DuplicateDelivery
    );
    // A NEW delivery identity cannot re-admit the erased record.
    assert!(matches!(
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-fresh", b"wire-bytes"))
            .await,
        Err(StoreError::RecordRefused { .. })
    ));
    // Erasure journalled exactly once: idempotent re-erasure does not repeat history.
    let journal = store.journal(0, 100).await.unwrap();
    assert_eq!(
        journal
            .iter()
            .filter(|record| matches!(record.event, StoreEvent::EvidenceRecordErased { .. }))
            .count(),
        1
    );

    harness.teardown().await;
}

#[tokio::test]
async fn evidence_identities_are_tenant_partitioned_against_postgres() {
    // The same evidence identities under two tenants are independent rows on real
    // PostgreSQL too: reads, lists, transitions and erasure all resolve inside the
    // caller's partition and never cross it.
    let harness = required_harness().await;
    let store = &harness.store;

    store
        .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
        .await
        .unwrap();
    assert_eq!(
        store
            .put_evidence_record(&evidence_envelope_in(
                "tenant-2",
                "event-1",
                "idem-1",
                b"other-wire"
            ))
            .await
            .unwrap(),
        EvidencePutOutcome::Stored {
            record_sha256: bytes_sha256(b"other-wire")
        }
    );
    let one = store
        .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
        .await
        .unwrap()
        .unwrap();
    let two = store
        .get_evidence_record("tenant-2", "typed-interaction-event", "event-1")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(one.tenant_id, "tenant-1");
    assert_eq!(two.tenant_id, "tenant-2");
    assert_eq!(one.record_sha256, bytes_sha256(b"wire-bytes"));
    assert_eq!(two.record_sha256, bytes_sha256(b"other-wire"));
    assert_eq!(
        store.list_evidence_records("tenant-1").await.unwrap().len(),
        1
    );
    assert!(
        store
            .list_evidence_records("tenant-3")
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        store
            .get_evidence_record("tenant-3", "typed-interaction-event", "event-1")
            .await
            .unwrap(),
        None
    );

    store
        .put_evidence_transition(&evidence_transition_envelope(
            "transition-1",
            "idem-t1",
            "event-1",
            0,
            b"transition-bytes",
        ))
        .await
        .unwrap();
    // The same transition id under a different tenant is a different transition, and the
    // lifecycle revision fence is partition-local.
    assert_eq!(
        store
            .put_evidence_transition(&evidence_transition_envelope_in(
                "tenant-2",
                "transition-1",
                "idem-t1",
                "event-1",
                0,
                b"other-transition"
            ))
            .await
            .unwrap(),
        EvidencePutOutcome::Stored {
            record_sha256: bytes_sha256(b"other-transition")
        }
    );
    assert_eq!(
        store
            .get_evidence_transition("tenant-1", "transition-1")
            .await
            .unwrap()
            .unwrap()
            .transition_bytes,
        b"transition-bytes".to_vec()
    );
    assert_eq!(
        store
            .get_evidence_transition("tenant-2", "transition-1")
            .await
            .unwrap()
            .unwrap()
            .transition_bytes,
        b"other-transition".to_vec()
    );
    // A transition can only resolve a record inside its own partition.
    assert!(matches!(
        store
            .put_evidence_transition(&evidence_transition_envelope_in(
                "tenant-2",
                "transition-foreign",
                "idem-tf",
                "event-foreign",
                0,
                b"x"
            ))
            .await,
        Err(StoreError::RecordRefused { .. })
    ));

    // Erasure resolves inside the named partition only: a transition id that exists in
    // another tenant refuses rather than tombstoning foreign content.
    store
        .put_evidence_transition(&evidence_transition_envelope(
            "transition-erase",
            "idem-erase",
            "event-1",
            1,
            b"erasure-wire",
        ))
        .await
        .unwrap();
    assert!(matches!(
        store
            .erase_evidence_record(&EvidenceErasureRequest {
                tenant_id: "tenant-2".to_owned(),
                record_kind: "typed-interaction-event".to_owned(),
                record_id: "event-1".to_owned(),
                erasure_transition_id: "transition-erase".to_owned(),
                tombstone_bytes: b"cross-tenant-tombstone".to_vec(),
            })
            .await,
        Err(StoreError::RecordRefused { .. })
    ));
    store
        .erase_evidence_record(&EvidenceErasureRequest {
            tenant_id: "tenant-1".to_owned(),
            record_kind: "typed-interaction-event".to_owned(),
            record_id: "event-1".to_owned(),
            erasure_transition_id: "transition-erase".to_owned(),
            tombstone_bytes: b"tombstone-coordinates".to_vec(),
        })
        .await
        .unwrap();
    assert!(matches!(
        store
            .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap()
            .payload,
        EvidencePayload::Erased { .. }
    ));
    assert!(matches!(
        store
            .get_evidence_record("tenant-2", "typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap()
            .payload,
        EvidencePayload::Available { .. }
    ));
    harness.teardown().await;
}

#[tokio::test]
async fn continuity_rosters_replace_whole_and_journal_against_postgres() {
    let harness = required_harness().await;
    let store = &harness.store;

    assert!(
        store
            .get_continuity_roster("tenant-1")
            .await
            .unwrap()
            .is_none()
    );
    // Empty bytes are no roster.
    assert!(matches!(
        store
            .put_continuity_roster(
                "tenant-1",
                &SealedContinuityRoster {
                    roster_bytes: Vec::new(),
                    signature_hex: "1".repeat(128),
                },
                None,
            )
            .await,
        Err(StoreError::RecordRefused { .. })
    ));
    // A roster whose governor signature was dropped cannot be re-verified on open, so it is
    // not a roster: the signature is stored with the bytes or nothing is stored.
    assert!(matches!(
        store
            .put_continuity_roster(
                "tenant-1",
                &SealedContinuityRoster {
                    roster_bytes: b"continuity-v1".to_vec(),
                    signature_hex: String::new(),
                },
                None,
            )
            .await,
        Err(StoreError::RecordRefused { .. })
    ));
    assert!(store.journal(0, 100).await.unwrap().is_empty());

    let first = SealedContinuityRoster {
        roster_bytes: b"continuity-v1".to_vec(),
        signature_hex: "1".repeat(128),
    };
    assert_eq!(
        store
            .put_continuity_roster("tenant-1", &first, None)
            .await
            .unwrap(),
        SnapshotRevision(1)
    );
    // The compare-and-set fence: a publisher whose belief about the row is stale is refused
    // and writes nothing, in both directions of disagreement.
    let second = SealedContinuityRoster {
        roster_bytes: b"continuity-v2".to_vec(),
        signature_hex: "2".repeat(128),
    };
    assert!(matches!(
        store.put_continuity_roster("tenant-1", &second, None).await,
        Err(StoreError::RevisionConflict {
            expected: None,
            found: Some(1),
        })
    ));
    assert!(matches!(
        store
            .put_continuity_roster("tenant-1", &second, Some(SnapshotRevision(7)))
            .await,
        Err(StoreError::RevisionConflict {
            expected: Some(7),
            found: Some(1),
        })
    ));
    assert_eq!(
        store
            .get_continuity_roster("tenant-1")
            .await
            .unwrap()
            .unwrap(),
        StoredContinuityRoster {
            roster: first.clone(),
            revision: SnapshotRevision(1),
        }
    );
    assert_eq!(
        store
            .put_continuity_roster("tenant-1", &second, Some(SnapshotRevision(1)))
            .await
            .unwrap(),
        SnapshotRevision(2)
    );
    // The newest roster wins whole, signature included, at exactly the next revision; history
    // is in the journal.
    assert_eq!(
        store
            .get_continuity_roster("tenant-1")
            .await
            .unwrap()
            .unwrap(),
        StoredContinuityRoster {
            roster: second,
            revision: SnapshotRevision(2),
        }
    );
    // Tenants are isolated.
    assert!(
        store
            .get_continuity_roster("tenant-2")
            .await
            .unwrap()
            .is_none()
    );
    let journal = store.journal(0, 100).await.unwrap();
    assert_eq!(journal.len(), 2);
    assert!(matches!(
        &journal[1].event,
        StoreEvent::ContinuityRosterReplaced {
            tenant_id,
            roster_sha256,
        } if tenant_id == "tenant-1"
            && roster_sha256 == &bytes_sha256(b"continuity-v2")
    ));

    harness.teardown().await;
}

#[tokio::test]
async fn tenant_journal_streams_partition_fence_and_refuse_holes_against_postgres() {
    // The tenant evidence coordinate against real PostgreSQL: a per-tenant stream inside
    // the shared journal that advances only on that tenant's evidence commits, pages in
    // commit order, and refuses to attest a stream with a hole. Store-global commits
    // (ServiceSnapshotReplaced, written by every service command including token
    // exchange) and foreign tenants' evidence events share the journal but never enter
    // this tenant's stream.
    let harness = required_harness().await;
    let store = &harness.store;

    assert_eq!(
        store.tenant_journal_high_water("tenant-1").await.unwrap(),
        0
    );
    assert!(
        store
            .tenant_journal("tenant-1", 0, 10)
            .await
            .unwrap()
            .is_empty()
    );

    // One same-tenant evidence commit takes tenant_sequence 1.
    store
        .put_evidence_record(&evidence_envelope_in(
            "tenant-1",
            "event-1",
            "idem-1",
            b"wire-bytes",
        ))
        .await
        .unwrap();
    assert_eq!(
        store.tenant_journal_high_water("tenant-1").await.unwrap(),
        1
    );

    // A store-global service commit journals a row with no tenant coordinate: the global
    // head advances, tenant-1's revision does not.
    let operator = OperatorPrincipal::new("operator-tenant-stream").unwrap();
    store
        .put_service_snapshot(&operator, &service_snapshot(b"sealed-service-v1"), None)
        .await
        .unwrap();
    assert_eq!(
        store.tenant_journal_high_water("tenant-1").await.unwrap(),
        1
    );

    // A foreign tenant's evidence commits advance their own stream only.
    store
        .put_evidence_record(&evidence_envelope_in(
            "tenant-2",
            "event-1",
            "idem-foreign",
            b"foreign-wire",
        ))
        .await
        .unwrap();
    assert_eq!(
        store.tenant_journal_high_water("tenant-2").await.unwrap(),
        1
    );
    assert_eq!(
        store.tenant_journal_high_water("tenant-1").await.unwrap(),
        1
    );

    // Same-tenant transition and roster commits take the next tenant sequences in commit
    // order — the roster replace is a tenant-scoped event.
    store
        .put_evidence_transition(&evidence_transition_envelope_in(
            "tenant-1",
            "transition-1",
            "idem-transition-1",
            "event-1",
            0,
            b"transition-wire",
        ))
        .await
        .unwrap();
    store
        .put_continuity_roster(
            "tenant-1",
            &SealedContinuityRoster {
                roster_bytes: b"continuity-v1".to_vec(),
                signature_hex: "1".repeat(128),
            },
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        store.tenant_journal_high_water("tenant-1").await.unwrap(),
        3
    );
    assert_eq!(store.tenant_journal_head("tenant-1").await.unwrap(), 3);

    // The stream pages exactly tenant-1's events, in tenant-sequence order: the global
    // service commit and the tenant-2 record never appear, and each event's own tenant
    // kind round-trips with both coordinates intact.
    let stream = store.tenant_journal("tenant-1", 0, 10).await.unwrap();
    assert_eq!(stream.len(), 3);
    assert_eq!(
        stream
            .iter()
            .map(|row| row.tenant_sequence)
            .collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert!(matches!(
        stream[0].record.event,
        StoreEvent::EvidenceRecordStored { ref tenant_id, .. } if tenant_id == "tenant-1"
    ));
    assert!(matches!(
        stream[1].record.event,
        StoreEvent::EvidenceTransitionStored { ref tenant_id, .. } if tenant_id == "tenant-1"
    ));
    assert!(matches!(
        stream[2].record.event,
        StoreEvent::ContinuityRosterReplaced { ref tenant_id, .. } if tenant_id == "tenant-1"
    ));
    // The shared journal interleaved unrelated commits between this tenant's events: the
    // global sequence is not dense inside one tenant's stream and the stream must not
    // pretend it is.
    assert!(stream[1].record.sequence > stream[0].record.sequence + 1);

    // Cursor paging resumes strictly after the last returned tenant_sequence.
    let remainder = store.tenant_journal("tenant-1", 1, 10).await.unwrap();
    assert_eq!(remainder.len(), 2);
    assert_eq!(remainder[0].tenant_sequence, 2);

    // A hole in the tenant stream is corruption the high-water probe refuses rather than
    // reads past: excising the middle row leaves count 2 behind max 3. The cheap head
    // probe still reports 3 — that is exactly why only the verified probe may attest.
    sqlx::query(AssertSqlSafe(format!(
        "DELETE FROM \"{}\".journal WHERE tenant_id = 'tenant-1' AND tenant_sequence = 2",
        harness.schema
    )))
    .execute(&harness.admin)
    .await
    .unwrap();
    assert!(matches!(
        store.tenant_journal_high_water("tenant-1").await,
        Err(StoreError::JournalNotGapless {
            rows: 2,
            high_water: 3
        })
    ));
    assert_eq!(store.tenant_journal_head("tenant-1").await.unwrap(), 3);
    // The foreign tenant's stream is untouched by this tenant's hole.
    assert_eq!(
        store.tenant_journal_high_water("tenant-2").await.unwrap(),
        1
    );

    harness.teardown().await;
}

#[tokio::test]
async fn terminated_writer_sessions_never_acknowledge_an_uncommitted_snapshot() {
    let harness = required_harness().await;
    let url = env::var("RATAHQ_TEST_DATABASE_URL").unwrap();
    for (index, idle) in [
        std::time::Duration::from_millis(20),
        std::time::Duration::from_millis(1200),
    ]
    .into_iter()
    .enumerate()
    {
        let application_name = format!("{}_{index}", harness.schema);
        let options = PgConnectOptions::from_str(&url)
            .unwrap()
            .options([("search_path", harness.schema.as_str())])
            .application_name(&application_name);
        let store = PostgresStore::connect_runtime_with_options(options)
            .await
            .unwrap();
        let operator = OperatorPrincipal::new(format!("terminated-writer-{index}")).unwrap();
        assert_eq!(
            store
                .get_operation(&operator, &operation().key)
                .await
                .unwrap(),
            None
        );
        // Let the mandatory return-time validation complete. The second case also exceeds
        // the writer's one-second idle interval, exercising checkout revalidation.
        tokio::time::sleep(idle).await;
        let pids: Vec<i32> = sqlx::query_scalar(
            "SELECT pid FROM pg_stat_activity WHERE application_name = $1 \
             AND state = 'idle' AND query LIKE '%FROM operations%'",
        )
        .bind(&application_name)
        .fetch_all(&harness.admin)
        .await
        .unwrap();
        assert_eq!(
            pids.len(),
            1,
            "identify only this fresh store's writer session"
        );
        let killed: bool = sqlx::query_scalar("SELECT pg_terminate_backend($1)")
            .bind(pids[0])
            .fetch_one(&harness.admin)
            .await
            .unwrap();
        assert!(killed);
        let head = harness.store.journal_head().await.unwrap();
        let snapshot = service_snapshot(b"after-session-termination");
        let outcome = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            store.put_service_snapshot(&operator, &snapshot, None),
        )
        .await
        .unwrap();
        match outcome {
            Ok(revision) => assert_eq!(revision, SnapshotRevision(1)),
            Err(StoreError::NotCommitted { .. }) if index == 0 => {
                // A hot connection can die after validation, just as it can after a ping.
                // Before COMMIT this must be a decided refusal with no durable effect.
                assert_eq!(
                    harness.store.get_service_snapshot(&operator).await.unwrap(),
                    None
                );
                assert_eq!(harness.store.journal_head().await.unwrap(), head);
                assert_eq!(
                    store
                        .put_service_snapshot(&operator, &snapshot, None)
                        .await
                        .unwrap(),
                    SnapshotRevision(1)
                );
            }
            other => panic!("unexpected outcome after killing idle writer: {other:?}"),
        }
        let persisted = harness
            .store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(persisted.revision, SnapshotRevision(1));
        assert_eq!(persisted.snapshot, snapshot);
        assert_eq!(harness.store.journal_head().await.unwrap(), head + 1);
        store.close().await;
    }
    harness.teardown().await;
}

#[tokio::test]
async fn cancelled_writer_queries_retain_capacity_until_return_validation_finishes() {
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("cancelled-writer-capacity").unwrap();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    let mut blocker = harness.admin.begin().await.unwrap();
    let blocker_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *blocker)
        .await
        .unwrap();
    // The generated schema identifier is restricted to lowercase ASCII, digits and underscores.
    sqlx::query(AssertSqlSafe(format!(
        "LOCK TABLE \"{}\".operations IN ACCESS EXCLUSIVE MODE",
        harness.schema
    )))
    .execute(&mut *blocker)
    .await
    .unwrap();
    let readers: Vec<_> = (0..3)
        .map(|_| {
            let store = harness.store.clone();
            let operator = operator.clone();
            tokio::spawn(async move { store.get_operation(&operator, &operation().key).await })
        })
        .collect();
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(1500);
    loop {
        let blocked: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity WHERE $1 = ANY(pg_blocking_pids(pid))",
        )
        .bind(blocker_pid)
        .fetch_one(&harness.admin)
        .await
        .unwrap();
        if blocked == 3 {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "all reserved writer connections must be occupied"
        );
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    for reader in &readers {
        reader.abort();
    }
    for reader in readers {
        assert!(reader.await.unwrap_err().is_cancelled());
    }
    // Cancellation cannot make a still-busy session available for another query, even
    // when that next checkout would skip the redundant hot-connection ping.
    assert!(
        tokio::time::timeout(
            std::time::Duration::from_millis(100),
            harness.store.get_service_snapshot(&operator)
        )
        .await
        .is_err()
    );
    blocker.rollback().await.unwrap();
    let snapshot = service_snapshot(b"after-cancelled-queries");
    assert_eq!(
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            harness
                .store
                .put_service_snapshot(&operator, &snapshot, Some(SnapshotRevision(1)))
        )
        .await
        .unwrap()
        .unwrap(),
        SnapshotRevision(2)
    );
    assert_eq!(
        harness
            .store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap()
            .snapshot,
        snapshot
    );
    harness.teardown().await;
}

/// Writes and their reconciliation reads have a reserved pool. Saturate every serving-pool
/// connection with reads parked behind another session's table lock (plus as many again
/// queued for a connection); mutation pre-reads, a fenced snapshot write and its exact
/// readback still complete while those reads remain pending. Ordinary projections
/// continue to wait for the serving pool, rather than borrowing writer capacity.
#[tokio::test]
async fn writes_and_readback_proceed_while_every_serving_connection_is_held_by_reads() {
    const SERVING_POOL_CONNECTIONS: i64 = 16;
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("writer-pool-separation").unwrap();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();

    // Open every serving connection before the lock. The parked reads give up at the 2 s
    // lock_timeout, so connection handshakes inside that window (12 beyond the 4 warm ones)
    // made saturation miss its deadline on a loaded runner.
    for _ in 0..3 {
        let warmers: Vec<_> = (0..SERVING_POOL_CONNECTIONS * 4)
            .map(|_| {
                let store = harness.store.clone();
                let operator = operator.clone();
                // Roster reads hold serving connections without locking mutation tables.
                tokio::spawn(async move { store.get_roster(&operator).await })
            })
            .collect();
        for warmer in warmers {
            warmer.await.unwrap().unwrap();
        }
    }

    let mut blocker = harness.admin.begin().await.unwrap();
    let blocker_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *blocker)
        .await
        .unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "LOCK TABLE \"{}\".rosters IN ACCESS EXCLUSIVE MODE",
        harness.schema
    )))
    .execute(&mut *blocker)
    .await
    .unwrap();

    let reads: Vec<_> = (0..SERVING_POOL_CONNECTIONS * 2)
        .map(|_| {
            let store = harness.store.clone();
            let operator = operator.clone();
            tokio::spawn(async move { store.get_roster(&operator).await })
        })
        .collect();
    let saturated_by = tokio::time::Instant::now() + std::time::Duration::from_millis(1500);
    loop {
        let parked: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity WHERE $1 = ANY(pg_blocking_pids(pid))",
        )
        .bind(blocker_pid)
        .fetch_one(&harness.admin)
        .await
        .unwrap();
        if parked == SERVING_POOL_CONNECTIONS {
            break;
        }
        assert!(
            parked < SERVING_POOL_CONNECTIONS,
            "the serving pool exceeded its ceiling: {parked} parked reads"
        );
        assert!(
            tokio::time::Instant::now() < saturated_by,
            "reads never saturated the serving pool: {parked} parked"
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }

    let started = std::time::Instant::now();
    let store = std::sync::Arc::new(harness.store.clone());
    let writer_reads = store.writer_routed();
    let mut projection = tokio::spawn({
        let store = store.clone();
        let operator = operator.clone();
        async move {
            store
                .contribution_projection(&operator, &projection_query("pool-isolation-scope"))
                .await
        }
    });
    // Four independent probes queue safely through the three writer connections,
    // while no serving connection is available.
    let (claim, event, replacement, subject) = tokio::join!(
        writer_reads.latest_contribution_record(
            &operator,
            ContributionRecordKind::Claim,
            "pool-claim"
        ),
        writer_reads.latest_contribution_record(
            &operator,
            ContributionRecordKind::Event,
            "pool-event"
        ),
        writer_reads.latest_contribution_record(
            &operator,
            ContributionRecordKind::Claim,
            "pool-replacement"
        ),
        writer_reads.first_contribution_record_in_scope(
            &operator,
            ContributionRecordKind::Claim,
            "pool-isolation-scope"
        ),
    );
    assert_eq!(claim.unwrap(), None);
    assert_eq!(event.unwrap(), None);
    assert_eq!(replacement.unwrap(), None);
    assert_eq!(subject.unwrap(), None);
    let revision = harness
        .store
        .put_service_snapshot(
            &operator,
            &service_snapshot(b"written-under-read-saturation"),
            Some(SnapshotRevision(1)),
        )
        .await
        .unwrap();
    let readback = harness
        .store
        .get_service_snapshot(&operator)
        .await
        .unwrap()
        .unwrap();
    let elapsed = started.elapsed();
    let still_pending = reads.iter().filter(|read| !read.is_finished()).count();
    assert_eq!(revision, SnapshotRevision(2));
    assert_eq!(readback.revision, SnapshotRevision(2));
    assert_eq!(
        readback.snapshot.snapshot_bytes,
        b"written-under-read-saturation".to_vec()
    );
    assert_eq!(
        still_pending,
        reads.len(),
        "the write had to wait for a serving connection ({elapsed:?})"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(1),
        "write and readback took {elapsed:?} under read saturation"
    );
    // Keep polling the real query while the serving pool is held. A projection
    // incorrectly borrowing writer capacity can complete and must fail this assertion.
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(100), &mut projection)
            .await
            .is_err(),
        "projection bypassed the saturated serving pool",
    );

    blocker.rollback().await.unwrap();
    let page = projection.await.unwrap().unwrap();
    assert_eq!(page.snapshot_revision, Some(SnapshotRevision(2)));
    assert!(page.records.is_empty());
    for read in reads {
        match read.await.unwrap() {
            Ok(roster) => assert!(roster.is_none()),
            // Reads parked past the 2 s lock bound fail closed; that is their bound, not ours.
            Err(StoreError::Backend { reason }) => assert!(reason.contains("55P03"), "{reason}"),
            Err(other) => panic!("unexpected read failure: {other:?}"),
        }
    }
    harness.teardown().await;
}

/// A write that fails before `COMMIT` is sent is proven absent and says so: an acquire on a
/// closed pool never reached the database, so it is `NotCommitted`, not ambiguous `Backend`.
#[tokio::test]
async fn a_write_that_cannot_begin_is_reported_not_committed() {
    let harness = required_harness().await;
    let operator = OperatorPrincipal::new("not-committed-before-begin").unwrap();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"genesis"), None)
        .await
        .unwrap();
    harness.store.close().await;
    match harness
        .store
        .put_service_snapshot(
            &operator,
            &service_snapshot(b"after-close"),
            Some(SnapshotRevision(1)),
        )
        .await
    {
        Err(StoreError::NotCommitted { .. }) => {}
        other => panic!("expected a proven pre-commit failure, got {other:?}"),
    }
    let revision: i64 = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT revision FROM \"{}\".service_snapshots WHERE operator_principal = $1",
        harness.schema
    )))
    .bind(operator.as_str())
    .fetch_one(&harness.admin)
    .await
    .unwrap();
    assert_eq!(revision, 1, "nothing was written");
    harness.teardown().await;
}

#[tokio::test]
async fn oversized_historical_service_snapshot_is_refused_before_transfer() {
    let Some(harness) = harness().await else {
        return;
    };
    let operator = OperatorPrincipal::new("capacity-read-operator").unwrap();
    harness
        .store
        .put_service_snapshot(&operator, &service_snapshot(b"small"), None)
        .await
        .unwrap();
    // Model a row written by an older deployment. Create its bytes server-side;
    // the new adapter must return a capacity refusal, not transfer then hash them.
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE \"{}\".service_snapshots SET snapshot_bytes = decode(repeat('aa', $1), 'hex') WHERE operator_principal = $2",
        harness.schema
    )))
    .bind((ratahq_store::MAX_SERVICE_SNAPSHOT_BYTES + 1) as i32)
    .bind(operator.as_str())
    .execute(&harness.admin).await.unwrap();
    assert!(matches!(
        harness.store.get_service_snapshot(&operator).await,
        Err(StoreError::RecordRefused { .. })
    ));
    harness.teardown().await;
}

/// Migration 0004 on a populated store: global evidence identities become tenant partitions
/// and journal events gain their tenant.
///
/// A store written under the pre-0004 schema holds one tenant-1 record row whose available
/// content was erased, one still-available tenant-1 record, the transition and delivery rows
/// behind them, and a journal whose evidence events carry no `tenant_id`. Applying the
/// production migrator must (a) rekey `evidence_records` / `evidence_transitions` on
/// `(tenant_id, ...)` without touching row payloads, (b) backfill `tenant_id` into every
/// evidence journal event — including the erasure event resolved through its transition —
/// under the new journal CHECK, and (c) leave the same local identifiers free for another
/// tenant. A store seeded by the raw 0001-0003 SQL is indistinguishable from the real one:
/// `connect_runtime` re-verifies embedded checksums, so a mismatched legacy migrator fails
/// here, not in production.
#[tokio::test]
async fn migration_0004_backfills_and_partitions_populated_legacy_evidence() {
    let Ok(url) = env::var("RATAHQ_TEST_DATABASE_URL") else {
        panic!("RATAHQ_TEST_DATABASE_URL is required for production-consumer PostgreSQL evidence");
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
    let pool = PgPool::connect_with(options.clone()).await.unwrap();

    // Apply exactly migrations 0001-0003 through sqlx's own machinery: the embedded files'
    // bytes and their computed checksums are identical to the production `migrate!` source,
    // so `migrate_with_options` later treats them as already applied and runs only 0004.
    fn legacy_migration(
        version: i64,
        description: &'static str,
        sql: &'static str,
    ) -> sqlx::migrate::Migration {
        sqlx::migrate::Migration::new(
            version,
            std::borrow::Cow::Borrowed(description),
            sqlx::migrate::MigrationType::Simple,
            sqlx::SqlStr::from_static(sql),
            false,
        )
    }
    let legacy = sqlx::migrate::Migrator {
        migrations: std::borrow::Cow::Owned(vec![
            legacy_migration(1, "schema", include_str!("../migrations/0001_schema.sql")),
            legacy_migration(
                2,
                "browser remediation",
                include_str!("../migrations/0002_browser_remediation.sql"),
            ),
            legacy_migration(
                3,
                "business history high water",
                include_str!("../migrations/0003_business_history_high_water.sql"),
            ),
        ]),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    legacy.run(&pool).await.unwrap();

    // Populate evidence exactly as the pre-0004 adapter wrote it: tenant columns exist on the
    // state rows, but the record and transition identities are globally keyed and journal
    // events have no `tenant_id` member.
    let record_sha = bytes_sha256(b"legacy-wire");
    let transition_sha = bytes_sha256(b"legacy-transition");
    let tombstone_sha = bytes_sha256(b"legacy-tombstone");
    sqlx::query(
        "INSERT INTO evidence_records \
         (record_kind, record_id, tenant_id, key_epoch, idempotency_key, record_sha256, \
          record_bytes, tombstone_bytes, tombstone_sha256, lifecycle_revision) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, NULL, NULL, 0)",
    )
    .bind("typed-interaction-event")
    .bind("event-live")
    .bind("tenant-1")
    .bind(1_i64)
    .bind("idem-live")
    .bind(&record_sha)
    .bind(b"legacy-wire".as_slice())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO evidence_records \
         (record_kind, record_id, tenant_id, key_epoch, idempotency_key, record_sha256, \
          record_bytes, tombstone_bytes, tombstone_sha256, lifecycle_revision) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, NULL, NULL, 0)",
    )
    .bind("typed-interaction-event")
    .bind("event-erased")
    .bind("tenant-1")
    .bind(1_i64)
    .bind("idem-erased")
    .bind(bytes_sha256(b"legacy-erased-wire"))
    .bind(b"legacy-erased-wire".as_slice())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO evidence_transitions \
         (transition_id, target_kind, target_id, tenant_id, key_epoch, idempotency_key, \
          transition_sha256, transition_bytes) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind("transition-erased")
    .bind("typed-interaction-event")
    .bind("event-erased")
    .bind("tenant-1")
    .bind(1_i64)
    .bind("idem-transition")
    .bind(&transition_sha)
    .bind(b"legacy-transition".as_slice())
    .execute(&pool)
    .await
    .unwrap();
    // A completed erasure: content nulled to its tombstone and the lifecycle advanced.
    sqlx::query(
        "UPDATE evidence_records SET record_bytes = NULL, tombstone_bytes = $1, \
         tombstone_sha256 = $2, lifecycle_revision = 1 \
         WHERE record_kind = $3 AND record_id = $4",
    )
    .bind(b"legacy-tombstone".as_slice())
    .bind(&tombstone_sha)
    .bind("typed-interaction-event")
    .bind("event-erased")
    .execute(&pool)
    .await
    .unwrap();
    for (tenant, key_epoch, key, bound) in [
        ("tenant-1", 1_i64, "idem-live", record_sha.clone()),
        (
            "tenant-1",
            1_i64,
            "idem-erased",
            bytes_sha256(b"legacy-erased-wire"),
        ),
        ("tenant-1", 1_i64, "idem-transition", transition_sha.clone()),
    ] {
        sqlx::query(
            "INSERT INTO evidence_deliveries \
             (tenant_id, key_epoch, idempotency_key, bound_sha256) VALUES ($1, $2, $3, $4)",
        )
        .bind(tenant)
        .bind(key_epoch)
        .bind(key)
        .bind(bound)
        .execute(&pool)
        .await
        .unwrap();
    }
    // Journal as the pre-0004 adapter serialized it: kebab-case kinds, no `tenant_id`.
    for event in [
        serde_json::json!({
            "kind": "evidence-record-stored",
            "record_kind": "typed-interaction-event",
            "record_id": "event-live",
            "record_sha256": record_sha,
        }),
        serde_json::json!({
            "kind": "manifest-stored",
            "mechanism_sha256": bytes_sha256(b"legacy-manifest"),
        }),
        serde_json::json!({
            "kind": "evidence-record-stored",
            "record_kind": "typed-interaction-event",
            "record_id": "event-erased",
            "record_sha256": bytes_sha256(b"legacy-erased-wire"),
        }),
        serde_json::json!({
            "kind": "evidence-transition-stored",
            "transition_id": "transition-erased",
            "target_kind": "typed-interaction-event",
            "target_id": "event-erased",
            "transition_sha256": transition_sha,
        }),
        serde_json::json!({
            "kind": "evidence-record-erased",
            "record_kind": "typed-interaction-event",
            "record_id": "event-erased",
            "erasure_transition_id": "transition-erased",
            "tombstone_sha256": tombstone_sha,
        }),
    ] {
        sqlx::query(
            "INSERT INTO journal (\"sequence\", recorded_at_unix_seconds, event) \
             SELECT COALESCE(MAX(\"sequence\"), 0) + 1, $1, $2 FROM journal",
        )
        .bind(1700000000_i64)
        .bind(event)
        .execute(&pool)
        .await
        .unwrap();
    }

    // The real deployment path: apply the outstanding migration, then open under runtime
    // verification, which refuses on any checksum mismatch against the embedded source.
    pool.close().await;
    PostgresStore::migrate_with_options(options.clone())
        .await
        .unwrap();
    let store = PostgresStore::connect_runtime_with_options(options)
        .await
        .unwrap();

    // Legacy rows kept their tenant and their bytes; reads resolve inside the partition.
    let live = store
        .get_evidence_record("tenant-1", "typed-interaction-event", "event-live")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        live.payload,
        EvidencePayload::Available {
            record_bytes: b"legacy-wire".to_vec()
        }
    );
    assert_eq!(live.record_sha256, bytes_sha256(b"legacy-wire"));
    let erased = store
        .get_evidence_record("tenant-1", "typed-interaction-event", "event-erased")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        erased.payload,
        EvidencePayload::Erased {
            tombstone_bytes: b"legacy-tombstone".to_vec()
        }
    );
    let transition = store
        .get_evidence_transition("tenant-1", "transition-erased")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        transition.transition_sha256,
        bytes_sha256(b"legacy-transition")
    );
    assert_eq!(
        store
            .get_evidence_delivery(&evidence_delivery_key("idem-transition"))
            .await
            .unwrap(),
        Some(bytes_sha256(b"legacy-transition")),
        "delivery bindings survive the migration"
    );

    // The backfilled journal is legible end to end: gapless, tenant-attributed, and the
    // non-evidence event untouched.
    let journal = store.journal(0, 100).await.unwrap();
    assert_eq!(journal.len(), 5);
    assert_eq!(
        journal
            .iter()
            .map(|record| record.sequence)
            .collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5]
    );
    assert_eq!(
        journal[0].event,
        StoreEvent::EvidenceRecordStored {
            tenant_id: "tenant-1".to_owned(),
            record_kind: "typed-interaction-event".to_owned(),
            record_id: "event-live".to_owned(),
            record_sha256: bytes_sha256(b"legacy-wire"),
        }
    );
    assert_eq!(
        journal[3].event,
        StoreEvent::EvidenceTransitionStored {
            tenant_id: "tenant-1".to_owned(),
            transition_id: "transition-erased".to_owned(),
            target_kind: "typed-interaction-event".to_owned(),
            target_id: "event-erased".to_owned(),
            transition_sha256: bytes_sha256(b"legacy-transition"),
        }
    );
    assert_eq!(
        journal[4].event,
        StoreEvent::EvidenceRecordErased {
            tenant_id: "tenant-1".to_owned(),
            record_kind: "typed-interaction-event".to_owned(),
            record_id: "event-erased".to_owned(),
            erasure_transition_id: "transition-erased".to_owned(),
            tombstone_sha256: bytes_sha256(b"legacy-tombstone"),
        },
        "the erasure event resolves its tenant through the named transition"
    );

    // Partitioning is real, not relabeled: the same local identity under tenant-2 is a new
    // row, and the legacy partition is untouched by it.
    assert!(
        store
            .list_evidence_records("tenant-2")
            .await
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        store
            .put_evidence_record(&evidence_envelope_in(
                "tenant-2",
                "event-live",
                "idem-other",
                b"other-wire"
            ))
            .await
            .unwrap(),
        EvidencePutOutcome::Stored { .. }
    ));
    assert_eq!(
        store.list_evidence_records("tenant-1").await.unwrap().len(),
        2
    );
    let still = store
        .get_evidence_record("tenant-1", "typed-interaction-event", "event-live")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        still.payload,
        EvidencePayload::Available {
            record_bytes: b"legacy-wire".to_vec()
        },
        "a tenant-2 row at the same local identity must not touch the legacy payload"
    );

    store.close().await;
    sqlx::query(AssertSqlSafe(format!("DROP SCHEMA \"{schema}\" CASCADE")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

/// Subject sessions (end-person authentication P2) persist, touch, revoke one, revoke a family
/// and purge in PostgreSQL exactly as in the reference adapter.
#[tokio::test]
async fn subject_sessions_persist_revoke_and_purge_like_memory() {
    use ratahq_store::SubjectSessionRecord;
    let harness = required_harness().await;
    let postgres = &harness.store;
    let memory = ratahq_store::InMemoryStore::new();
    let operator = OperatorPrincipal::new("operator-subject-sessions").unwrap();
    let session = |verifier_byte: char, family: &str, expires: u64| SubjectSessionRecord {
        operator_principal: operator.as_str().to_owned(),
        verifier: verifier_byte.to_string().repeat(64),
        verifier_key_version: 1,
        family: family.to_owned(),
        application_id: "app.one".to_owned(),
        class: "ordinary".to_owned(),
        anchor: b"{\"opaque\":true}".to_vec(),
        issued_at_unix_seconds: 1_000,
        last_used_at_unix_seconds: 1_000,
        idle_timeout_seconds: 900,
        absolute_expires_at_unix_seconds: expires,
        revoked_at_unix_seconds: None,
        revocation_reason: None,
    };
    let a = session('a', "membership.one", 1_000 + 8 * 3_600);
    let b = session('b', "membership.one", 1_000 + 8 * 3_600);
    let c = session('c', "membership.two", 1_100);
    async fn exercise<S: ratahq_store::ServiceStateStore>(
        store: &S,
        operator: &OperatorPrincipal,
        sessions: [&SubjectSessionRecord; 3],
    ) -> Vec<String> {
        let mut trace = Vec::new();
        for session in sessions {
            store.put_subject_session(operator, session).await.unwrap();
        }
        trace.push(format!(
            "duplicate={:?}",
            store
                .put_subject_session(operator, sessions[0])
                .await
                .is_err()
        ));
        let mut bad = sessions[0].clone();
        bad.verifier = "not-hex".to_owned();
        trace.push(format!(
            "malformed={:?}",
            store.put_subject_session(operator, &bad).await.is_err()
        ));
        trace.push(format!(
            "touch={:?}",
            store
                .touch_subject_session(operator, &sessions[0].verifier, 1_200)
                .await
                .unwrap()
        ));
        trace.push(format!(
            "touch-back={:?}",
            store
                .touch_subject_session(operator, &sessions[0].verifier, 1_100)
                .await
                .unwrap()
        ));
        trace.push(format!(
            "after-touch={:?}",
            store
                .get_subject_session(operator, &sessions[0].verifier)
                .await
                .unwrap()
                .map(|s| s.last_used_at_unix_seconds)
        ));
        trace.push(format!(
            "revoke-one={:?}/{:?}",
            store
                .revoke_subject_session(operator, &sessions[2].verifier, "logout", 1_150)
                .await
                .unwrap(),
            store
                .revoke_subject_session(operator, &sessions[2].verifier, "logout", 1_151)
                .await
                .unwrap()
        ));
        trace.push(format!(
            "touch-revoked={:?}",
            store
                .touch_subject_session(operator, &sessions[2].verifier, 1_160)
                .await
                .unwrap()
        ));
        trace.push(format!(
            "family={:?}",
            store
                .revoke_subject_session_family(operator, "membership.one", "epoch-changed", 1_300)
                .await
                .unwrap()
        ));
        let revoked = store
            .get_subject_session(operator, &sessions[1].verifier)
            .await
            .unwrap()
            .unwrap();
        trace.push(format!(
            "family-row={:?}/{:?}",
            revoked.revoked_at_unix_seconds, revoked.revocation_reason
        ));
        trace.push(format!(
            "purge={:?}",
            store.purge_subject_sessions(operator, 2_000).await.unwrap()
        ));
        trace.push(format!(
            "purged-gone={:?} kept={:?}",
            store
                .get_subject_session(operator, &sessions[2].verifier)
                .await
                .unwrap()
                .is_none(),
            store
                .get_subject_session(operator, &sessions[0].verifier)
                .await
                .unwrap()
                .is_some()
        ));
        trace.push(format!(
            "other-operator={:?}",
            store
                .get_subject_session(
                    &OperatorPrincipal::new("operator-other").unwrap(),
                    &sessions[0].verifier
                )
                .await
                .unwrap()
                .is_none()
        ));
        trace
    }
    let expected = exercise(&memory, &operator, [&a, &b, &c]).await;
    assert_eq!(exercise(postgres, &operator, [&a, &b, &c]).await, expected);
    assert_eq!(
        expected,
        vec![
            "duplicate=true",
            "malformed=true",
            "touch=true",
            "touch-back=true",
            "after-touch=Some(1200)",
            "revoke-one=true/false",
            "touch-revoked=false",
            "family=2",
            "family-row=Some(1300)/Some(\"epoch-changed\")",
            "purge=1",
            "purged-gone=true kept=true",
            "other-operator=true",
        ]
    );
    harness.teardown().await;
}
