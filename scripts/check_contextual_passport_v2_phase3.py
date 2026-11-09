#!/usr/bin/env python3
"""Executable gate runner for Contextual Passport v2 Phase 3 persistence and authorization.

Each mode runs one leaf check of `gates/contextual-passport-v2-phase3/leaf-persistence.md`
and prints exactly one sentinel on success. Every mode fails closed: a missing named test, a
skipped database path, or a boundary site that disagrees with the others is a failure, never
a green result.

    --service   cargo test --locked -p ratahq-service --lib, requiring every named Phase 3
                and review-hardening regression test to execute and pass.
    --store     cargo test --locked -p ratahq-store -p ratahq-store-postgres --lib, requiring
                the store-contract and readiness-matrix tests by name.
    --postgres  scripts/production-consumer/postgres-gate.sh (a disposable real PostgreSQL),
                requiring the five mandatory-evidence v2 parity tests and the extended
                least-privilege readiness test to execute and pass with no skip.
    --boundary  static agreement of the least-privilege boundary across its three coupled
                sites: the readiness matrix in the Postgres adapter, the deployment SQL
                template, and the production-consumer process gate.
    --all       every mode above, in that order.

This runner proves execution and agreement. It does not sign off Phase 4, production
activation, or an external pilot; those remain outside every gate here.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

from _gate_common import repo_root
from generate_postgres_capabilities import (
    check_template,
    load_manifest,
    manifest_function_signatures,
    manifest_table_privileges,
)

REPO = repo_root()
ENGINE = REPO / "engine"

SERVICE_REQUIRED_TESTS = (
    # Phase 3 foundation.
    "evidence_persistence::tests::admitted_evidence_persists_and_rebuilds_byte_equivalently",
    "evidence_persistence::tests::ingestion_time_is_ledger_stamped_and_distinct_from_occurred_at",
    "evidence_persistence::tests::signature_authentication_fails_closed",
    "evidence_persistence::tests::key_registry_establishment_fails_closed",
    "evidence_persistence::tests::propagated_or_inferred_provenance_is_refused_and_nothing_is_stored",
    "evidence_persistence::tests::authority_bounds_and_independence_grounding_are_enforced",
    "evidence_persistence::tests::protected_references_are_bounded_and_digest_verified",
    "evidence_persistence::tests::inspection_visibility_matrix_fails_closed",
    "evidence_persistence::tests::durable_duplicate_delivery_is_idempotent_and_conflicts_refuse",
    "evidence_persistence::tests::erasure_tombstones_preserve_identity_and_refuse_resurrection",
    "evidence_persistence::tests::rebuild_completes_a_pending_erasure",
    "evidence_persistence::tests::rollback_and_stale_snapshots_are_refused",
    "evidence_persistence::tests::rebuild_refuses_corrupt_history",
    "evidence_persistence::tests::continuity_roster_is_forward_only_signed_and_nondisclosing",
    "evidence_persistence::tests::continuity_registry_establishment_fails_closed",
    # Review-hardening regressions.
    "evidence_persistence::tests::same_second_transitions_replay_in_journal_order_not_identifier_order",
    "evidence_persistence::tests::rebuild_refuses_a_deleted_erasure_transition_as_resurrection",
    "evidence_persistence::tests::rebuild_refuses_tampered_record_bytes_even_with_a_recomputed_witness",
    "evidence_persistence::tests::rebuild_refuses_a_stored_propagated_provenance_row",
    "evidence_persistence::tests::rebuild_refuses_an_empty_registry_when_records_exist",
    "evidence_persistence::tests::stored_roster_signature_is_re_verified_on_open",
    "evidence_persistence::tests::tombstone_failure_after_view_swap_leaves_a_pending_erasure_rebuild_completes",
    "evidence_persistence::tests::inspection_is_authorized_against_the_stored_declaration_not_a_synthesized_one",
    "evidence_persistence::tests::content_digest_must_bind_content_before_the_duplicate_short_circuit",
    "evidence_persistence::tests::stale_roster_revision_publish_is_refused_by_the_store_fence",
    "evidence_persistence::tests::rebuild_refuses_a_journal_with_an_excised_middle_row",
    "evidence_persistence::tests::unsigned_or_forged_manifests_are_refused_before_coordinate_comparison",
    "evidence_persistence::tests::a_manifest_sealed_for_another_tenant_is_foreign",
    "evidence_persistence::tests::authority_conflicts_and_dependencies_are_bounded",
    "evidence_persistence::tests::continuity_roster_entries_are_bounded",
    "evidence_contracts::tests::a_refused_transition_leaves_deliveries_unchanged",
)

STORE_REQUIRED_TESTS = (
    "memory::tests::evidence_reads_fail_closed_on_corrupted_bytes_get_and_list",
    "memory::tests::corrupted_tombstone_bytes_are_refused_on_read",
    "memory::tests::a_stale_expected_revision_refuses_and_changes_nothing",
    "tests::readiness_matrix_covers_every_migrated_domain_table_exactly",
)

POSTGRES_REQUIRED_TESTS = (
    "evidence_records_are_immutable_and_deliveries_are_idempotent_against_postgres",
    "evidence_gates_refuse_invalid_input_before_storage_against_postgres",
    "transitions_require_their_stored_target_and_are_immutable_against_postgres",
    "erasure_requires_its_stored_transition_and_tombstones_against_postgres",
    "continuity_rosters_replace_whole_and_journal_against_postgres",
    "runtime_readiness_requires_primary_writable_and_least_privilege_dml",
)

# Independent Phase 3 evidence requirements. The manifest owns grant generation; this gate
# checks that those generated capabilities still satisfy the approved evidence boundary.
EVIDENCE_TABLES = {
    "evidence_records": {"SELECT", "INSERT", "UPDATE"},
    "evidence_transitions": {"SELECT", "INSERT"},
    "evidence_deliveries": {"SELECT", "INSERT"},
    "continuity_rosters": {"SELECT", "INSERT", "UPDATE", "DELETE"},
}

PRIVILEGE_MANIFEST = ENGINE / "ratahq-store-postgres" / "permissions.json"
LEAST_PRIVILEGE_TEMPLATE = REPO / "deploy" / "sql" / "least-privilege.sql.example"
PROCESS_GATE = REPO / "scripts" / "production-consumer" / "process-journey.sh"
READINESS_TEST = ENGINE / "ratahq-store-postgres" / "tests" / "postgres_semantics.rs"

SUMMARY_RE = re.compile(
    r"test result: ok\. (\d+) passed; 0 failed; 0 ignored; 0 measured; 0 filtered out"
)


def run(command: list[str], cwd: Path, timeout: int) -> tuple[int, str]:
    completed = subprocess.run(
        command,
        cwd=cwd,
        capture_output=True,
        text=True,
        timeout=timeout,
        check=False,
    )
    return completed.returncode, completed.stdout + completed.stderr


def fail(message: str) -> int:
    print(f"CPV2_PHASE3_REFUSED: {message}", file=sys.stderr)
    return 1


def require_tests(output: str, names: tuple[str, ...]) -> str | None:
    for name in names:
        if not re.search(rf"^test {re.escape(name)} \.\.\. ok$", output, flags=re.MULTILINE):
            return f"required test did not execute successfully: {name}"
    if not SUMMARY_RE.search(output):
        return "no complete zero-failure test summary was emitted"
    if re.search(r"[1-9][0-9]* (failed|ignored)", output):
        return "a test failed or was ignored"
    return None


def check_service() -> int:
    status, output = run(
        ["cargo", "test", "--locked", "-p", "ratahq-service", "--lib"], ENGINE, 1800
    )
    if status != 0:
        return fail(f"ratahq-service library suite exited {status}")
    problem = require_tests(output, SERVICE_REQUIRED_TESTS)
    if problem:
        return fail(problem)
    passed = SUMMARY_RE.search(output).group(1)
    print(f"ratahq-service library: {passed} passed, 0 failed, {len(SERVICE_REQUIRED_TESTS)} named Phase 3 tests present")
    print("CPV2_PHASE3_SERVICE_OK")
    return 0


def check_store() -> int:
    status, output = run(
        [
            "cargo",
            "test",
            "--locked",
            "-p",
            "ratahq-store",
            "-p",
            "ratahq-store-postgres",
            "--lib",
        ],
        ENGINE,
        1800,
    )
    if status != 0:
        return fail(f"store library suites exited {status}")
    problem = require_tests(output, STORE_REQUIRED_TESTS)
    if problem:
        return fail(problem)
    summaries = [int(match.group(1)) for match in SUMMARY_RE.finditer(output)]
    print(f"store library suites: {summaries} passed per crate, 0 failed")
    print("CPV2_PHASE3_STORE_OK")
    return 0


def check_postgres() -> int:
    gate = REPO / "scripts" / "production-consumer" / "postgres-gate.sh"
    status, output = run(["bash", str(gate)], REPO, 2400)
    if status != 0:
        return fail(f"real PostgreSQL gate exited {status}")
    if "PRODUCTION_CONSUMER_POSTGRES_OK" not in output:
        return fail("real PostgreSQL gate emitted no success sentinel")
    if "skipped: RATAHQ_TEST_DATABASE_URL unset" in output:
        return fail("PostgreSQL adapter suite reported its environment skip path")
    problem = require_tests(output, POSTGRES_REQUIRED_TESTS)
    if problem:
        return fail(problem)
    passed = SUMMARY_RE.search(output).group(1)
    print(f"real PostgreSQL: {passed} adapter tests passed, 0 failed, 0 skipped; five mandatory-evidence v2 parity tests and the extended readiness test executed")
    print("CPV2_PHASE3_POSTGRES_OK")
    return 0


def grants_in_sql(text: str) -> dict[str, set[str]]:
    """Parse `GRANT p, q ON TABLE a, b TO role` statements into table -> privileges."""
    found: dict[str, set[str]] = {}
    for match in re.finditer(
        r"GRANT\s+([A-Z,\s]+?)\s+ON\s+TABLE\s+(.+?)\s+TO\s+", text, flags=re.DOTALL
    ):
        privileges = {p.strip() for p in match.group(1).split(",")}
        for raw in match.group(2).split(","):
            table = raw.strip().split(".")[-1].strip('"')
            found.setdefault(table, set()).update(privileges)
    return found


def check_boundary() -> int:
    try:
        manifest = load_manifest(PRIVILEGE_MANIFEST)
    except ValueError as error:
        return fail(str(error))
    expected_tables = manifest_table_privileges(manifest)
    template_text = LEAST_PRIVILEGE_TEMPLATE.read_text(encoding="utf-8")
    template = grants_in_sql(template_text)
    process_text = PROCESS_GATE.read_text(encoding="utf-8")
    readiness = READINESS_TEST.read_text(encoding="utf-8")
    problems: list[str] = []
    try:
        check_template(LEAST_PRIVILEGE_TEMPLATE, PRIVILEGE_MANIFEST)
    except (OSError, ValueError) as error:
        problems.append(str(error))
    for table, expected in expected_tables.items():
        actual = template.get(table)
        if actual != expected:
            problems.append(
                f"deployment template: {table} grants {sorted(actual or [])}, expected {sorted(expected)}"
            )
    ledger = manifest["migration_ledger"]
    if template.get(ledger["name"]) != set(ledger["privileges"]):
        problems.append(
            f"deployment template: {ledger['name']} grants "
            f"{sorted(template.get(ledger['name']) or [])}, expected {sorted(set(ledger['privileges']))}"
        )
    for signature in manifest_function_signatures(manifest):
        if signature not in template_text:
            problems.append(f"deployment template does not grant manifest function {signature}")
    if ('scripts/generate_postgres_capabilities.py" --sql' not in process_text
            or '--file=- < "$WORK_DIR/runtime-capabilities.sql"' not in process_text):
        problems.append("process gate does not apply the manifest-generated runtime capabilities")
    if "--variable ratahq_schema=public" not in process_text:
        problems.append("process gate does not bind the least-privilege schema variable")
    if "--variable ratahq_runtime_role=" not in process_text:
        problems.append("process gate does not bind the least-privilege runtime role variable")
    if 'include_str!("../permissions.json")' not in readiness:
        problems.append("readiness test does not consume permissions.json")
    if "least_privilege_grants" not in readiness:
        problems.append("readiness test has no manifest-backed grant setup")
    for table, approved in EVIDENCE_TABLES.items():
        if expected_tables.get(table) != approved:
            problems.append(
                f"manifest: {table} grants {sorted(expected_tables.get(table, set()))}, "
                f"expected approved evidence privileges {sorted(approved)}"
            )
        if table not in readiness:
            problems.append(f"readiness test does not mention evidence table {table}")
    if problems:
        for problem in problems:
            print(f"ERROR: {problem}", file=sys.stderr)
        return fail("least-privilege boundary sites disagree")
    print("least-privilege boundary: manifest, deployment template, process gate and readiness test agree on all current capabilities")
    print("CPV2_PHASE3_BOUNDARY_OK")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--service", action="store_true")
    group.add_argument("--store", action="store_true")
    group.add_argument("--postgres", action="store_true")
    group.add_argument("--boundary", action="store_true")
    group.add_argument("--all", action="store_true")
    args = parser.parse_args()
    if args.all:
        for check in (check_service, check_store, check_boundary, check_postgres):
            status = check()
            if status != 0:
                return status
        print("CPV2_PHASE3_ALL_OK")
        return 0
    if args.service:
        return check_service()
    if args.store:
        return check_store()
    if args.postgres:
        return check_postgres()
    return check_boundary()


if __name__ == "__main__":
    raise SystemExit(main())
