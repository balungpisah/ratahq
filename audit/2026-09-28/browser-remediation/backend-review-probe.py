#!/usr/bin/env python3
"""Read-only backend contract probes for the browser-remediation review.

This probe only reads source, migration, OpenAPI, and grant files.  It does not start the
service, mutate a database, or call an HTTP endpoint.  A non-zero result means one or more
review invariants are still unresolved in the source snapshot that was inspected.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parents[3]
SERVICE = ROOT / "engine/ratahq-service/src"
STORE = ROOT / "engine/ratahq-store/src"
PG = ROOT / "engine/ratahq-store-postgres/src/lib.rs"
API = ROOT / "engine/ratahq-api/src/consumer.rs"
OPENAPI = ROOT / "api/production-consumer-v1/openapi.json"
GRANTS = ROOT / "deploy/sql/least-privilege.sql.example"
JOURNEY = ROOT / "scripts/production-consumer/process-journey.sh"


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def line(path: Path, needle: str) -> int | None:
    for number, value in enumerate(read(path).splitlines(), 1):
        if needle in value:
            return number
    return None


def main() -> int:
    service_status = read(SERVICE / "persistence/registration_status.rs")
    service = read(SERVICE / "service.rs")
    persistence = read(SERVICE / "persistence.rs")
    consumer = read(SERVICE / "consumer.rs")
    memory = read(STORE / "memory.rs")
    store = read(STORE / "lib.rs")
    pg = read(PG)
    api = read(API)
    openapi = json.loads(read(OPENAPI))
    grants = read(GRANTS)
    journey = read(JOURNEY)

    passed: list[dict[str, object]] = []
    failed: list[dict[str, object]] = []

    def check(name: str, ok: bool, evidence: str, path: Path | None = None, needle: str | None = None) -> None:
        record: dict[str, object] = {"check": name, "evidence": evidence}
        if path is not None and needle is not None:
            record["source"] = f"{path.relative_to(ROOT)}:{line(path, needle) or '?'}"
        (passed if ok else failed).append(record)

    check(
        "status-route-and-openapi",
        "/registration-status/challenge" in api
        and "/registration-status" in api
        and "/registration-status/challenge" in openapi.get("paths", {})
        and "/registration-status" in openapi.get("paths", {}),
        "API router and production OpenAPI both declare the two proof-only routes",
        API,
        "/registration-status/challenge",
    )
    check(
        "exact-status-proof-domain",
        'REGISTRATION_STATUS_PROOF_TYPE: &str = "ratahq-registration-status+jwt"' in service_status
        and 'REGISTRATION_STATUS_PROOF_AUDIENCE: &str = "ratahq-registration-status"' in service_status
        and 'header.alg != "EdDSA"' in service_status
        and "verify_strict" in service_status
        and "consume_status_challenge" in service_status,
        "dedicated typ/audience/EdDSA verification and single-use consume are present",
        SERVICE / "persistence/registration_status.rs",
        "header.alg != \"EdDSA\"",
    )
    check(
        "operator-partitioned-original-key-lookup",
        "operator_principal = $1 AND application_id = $2 AND key_id = $3" in pg
        and "AND verifying_key = $4" in pg
        and "registration_archives(\n                &self.operator" in service_status,
        "status lookup binds the configured operator and exact application/key/public key",
        PG,
        "AND verifying_key = $4",
    )
    check(
        "deployment-grants",
        all(table in grants and table in journey for table in ("business_history", "business_history_high_water", "registration_archives", "status_challenges")),
        "least-privilege example and production journey grant all durable remediation tables",
        GRANTS,
        "business_history",
    )
    check(
        "postgres-atomic-publication",
        "in_serializable_transaction" in pg
        and "persist_registration_archive(&mut *connection, archive).await?" in pg
        and "INSERT INTO business_history" in pg,
        "Postgres writes operation/snapshot/archive/history in the serializable publication path",
        PG,
        "persist_registration_archive(&mut *connection, archive).await?",
    )

    memory_history = memory.split("async fn business_history", 1)[-1].split(
        "async fn list_operations_for_history_backfill", 1
    )[0]
    memory_detail = memory.split("async fn business_history_detail", 1)[-1].split(
        "async fn registration_archives", 1
    )[0]
    pg_history = pg.split("async fn business_history", 1)[-1].split(
        "async fn business_history_detail", 1
    )[0]
    pg_detail = pg.split("async fn business_history_detail", 1)[-1].split(
        "async fn registration_archives", 1
    )[0]
    check(
        "history-retention-enforced-on-read",
        "retention_before_unix_seconds" in memory_history
        and "recorded_at_unix_seconds >= query.retention_before_unix_seconds" in memory_history
        and "recorded_at_unix_seconds >= $11" in pg_history
        and "retention_before_unix_seconds" in memory_detail
        and "recorded_at_unix_seconds >= retention_before_unix_seconds" in memory_detail
        and "recorded_at_unix_seconds >= $3" in pg_detail,
        "business history reads must apply an effective server-side retention cutoff even when purge lags",
        STORE / "memory.rs",
        "async fn business_history",
    )
    check(
        "history-retention-configurable",
        "RATAHQ_HISTORY_RETENTION_SECONDS" in read(ROOT / "audit/2026-09-28/browser-remediation/BACKEND-CONTRACT.md")
        and "RATAHQ_HISTORY_RETENTION_SECONDS" in service
        and "history_retention_seconds" in service
        and "MAX_BUSINESS_HISTORY_RETENTION_SECONDS" in store,
        "the contract names a bounded retention setting; the implementation should carry it into service writes",
        SERVICE / "service.rs",
        "RATAHQ_HISTORY_RETENTION_SECONDS",
    )
    check(
        "archive-and-challenge-cleanup",
        "DELETE FROM registration_archives" in pg
        and re.search(r"DELETE FROM status_challenges[\s\S]{0,300}expires_at_unix_seconds", pg) is not None
        and "fn purge_expired_auxiliary_rows" in memory
        and "state.registration_archives.remove" in memory
        and "state.status_challenges.remove" in memory,
        "expired archives and challenges need bounded cleanup, not only a read-side status filter",
        PG,
        "DELETE FROM status_challenges",
    )
    check(
        "affected-workload-history-scope",
        "scope: ratahq_store::HistoryScope::Workload {\n            client_id: intent.workload.client_id.clone()" not in consumer,
        "manager onboarding/lifecycle/registration events must scope to the affected client/application while actor remains the caller",
        SERVICE / "consumer.rs",
        "scope: ratahq_store::HistoryScope::Workload {",
    )
    check(
        "archive-retention-parity",
        "*existing = archive.clone()" in memory,
        "memory decision publication must update the same decision retention deadline that Postgres writes",
        STORE / "memory.rs",
        "*existing = archive.clone()",
    )
    memory_atomic = memory.split(
        "async fn put_service_snapshot_and_operation_with_history", 1
    )[-1].split("async fn append_business_history", 1)[0]
    check(
        "memory-atomic-rollback",
        "let mut state = base.clone()" in memory_atomic
        and "*base = state" in memory_atomic,
        "a late store error must roll back earlier operation/id/archive/snapshot mutations in the in-memory atomic adapter",
        STORE / "memory.rs",
        "async fn put_service_snapshot_and_operation_with_history",
    )
    check(
        "history-upgrade-backfill",
        "backfill_business_history" in persistence or "business_history" in persistence.split("async fn backfill_registration_archives", 1)[-1],
        "upgrade must account for surviving operation rows with honest history provenance/coverage",
        SERVICE / "persistence.rs",
        "backfill_registration_archives",
    )
    check(
        "upgrade-conflict-is-not-hidden",
        "Err(StoreError::IdempotencyConflict { .. }) => {}" not in persistence,
        "an upgrade may ignore only an exact archive replay; a differing durable archive must stop startup",
        SERVICE / "persistence.rs",
        "Err(StoreError::IdempotencyConflict { .. }) => {}",
    )

    print(json.dumps({"passed": passed, "failed": failed}, indent=2, sort_keys=True))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
