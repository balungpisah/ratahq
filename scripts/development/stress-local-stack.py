#!/usr/bin/env python3
"""Sustained authenticated load against a kept local stack, through Caddy, with pinned TLS.

Usage:
  LOCAL_STACK_KEEP=1 scripts/development/local-stack.sh > summary.json
  scripts/development/stress-local-stack.py summary.json [--workers 32] [--write-seconds 60]
      [--read-seconds 30] [--mixed-seconds 30] [--replay 64] [--subjects 1]

Every worker is its own consumer client: it exchanges the demo credential for a bearer token
(EdDSA client assertion, exactly like ratahq-consumer) and then drives the public API on a
persistent TLS connection. The shell BFF is deliberately bypassed: its demo rate limiter is a
feature, not the thing under test. Admissions are spread over `--subjects` subjects (the demo
subject plus generated ones) so per-subject read cost and per-subject sealed terms are both
measurable. While the phases run, a sampler records container memory/CPU and edge readiness
every few seconds. Afterwards the tool checks that concurrency never produced an inconsistent
ledger: identical replays return identical bytes, a divergent replay is refused, the
owner-presented Passport of every subject accounts for exactly the accepted admissions, and
write throughput did not decay as the ledger grew (last third of the write phase at least 60% of
the first third, measured over full 10 s buckets; needs a write phase of 60 s or more).

Output: one JSON report on stdout (phases, latency percentiles, status distribution, resource
peaks, verdicts); human-readable progress on stderr. Exit 1 when any verdict fails.
"""

from __future__ import annotations

import argparse
import base64
import json
import math
import os
import secrets
import socket
import ssl
import statistics
import subprocess
import sys
import threading
import time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPSConnection

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

ASSERTION_TYPE = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer"


def b64url(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def log(message: str) -> None:
    print(message, file=sys.stderr, flush=True)


class Edge:
    """Pinned-TLS HTTPS to the local Caddy edge under the stack's private name."""

    def __init__(self, summary: dict):
        self.domain = summary["domain"]
        self.port = int(summary["edge_port"])
        self.context = ssl.create_default_context(cafile=summary["edge_root_path"])
        real_getaddrinfo = socket.getaddrinfo

        def resolve(host, *args, **kwargs):
            if host == self.domain:
                host = "127.0.0.1"
            return real_getaddrinfo(host, *args, **kwargs)

        socket.getaddrinfo = resolve

    def connection(self) -> HTTPSConnection:
        return HTTPSConnection(self.domain, self.port, context=self.context, timeout=40)


class Client:
    def __init__(self, edge: Edge, credential: dict, audience: str):
        self.edge = edge
        self.credential = credential
        self.audience = audience
        self.key = Ed25519PrivateKey.from_private_bytes(
            base64.urlsafe_b64decode(credential["seed"] + "==")
        )
        self.conn = edge.connection()
        self.token: str | None = None

    def assertion(self) -> str:
        now = int(time.time())
        header = b64url(
            json.dumps(
                {"alg": "EdDSA", "kid": self.credential["key_id"], "typ": "JWT"},
                separators=(",", ":"),
            ).encode()
        )
        claims = b64url(
            json.dumps(
                {
                    "iss": self.credential["client_id"],
                    "sub": self.credential["client_id"],
                    "aud": self.audience,
                    "iat": now,
                    "exp": now + 120,
                    "jti": secrets.token_hex(16),
                },
                separators=(",", ":"),
            ).encode()
        )
        signing_input = f"{header}.{claims}".encode()
        return f"{header}.{claims}.{b64url(self.key.sign(signing_input))}"

    def request(self, method: str, path: str, body=None, headers=None) -> tuple[int, bytes, float]:
        payload = None if body is None else json.dumps(body).encode()
        sent = {"Accept": "application/json"}
        if payload is not None:
            sent["Content-Type"] = "application/json"
        if self.token and path != "/api/v1/token":
            sent["Authorization"] = f"Bearer {self.token}"
        sent.update(headers or {})
        started = time.perf_counter()
        for attempt in (1, 2):
            try:
                self.conn.request(method, path, body=payload, headers=sent)
                response = self.conn.getresponse()
                data = response.read()
                return response.status, data, time.perf_counter() - started
            except (ConnectionError, ssl.SSLError, socket.timeout, OSError):
                self.conn.close()
                self.conn = self.edge.connection()
                if attempt == 2:
                    raise
        raise RuntimeError("unreachable")

    def exchange_token(self) -> float:
        status, data, elapsed = self.request(
            "POST",
            "/api/v1/token",
            {
                "client_id": self.credential["client_id"],
                "client_assertion_type": ASSERTION_TYPE,
                "client_assertion": self.assertion(),
            },
        )
        if status != 200:
            raise RuntimeError(f"token exchange refused: {status} {data[:200]!r}")
        self.token = json.loads(data)["access_token"]
        return elapsed


def idempotency_key() -> str:
    return "stress_" + secrets.token_hex(12)


def claim_body(bootstrap: dict, receipt: str, subject: str) -> dict:
    iso = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    return {
        "intended_use": "living_record",
        "subject": subject,
        "recorded_at": iso,
        "receipt": receipt,
        "context_ref": bootstrap["demo_context_ref"],
        "contest_path": f"demo://subjects/{subject}/cases/{receipt}",
        "sensitivity": "member-visible",
        "period": {"from": iso, "to": iso},
        "signal_type": "community:appreciation/v1",
        "category": "reaction",
        "authority": "human",
        "actor": "subject-demo-morgan",
        "claim": "stress reaction",
        "value": {"sentiment": "positive", "response": "appreciation"},
        "incentive_context": {"mechanisms": ["relatedness"], "description": "stress"},
        "evidence": ["demo://community/decision-notes/42"],
        "entitlement": "member",
        "vantage": "direct",
        "known_gaps": "synthetic",
        "claimed_at": iso,
    }


def claim_headers(bootstrap: dict, key: str) -> dict:
    return {
        "Idempotency-Key": key,
        "Expected-Participation-Epoch": str(bootstrap["expected_participation_epoch"]),
        "Owner-Presentation-Grant-Id": bootstrap["owner_presentation_grant_id"],
    }


def passport_path(bootstrap: dict, subject: str, limit: int = 200, after: str | None = None) -> str:
    query = (
        f"owner_presentation_grant_id={bootstrap['owner_presentation_grant_id']}"
        f"&purpose={bootstrap['demo_purpose']}&recipient={bootstrap['demo_recipient']}"
        f"&period_starts_at_unix_seconds={bootstrap['demo_period_starts_at_unix_seconds']}"
        f"&period_ends_at_unix_seconds={bootstrap['demo_period_ends_at_unix_seconds']}"
        f"&limit={limit}"
    )
    if after:
        query += f"&after_claim_id={after}"
    return f"/api/v1/passport/subjects/{subject}/projection?{query}"


def write_flatness(per_10s: list[dict], seconds: int) -> dict | None:
    """Throughput of the last third of full buckets against the first third; None when the phase
    is too short to say anything (fewer than six full buckets)."""
    full = [bucket["rps"] for bucket in per_10s if bucket["t"] + 10 <= seconds]
    if len(full) < 6:
        return None
    third = len(full) // 3
    first = sum(full[:third]) / third
    last = sum(full[-third:]) / third
    return {"full_buckets": len(full), "first_third_rps": round(first, 1), "last_third_rps": round(last, 1),
            "ratio": round(last / first, 2) if first else 0.0}


def read_performance_verdicts(phase: dict, min_rps: float, max_p95_ms: float) -> dict[str, bool]:
    """Refusals and empty phases cannot satisfy a latency/throughput gate."""
    succeeded = phase["requests"] > 0 and {
        int(status) for status in phase["status"]
    } == {200}
    p95 = phase["latency"].get("p95_ms")
    return {
        "passport_reads_succeeded": succeeded,
        "passport_read_throughput": succeeded and phase["throughput_rps"] >= min_rps,
        "passport_read_latency": succeeded and p95 is not None and p95 <= max_p95_ms,
    }


class Sampler(threading.Thread):
    def __init__(self, project: str, edge: Edge):
        super().__init__(daemon=True)
        self.project = project
        self.edge = edge
        self.samples: list[dict] = []
        self.stop = threading.Event()

    def run(self) -> None:
        probe = self.edge.connection()
        while not self.stop.is_set():
            sample = {"at": time.time()}
            stats = subprocess.run(
                ["docker", "stats", "--no-stream", "--format", "{{.Name}}\t{{.MemUsage}}\t{{.CPUPerc}}"],
                capture_output=True,
                text=True,
            ).stdout
            for line in stats.splitlines():
                name, mem, cpu = line.split("\t")
                if self.project not in name:
                    continue
                service = name.replace(f"{self.project}-", "").rsplit("-", 1)[0]
                used = mem.split("/")[0].strip()
                sample[service] = {"mem_mib": parse_mib(used), "cpu_pct": float(cpu.rstrip("%"))}
            try:
                probe.request("GET", "/readyz")
                response = probe.getresponse()
                response.read()
                sample["readyz"] = response.status
            except Exception:  # noqa: BLE001 - readiness sampling must not stop the sampler
                probe.close()
                probe = self.edge.connection()
                sample["readyz"] = 0
            self.samples.append(sample)
            self.stop.wait(5)


def parse_mib(text: str) -> float:
    units = {"GiB": 1024, "MiB": 1, "KiB": 1 / 1024, "kB": 1 / 1024, "MB": 1, "GB": 1024, "B": 1 / 1024**2}
    for unit, factor in units.items():
        if text.endswith(unit):
            return round(float(text[: -len(unit)]) * factor, 1)
    return float(text)


def percentiles(values: list[float]) -> dict:
    if not values:
        return {}
    ordered = sorted(values)

    def pct(p: float) -> float:
        index = min(len(ordered) - 1, int(round(p / 100 * (len(ordered) - 1))))
        return round(ordered[index] * 1000, 1)

    return {"p50_ms": pct(50), "p95_ms": pct(95), "p99_ms": pct(99), "max_ms": round(ordered[-1] * 1000, 1)}


def run_phase(name: str, seconds: int, clients: list[Client], action) -> tuple[dict, list]:
    log(f"phase {name}: {len(clients)} workers for {seconds}s")
    started = time.time()
    deadline = started + seconds
    lock = threading.Lock()
    latencies: list[float] = []
    statuses: Counter = Counter()
    accepted: list = []
    buckets: dict[int, list[float]] = {index: [] for index in range(seconds // 10)}

    def worker(client: Client) -> None:
        while time.time() < deadline:
            status, data, elapsed = action(client)
            with lock:
                latencies.append(elapsed)
                statuses[status] += 1
                buckets.setdefault(int((time.time() - started) // 10), []).append(elapsed)
                if status == 200:
                    accepted.append(data)

    with ThreadPoolExecutor(len(clients)) as pool:
        list(pool.map(worker, clients))
    wall = time.time() - started
    report = {
        "seconds": round(wall, 1),
        "requests": sum(statuses.values()),
        "throughput_rps": round(sum(statuses.values()) / wall, 1),
        "status": dict(sorted(statuses.items())),
        "latency": percentiles(latencies),
        # Per-10s buckets: a downward trend means per-request cost grows with the ledger.
        "per_10s": [
            {"t": index * 10, "rps": round(len(values) / 10, 1), "p50_ms": percentiles(values).get("p50_ms")}
            for index, values in sorted(buckets.items())
        ],
    }
    log(f"  {report}")
    return report, accepted


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("summary")
    parser.add_argument("--workers", type=int, default=32)
    parser.add_argument("--write-seconds", type=int, default=60)
    parser.add_argument("--read-seconds", type=int, default=30)
    parser.add_argument("--mixed-seconds", type=int, default=30)
    parser.add_argument("--replay", type=int, default=64)
    parser.add_argument("--subjects", type=int, default=1,
                        help="spread admissions over this many subjects (the demo subject plus generated ones)")
    parser.add_argument("--min-read-rps", type=float, default=32.0,
                        help="minimum sustained Passport read rate (default: 32 requests/s)")
    parser.add_argument("--max-read-p95-ms", type=float, default=1000.0,
                        help="maximum Passport read p95 (default: 1000 ms)")
    args = parser.parse_args()
    if args.subjects < 1:
        parser.error("--subjects must be positive")
    for name in ("min_read_rps", "max_read_p95_ms"):
        value = getattr(args, name)
        if not math.isfinite(value) or value <= 0:
            parser.error(f"--{name.replace('_', '-')} must be finite and positive")

    summary = json.load(open(args.summary, encoding="utf-8"))
    bootstrap = summary["bootstrap_summary"]
    credential = json.load(open(summary["demo_credential_path"], encoding="utf-8"))
    edge = Edge(summary)
    audience = bootstrap["token_audience"]

    sampler = Sampler(summary["project_name"], edge)
    sampler.start()
    report: dict = {
        "workers": args.workers, "subjects": args.subjects, "phases": {}, "verdicts": {},
        "read_thresholds": {"min_rps": args.min_read_rps, "max_p95_ms": args.max_read_p95_ms},
    }
    subjects = [bootstrap["demo_subject"]] + [
        f"subject-stress-{index:04d}-{secrets.token_hex(3)}" for index in range(1, args.subjects)
    ]

    # Authentication: every worker exchanges its own token; measured as its own phase.
    clients = [Client(edge, credential, audience) for _ in range(args.workers)]
    with ThreadPoolExecutor(args.workers) as pool:
        token_latencies = list(pool.map(Client.exchange_token, clients))
    report["phases"]["token_exchange"] = {"requests": len(token_latencies), "latency": percentiles(token_latencies)}
    log(f"token exchange: {report['phases']['token_exchange']}")

    accepted_claims: set[str] = set()
    accepted_subjects: set[str] = set()

    def write(client: Client):
        receipt = "receipt-stress-" + secrets.token_hex(8)
        subject = subjects[secrets.randbelow(len(subjects))]
        status, data, elapsed = client.request(
            "POST",
            "/api/v1/contribution/typed-claims",
            claim_body(bootstrap, receipt, subject),
            claim_headers(bootstrap, idempotency_key()),
        )
        if status == 200:
            accepted_claims.add(json.loads(data)["result"]["claim_id"])
            accepted_subjects.add(subject)
        return status, data, elapsed

    def read(client: Client):
        return client.request("GET", passport_path(bootstrap, subjects[secrets.randbelow(len(subjects))]))

    def mixed(client: Client):
        return write(client) if secrets.randbelow(4) == 0 else read(client)

    report["phases"]["write"], _ = run_phase("write", args.write_seconds, clients, write)
    report["phases"]["read"], _ = run_phase("read", args.read_seconds, clients, read)
    report["phases"]["mixed"], _ = run_phase("mixed", args.mixed_seconds, clients, mixed)

    # Idempotent replay under contention: one key, one body, many simultaneous senders.
    key = idempotency_key()
    body = claim_body(bootstrap, "receipt-stress-replay-" + secrets.token_hex(4), subjects[0])
    headers = claim_headers(bootstrap, key)
    replayers = clients[: min(args.replay, len(clients))]

    def replay(client: Client):
        return client.request("POST", "/api/v1/contribution/typed-claims", body, headers)

    with ThreadPoolExecutor(len(replayers)) as pool:
        outcomes = list(pool.map(replay, replayers))
    replay_bodies = {data for status, data, _ in outcomes if status == 200}
    replay_statuses = Counter(status for status, _, _ in outcomes)
    divergent = dict(body, known_gaps="divergent replay")
    conflict_status, conflict_body, _ = clients[0].request(
        "POST", "/api/v1/contribution/typed-claims", divergent, headers
    )
    if replay_statuses.get(200):
        accepted_claims.add(json.loads(next(iter(replay_bodies)))["result"]["claim_id"])
        accepted_subjects.add(subjects[0])
    report["phases"]["replay"] = {
        "senders": len(replayers),
        "status": dict(replay_statuses),
        "distinct_success_bodies": len(replay_bodies),
        "divergent_replay": {"status": conflict_status, "code": json.loads(conflict_body or b"{}").get("code")},
    }
    log(f"replay: {report['phases']['replay']}")

    sampler.stop.set()
    sampler.join(timeout=15)

    # Ledger accounting: page subjects with accepted admissions; untouched subjects may not exist.
    seen: set[str] = set()
    pages = 0
    active_total = 0
    for subject in subjects:
        if subject not in accepted_subjects:
            continue
        after = None
        while True:
            status, data, _ = clients[0].request("GET", passport_path(bootstrap, subject, 200, after))
            if status != 200:
                report["verdicts"]["passport_paging"] = f"HTTP {status} for {subject}"
                break
            page = json.loads(data)
            pages += 1
            for signal in page["signals"]:
                seen.add(signal["claim"]["claim_id"])
            after = page.get("next_cursor")
            if not after:
                active_total += sum(item["active"] for item in page["counts_by_type"].values())
                break
        if "passport_paging" in report["verdicts"]:
            break
    stress_seen = {claim for claim in seen if claim.startswith("receipt-stress-")}

    peaks = {}
    for sample in sampler.samples:
        for service, usage in sample.items():
            if isinstance(usage, dict):
                peak = peaks.setdefault(service, {"mem_mib": 0.0, "cpu_pct": 0.0})
                peak["mem_mib"] = max(peak["mem_mib"], usage["mem_mib"])
                peak["cpu_pct"] = max(peak["cpu_pct"], usage["cpu_pct"])
    readiness = Counter(sample.get("readyz") for sample in sampler.samples)
    restarts = subprocess.run(
        ["docker", "ps", "--filter", f"label=com.docker.compose.project={summary['project_name']}",
         "--format", "{{.Names}}"],
        capture_output=True, text=True,
    ).stdout.split()
    restart_counts = {}
    for name in restarts:
        count = subprocess.run(["docker", "inspect", "--format", "{{.RestartCount}}", name],
                               capture_output=True, text=True).stdout.strip()
        restart_counts[name.replace(f"{summary['project_name']}-", "")] = int(count or 0)

    report["resources"] = {"peaks": peaks, "samples": len(sampler.samples), "readyz": dict(readiness),
                           "restart_counts": restart_counts}
    report["ledger"] = {"accepted_admissions": len(accepted_claims), "passport_pages": pages,
                        "passport_stress_signals": len(stress_seen), "passport_active_total": active_total}

    verdicts = report["verdicts"]
    verdicts.update(read_performance_verdicts(
        report["phases"]["read"], args.min_read_rps, args.max_read_p95_ms,
    ))
    verdicts["no_server_errors"] = all(
        not any(500 <= int(code) <= 599 for code in phase.get("status", {}))
        for phase in report["phases"].values() if isinstance(phase, dict)
    )
    verdicts["replay_one_effect"] = (
        replay_statuses.get(200, 0) == len(replayers) and len(replay_bodies) == 1
        and conflict_status == 409
    )
    # Subset, not equality: a kept stack may already hold signals from an earlier run.
    verdicts["passport_accounts_for_every_admission"] = accepted_claims <= stress_seen
    verdicts["readiness_held"] = set(readiness) == {200}
    verdicts["no_restarts"] = all(count == 0 for count in restart_counts.values())
    api_peak = peaks.get("ratahq", {}).get("mem_mib", 0.0)
    verdicts["api_within_ceiling"] = api_peak < 1024 * 0.5
    verdicts.setdefault("passport_paging", "ok")
    flatness = write_flatness(report["phases"]["write"]["per_10s"], args.write_seconds)
    if flatness is None:
        log("write flatness not measured: fewer than six full 10 s buckets")
    else:
        report["phases"]["write"]["flatness"] = flatness
        verdicts["write_throughput_flat"] = flatness["ratio"] >= 0.6

    print(json.dumps(report, indent=2))
    failed = [name for name, value in verdicts.items() if value is not True and value != "ok"]
    log(f"verdicts failed: {failed}" if failed else "all verdicts passed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
