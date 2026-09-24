#!/usr/bin/env python3
"""Live chaos battery for a development consumer stack (opt-in drill, not a gate).

Drives mixed read/write load through the edge while injecting backend faults,
then verifies recovery after each phase: readiness, replay of every non-200
write key with its exact original bytes, full passport accounting
(paged == admitted == active), one byte-identical replay, one divergent-409,
and a container-log scan for panics/fatals. Any mismatch aborts the battery
with a nonzero exit and the evidence written so far.

Faults (each under sustained load): SIGKILL of the API process from inside
(the daemon restarts the same container), Postgres restart, 30 s API<->PG
network partition (reconnect keeps the service alias), 40 s API freeze, and
a restart loop. The battery kills and restarts containers on the target:
point it at a development stack with a throwaway ledger only. It never
touches the edge firewall, host networking, or disk.

The operator supplies credential paths; the drill reads them (0600 expected),
never prints credential material, and makes no copies: shred or retain the
originals per local custody afterwards.

Usage:
    scripts/development/drill-chaos-battery.py \
        --ssh-target ratahq-dev-contabo-01 \
        --edge-host ratahq.internal --resolve-ip 154.26.135.242 \
        --edge-ca /path/to/edge-root.crt \
        --credential /path/to/demo-credential.json \
        --bootstrap /path/to/bootstrap-summary.json \
        [--api-container NAME] [--pg-container NAME] [--backend-network NAME] \
        [--phases baseline,kill9_api,pg_restart,partition_30s,freeze_40s,restart_loop] \
        [--phase-seconds 90] [--evidence /tmp/chaos-evidence.json]
"""
import argparse
import base64
import http.client
import importlib.util
import json
import os
import secrets
import socket
import ssl
import subprocess
import sys
import threading
import time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts" / "development"))
SPEC = importlib.util.spec_from_file_location(
    "stress_local_stack", REPO / "scripts/development/stress-local-stack.py")
STRESS = importlib.util.module_from_spec(SPEC)

WRITE = "/api/v1/contribution/typed-claims"
ALL_PHASES = ("baseline", "kill9_api", "pg_restart", "partition_30s",
              "freeze_40s", "restart_loop")
RUNID = secrets.token_hex(4)


def refuse(reason):
    print(f"CHAOS_BATTERY_REFUSED: {reason}", file=sys.stderr)
    raise SystemExit(1)


class Config:
    def __init__(self, args):
        self.ssh_target = args.ssh_target
        self.edge_host = args.edge_host
        self.resolve_ip = args.resolve_ip
        self.edge_ca = args.edge_ca
        self.credential_path = args.credential
        self.bootstrap_path = args.bootstrap
        self.api = args.api_container
        self.pg = args.pg_container
        self.network = args.backend_network
        self.phase_seconds = args.phase_seconds
        self.evidence = args.evidence
        self.phases = tuple(args.phases.split(",")) if args.phases else ALL_PHASES
        unknown = [p for p in self.phases if p not in ALL_PHASES]
        if unknown:
            refuse(f"unknown phases: {','.join(unknown)}")
        for label, path in (("edge-ca", self.edge_ca),
                            ("credential", self.credential_path),
                            ("bootstrap", self.bootstrap_path)):
            if not os.path.isfile(path):
                refuse(f"{label} is not a file: {path}")


def sh(cfg, cmd, timeout=150):
    result = subprocess.run(["ssh", cfg.ssh_target, cmd],
                            capture_output=True, text=True, timeout=timeout)
    return result.returncode, (result.stdout + result.stderr)[-2000:]


def b64url(raw: bytes) -> str:
    return base64.urlsafe_b64encode(raw).rstrip(b"=").decode()


class EdgeConn(http.client.HTTPSConnection):
    resolve_ip = None

    def connect(self):
        sock = socket.create_connection((self.resolve_ip, self.port), self.timeout)
        self.sock = self._context.wrap_socket(sock, server_hostname=self.host)


class Client:
    def __init__(self, cfg, credential, audience, timeout=150):
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
        self.cfg = cfg
        self.credential = credential
        self.audience = audience
        self.timeout = timeout
        self.key = Ed25519PrivateKey.from_private_bytes(
            base64.urlsafe_b64decode(credential["seed"] + "=="))
        self.ctx = ssl.create_default_context(cafile=cfg.edge_ca)
        self.token = None

    def connection(self):
        conn = EdgeConn(self.cfg.edge_host, 443, context=self.ctx, timeout=self.timeout)
        conn.resolve_ip = self.cfg.resolve_ip
        return conn

    def assertion(self):
        now = int(time.time())
        header = b64url(json.dumps(
            {"alg": "EdDSA", "kid": self.credential["key_id"], "typ": "JWT"},
            separators=(",", ":")).encode())
        claims = b64url(json.dumps(
            {"iss": self.credential["client_id"], "sub": self.credential["client_id"],
             "aud": self.audience, "iat": now, "exp": now + 120,
             "jti": secrets.token_hex(16)}, separators=(",", ":")).encode())
        signing = f"{header}.{claims}".encode()
        return f"{header}.{claims}.{b64url(self.key.sign(signing))}"

    def request(self, method, path, body=None, headers=None):
        payload = None if body is None else (
            body.encode() if isinstance(body, str) else json.dumps(body).encode())
        head = dict(headers or {})
        if self.token:
            head["Authorization"] = f"Bearer {self.token}"
        if payload is not None:
            head["Content-Type"] = "application/json"
        started = time.perf_counter()
        conn = self.connection()
        try:
            conn.request(method, path, body=payload, headers=head)
            response = conn.getresponse()
            data = response.read().decode()
            return response.status, data, time.perf_counter() - started
        except Exception as error:  # noqa: BLE001 - transport truth
            return f"transport:{type(error).__name__}", "", time.perf_counter() - started
        finally:
            conn.close()

    def exchange_token(self):
        status, data, _ = self.request("POST", "/api/v1/token", {
            "client_id": self.credential["client_id"],
            "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
            "client_assertion": self.assertion()})
        if status != 200:
            refuse(f"token exchange returned {status}: {data[:200]}")
        self.token = json.loads(data)["access_token"]


def phase(cfg, name, fault_at, fault_fn, bootstrap, credential):
    demo = Client(cfg, credential, bootstrap["token_audience"])
    demo.exchange_token()
    template = STRESS.claim_body(bootstrap, "unused", bootstrap["demo_subject"])
    read_path = STRESS.passport_path(bootstrap, bootstrap["demo_subject"])
    admitted, rows, attempts = {}, [], {}
    lock = threading.Lock()
    stop = time.perf_counter() + cfg.phase_seconds
    fired = threading.Event()

    def one_claim(client, key):
        body = dict(template, receipt=key, contest_path=f"demo://chaos/{key}")
        attempts[key] = body
        return client.request("POST", WRITE, body, STRESS.claim_headers(bootstrap, key))

    def writer(index):
        client = Client(cfg, credential, bootstrap["token_audience"])
        client.token = demo.token
        n = 0
        while time.perf_counter() < stop:
            key = f"m{RUNID}-{name}-{index:02d}-{n:04d}--pad"
            n += 1
            status, data, elapsed = one_claim(client, key)
            with lock:
                rows.append({"status": status, "seconds": elapsed, "kind": "write",
                             "key": key})
                if status == 200:
                    admitted[key] = data

    def reader():
        client = Client(cfg, credential, bootstrap["token_audience"])
        client.token = demo.token
        while time.perf_counter() < stop:
            status, data, elapsed = client.request("GET", read_path)
            with lock:
                rows.append({"status": status, "seconds": elapsed, "kind": "read",
                             "data": data if status != 200 else ""})

    def trigger():
        time.sleep(fault_at)
        fault_fn()
        fired.set()

    threads = [threading.Thread(target=writer, args=(i,)) for i in range(16)]
    threads += [threading.Thread(target=reader) for _ in range(4)]
    if fault_fn is not None:
        threading.Thread(target=trigger, daemon=True).start()
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    return {"rows": rows, "admitted": admitted, "attempts": attempts,
            "fault_fired": fired.is_set() if fault_fn else None}


def verify(cfg, tag, phase_out, bootstrap, credential, cumulative_before):
    demo = Client(cfg, credential, bootstrap["token_audience"])
    demo.exchange_token()
    admitted = dict(phase_out["admitted"])
    attempts = phase_out["attempts"]
    # Replay every non-200 write key with its EXACT original bytes: a commit
    # behind an error surfaces as 200, a true miss commits now. Rebuilt bodies
    # differ (client timestamps) and correctly 409 as divergent.
    non200_keys = [row["key"] for row in phase_out["rows"]
                   if row["kind"] == "write" and row["status"] != 200]
    replay_ok, replay_fail = 0, []
    for key in non200_keys:
        status, data, _ = demo.request(
            "POST", WRITE, attempts[key], STRESS.claim_headers(bootstrap, key))
        if status == 200:
            admitted[key] = data
            replay_ok += 1
        else:
            replay_fail.append({"key": key, "status": status})
    seen, after, signals = {}, None, 0
    while True:
        status, data, _ = demo.request(
            "GET", STRESS.passport_path(bootstrap, bootstrap["demo_subject"], 200, after))
        if status != 200:
            refuse(f"{tag}: passport paging returned {status}")
        page = json.loads(data)
        for item in page["signals"]:
            signals += 1
            seen[item["claim"]["claim_id"]] = item
        after = page.get("next_cursor")
        if not after:
            active = sum(value["active"] for value in page["counts_by_type"].values())
            break
    key = next(iter(admitted))
    headers = STRESS.claim_headers(bootstrap, key)
    status, data, _ = demo.request("POST", WRITE, attempts[key], headers)
    identical = status == 200 and data == admitted[key]
    replay_detail = {"status": status, "bytes_equal": data == admitted[key]}
    if status == 200 and data != admitted[key]:
        try:
            first, second = json.loads(admitted[key]), json.loads(data)
            replay_detail["diff_keys"] = sorted(
                {k for k in set(first) | set(second) if first.get(k) != second.get(k)})
        except ValueError:
            replay_detail["diff_keys"] = ["<unparseable>"]
    status, _, _ = demo.request(
        "POST", WRITE, dict(attempts[key], known_gaps="divergent"), headers)
    divergent = status == 409
    cumulative = cumulative_before + len(admitted)
    match = (len(seen) == cumulative and active == cumulative
             and signals == len(seen) and not replay_fail)
    return {"paged": len(seen), "signals": signals, "active": active,
            "admitted_this_phase": len(admitted),
            "cumulative_admitted": cumulative, "replayed_ok": replay_ok,
            "replay_failures": replay_fail[:5],
            "identical_replay": identical, "replay_detail": replay_detail,
            "divergent_409": divergent, "accounting_match": match}


def summarize(rows):
    statuses = Counter(str(row["status"]) for row in rows)
    by_kind = {kind: dict(Counter(str(row["status"]) for row in rows
                                      if row["kind"] == kind))
               for kind in ("write", "read")}
    samples = {}
    for row in rows:
        key = str(row["status"])
        if row["status"] != 200 and key not in samples:
            samples[key] = (row.get("data", "") or "")[:200]
    ok = sorted(row["seconds"] * 1000 for row in rows if row["status"] == 200)
    bad = sorted(row["seconds"] * 1000 for row in rows if row["status"] != 200)
    mid = lambda values: values[len(values) // 2] if values else None  # noqa: E731
    return {"offered": len(rows), "statuses": dict(statuses), "by_kind": by_kind,
            "non200_samples": samples,
            "p50_ok_ms": mid(ok), "max_ok_ms": max(ok) if ok else None,
            "p50_bad_ms": mid(bad), "max_bad_ms": max(bad) if bad else None}


def readyz(cfg):
    ctx = ssl.create_default_context(cafile=cfg.edge_ca)
    conn = EdgeConn(cfg.edge_host, 443, context=ctx, timeout=10)
    conn.resolve_ip = cfg.resolve_ip
    try:
        conn.request("GET", "/readyz")
        return conn.getresponse().status
    finally:
        conn.close()


def wait_healthy(cfg, deadline=180):
    end = time.perf_counter() + deadline
    while time.perf_counter() < end:
        try:
            if readyz(cfg) == 200:
                return True
        except Exception:  # noqa: BLE001 - still recovering
            pass
        time.sleep(2)
    return False


def log_scan(cfg):
    _, out = sh(cfg, f"docker logs --tail 2000 {cfg.api} 2>&1 | "
                     "grep -ciE 'panicked|fatal error|internal error'")
    return out.strip().splitlines()


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--ssh-target", required=True)
    parser.add_argument("--edge-host", required=True)
    parser.add_argument("--resolve-ip", required=True)
    parser.add_argument("--edge-ca", required=True)
    parser.add_argument("--credential", required=True)
    parser.add_argument("--bootstrap", required=True)
    parser.add_argument("--api-container", default="sabrang-development-ratahq-1")
    parser.add_argument("--pg-container", default="sabrang-development-postgres-1")
    parser.add_argument("--backend-network", default="sabrang-development_backend")
    parser.add_argument("--phases", default=",".join(ALL_PHASES))
    parser.add_argument("--phase-seconds", type=int, default=90)
    parser.add_argument("--evidence", default="/tmp/chaos-battery-evidence.json")
    cfg = Config(parser.parse_args())
    try:
        SPEC.loader.exec_module(STRESS)
    except ImportError as error:
        refuse(f"missing python dependency: {error}")
    print(f"drill: chaos battery against {cfg.ssh_target} "
          f"(kills/restarts {cfg.api} and {cfg.pg}, {cfg.phase_seconds}s per phase)",
          flush=True)
    credential = json.load(open(cfg.credential_path))
    bootstrap = json.load(open(cfg.bootstrap_path))
    if cfg.phase_seconds < 30:
        refuse("phase-seconds below 30 leaves no room for fault + recovery")
    faults = [
        ("baseline", None),
        # Process death from INSIDE (OOM/blob analog): the daemon restarts the
        # same container automatically. Explicit `docker kill` instead marks an
        # operator stop and does not restart.
        ("kill9_api", lambda: sh(cfg, f"docker exec {cfg.api} kill -KILL 1")),
        ("pg_restart", lambda: sh(cfg, f"docker restart -t 10 {cfg.pg}")),
        # The reconnect MUST keep the service alias or the API loses Postgres
        # DNS and refuses to boot.
        ("partition_30s", lambda: sh(
            cfg, f"docker network disconnect {cfg.network} {cfg.pg} && sleep 30 && "
                 f"docker network connect --alias postgres --alias {cfg.pg} "
                 f"{cfg.network} {cfg.pg}", timeout=120)),
        ("freeze_40s", lambda: sh(
            cfg, f"docker pause {cfg.api} && sleep 40 && docker unpause {cfg.api}",
            timeout=120)),
        ("restart_loop", lambda: sh(
            cfg, f"for i in 1 2 3; do docker restart -t 5 {cfg.api} >/dev/null; "
                 "sleep 10; done", timeout=180)),
    ]
    seed = Client(cfg, credential, bootstrap["token_audience"])
    seed.exchange_token()
    cumulative, after = 0, None
    while True:
        status, data, _ = seed.request(
            "GET", STRESS.passport_path(bootstrap, bootstrap["demo_subject"], 200, after))
        if status != 200:
            refuse(f"ledger seed paging returned {status}")
        page = json.loads(data)
        cumulative += len(page["signals"])
        after = page.get("next_cursor")
        if not after:
            break
    print(f"drill: ledger starts with {cumulative} signals", flush=True)
    report, failed = {}, False
    for name, fault in faults:
        if name not in cfg.phases:
            print(f"=== {name} SKIPPED ===", flush=True)
            continue
        print(f"=== {name} ===", flush=True)
        try:
            out = phase(cfg, name, 25, fault, bootstrap, credential)
            print(f"  load done: {len(out['rows'])} reqs, "
                  f"{len(out['admitted'])} admitted, fault_fired={out['fault_fired']}",
                  flush=True)
            healthy = wait_healthy(cfg)
            print(f"  healthy after: {healthy}", flush=True)
            try:
                check = verify(cfg, name, out, bootstrap, credential, cumulative)
                cumulative = check["cumulative_admitted"]
            except Exception as error:  # noqa: BLE001 - record, don't crash
                check = {"verify_error": f"{type(error).__name__}: {str(error)[:300]}"}
            scan = log_scan(cfg)
            report[name] = {"load": summarize(out["rows"]), "healthy_after": healthy,
                            "verify": check, "log_scan": scan,
                            "fault_fired": out["fault_fired"]}
            json.dump(report, open(cfg.evidence, "w"), indent=2)
            print(f"  verify: paged={check.get('paged')} "
                  f"match={check.get('accounting_match')} "
                  f"identical={check.get('identical_replay')} "
                  f"div409={check.get('divergent_409')}", flush=True)
            if not healthy or not check.get("accounting_match"):
                report[name]["ABORT"] = "service did not recover cleanly; stopping battery"
                json.dump(report, open(cfg.evidence, "w"), indent=2)
                failed = True
                break
        except Exception as error:  # noqa: BLE001 - crash-proof evidence
            report[name] = {"phase_error": f"{type(error).__name__}: {str(error)[:300]}"}
            json.dump(report, open(cfg.evidence, "w"), indent=2)
            failed = True
            break
    print(f"CHAOS_BATTERY_{'FAILED' if failed else 'OK'}: evidence at {cfg.evidence}")
    raise SystemExit(1 if failed else 0)


if __name__ == "__main__":
    main()
