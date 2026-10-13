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
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import math
import os
from pathlib import Path
import platform
import signal
import select
import socket
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from collections import Counter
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


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def log(message):
    print(message, file=sys.stderr, flush=True)


def run(args, *, env=None, input=None, timeout=30):
    # Never include command arguments/stdout/stderr in errors: they can contain secrets.
    result = subprocess.run(args, input=input, env=env, capture_output=True,
                            text=True, timeout=timeout)
    require(result.returncode == 0, f"{Path(args[0]).name} failed ({result.returncode}); output suppressed")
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
    def request(self, method, path, body=None, headers=None):
        payload = None if body is None else json.dumps(body).encode()
        sent = {"Accept": "application/json"}
        if payload is not None:
            sent["Content-Type"] = "application/json"
        if self.token and path != "/api/v1/token":
            sent["Authorization"] = "Bearer " + self.token
        sent.update(headers or {})
        started = time.perf_counter()
        try:
            self.conn.request(method, path, payload, sent)
            response = self.conn.getresponse()
            data = response.read()
            return response.status, data, time.perf_counter() - started
        except Exception as error:
            # Close failed connection; never retry the failed request.
            self.conn.close()
            return "transport:" + type(error).__name__, b"", time.perf_counter() - started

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


def load(client, clients, count, scenario, bootstrap, template):
    barrier = threading.Barrier(len(clients) + 1, timeout=40)
    path = STRESS.passport_path(bootstrap, bootstrap["demo_subject"])

    def worker(index):
        c = clients[index]
        rows = []
        barrier.wait()
        for i in range(index, count, len(clients)):
            write = scenario == "write" or (scenario == "mix" and i % 2 == 1)
            if write:
                key = f"benchmark-write-{i:012d}"
                body = dict(template, receipt=key, contest_path=f"demo://benchmark/{key}")
                status, _, elapsed = c.request("POST", WRITE, body, STRESS.claim_headers(bootstrap, key))
            else:
                status, _, elapsed = c.request("GET", path)
            rows.append({"index": i, "worker": index, "kind": "write" if write else "read",
                         "status": status, "seconds": elapsed})
        return rows

    with ThreadPoolExecutor(len(clients)) as pool:
        futures = [pool.submit(worker, i) for i in range(len(clients))]
        start = time.perf_counter()
        barrier.wait()
        rows = [row for future in futures for row in future.result()]
        wall = time.perf_counter() - start
    return summarize(sorted(rows, key=lambda r: r["index"]), wall)


def verify(client, bootstrap, expected, replay):
    body, headers, original = replay
    status, data, _ = client.request("POST", WRITE, body, headers)
    require(status == 200 and data == original, "identical replay bytes differ")
    status, _, _ = client.request("POST", WRITE, dict(body, known_gaps="divergent"), headers)
    require(status == 409, "divergent replay did not return 409")
    seen, cursors, after = set(), set(), None
    while True:
        status, data, _ = client.request("GET", STRESS.passport_path(bootstrap, bootstrap["demo_subject"], 200, after))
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


GRANTS = """
GRANT USAGE ON SCHEMA public TO bench_runtime;
GRANT SELECT, INSERT ON journal, contribution_records, snapshots, manifests, artifacts TO bench_runtime;
GRANT SELECT, INSERT, DELETE ON rosters TO bench_runtime;
GRANT SELECT, INSERT, UPDATE, DELETE ON service_snapshots, operations, continuity_rosters TO bench_runtime;
GRANT SELECT, INSERT, DELETE ON business_history TO bench_runtime;
GRANT SELECT, INSERT, UPDATE ON business_history_high_water TO bench_runtime;
GRANT SELECT, INSERT, UPDATE, DELETE ON registration_archives TO bench_runtime;
GRANT SELECT, INSERT, DELETE ON status_challenges TO bench_runtime;
GRANT SELECT, INSERT, UPDATE ON evidence_records TO bench_runtime;
GRANT SELECT, INSERT ON evidence_transitions, evidence_deliveries TO bench_runtime;
GRANT SELECT ON _sqlx_migrations TO bench_runtime;
REVOKE INSERT, UPDATE, DELETE ON _sqlx_migrations FROM bench_runtime;
GRANT SELECT, INSERT, UPDATE ON contribution_projection_current TO bench_runtime;
GRANT SELECT, INSERT ON contribution_projection_partitions TO bench_runtime;
GRANT SELECT, INSERT, UPDATE, DELETE ON contribution_projection_counts TO bench_runtime;
GRANT SELECT, INSERT, DELETE ON contribution_projection_members TO bench_runtime;
GRANT EXECUTE ON FUNCTION contribution_partition_id(TEXT,TEXT,TEXT,TEXT,TEXT), contribution_projection_apply(TEXT,BIGINT,BIGINT) TO bench_runtime;
"""


@contextmanager
def postgres():
    identity = uuid.uuid4().hex
    name = "ratahq-benchmark-" + identity
    try:
        run(["docker", "run", "-d", "--name", name, "--label", f"{LABEL}={identity}",
             "--publish", "127.0.0.1::5432", "--tmpfs", "/var/lib/postgresql:rw",
             "-e", f"POSTGRES_PASSWORD={ADMIN_PASSWORD}", IMAGE,
             "-c", "max_pred_locks_per_transaction=256"], timeout=300)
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


def slow_case(client, bootstrap, pid, expected_write_slots=None):
    sockets = []
    start = time.perf_counter()
    deadline = start + 8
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
                sock = socket.create_connection(("127.0.0.1", client.edge.port), timeout=.2)
                sockets.append(sock)
                sock.sendall(header.replace(b"benchmark-slowbody-000000000001",
                                            f"benchmark-slowbody-{index:012d}".encode()))
            # Allow the server to classify every header before measuring held slots.
            waiting = set(sockets)
            refused = Counter()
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
                conn.timeout = max(.01, min(1, deadline - time.perf_counter()))
                c = object.__new__(Client)
                c.conn, c.token = conn, client.token
                try:
                    status, _, elapsed = c.request("GET", STRESS.passport_path(bootstrap, bootstrap["demo_subject"]))
                    return {"index": i, "kind": "read", "status": status, "seconds": elapsed}
                finally:
                    conn.close()
            reads_start = time.perf_counter()
            # Stay inside the current read class while its write class is full.
            with ThreadPoolExecutor(32) as pool:
                rows = list(pool.map(read_one, range(64)))
            result = summarize(rows, time.perf_counter() - reads_start)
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
                      pending_sockets_before_reads=pending, socket_refusals=dict(refused))
        require(result["readiness"] == 200, "readiness failed under slow writers")
        require(result["successful"] > 0, "slow writers starved all reads")
        require(all(row["status"] in (200, 503) for row in rows), "unexpected read result under slow writers")
        if expected_write_slots is not None:
            require(result["successful"] == len(rows), "slow writers consumed reserved read capacity")
    finally:
        for sock in sockets:
            sock.close()
    result["case_seconds"] = time.perf_counter() - start
    require(result["case_seconds"] < 10, "slow-body case exceeded 10 seconds")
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


def trial(binary, after, container, endpoint, directory, bootstrap, port, number, scenario, workers, count, template,
          expected_write_slots=None):
    db = f"trial_{number}"
    sql(container, "postgres", f"CREATE DATABASE {db}; REVOKE TEMPORARY ON DATABASE {db} FROM PUBLIC; GRANT CONNECT ON DATABASE {db} TO bench_runtime;")
    env = {k: v for k, v in os.environ.items() if not k.startswith("RATAHQ_")}
    env["RATAHQ_DATABASE_URL"] = urlunsplit(("postgres", f"postgres:{ADMIN_PASSWORD}@{endpoint}", f"/{db}", "", ""))
    run([after, "--migrate-only"], env=env, timeout=120)
    sql(container, db, GRANTS)
    env.update(RATAHQ_DATABASE_URL=urlunsplit(("postgres", f"bench_runtime:{RUNTIME_PASSWORD}@{endpoint}", f"/{db}", "", "")),
               RATAHQ_CONFIG_PATH=str(directory / bootstrap["files"]["runtime"]))
    child = subprocess.Popen([binary], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    connections = []
    try:
        edge = Edge(port)
        wait_ready(child, port)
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
        for i in range(64):
            key = f"benchmark-seed--{i:012d}"
            body = dict(template, receipt=key, contest_path=f"demo://benchmark/{key}")
            headers = STRESS.claim_headers(bootstrap, key)
            status, data, _ = demo.request("POST", WRITE, body, headers)
            require(status == 200, f"seed status {status}")
            replay = body, headers, data
        for _ in range(32):
            status, _, _ = demo.request("GET", STRESS.passport_path(bootstrap, bootstrap["demo_subject"]))
            require(status == 200, f"warmup status {status}")
        before_metrics = work_metrics(demo)
        if scenario == "slow-body":
            result = slow_case(demo, bootstrap, child.pid, expected_write_slots)
            writes = 0
        else:
            clients = [client("demo_credential") for _ in range(workers)]
            for c in clients:
                c.token = demo.token
                c.conn.connect()  # Independent connections prepared outside timing.
            with Monitor(child.pid) as monitor:
                result = load(demo, clients, count, scenario, bootstrap, template)
            result["resources"] = monitor.result
            writes = sum(r["kind"] == "write" and r["status"] == 200 for r in result["raw"])
        result["work_metrics_delta"] = {key: value - before_metrics.get(key, 0)
                                        for key, value in work_metrics(demo).items()}
        result["checks"] = verify(demo, bootstrap, 64 + writes, replay)
        result["snapshot_preflight"] = json.loads(sql(container, db,
            (ROOT / "scripts/production-consumer/snapshot-capacity-preflight.sql").read_text()))
        require(result["snapshot_preflight"]["snapshot_rows"] == 1, "expected one service snapshot")
        require(not any(value for key, value in result["snapshot_preflight"].items() if key.endswith("refusals")),
                "snapshot failed upgrade preflight")
        # Admission totals and the exact seeded retry must survive a real process restart.
        # Keep the issued bearer token: obtaining a fresh token would hide lost auth state.
        for conn in connections:
            conn.close()
        child.terminate()
        require(child.wait(timeout=15) == 0, "API did not stop gracefully")
        started = time.perf_counter()
        child = subprocess.Popen([binary], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        wait_ready(child, port)
        result["restart_ready_seconds"] = time.perf_counter() - started
        result["restart_checks"] = verify(demo, bootstrap, 64 + writes, replay)
        result["healthy_ok"] = scenario == "slow-body" or result["successful"] == count
        return result
    finally:
        for conn in connections:
            conn.close()
        stop_child(child)
        sql(container, "postgres", f"DROP DATABASE {db} WITH (FORCE);")


def parser():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--before")
    p.add_argument("--after")
    p.add_argument("--candidate", help="validate one build; mutually exclusive with --before/--after")
    p.add_argument("--write-slots", type=int, default=32, help="expected held writes in candidate slow-body check")
    p.add_argument("--output", type=Path)
    p.add_argument("--requests", type=int, default=1000)
    p.add_argument("--repetitions", type=int, default=4)
    p.add_argument("--workers", default="8,32")
    p.add_argument("--cases", help="optional ordered scenario:workers pairs, e.g. write:64,mix:8")
    p.add_argument("--smoke", action="store_true", help="64 requests, one repetition; seeds/warmup/slow sockets unchanged")
    p.add_argument("--build-settings", default="unknown: supply compiler versions and build flags for both binaries")
    p.add_argument("--self-test", action="store_true")
    return p


def main():
    args = parser().parse_args()
    if args.self_test:
        require(cpu_seconds("1-02:03:04.5") == 93784.5, "CPU parser")
        require(cpu_seconds("00:01.25") == 1.25, "CPU fraction parser")
        require(percentile([4, 1, 3, 2], .5) == 2, "percentile")
        result = summarize([{"kind": "read", "status": 200, "seconds": .01},
                            {"kind": "read", "status": 503, "seconds": .02}], 2)
        require(result["goodput_successful_per_second"] == .5, "goodput counts refusals")
        require(parser().parse_args([]).requests == 1000, "CLI defaults")
        log("parse/helper self-tests passed")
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
    require(max(workers) <= args.requests, "workers must not exceed requests")
    scenarios = [(s, w) for s in ("read", "write", "mix") for w in workers] + [("slow-body", 32)]
    if args.cases:
        scenarios = [(s, int(w)) for s, w in (case.split(":") for case in args.cases.split(","))]
        require(all(s in ("read", "write", "mix", "slow-body") and 0 < w <= args.requests for s, w in scenarios), "invalid case selector")
        require(all(s != "slow-body" or w == 32 for s, w in scenarios), "slow-body uses exactly 32 read workers")
    log("Fixture: shared after-binary offline init; fresh DB, 64 seeds, 32 warmup reads per trial; synthetic loopback only")
    report = {"platform": platform.platform(), "python": sys.version, "build_settings": args.build_settings,
              "harness_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              "binaries": {name: {"path": str(Path(value)), "sha256": hashlib.sha256(Path(value).read_bytes()).hexdigest()}
                           for name, value in binaries.items()},
              "settings": {"requests": args.requests, "workers": workers, "repetitions": args.repetitions,
                           "cases": scenarios, "seeds": 64, "warmup_reads": 32, "postgres": IMAGE, "transport": "loopback HTTP, no retries",
                           "latencies": "nearest-rank, all statuses, request through full response body",
                           "goodput": "HTTP 200 / wall seconds including worker completion",
                           "mix": "even index read, odd index write; equal-size write bodies",
                           "slow_body": "520 headers-only POSTs, Content-Length 4096; 64 GETs over 32 workers; <10s",
                           "expected_write_slots": args.write_slots if args.candidate else None,
                           "order": "single candidate" if args.candidate else "AB,BA alternating per scenario/concurrency",
                           "migration_binary": "candidate" if args.candidate else "after"}, "trials": []}
    require(args.candidate or report["binaries"]["before"]["sha256"] != report["binaries"]["after"]["sha256"],
            "before and after binaries have identical SHA256")
    try:
        with tempfile.TemporaryDirectory(prefix="ratahq-benchmark-") as temp, postgres() as (container, endpoint):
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
                        result = trial(binaries[variant], after, container, endpoint, directory, bootstrap, port,
                                       len(report["trials"]), scenario, concurrency, args.requests, template,
                                       args.write_slots if args.candidate else None)
                        result.update(variant=variant, scenario=scenario, workers=concurrency, repetition=repetition + 1)
                        report["trials"].append(result)
                        args.output.write_text(json.dumps(report, indent=2) + "\n")
                        require(result["healthy_ok"], "healthy workload returned non-200 responses")
        report["ok"] = True
    except Exception as error:
        report.update(ok=False, error_type=type(error).__name__,
                      error=str(error) if isinstance(error, RuntimeError) else "details suppressed")
        log(f"Benchmark failed: {report['error']}; sensitive subprocess output suppressed")
    finally:
        args.output.write_text(json.dumps(report, indent=2) + "\n")
    return 0 if report.get("ok") else 1


if __name__ == "__main__":
    def interrupted(signum, _frame):
        raise RuntimeError(f"interrupted by signal {signum}")
    for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, interrupted)
    sys.exit(main())
