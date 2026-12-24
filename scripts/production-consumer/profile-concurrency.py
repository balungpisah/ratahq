#!/usr/bin/env python3
"""Opt-in Linux/PostgreSQL attribution around benchmark-concurrency.py.

Uses its CLI, fixtures and correctness checks unchanged. Requires psycopg 3 in
addition to the ordinary harness dependencies. Measurements include diagnostic
overhead and must be reported separately from ordinary benchmark campaigns.
Only numeric counters, fixed statement classes and wait-event names are saved;
SQL text, parameters, credentials and response bodies are never retained.
"""
import importlib.util
import hashlib
import json
import math
import os
from pathlib import Path
import threading
import time

import psycopg
from psycopg import sql as pg_sql
from psycopg.rows import dict_row

SPEC = importlib.util.spec_from_file_location(
    "benchmark", Path(__file__).with_name("benchmark-concurrency.py"))
B = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(B)
original_run, original_sql = B.run, B.sql
original_spawn, original_load = B.spawn, B.load
original_request = B.Client.request
original_parser = B.parser
state = {}
write_lock = threading.Lock()


def sanitize_plan(node):
    """Only plan structure/costs: conditions and outputs can contain authority."""
    names = {"Node Type", "Relation Name", "Index Name", "Scan Direction", "Join Type"}
    numbers = {"Plan Rows", "Plan Width", "Startup Cost", "Total Cost"}
    result = {key: value for key, value in node.items() if key in names | numbers}
    if "Plans" in node:
        result["Plans"] = [sanitize_plan(child) for child in node["Plans"]]
    return result


def prepare_receipt_explain(connection):
    columns = ("operator_principal", "client_id", "application_id", "tenant_id",
               "api_major", "operation_kind", "idempotency_key")
    keys = connection.execute("SELECT " + ", ".join(columns) + " FROM operations LIMIT 1").fetchone()
    connection.execute("SET plan_cache_mode = force_generic_plan")
    connection.execute(
        "PREPARE profile_receipt (text,text,text,text,text,text,text) AS "
        "SELECT operation_id, semantic_fingerprint_sha256, created_at_unix_seconds, result_bytes, result_sha256 "
        "FROM operations WHERE operator_principal=$1 AND client_id=$2 AND application_id=$3 AND tenant_id=$4 "
        "AND api_major=$5 AND operation_kind=$6 AND idempotency_key=$7")
    # Actual synthetic receipt bindings remain in memory only; never retain conditions.
    command = pg_sql.SQL("EXPLAIN (FORMAT JSON) EXECUTE profile_receipt ({})").format(
        pg_sql.SQL(", ").join(pg_sql.Literal(keys[column]) for column in columns))

    def explain():
        return sanitize_plan(connection.execute(command).fetchone()["QUERY PLAN"][0]["Plan"])

    return explain


def parser():
    result = original_parser()
    result.add_argument("--analyze-after-writes", type=int,
                        help="diagnostic intervention: ANALYZE the disposable trial after this many completed writes")
    result.add_argument("--disable-autovacuum", action="store_true",
                        help="diagnostic control on the disposable PostgreSQL server only")
    return result


class ProfileEvents(B.ServerEvents):
    def __init__(self):
        super().__init__()
        self.profiles = []
        self.profile_seen = 0
        self.api_profiles = []
        self.api_profile_seen = 0

    def record(self, line, name, generation):
        try:
            value = json.loads(line)
        except (ValueError, RecursionError):
            return super().record(line, name, generation)
        if isinstance(value, dict) and value.get("event") == "api-profile":
            return self.record_api_profile(value, name, generation)
        if not isinstance(value, dict) or value.get("event") != "write-profile":
            return super().record(line, name, generation)
        allowed = {"prepare", "pre-read", "capacity", "stage", "serialize-preflight",
                   "history-probe", "store-commit", "finish", "acquire", "begin", "attempt", "commit",
                   "disposition", "purge-auxiliary", "snapshot-replace", "release-operation-id",
                   "insert-ledger", "append-history", "decode", "serialize"}
        numeric = lambda v: isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v) and v >= 0
        phases = value.get("phases")
        if (value.get("kind") not in ("typed-claim", "persist-command", "pg-transaction", "pg-operation", "passport-compute")
                or not numeric(value.get("unix_seconds")) or not numeric(value.get("duration_ms"))
                or not isinstance(phases, list) or len(phases) > 10
                or not all(isinstance(p, list) and len(p) == 2 and isinstance(p[0], str)
                           and p[0] in allowed and numeric(p[1])
                           for p in phases)):
            self.count(name, "invalid-write-profile")
            return
        with self.lock:
            self.profile_seen += 1
            if len(self.profiles) < 20000:
                self.profiles.append({"phase": self.phase, "generation": generation,
                                      "kind": value["kind"], "unix_seconds": value["unix_seconds"],
                                      "duration_ms": value["duration_ms"], "phases": phases})

    def record_api_profile(self, value, name, generation):
        numeric = lambda v: isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v) and v >= 0
        integer = lambda v: isinstance(v, int) and not isinstance(v, bool) and 0 <= v <= 2**64 - 1
        kinds = {"mutation-handler", "mutation-lock", "mutation-execute", "passport-handler", "passport-fetch"}
        allowed = {"writer-lock", "prepare", "page-slot", "fetch", "catch-up", "finalize", "serialize", "finish"}
        if (not isinstance(value.get("kind"), str) or value["kind"] not in kinds
                or not integer(value.get("trace")) or not numeric(value.get("unix_seconds"))
                or not numeric(value.get("duration_ms"))):
            self.count(name, "invalid-api-profile")
            return
        row = {k: value[k] for k in ("kind", "trace", "unix_seconds", "duration_ms")}
        phases = value.get("phases")
        if value["kind"].endswith("handler"):
            if (not isinstance(phases, list) or len(phases) > 10
                    or not all(isinstance(p, list) and len(p) == 2 and isinstance(p[0], str)
                               and p[0] in allowed and numeric(p[1]) for p in phases)):
                self.count(name, "invalid-api-profile")
                return
            row["phases"] = phases
        else:
            times = ("poll_ms", "pending_ms", "ready_delay_ms", "first_poll_delay_ms")
            if (not all(numeric(value.get(k)) for k in times)
                    or not all(integer(value.get(k)) for k in ("polls", "unnotified_polls"))
                    or not isinstance(value.get("completed"), bool)):
                self.count(name, "invalid-api-profile")
                return
            row.update({k: value[k] for k in (*times, "polls", "unnotified_polls", "completed")})
        with self.lock:
            self.api_profile_seen += 1
            if len(self.api_profiles) < 30000:
                self.api_profiles.append({"phase": self.phase, "generation": generation, **row})

    def snapshot(self):
        result = super().snapshot()
        with self.lock:
            result["write_profiles"] = list(self.profiles)
            result["write_profile_seen"] = self.profile_seen
            result["write_profile_dropped"] = self.profile_seen - len(self.profiles)
            result["api_profiles"] = list(self.api_profiles)
            result["api_profile_seen"] = self.api_profile_seen
            result["api_profile_dropped"] = self.api_profile_seen - len(self.api_profiles)
        return result


def run(args, **kwargs):
    if args[:2] == ["docker", "run"]:
        args = args + ["-c", "shared_preload_libraries=pg_stat_statements",
                       "-c", "track_io_timing=on"]
        if state.get("disable_autovacuum"):
            args += ["-c", "autovacuum=off"]
    result = original_run(args, **kwargs)
    if args[:2] == ["docker", "port"]:
        state["endpoint"] = result.strip().rsplit(":", 1)
    return result


def sql(container, database, statement):
    result = original_sql(container, database, statement)
    if statement.startswith("CREATE DATABASE "):
        state["database"] = statement.split()[2].rstrip(";")
    return result


def spawn(*args, **kwargs):
    child = original_spawn(*args, **kwargs)
    state["pid"] = child.pid
    return child


def key_values(path):
    return {line.split()[0].rstrip(":"): int(line.split()[1])
            for line in Path(path).read_text().splitlines()}


def process_sample(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    threads = []
    for task in Path(f"/proc/{pid}/task").iterdir():
        try:
            threads.append({"tid": int(task.name), "schedstat": [int(v) for v in
                           (task / "schedstat").read_text().split()]})
        except FileNotFoundError:
            pass  # A short-lived thread can exit between directory and file reads.
    # Fields after comm start at proc(5) field 3 (state).
    return {"utime_ticks": int(fields[11]), "stime_ticks": int(fields[12]),
            "threads": int(fields[17]), "rss_pages": int(fields[21]),
            "schedstat": [int(v) for v in Path(f"/proc/{pid}/schedstat").read_text().split()],
            "thread_schedstat": threads,
            "io": key_values(f"/proc/{pid}/io")}


def optional_cgroup_value(path):
    # The root cgroup can expose CPU statistics without a quota interface.
    try:
        return path.read_text().strip()
    except FileNotFoundError:
        return None


def linux_sample(pid):
    cgroup = Path("/sys/fs/cgroup")
    return {"at": time.perf_counter(), "unix_seconds": time.time(), "process": process_sample(pid),
            "cpu": key_values(cgroup / "cpu.stat"),
            "pressure": {name: optional_cgroup_value(cgroup / f"{name}.pressure")
                         for name in ("cpu", "io", "memory")}}


def statement_class(query):
    text = query.lower()
    first = text.split()[0] if text.split() else "empty"
    verb = first if first in {"select", "insert", "update", "delete", "with", "begin", "commit",
                             "rollback", "set", "show", "analyze", "prepare", "explain", "empty"} else "other"
    if "contribution_projection_members" in text and "select" in text:
        return "passport-page"
    if "released as" in text and "current_revision as" in text:
        return "operation-disposition"
    if "update service_snapshots" in text:
        return "snapshot-replacement"
    for table in ("business_history_high_water", "business_history", "operations",
                  "contribution_records", "service_snapshots", "journal",
                  "contribution_projection_current", "contribution_projection_counts"):
        if table in text:
            return verb + ":" + table
    return verb


def statement_stats(connection, database_oid):
    # Never serialize the query column or query parameters.
    rows = connection.execute(
        "SELECT * FROM pg_stat_statements WHERE dbid = %s", (database_oid,)).fetchall()
    keys = ("queryid", "calls", "total_plan_time", "total_exec_time", "max_exec_time",
            "mean_exec_time", "stddev_exec_time", "rows", "shared_blks_hit",
            "shared_blks_read", "shared_blks_dirtied", "shared_blks_written",
            "temp_blks_read", "temp_blks_written", "shared_blk_read_time",
            "shared_blk_write_time", "temp_blk_read_time", "temp_blk_write_time",
            "wal_records", "wal_fpi", "wal_bytes")
    return [{"class": statement_class(row["query"]),
             **{key: float(row[key]) if key == "wal_bytes" else row[key]
                for key in keys if key in row}} for row in rows]


def backend_stats(rows):
    """Keep fixed statement classes and wait metadata, never backend SQL text."""
    return [{**{k: row[k] for k in ("pid", "state", "wait_event_type", "wait_event")},
             "class": statement_class(row["query"] or "")} for row in rows]


def request(self, method, path, *args, **kwargs):
    context = state.get("active")
    start = time.perf_counter()
    result = original_request(self, method, path, *args, **kwargs)
    if context is not None:
        context["requests"].append({"start": start, "end": time.perf_counter(),
                                    "kind": "write" if method == "POST" else "read",
                                    "status": result[0]})
        if method == "POST" and result[0] == 200:
            with write_lock:
                context["writes_completed"] += 1
    return result


def load(*args, **kwargs):
    host, port = state["endpoint"]
    with psycopg.connect(host=host, port=port, user="postgres", password=B.ADMIN_PASSWORD,
                         dbname="postgres", autocommit=True, row_factory=dict_row) as conn, \
         psycopg.connect(host=host, port=port, user="postgres", password=B.ADMIN_PASSWORD,
                         dbname=state["database"], autocommit=True, row_factory=dict_row) as trial_conn:
        conn.execute("CREATE EXTENSION IF NOT EXISTS pg_stat_statements")
        oid = conn.execute("SELECT oid FROM pg_database WHERE datname=%s",
                           (state["database"],)).fetchone()["oid"]
        context = {"samples": [], "requests": [], "errors": [], "period_seconds": .05,
                   "writes_completed": 0}
        explain = None
        if state.get("analyze_after_writes") is not None:
            explain = prepare_receipt_explain(trial_conn)
            context["initial_reproduced_receipt_plan"] = explain()
        conn.execute("SELECT pg_stat_statements_reset()")
        stop = threading.Event()

        def sample():
            value = linux_sample(state["pid"])
            # SQL is classified in memory and never enters the retained rows.
            backends = conn.execute(
                "SELECT pid, state, wait_event_type, wait_event, query "
                "FROM pg_stat_activity WHERE datid=%s", (oid,)).fetchall()
            value["postgres"] = backend_stats(backends)
            value["statements"] = statement_stats(conn, oid)
            return value

        def loop():
            while not stop.wait(.05):
                try:
                    context["samples"].append(sample())
                    with write_lock:
                        completed = context["writes_completed"]
                    target = state.get("analyze_after_writes")
                    if target is not None and completed >= target and "analyze" not in context:
                        intervention = {"requested_after_writes": target, "completed_writes": completed,
                                        "start_unix_seconds": time.time(),
                                        "statements_before": statement_stats(conn, oid)}
                        context["analyze"] = intervention
                        intervention["reproduced_receipt_plan_before"] = explain()
                        trial_conn.execute("ANALYZE")
                        intervention["end_unix_seconds"] = time.time()
                        intervention["statements_after"] = statement_stats(conn, oid)
                        intervention["reproduced_receipt_plan_after"] = explain()
                except Exception as error:
                    context["errors"].append(type(error).__name__)
                    return

        context["samples"].append(sample())
        state["active"] = context
        thread = threading.Thread(target=loop, daemon=True)
        thread.start()
        try:
            result = original_load(*args, **kwargs)
        finally:
            state.pop("active", None)
            stop.set()
            thread.join(5)
        context["samples"].append(sample())
        context["statements"] = statement_stats(conn, oid)
        context["table_statistics"] = trial_conn.execute(
            "SELECT s.relname, c.reltuples, c.relpages, s.seq_scan, s.idx_scan, "
            "s.n_live_tup, s.n_dead_tup, s.n_mod_since_analyze, "
            "s.last_analyze::text, s.last_autoanalyze::text, s.analyze_count, s.autoanalyze_count "
            "FROM pg_stat_user_tables s JOIN pg_class c ON c.oid=s.relid ORDER BY s.relname").fetchall()
        context["cpu_max"] = optional_cgroup_value(Path("/sys/fs/cgroup/cpu.max"))
        context["ok"] = (not context["errors"] and not thread.is_alive()
                         and (state.get("analyze_after_writes") is None or "analyze" in context))
        result["attribution"] = context
        return result


if __name__ == "__main__":
    source_sha = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
    B.parser = parser
    args = B.parser().parse_args()
    if args.self_test:
        raise SystemExit(B.main())
    B.require(args.analyze_after_writes is None or args.analyze_after_writes > 0,
              "--analyze-after-writes must be positive")
    state.update(analyze_after_writes=args.analyze_after_writes, disable_autovacuum=args.disable_autovacuum)
    B.run, B.sql, B.spawn, B.load, B.Client.request = run, sql, spawn, load, request
    B.ServerEvents = ProfileEvents
    def interrupted(signum, _frame):
        raise RuntimeError(f"interrupted by signal {signum}")
    for sig in (B.signal.SIGINT, B.signal.SIGTERM, B.signal.SIGHUP):
        B.signal.signal(sig, interrupted)
    result = B.main()
    if args.output is not None and args.output.exists():
        report = json.loads(args.output.read_text())
        report["attribution_settings"] = {
            "source_sha256": source_sha, "psycopg": psycopg.__version__,
            "sample_period_seconds": .05, "process_cpu_ticks_per_second": os.sysconf("SC_CLK_TCK"),
            "pg_stat_statements": True, "track_io_timing": True,
            "autovacuum_disabled": args.disable_autovacuum or args.stable_statistics,
            "analyze_after_writes": args.analyze_after_writes,
            "cpu_max_unavailable": "null means kernel interface absent",
            "pressure_unavailable": "null means kernel interface absent",
        }
        if any(not t.get("attribution", {}).get("ok", True) for t in report["trials"]):
            report.update(ok=False, attribution_error="sampling failed; completed workload and samples retained")
            result = 1
        args.output.write_text(json.dumps(report, indent=2) + "\n")
    raise SystemExit(result)
