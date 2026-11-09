#!/usr/bin/env python3
"""Disposable A/B API benchmark; no application changes or third-party monitor.

Run: python3 scripts/production-consumer/benchmark-concurrency.py \
    --before /absolute/baseline --after /absolute/current --output results.json
Or validate one build: --candidate /absolute/current --output results.json
Requires Docker, ps, cryptography, and compatible release binaries. Init and all
migrations use --after (or --candidate). One synthetic offline fixture is shared by every fresh
trial DB; no real credentials or data are accepted. HTTP is direct loopback (no
TLS/edge). Compiler/build flags cannot be recovered from binaries: record them
with --build-settings. Live trials are deliberately not part of --self-test.
Use --arrival-rate with explicit ordinary --cases to compare equal request
arrival rates; scheduled latency includes client backlog as well as HTTP time.
Use --stable-statistics to analyze the seeded fixture and disable automatic
maintenance on its disposable PostgreSQL server during a controlled campaign.
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import io
import json
import math
import os
from pathlib import Path
import platform
import re
import signal
import select
import socket
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from collections import Counter, deque
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from http.client import HTTPConnection
from urllib.parse import urlunsplit

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from _gate_common import repo_root

ROOT = repo_root()
SPEC = importlib.util.spec_from_file_location("stress_helper", ROOT / "scripts/development/stress-local-stack.py")
STRESS = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(STRESS)
WRITE = "/api/v1/contribution/typed-claims"
IMAGE = "postgres:18.6-alpine"
LABEL = "ratahq.benchmark-concurrency"
ADMIN_PASSWORD = uuid.uuid4().hex
RUNTIME_PASSWORD = uuid.uuid4().hex
CONTRACT = ROOT / "api/production-consumer-v1"
PRIVILEGE_MANIFEST = ROOT / "engine/ratahq-store-postgres/permissions.json"
_REGISTRY = json.loads((CONTRACT / "problem-types.json").read_text())
# Only registered problem codes and OpenAPI route templates survive into evidence.
PROBLEM_CODES = frozenset(_REGISTRY["codes"]) | frozenset(_REGISTRY["collapsed_non_enumerating_codes"])
ROUTES = frozenset("/api/v1" + path for path in json.loads((CONTRACT / "openapi.json").read_text())["paths"]) | {"unmatched"}
REQUEST_ID = re.compile(r"rqh-[0-9a-f]{16}")
DIAGNOSTIC_BODY_LIMIT = 64 * 1024
WORKER_DIAGNOSTICS = 8
TRIAL_DIAGNOSTICS = 64
LINE_LIMIT = 8 * 1024
RING_EVENTS = 64
RING_BYTES = 16 * 1024
PHASES = ("startup", "setup", "timed-load", "verification", "restart", "cleanup")
SERVER_EVENTS = frozenset({
    "http-request", "process-refused", "startup-begin", "migrations-complete", "startup-database-verified",
    "startup-service-restored", "startup-genesis-settled", "startup-management-bootstrap-settled", "listening",
    "database-health-changed", "service-poisoned", "clock-stepped", "shutdown-begin", "shutdown-complete",
    "mutation-task-failed", "mutation-task-unsettled", "mutation-deadline-expired"})
NUMERIC_FIELDS = ("ts", "duration_ms", "startup_ms", "shutdown_ms", "step_millis", "tolerance_millis",
                  "clock_step_tolerance_millis")
METHODS = frozenset({"GET", "POST", "PUT", "DELETE", "HEAD", "OPTIONS", "PATCH", "OTHER"})


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def log(message):
    print(message, file=sys.stderr, flush=True)


def valid_request_id(value):
    return value if isinstance(value, str) and REQUEST_ID.fullmatch(value) else None


def problem_diagnostic(data, header_request_id):
    """Classify one non-200 body. Only a registered code and validated request IDs survive;
    detail, title, type URL and every other server string are dropped."""
    diagnostic = {"body_bytes": len(data)}
    request_id = valid_request_id(header_request_id)
    if request_id:
        diagnostic["request_id"] = request_id
    elif header_request_id is not None:
        diagnostic["header_request_id_invalid"] = True
    if len(data) > DIAGNOSTIC_BODY_LIMIT:
        diagnostic["classification"] = "oversize"
        return diagnostic
    try:
        body = json.loads(data)
    except (ValueError, RecursionError):
        diagnostic["classification"] = "non-json"
        return diagnostic
    if not isinstance(body, dict):
        diagnostic["classification"] = "invalid-shape"
        return diagnostic
    diagnostic["classification"] = "problem"
    code = body.get("code")
    if isinstance(code, str) and code in PROBLEM_CODES:
        diagnostic["code"] = code
    else:
        diagnostic["code_unrecognized" if "code" in body else "code_missing"] = True
    body_id = valid_request_id(body.get("request_id"))
    if body_id and not request_id:
        diagnostic["request_id"] = body_id
    elif body_id and body_id != request_id:
        diagnostic["body_request_id"] = body_id
    elif "request_id" in body and not body_id:
        diagnostic["body_request_id_invalid"] = True
    return diagnostic


def peeked_diagnostic(data):
    """Diagnose a refusal from bytes already peeked from a socket; never reads further."""
    head, separator, body = data.partition(b"\r\n\r\n")
    request_id, length = None, None
    for line in head.split(b"\r\n")[1:]:
        name, _, value = line.partition(b":")
        name = name.strip().lower()
        if name == b"x-request-id":
            request_id = value.strip().decode("ascii", "replace")
        elif name == b"content-length" and value.strip().isdigit():
            length = int(value.strip())
    if separator and length is not None and len(body) >= length:
        return problem_diagnostic(body[:length], request_id)
    diagnostic = {"body_incomplete": True}
    if valid_request_id(request_id):
        diagnostic["request_id"] = request_id
    return diagnostic


def sanitize_event(event):
    """Keep only allowlisted structured server-event fields; None for any other event."""
    name = event.get("event")
    if not isinstance(name, str) or name not in SERVER_EVENTS:
        return None
    clean = {"event": name}
    level = event.get("level")
    if isinstance(level, str) and level in ("info", "warn", "error"):
        clean["level"] = level
    for field in NUMERIC_FIELDS:
        value = event.get(field)
        if isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(value):
            clean[field] = value
    status = event.get("status")
    if isinstance(status, int) and not isinstance(status, bool) and 100 <= status <= 599:
        clean["status"] = status
    if isinstance(event.get("healthy"), bool):
        clean["healthy"] = event["healthy"]
    if valid_request_id(event.get("request_id")):
        clean["request_id"] = event["request_id"]
    code = event.get("code")
    if isinstance(code, str) and code in PROBLEM_CODES:
        clean["code"] = code
    method = event.get("method")
    if isinstance(method, str) and method in METHODS:
        clean["method"] = method
    route = event.get("route")
    if isinstance(route, str) and route in ROUTES:
        clean["route"] = route
    return clean


class ServerEvents:
    """Continuously drain serving-process streams into bounded per-phase rings of sanitized
    events. Raw lines, banners and environments are never retained or spooled."""

    def __init__(self):
        self.lock = threading.Lock()
        self.phase = "startup"
        self.sequence = 0
        self.rings = {phase: {"priority": deque(maxlen=RING_EVENTS), "routine": deque(maxlen=RING_EVENTS // 2),
                              "seen": 0} for phase in PHASES}
        self.counters = Counter()
        self.collector_errors = []
        self.threads = []

    def attach(self, child, generation):
        for name, stream in (("stdout", child.stdout), ("stderr", child.stderr)):
            thread = threading.Thread(target=self.collect, args=(stream, name, generation), daemon=True)
            thread.start()
            self.threads.append(thread)

    def collect(self, stream, name, generation):
        try:
            while True:
                line = stream.readline(LINE_LIMIT + 1)
                if not line:
                    return
                if len(line) > LINE_LIMIT:
                    # Discard through the newline in bounded chunks; never accumulate.
                    self.count(name, "overlong")
                    while line and not line.endswith(b"\n"):
                        line = stream.readline(LINE_LIMIT + 1)
                    continue
                self.record(line, name, generation)
        except Exception as error:
            with self.lock:
                self.collector_errors.append({"stream": name, "generation": generation,
                                              "error_class": type(error).__name__})
            # Keep draining so the server can never block on a full pipe.
            try:
                while stream.read(LINE_LIMIT):
                    pass
            except Exception:
                pass

    def count(self, name, kind):
        with self.lock:
            self.counters[f"{name}:{kind}"] += 1

    def record(self, line, name, generation):
        try:
            event = json.loads(line)
        except (ValueError, RecursionError):
            self.count(name, "malformed")
            return
        clean = sanitize_event(event) if isinstance(event, dict) else None
        if clean is None:
            self.count(name, "unknown" if isinstance(event, dict) else "malformed")
            return
        with self.lock:
            self.counters[f"{name}:events"] += 1
            self.sequence += 1
            ring = self.rings[self.phase]
            ring["seen"] += 1
            entry = {"sequence": self.sequence, "stream": name, "generation": generation, **clean}
            routine = clean["event"] == "http-request" and clean.get("status") == 200
            ring["routine" if routine else "priority"].append(entry)

    def join(self, timeout=5):
        for thread in self.threads:
            thread.join(timeout)
            if thread.is_alive():
                with self.lock:
                    self.collector_errors.append({"error_class": "collector-join-timeout"})

    def snapshot(self):
        phases = {}
        with self.lock:
            for phase, ring in self.rings.items():
                priority, routine = list(ring["priority"]), list(ring["routine"])
                # Half of each ring is reserved for failures and lifecycle events.
                routine = routine[len(routine) - min(len(routine), RING_EVENTS - len(priority)):]
                while priority or routine:
                    size = len(json.dumps(priority + routine))
                    if size <= RING_BYTES:
                        break
                    (routine or priority).pop(0)
                events = sorted(priority + routine, key=lambda entry: entry["sequence"])
                phases[phase] = {"events": events, "seen": ring["seen"], "dropped": ring["seen"] - len(events)}
            return {"phases": phases, "counters": dict(sorted(self.counters.items())),
                    "collector_errors": list(self.collector_errors)}


def run(args, *, env=None, input=None, timeout=30, phase=None):
    # Never include command arguments/stdout/stderr in errors: they can contain secrets.
    # Only a static caller phase label and the numeric exit code are reported.
    result = subprocess.run(args, input=input, env=env, capture_output=True,
                            text=True, timeout=timeout)
    label = f"{phase}: " if phase else ""
    require(result.returncode == 0, f"{label}{Path(args[0]).name} failed ({result.returncode}); output suppressed")
    return result.stdout


def cpu_seconds(value):
    days, sep, rest = value.partition("-")
    fields = (rest if sep else days).split(":")
    return (int(days) * 86400 if sep else 0) + sum(float(v) * 60 ** i for i, v in enumerate(reversed(fields)))


def process_sample(pid):
    rss, cpu = run(["ps", "-p", str(pid), "-o", "rss=", "-o", "time="], timeout=2).split()
    return {"rss_kib": int(rss), "cpu_seconds": cpu_seconds(cpu)}


class Monitor:
    def __init__(self, pid):
        self.pid, self.samples, self.errors = pid, [], []
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self.loop, daemon=True)

    def loop(self):
        while not self.stop.is_set():
            try:
                self.samples.append(process_sample(self.pid))
            except Exception as error:
                self.errors.append(type(error).__name__)
            self.stop.wait(.2)

    def __enter__(self):
        self.first = process_sample(self.pid)
        self.thread.start()
        return self

    def __exit__(self, *_):
        self.stop.set()
        self.thread.join(3)
        last = process_sample(self.pid)
        self.result = {"cpu_seconds_delta": last["cpu_seconds"] - self.first["cpu_seconds"],
                       "peak_rss_kib": max(s["rss_kib"] for s in [self.first, last] + self.samples),
                       "samples": self.samples, "sampling_errors": self.errors,
                       "cpu_resolution": "platform ps time resolution"}
        require(not self.errors, "process sampling failed")


class Edge:
    def __init__(self, port, timeout=30):
        self.port, self.timeout = port, timeout

    def connection(self):
        return HTTPConnection("127.0.0.1", self.port, timeout=self.timeout)


class Client(STRESS.Client):
    """Reuse signing, not the stress helper's retrying transport."""
    diagnostic = None

    def request(self, method, path, body=None, headers=None):
        payload = None if body is None else json.dumps(body).encode()
        sent = {"Accept": "application/json"}
        if payload is not None:
            sent["Content-Type"] = "application/json"
        if self.token and path != "/api/v1/token":
            sent["Authorization"] = "Bearer " + self.token
        sent.update(headers or {})
        # The latest non-200 response's bounded, sanitized diagnostic; never a success body.
        self.diagnostic = None
        started = time.perf_counter()
        try:
            self.conn.request(method, path, payload, sent)
            response = self.conn.getresponse()
            data = response.read()
            elapsed = time.perf_counter() - started
        except Exception as error:
            # Close failed connection; never retry the failed request.
            self.conn.close()
            elapsed = time.perf_counter() - started
            self.diagnostic = {"classification": "transport"}
            return "transport:" + type(error).__name__, b"", elapsed
        if response.status != 200:
            self.diagnostic = problem_diagnostic(data, response.getheader("x-request-id"))
        return response.status, data, elapsed

    def exchange_token(self):
        status, data, _ = self.request("POST", "/api/v1/token", {
            "client_id": self.credential["client_id"],
            "client_assertion_type": STRESS.ASSERTION_TYPE, "client_assertion": self.assertion()})
        require(status == 200, f"token exchange status {status}")
        self.token = json.loads(data)["access_token"]


def percentile(values, fraction):
    return sorted(values)[max(0, math.ceil(len(values) * fraction) - 1)] if values else None


def summarize(rows, wall):
    kinds = {}
    for kind in sorted({row["kind"] for row in rows}):
        selected = [row for row in rows if row["kind"] == kind]
        values = [row["seconds"] * 1000 for row in selected]
        kinds[kind] = {"offered": len(selected), "statuses": dict(Counter(str(r["status"]) for r in selected)),
                       **{f"p{p}_ms": percentile(values, p / 100) for p in (50, 95, 99)},
                       "by_outcome": {outcome: {
                           "count": len(subset),
                           **{f"p{p}_ms": percentile(subset, p / 100) for p in (50, 95, 99)}}
                           for outcome, subset in (
                               ("success", [r["seconds"] * 1000 for r in selected if r["status"] == 200]),
                               ("non_success", [r["seconds"] * 1000 for r in selected if r["status"] != 200]))}}
    successful = sum(row["status"] == 200 for row in rows)
    return {"wall_seconds": wall, "offered": len(rows), "successful": successful,
            "goodput_successful_per_second": successful / wall, "per_kind": kinds, "raw": rows}


def load(client, clients, count, scenario, bootstrap, template, arrival_rate=None, read_limit=200):
    require(arrival_rate is None or (math.isfinite(arrival_rate) and arrival_rate > 0),
            "arrival rate must be finite and positive")
    barrier = threading.Barrier(len(clients) + 1, timeout=40)
    path = STRESS.passport_path(bootstrap, bootstrap["demo_subject_handle"], read_limit)

    def worker(index):
        c = clients[index]
        rows, examples, omitted = [], [], 0
        barrier.wait()
        for i in range(index, count, len(clients)):
            if arrival_rate is not None:
                scheduled = start + i / arrival_rate
                time.sleep(max(0, scheduled - time.perf_counter()))
                issued = time.perf_counter()
            write = scenario == "write" or (scenario == "mix" and i % 2 == 1)
            if write:
                key = f"benchmark-write-{i:012d}"
                body = dict(template, receipt=key, contest_path=f"demo://benchmark/{key}")
                status, data, elapsed = c.request("POST", WRITE, body, STRESS.claim_headers(bootstrap, key))
            else:
                status, data, elapsed = c.request("GET", path)
            rows.append({"index": i, "worker": index, "kind": "write" if write else "read",
                         "status": status, "seconds": elapsed, "response_bytes": len(data)})
            if arrival_rate is not None:
                rows[-1].update(scheduled_seconds=i / arrival_rate,
                                start_delay_seconds=max(0, issued - scheduled),
                                scheduled_latency_seconds=time.perf_counter() - scheduled)
            if status != 200:
                if len(examples) < WORKER_DIAGNOSTICS:
                    examples.append({"index": i, "worker": index, "kind": rows[-1]["kind"],
                                     "status": status, **(c.diagnostic or {})})
                else:
                    omitted += 1
        return rows, examples, omitted

    with ThreadPoolExecutor(len(clients)) as pool:
        futures = [pool.submit(worker, i) for i in range(len(clients))]
        start = time.perf_counter()
        barrier.wait()
        results = [future.result() for future in futures]
        rows = [row for worker_rows, _, _ in results for row in worker_rows]
        wall = time.perf_counter() - start
    result = summarize(sorted(rows, key=lambda r: r["index"]), wall)
    if arrival_rate is not None:
        # Include client-side backlog: otherwise a late worker silently lowers the
        # offered rate and conceals queueing (coordinated omission).
        result["paced"] = {"arrival_rate_per_second": arrival_rate,
            "per_kind": {kind: {
                **{f"p{p}_scheduled_ms": percentile(
                    [r["scheduled_latency_seconds"] * 1000 for r in rows if r["kind"] == kind], p / 100)
                   for p in (50, 95, 99)},
                "max_start_delay_ms": max(r["start_delay_seconds"] * 1000 for r in rows if r["kind"] == kind)}
                for kind in sorted({r["kind"] for r in rows})}}
    examples = sorted((example for _, worker_examples, _ in results for example in worker_examples),
                      key=lambda example: example["index"])
    result["diagnostics"] = {
        "non_success_examples": examples[:TRIAL_DIAGNOSTICS],
        "omitted": sum(omitted for _, _, omitted in results) + max(0, len(examples) - TRIAL_DIAGNOSTICS)}
    return result


def verify(client, bootstrap, expected, replay):
    body, headers, original = replay
    status, data, _ = client.request("POST", WRITE, body, headers)
    require(status == 200 and data == original, "identical replay bytes differ")
    status, _, _ = client.request("POST", WRITE, dict(body, known_gaps="divergent"), headers)
    require(status == 409, "divergent replay did not return 409")
    seen, cursors, after = set(), set(), None
    while True:
        status, data, _ = client.request("GET", STRESS.passport_path(bootstrap, bootstrap["demo_subject_handle"], 200, after))
        require(status == 200, "Passport verification failed")
        page = json.loads(data)
        for item in page["signals"]:
            claim = item["claim"]["claim_id"]
            require(claim not in seen, "duplicate paginated claim")
            seen.add(claim)
        after = page.get("next_cursor")
        if not after:
            active = sum(v["active"] for v in page["counts_by_type"].values())
            break
        require(after not in cursors, "repeated pagination cursor")
        cursors.add(after)
    require(len(seen) == active == expected, f"admission count mismatch: {len(seen)}/{active}, expected {expected}")
    return {"admissions": active, "expected": expected, "identical_replay": True, "divergent_replay_409": True}


def work_metrics(client):
    status, data, _ = client.request("GET", "/metrics")
    require(status == 200, "work metrics unavailable")
    result = {}
    for line in data.decode().splitlines():
        if line.startswith("ratahq_work_duration_seconds_"):
            key, value = line.rsplit(" ", 1)
            result[key] = float(value)
    require(bool(result), "work metrics missing")
    return result


# This is intentionally explicit. The benchmark is allowed to select a stable subset of the
# production capability manifest; adding a table to the schema manifest must not silently widen
# benchmark authority or its measured workload.
BENCHMARK_TABLES = (
    "journal",
    "contribution_records",
    "snapshots",
    "manifests",
    "artifacts",
    "rosters",
    "service_snapshots",
    "operations",
    "continuity_rosters",
    "business_history",
    "business_history_high_water",
    "registration_archives",
    "status_challenges",
    "subject_sessions",
    "evidence_records",
    "evidence_transitions",
    "evidence_deliveries",
    "contribution_projection_current",
    "contribution_projection_partitions",
    "contribution_projection_counts",
    "contribution_projection_members",
)


def _benchmark_grants():
    manifest = json.loads(PRIVILEGE_MANIFEST.read_text(encoding="utf-8"))
    table_privileges = {
        entry["name"]: tuple(entry["privileges"])
        for entry in manifest["tables"]
    }
    missing = [name for name in BENCHMARK_TABLES if name not in table_privileges]
    require(not missing, f"benchmark tables missing from privilege manifest: {missing}")
    lines = ["GRANT USAGE ON SCHEMA public TO bench_runtime;"]
    for table in BENCHMARK_TABLES:
        privileges = ", ".join(table_privileges[table])
        lines.append(f"GRANT {privileges} ON {table} TO bench_runtime;")
    lines.extend(
        [
            "GRANT SELECT ON _sqlx_migrations TO bench_runtime;",
            "REVOKE INSERT, UPDATE, DELETE ON _sqlx_migrations FROM bench_runtime;",
        ]
    )
    for function in manifest["functions"]:
        require(
            function["privilege"] == "EXECUTE",
            f"unsupported benchmark function privilege: {function['privilege']}",
        )
        lines.append(
            f"GRANT EXECUTE ON FUNCTION {function['name']}({function['signature']}) "
            "TO bench_runtime;"
        )
    return "\n".join(lines) + "\n"


GRANTS = _benchmark_grants()


@contextmanager
def postgres(stable_statistics=False):
    identity = uuid.uuid4().hex
    name = "ratahq-benchmark-" + identity
    try:
        maintenance = ["-c", "autovacuum=off"] if stable_statistics else []
        run(["docker", "run", "-d", "--name", name, "--label", f"{LABEL}={identity}",
             "--publish", "127.0.0.1::5432", "--tmpfs", "/var/lib/postgresql:rw",
             "-e", f"POSTGRES_PASSWORD={ADMIN_PASSWORD}", IMAGE,
             "-c", "max_pred_locks_per_transaction=256", *maintenance], timeout=300)
        endpoint = run(["docker", "port", name, "5432/tcp"]).strip()
        require(endpoint.startswith("127.0.0.1:") and "\n" not in endpoint, "non-loopback PostgreSQL mapping")
        for _ in range(90):
            try:
                # The image's temporary init server accepts Unix sockets but not TCP.
                # Wait for the final server, or the first SQL command can race its restart.
                run(["docker", "exec", name, "pg_isready", "-h", "127.0.0.1", "-U", "postgres"], timeout=3)
                break
            except RuntimeError:
                time.sleep(.5)
        else:
            raise RuntimeError("PostgreSQL readiness timeout")
        yield name, endpoint
    finally:
        recorded = run(["docker", "inspect", "--format", '{{ index .Config.Labels "' + LABEL + '" }}', name])
        require(recorded.strip() == identity, "refusing foreign container cleanup")
        run(["docker", "rm", "--force", "--volumes", name])


def sql(container, database, statement):
    return run(["docker", "exec", "-i", container, "psql", "-U", "postgres", "-d", database,
                "-X", "-q", "-A", "-t", "-v", "ON_ERROR_STOP=1"], input=statement)


def stop_child(child):
    if child.poll() is None:
        child.terminate()
        try:
            child.wait(timeout=3)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait(timeout=3)


def executor_thread_index():
    """The current pool thread's numeric suffix (fixed grammar), or None."""
    suffix = threading.current_thread().name.rpartition("_")[2]
    return int(suffix) if suffix.isdigit() else None


def slow_case(client, bootstrap, pid, expected_write_slots=None, partial=None, read_limit=200):
    # `partial` receives evidence as it is produced, so a failed check keeps it.
    partial = {} if partial is None else partial
    sockets = []
    start = time.perf_counter()
    deadline = start + 20
    header = (f"POST {WRITE} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {client.token}\r\n"
              f"Expected-Participation-Epoch: {bootstrap['expected_participation_epoch']}\r\n"
              f"Owner-Presentation-Grant-Id: {bootstrap['owner_presentation_grant_id']}\r\n"
              "Idempotency-Key: benchmark-slowbody-000000000001\r\n"
              "Content-Type: application/json\r\nContent-Length: 4096\r\n\r\n").encode()
    rows = []
    try:
        with Monitor(pid) as monitor:
            for index in range(520):
                require(time.perf_counter() < deadline - 2, "slow socket setup exceeded budget")
                sock = socket.create_connection(("127.0.0.1", client.edge.port), timeout=2)
                sockets.append(sock)
                sock.sendall(header.replace(b"benchmark-slowbody-000000000001",
                                            f"benchmark-slowbody-{index:012d}".encode()))
            # Allow the server to classify every header before measuring held slots.
            waiting = set(sockets)
            indexes = {sock: index for index, sock in enumerate(sockets)}
            refused = Counter()
            refusal_examples, refusals_omitted = [], 0
            partial.update(socket_refusals=refused, refusal_diagnostics=refusal_examples)
            settle_deadline = time.perf_counter() + 1
            while time.perf_counter() < settle_deadline:
                readable, _, _ = select.select(list(waiting), [], [], .05)
                for sock in readable:
                    data = sock.recv(4096, socket.MSG_PEEK)
                    require(data.startswith(b"HTTP/1.1 "), "slow-body socket closed or malformed refusal")
                    if b"\r\n" not in data:
                        continue
                    status = int(data.split(b" ", 2)[1])
                    refused[status] += 1
                    if len(refusal_examples) < TRIAL_DIAGNOSTICS:
                        refusal_examples.append({"socket": indexes[sock], "status": status, **peeked_diagnostic(data)})
                    else:
                        refusals_omitted += 1
                        partial["refusal_diagnostics_omitted"] = refusals_omitted
                    require(status in (429, 503), f"unexpected slow-body fixture status {status}")
                    waiting.remove(sock)
                if expected_write_slots is not None and len(waiting) == expected_write_slots:
                    break
            pending = len(waiting)
            require(0 < pending < len(sockets), f"slow-body fixture did not hold and shed requests: {pending}")
            if expected_write_slots is not None:
                require(pending == expected_write_slots, f"held {pending} writes, expected {expected_write_slots}")
            def read_one(i):
                conn = client.edge.connection()
                conn.timeout = max(.5, min(2, deadline - time.perf_counter()))
                c = object.__new__(Client)
                c.conn, c.token = conn, client.token
                try:
                    status, data, elapsed = c.request("GET", STRESS.passport_path(bootstrap, bootstrap["demo_subject_handle"], read_limit))
                    row = {"index": i, "kind": "read", "status": status, "seconds": elapsed,
                           "executor_thread": executor_thread_index(), "response_bytes": len(data)}
                    return (row, c.diagnostic) if status != 200 else (row, None)
                finally:
                    conn.close()
            reads_start = time.perf_counter()
            # Stay inside the current read class while its write class is full.
            with ThreadPoolExecutor(32) as pool:
                outcomes = list(pool.map(read_one, range(64)))
            reads_wall = time.perf_counter() - reads_start
            rows = [row for row, _ in outcomes]
            result = summarize(rows, reads_wall)
            examples = [{"index": row["index"], "executor_thread": row["executor_thread"], "kind": "read",
                         "status": row["status"], **diagnostic}
                        for row, diagnostic in outcomes if diagnostic is not None]
            result["diagnostics"] = {"non_success_examples": examples[:TRIAL_DIAGNOSTICS],
                                     "omitted": max(0, len(examples) - TRIAL_DIAGNOSTICS)}
            partial.update(raw=rows, diagnostics=result["diagnostics"])
            probe = Edge(client.edge.port, .5).connection()
            try:
                probe.request("GET", "/readyz")
                response = probe.getresponse()
                result["readiness"] = response.status
                response.read()
            except Exception as error:
                result["readiness"] = type(error).__name__
            finally:
                probe.close()
        result.update(resources=monitor.result, opened_sockets=len(sockets),
                      pending_sockets_before_reads=pending, socket_refusals=dict(refused),
                      refusal_diagnostics=refusal_examples, refusal_diagnostics_omitted=refusals_omitted)
        partial.update(result)
        require(result["readiness"] == 200, "readiness failed under slow writers")
        require(result["successful"] > 0, "slow writers starved all reads")
        require(all(row["status"] in (200, 503) for row in rows), "unexpected read result under slow writers")
        if expected_write_slots is not None:
            require(result["successful"] == len(rows), "slow writers consumed reserved read capacity")
    finally:
        for sock in sockets:
            sock.close()
    result["case_seconds"] = time.perf_counter() - start
    require(result["case_seconds"] < 25, "slow-body case exceeded 25 seconds")
    return result


def wait_ready(child, port):
    for _ in range(200):
        require(child.poll() is None, "API exited during startup; output suppressed")
        probe = Edge(port, .2).connection()
        try:
            probe.request("GET", "/readyz")
            response = probe.getresponse()
            response.read()
            if response.status == 200:
                return
        except OSError:
            pass
        finally:
            probe.close()
        time.sleep(.1)
    raise RuntimeError("API readiness timeout")


def safe_checkpoint(checkpoint):
    """Persist evidence; an I/O failure is reported separately and never blocks cleanup."""
    try:
        checkpoint()
    except OSError as error:
        log(f"evidence checkpoint failed ({type(error).__name__}); cleanup continues")
        return type(error).__name__
    return None


@contextmanager
def trial_evidence(record, events, checkpoint, stop):
    """Checkpoint a failure's phase and partial evidence BEFORE any cleanup and re-raise it
    unchanged; then stop the serving processes, drain their streams, and checkpoint again."""
    try:
        yield
    except BaseException as error:
        record["failure"] = {"phase": record.get("phase"), "error_class": type(error).__name__}
        safe_checkpoint(checkpoint)
        raise
    finally:
        record["phase"] = events.phase = "cleanup"
        try:
            stop()
        finally:
            events.join()
            record["server_events"] = events.snapshot()
            failure = safe_checkpoint(checkpoint)
            if failure:
                record["evidence_io_failure"] = failure


def spawn(binary, env, events, generation):
    child = subprocess.Popen([binary], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    events.attach(child, generation)
    return child


def trial(binary, after, container, endpoint, directory, bootstrap, port, number, scenario, workers, count, template,
          expected_write_slots=None, record=None, checkpoint=lambda: None, arrival_rate=None,
          stable_statistics=False, seed_claims=64, read_limit=200):
    record = {} if record is None else record
    events = ServerEvents()

    def enter(phase):
        record["phase"] = phase
        if phase in PHASES:
            events.phase = phase

    enter("fixture")
    db = f"trial_{number}"
    sql(container, "postgres", f"CREATE DATABASE {db}; REVOKE TEMPORARY ON DATABASE {db} FROM PUBLIC; GRANT CONNECT ON DATABASE {db} TO bench_runtime;")
    env = {k: v for k, v in os.environ.items() if not k.startswith("RATAHQ_")}
    env["RATAHQ_DATABASE_URL"] = urlunsplit(("postgres", f"postgres:{ADMIN_PASSWORD}@{endpoint}", f"/{db}", "", ""))
    run([after, "--migrate-only"], env=env, timeout=120, phase="migrate")
    sql(container, db, GRANTS)
    env.update(RATAHQ_DATABASE_URL=urlunsplit(("postgres", f"bench_runtime:{RUNTIME_PASSWORD}@{endpoint}", f"/{db}", "", "")),
               RATAHQ_CONFIG_PATH=str(directory / bootstrap["files"]["runtime"]))
    membership = {
        "application": bootstrap["demo_application_id"],
        "tenant": bootstrap["management_tenant_id"],
        "subject": bootstrap["demo_subject"],
        "participation_epoch": "benchmark-participation",
        "account_user": "benchmark-account",
    }
    with tempfile.NamedTemporaryFile(mode="w", suffix=".json", prefix="benchmark-seed-", dir=directory) as seed:
        json.dump({"memberships": [membership]}, seed)
        seed.flush()
        receipt = json.loads(run([after, "seed", "--file", seed.name], env=env, timeout=120, phase="seed"))
    require(isinstance(receipt, dict) and isinstance(receipt.get("memberships"), list),
            "malformed membership provisioning receipt")
    records = receipt["memberships"]
    require(all(isinstance(record, dict) for record in records), "malformed membership receipt row")
    matches = [record for record in records
               if all(record.get(field) == membership[field] for field in ("application", "tenant", "subject"))]
    require(len(matches) == 1, "missing or duplicate membership provisioning receipt")
    handle = matches[0].get("handle")
    require(isinstance(handle, str) and len(handle) == 32
            and all(char in "0123456789abcdef" for char in handle), "malformed provisioned membership handle")
    bootstrap = dict(bootstrap, demo_subject_handle=handle)
    template = dict(template, subject=handle)
    processes, connections = [], []

    def stop():
        for conn in connections:
            conn.close()
        for process in processes:
            stop_child(process)

    try:
        with trial_evidence(record, events, checkpoint, stop):
            enter("startup")
            processes.append(spawn(binary, env, events, "initial"))
            edge = Edge(port)
            wait_ready(processes[-1], port)
            enter("setup")
            def client(credential):
                c = Client(edge, json.loads((directory / bootstrap["files"][credential]).read_text()), bootstrap["token_audience"])
                connections.append(c.conn)
                return c
            manager = client("manager_credential")
            manager.exchange_token()
            status, _, _ = manager.request("POST", "/api/v1/management/applications", {
                "created_at_unix_seconds": int(time.time()), "application_id": bootstrap["demo_application_id"]},
                {"Idempotency-Key": "benchmark-onboard-000000000001"})
            require(status == 200, f"onboarding status {status}")
            demo = client("demo_credential")
            demo.exchange_token()
            replay = None
            for i in range(seed_claims):
                key = f"benchmark-seed--{i:012d}"
                body = dict(template, receipt=key, contest_path=f"demo://benchmark/{key}")
                headers = STRESS.claim_headers(bootstrap, key)
                status, data, _ = demo.request("POST", WRITE, body, headers)
                problem = data.get("type") if isinstance(data, dict) else None
                title = data.get("title") if isinstance(data, dict) else None
                require(status == 200, f"seed status {status} type={problem} title={title}")
                replay = body, headers, data
            if stable_statistics:
                # Fixture administration, outside timing and outside the serving
                # role. Invalidate plans retained from empty bootstrap tables.
                sql(container, db, "ANALYZE;")
            for _ in range(32):
                status, _, _ = demo.request("GET", STRESS.passport_path(bootstrap, bootstrap["demo_subject_handle"], read_limit))
                require(status == 200, f"warmup status {status}")
            before_metrics = work_metrics(demo)
            safe_checkpoint(checkpoint)
            if scenario == "slow-body":
                enter("timed-load")
                record.update(slow_case(demo, bootstrap, processes[-1].pid, expected_write_slots, record, read_limit))
                writes = 0
            else:
                clients = [client("demo_credential") for _ in range(workers)]
                for c in clients:
                    c.token = demo.token
                    c.conn.connect()  # Independent connections prepared outside timing.
                enter("timed-load")
                with Monitor(processes[-1].pid) as monitor:
                    record.update(load(demo, clients, count, scenario, bootstrap, template, arrival_rate, read_limit))
                record["resources"] = monitor.result
                writes = sum(r["kind"] == "write" and r["status"] == 200 for r in record["raw"])
            safe_checkpoint(checkpoint)
            enter("verification")
            record["work_metrics_delta"] = {key: value - before_metrics.get(key, 0)
                                            for key, value in work_metrics(demo).items()}
            record["checks"] = verify(demo, bootstrap, seed_claims + writes, replay)
            record["snapshot_preflight"] = json.loads(sql(container, db,
                (ROOT / "scripts/production-consumer/snapshot-capacity-preflight.sql").read_text()))
            require(record["snapshot_preflight"]["snapshot_rows"] == 1, "expected one service snapshot")
            if any(value for key, value in record["snapshot_preflight"].items() if key.endswith("refusals")):
                # Schema-shape diagnostic only: key names, JSON types, lengths, and the
                # format-version number — never authority bytes, signatures, or identifiers.
                record["wire_shape_debug"] = json.loads(sql(container, db,
                    "WITH w AS (SELECT convert_from(snapshot_bytes,'UTF8')::jsonb AS wire FROM service_snapshots)"
                    "SELECT jsonb_build_object("
                    " 'format_version', (SELECT wire -> 'format_version' FROM w),"
                    " 'shape', (SELECT jsonb_object_agg(key, jsonb_typeof(value)) FROM w, LATERAL jsonb_each(wire)),"
                    " 'probe_types', (SELECT jsonb_object_agg(n, jsonb_typeof(v)) FROM w,"
                    "   LATERAL (VALUES ('identity.snapshot', wire #> '{identity,snapshot}'),"
                    "   ('registry.snapshot', wire #> '{registry,snapshot}'),"
                    "   ('client_authority', wire -> 'client_authority'),"
                    "   ('owner_grants', wire -> 'owner_grants')) p(n,v))"))
                safe_checkpoint(checkpoint)
                raise RuntimeError(f"snapshot failed upgrade preflight: {record['snapshot_preflight']}")
            safe_checkpoint(checkpoint)
            # Admission totals and the exact seeded retry must survive a real process restart.
            # Keep the issued bearer token: obtaining a fresh token would hide lost auth state.
            enter("restart")
            for conn in connections:
                conn.close()
            processes[-1].terminate()
            require(processes[-1].wait(timeout=15) == 0, "API did not stop gracefully")
            started = time.perf_counter()
            processes.append(spawn(binary, env, events, "restart"))
            wait_ready(processes[-1], port)
            record["restart_ready_seconds"] = time.perf_counter() - started
            record["restart_checks"] = verify(demo, bootstrap, seed_claims + writes, replay)
            record["healthy_ok"] = scenario == "slow-body" or record["successful"] == count
            safe_checkpoint(checkpoint)
        return record
    finally:
        sql(container, "postgres", f"DROP DATABASE {db} WITH (FORCE);")


def parser():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--before")
    p.add_argument("--after")
    p.add_argument("--candidate", help="validate one build; mutually exclusive with --before/--after")
    p.add_argument("--write-slots", type=int, default=32, help="expected held writes in candidate slow-body check")
    p.add_argument("--output", type=Path)
    p.add_argument("--requests", type=int, default=1000)
    p.add_argument("--arrival-rate", type=float,
                   help="requests/s scheduled at a fixed rate; report latency from scheduled arrival including backlog")
    p.add_argument("--stable-statistics", action="store_true",
                   help="ANALYZE seeded fixture before warmup; disable autovacuum on disposable benchmark PostgreSQL")
    p.add_argument("--seed-claims", type=int, default=64,
                   help="claims installed before warmup/timing; increase explicitly for a warm-ledger comparison")
    p.add_argument("--read-limit", type=int, default=200,
                   help="Passport page size for timed and warmup reads; seed at least this many to hold page size constant")
    p.add_argument("--repetitions", type=int, default=4)
    p.add_argument("--workers", default="8,32")
    p.add_argument("--cases", help="optional ordered scenario:workers pairs, e.g. write:64,mix:8")
    p.add_argument("--smoke", action="store_true", help="64 requests, one repetition; seeds/warmup/slow sockets unchanged")
    p.add_argument("--build-settings", default="unknown: supply compiler versions and build flags for both binaries")
    p.add_argument("--self-test", action="store_true")
    return p


def self_test():
    require(cpu_seconds("1-02:03:04.5") == 93784.5, "CPU parser")
    require(cpu_seconds("00:01.25") == 1.25, "CPU fraction parser")
    require(percentile([4, 1, 3, 2], .5) == 2, "percentile")
    result = summarize([{"kind": "read", "status": 200, "seconds": .01},
                        {"kind": "read", "status": 503, "seconds": .02}], 2)
    require(result["goodput_successful_per_second"] == .5, "goodput counts refusals")

    # Problem diagnostics keep only a registered code and validated request IDs.
    secret = "synthetic-secret-token-value"
    rid, other = "rqh-0123456789abcdef", "rqh-fedcba9876543210"
    body = json.dumps({"code": "invalid-token", "request_id": other, "detail": secret, "title": secret,
                       "type": "https://example.test/" + secret, "access_token": secret}).encode()
    diagnostic = problem_diagnostic(body, rid)
    require(diagnostic == {"body_bytes": len(body), "request_id": rid, "classification": "problem",
                           "code": "invalid-token", "body_request_id": other}, "problem diagnostic fields")
    hostile = problem_diagnostic(json.dumps({"code": secret, "request_id": secret}).encode(), secret)
    require(secret not in json.dumps(hostile) and hostile.get("code_unrecognized")
            and hostile.get("header_request_id_invalid") and hostile.get("body_request_id_invalid"),
            "unregistered problem strings survived")
    fallback = json.dumps({"request_id": rid}).encode()
    require(problem_diagnostic(fallback, None)
            == {"body_bytes": len(fallback), "classification": "problem", "code_missing": True, "request_id": rid},
            "body request ID fallback")
    oversize = b"{" * (DIAGNOSTIC_BODY_LIMIT + 1)
    require(problem_diagnostic(oversize, None) == {"body_bytes": len(oversize), "classification": "oversize"},
            "oversize body was parsed")
    html = b"<html>" + secret.encode()
    require(problem_diagnostic(html, None) == {"body_bytes": len(html), "classification": "non-json"},
            "non-JSON body")
    require(problem_diagnostic(b"[" * 50000, None)["classification"] == "non-json", "deeply nested body")
    require(problem_diagnostic(b'["x"]', None)["classification"] == "invalid-shape", "non-object body")
    peeked = (b"HTTP/1.1 503 Service Unavailable\r\nX-Request-Id: " + rid.encode()
              + b"\r\nContent-Length: " + str(len(body)).encode() + b"\r\n\r\n" + body)
    require(peeked_diagnostic(peeked).get("code") == "invalid-token", "complete peeked refusal")
    require(peeked_diagnostic(peeked[:-5]) == {"body_incomplete": True, "request_id": rid}, "partial peeked refusal")

    # Server streams: bounded reads, allowlisted fields, and counted suppression.
    class Stream:
        def __init__(self, data):
            self.data, self.largest = io.BytesIO(data), 0

        def readline(self, limit=-1):
            require(0 < limit <= LINE_LIMIT + 1, "unbounded stream read")
            self.largest = max(self.largest, limit)
            return self.data.readline(limit)

        def read(self, size=-1):
            require(0 < size <= LINE_LIMIT, "unbounded stream read")
            return self.data.read(size)

    malicious = {"event": "http-request", "level": "info", "status": 503, "code": "dependency-unavailable",
                 "request_id": rid, "method": "GET", "route": "/api/v1/token", "duration_ms": 3,
                 "reason": secret, "address": secret, "outcome": secret}
    stream = Stream(b"x" * (1 << 20) + b"\n" + json.dumps(malicious).encode() + b"\n"
                    + b"banner " + secret.encode() + b"\n"
                    + json.dumps({"event": "unknown-" + secret}).encode() + b"\n"
                    + json.dumps({"event": "listening", "route": "/api/v1/token?" + secret, "method": secret,
                                  "healthy": "yes", "ts": float("nan"), "level": secret}).encode() + b"\n"
                    + b"y" * (3 * LINE_LIMIT))
    events = ServerEvents()
    events.collect(stream, "stderr", "initial")
    snapshot = events.snapshot()
    require(secret not in json.dumps(snapshot), "server stream content survived sanitization")
    require(snapshot["counters"] == {"stderr:events": 2, "stderr:malformed": 1, "stderr:overlong": 2,
                                     "stderr:unknown": 1}, "stream suppression counts")
    require(snapshot["phases"]["startup"]["events"] == [
        {"sequence": 1, "stream": "stderr", "generation": "initial", "event": "http-request", "level": "info",
         "duration_ms": 3, "status": 503, "request_id": rid, "code": "dependency-unavailable", "method": "GET",
         "route": "/api/v1/token"},
        {"sequence": 2, "stream": "stderr", "generation": "initial", "event": "listening"}], "sanitized events")

    for failures, successes, expected in ((100, 200, 64), (10, 200, 42), (0, 200, 32)):
        ring = ServerEvents()
        ring.phase = "timed-load"
        for index in range(successes):
            ring.record(json.dumps({"event": "http-request", "status": 200, "duration_ms": index}).encode(),
                        "stderr", "initial")
        for index in range(failures):
            ring.record(json.dumps({"event": "http-request", "status": 503, "code": "dependency-unavailable",
                                    "request_id": f"rqh-{index:016x}", "duration_ms": index}).encode(),
                        "stderr", "initial")
        phase = ring.snapshot()["phases"]["timed-load"]
        require(len(phase["events"]) == expected and len(json.dumps(phase["events"])) <= RING_BYTES
                and phase["seen"] == failures + successes
                and phase["dropped"] == failures + successes - expected
                and sum(event["status"] == 503 for event in phase["events"]) == min(failures, RING_EVENTS),
                "ring caps and reserved failure half")

    # A failure after load is checkpointed with its rows/phase before cleanup, then re-raised.
    record, writes, order = {"phase": "pending"}, [], []
    def checkpoint():
        writes.append(json.loads(json.dumps(record)))
    failure = RuntimeError("Passport verification failed")
    try:
        with trial_evidence(record, ServerEvents(), checkpoint, lambda: order.append(len(writes))):
            record.update(phase="verification", raw=[{"index": 0, "status": 503}],
                          diagnostics={"non_success_examples": [{"index": 0, "code": "dependency-unavailable"}],
                                       "omitted": 0})
            raise failure
    except RuntimeError as raised:
        require(raised is failure, "a different failure was raised")
    else:
        require(False, "trial failure was swallowed")
    require(writes[0]["failure"] == {"phase": "verification", "error_class": "RuntimeError"}
            and writes[0]["raw"] and writes[0]["diagnostics"]["non_success_examples"], "partial evidence lost")
    require(order == [1], "cleanup preceded the failure checkpoint")
    require(len(writes) == 2 and writes[1]["phase"] == "cleanup" and "server_events" in writes[1],
            "final drained checkpoint")
    def unwritable():
        raise OSError("synthetic evidence write failure")
    stopped = []
    with trial_evidence({}, ServerEvents(), unwritable, lambda: stopped.append(True)):
        pass
    require(stopped == [True], "an evidence write failure blocked cleanup")

    # Subprocess output and arguments never reach errors.
    try:
        run([sys.executable, "-c", f"import sys; print({secret!r}); print({secret!r}, file=sys.stderr); sys.exit(3)"],
            phase="self-test")
    except RuntimeError as error:
        require(secret not in str(error) and str(error).startswith("self-test: ") and "(3)" in str(error),
                "subprocess failure message")
    else:
        require(False, "failing subprocess was accepted")

    # Load keeps every raw row and bounded, sanitized examples per worker and trial.
    class FakeClient:
        diagnostic = None

        def __init__(self, worker):
            self.worker, self.calls = worker, 0

        def request(self, method, path, body=None, headers=None):
            self.calls += 1
            status = 503 if (self.worker + self.calls) % 3 == 0 else 200
            self.diagnostic = None if status == 200 else problem_diagnostic(
                json.dumps({"code": "dependency-unavailable", "detail": secret}).encode(),
                f"rqh-{self.worker * 1000 + self.calls:016x}")
            return status, b"", .001 * self.calls

    bootstrap = {"owner_presentation_grant_id": "grant", "demo_purpose": "living_record", "demo_recipient": "r",
                 "demo_period_starts_at_unix_seconds": 1, "demo_period_ends_at_unix_seconds": 2,
                 "demo_subject_handle": "0" * 32, "expected_participation_epoch": 1}
    loaded = load(None, [FakeClient(worker) for worker in range(4)], 200, "mix", bootstrap, {"subject": "0" * 32})
    failures = sum(row["status"] != 200 for row in loaded["raw"])
    examples = loaded["diagnostics"]["non_success_examples"]
    require([row["index"] for row in loaded["raw"]] == list(range(200)), "raw rows lost")
    require(failures > 4 * WORKER_DIAGNOSTICS and len(examples) == 4 * WORKER_DIAGNOSTICS
            and len(examples) + loaded["diagnostics"]["omitted"] == failures
            and all(sum(example["worker"] == worker for example in examples) == WORKER_DIAGNOSTICS
                    for worker in range(4)), "per-worker example bounds")
    require(secret not in json.dumps(loaded), "load diagnostics leaked a response string")
    # A deliberately slow connection must retain its scheduled arrivals and
    # report backlog instead of hiding it by reducing the offered rate.
    class BackloggedClient:
        diagnostic = None

        def request(self, *_):
            time.sleep(.01)
            return 200, b"", .01

    paced = load(None, [BackloggedClient(), BackloggedClient()], 8, "mix", bootstrap,
                 {"subject": "0" * 32}, arrival_rate=1000)
    require(paced["successful"] == 8 and len(paced["raw"]) == 8, "paced request lost")
    require([r["scheduled_seconds"] for r in paced["raw"]] == [i / 1000 for i in range(8)],
            "paced schedule changed with backlog")
    require(all(r["start_delay_seconds"] >= 0 and r["scheduled_latency_seconds"] >= .01
                for r in paced["raw"]), "paced latency omitted backlog or response time")
    require(max(r["start_delay_seconds"] for r in paced["raw"]) >= .005,
            "deliberately backlogged worker was not measured")
    require(paced["per_kind"]["read"]["offered"] == paced["per_kind"]["write"]["offered"] == 4,
            "paced mix is not exactly half reads/writes")
    for invalid_rate in (0, -1, float("nan"), float("inf")):
        try:
            load(None, [], 8, "mix", bootstrap, {}, arrival_rate=invalid_rate)
        except RuntimeError:
            pass
        else:
            require(False, "invalid arrival rate accepted")
    log("parse/helper/diagnostic self-tests passed")


def main():
    args = parser().parse_args()
    if args.self_test:
        self_test()
        return 0
    require(args.output is not None, "--output required")
    require(not args.candidate or not (args.before or args.after), "--candidate cannot be combined with --before/--after")
    binaries = {"candidate": args.candidate} if args.candidate else {"before": args.before, "after": args.after}
    after = args.candidate or args.after
    for binary in binaries.values():
        require(binary and Path(binary).is_absolute() and os.access(binary, os.X_OK), "absolute executable binaries required")
    require(0 < args.write_slots < 520, "--write-slots must be between 1 and 519")
    workers = [int(v) for v in args.workers.split(",")]
    if args.smoke:
        args.requests, args.repetitions = 64, 1
    require(args.requests > 0 and args.requests % 2 == 0 and args.repetitions > 0 and workers and min(workers) > 0,
            "positive counts and even requests required for exact 50:50 mix")
    require(args.seed_claims > 0, "at least one seed claim is required for replay verification")
    require(1 <= args.read_limit <= 200, "read limit must be within the API bound 1..200")
    require(max(workers) <= args.requests, "workers must not exceed requests")
    scenarios = [(s, w) for s in ("read", "write", "mix") for w in workers] + [("slow-body", 32)]
    if args.cases:
        scenarios = [(s, int(w)) for s, w in (case.split(":") for case in args.cases.split(","))]
        require(all(s in ("read", "write", "mix", "slow-body") and 0 < w <= args.requests for s, w in scenarios), "invalid case selector")
        require(all(s != "slow-body" or w == 32 for s, w in scenarios), "slow-body uses exactly 32 read workers")
    require(args.arrival_rate is None or (math.isfinite(args.arrival_rate) and args.arrival_rate > 0
            and all(s != "slow-body" for s, _ in scenarios)),
            "--arrival-rate requires a finite positive rate and explicit ordinary --cases")
    log(f"Fixture: shared after-binary offline init; fresh DB, {args.seed_claims} seeds, 32 warmup reads per trial; synthetic loopback only")
    report = {"platform": platform.platform(), "python": sys.version, "build_settings": args.build_settings,
              "harness_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              "binaries": {name: {"path": str(Path(value)), "sha256": hashlib.sha256(Path(value).read_bytes()).hexdigest()}
                           for name, value in binaries.items()},
              "settings": {"requests": args.requests, "workers": workers, "repetitions": args.repetitions,
                           "cases": scenarios, "seeds": args.seed_claims, "warmup_reads": 32, "postgres": IMAGE, "transport": "loopback HTTP, no retries",
                           "latencies": "nearest-rank, all statuses, request through full response body",
                           "goodput": "HTTP 200 / wall seconds including worker completion",
                           "mix": "even index read, odd index write; equal-size write bodies",
                           "slow_body": "520 headers-only POSTs, Content-Length 4096; 64 GETs over 32 workers; <25s",
                           "expected_write_slots": args.write_slots if args.candidate else None,
                           "order": "single candidate" if args.candidate else "AB,BA alternating per scenario/concurrency",
                           "arrival_rate_per_second": args.arrival_rate,
                           "statistics": ("ANALYZE after seeds; autovacuum disabled on disposable server"
                                          if args.stable_statistics else "default autovacuum; no explicit ANALYZE"),
                           "read_limit": args.read_limit,
                           "migration_binary": "candidate" if args.candidate else "after"}, "trials": []}
    require(args.candidate or report["binaries"]["before"]["sha256"] != report["binaries"]["after"]["sha256"],
            "before and after binaries have identical SHA256")
    def checkpoint():
        args.output.write_text(json.dumps(report, indent=2) + "\n")

    try:
        with tempfile.TemporaryDirectory(prefix="ratahq-benchmark-") as temp, postgres(args.stable_statistics) as (container, endpoint):
            report["postgres_image_id"] = run(["docker", "inspect", "--format", "{{.Image}}", container]).strip()
            sql(container, "postgres", f"CREATE ROLE bench_runtime LOGIN PASSWORD '{RUNTIME_PASSWORD}';")
            with socket.socket() as reservation:
                reservation.bind(("127.0.0.1", 0))
                port = reservation.getsockname()[1]
            directory = Path(temp) / "fixture"
            run([after, "init", "--directory", str(directory), "--public-origin", "https://api.ratahq.test",
                 "--listen", f"127.0.0.1:{port}"])
            bootstrap = json.loads((directory / "bootstrap-summary.json").read_text())
            template = STRESS.claim_body(bootstrap, "unused", bootstrap["demo_subject"])
            for scenario, concurrency in scenarios:
                for repetition in range(args.repetitions):
                    variants = ("candidate",) if args.candidate else (("before", "after") if repetition % 2 == 0 else ("after", "before"))
                    for variant in variants:
                        log(f"{scenario} workers={concurrency} repetition={repetition + 1} variant={variant}")
                        # Registered before its fixture exists; `complete` marks a counted repetition.
                        record = {"trial": len(report["trials"]), "variant": variant, "scenario": scenario,
                                  "workers": concurrency, "repetition": repetition + 1,
                                  "phase": "pending", "complete": False}
                        report["trials"].append(record)
                        checkpoint()
                        trial(binaries[variant], after, container, endpoint, directory, bootstrap, port,
                              record["trial"], scenario, concurrency, args.requests, template,
                              args.write_slots if args.candidate else None, record, checkpoint,
                              args.arrival_rate, args.stable_statistics, args.seed_claims, args.read_limit)
                        record["complete"] = True
                        checkpoint()
                        require(record["healthy_ok"], "healthy workload returned non-200 responses")
        report["ok"] = True
    except Exception as error:
        # Harness failures carry trusted fixed messages; anything else is reported by class only.
        report.update(ok=False, error_type=type(error).__name__)
        if isinstance(error, RuntimeError):
            report["error"] = str(error)[:512]
        log(f"Benchmark failed: {report.get('error', report['error_type'])}; sensitive subprocess output suppressed")
    finally:
        args.output.write_text(json.dumps(report, indent=2) + "\n")
    return 0 if report.get("ok") else 1


if __name__ == "__main__":
    def interrupted(signum, _frame):
        raise RuntimeError(f"interrupted by signal {signum}")
    for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, interrupted)
    sys.exit(main())
