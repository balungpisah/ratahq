#!/usr/bin/env python3
"""Check the bounded runtime/service research and conceptual decision.

These are textual regression alarms, not evidence that the crates, a future
implementation, deployment, or production operation satisfy RataHQ.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path


RESEARCH = "prior-art/runtime-and-service-execution-research.md"
DECISION = "architecture/runtime-http-and-worker-execution-decision.md"
POLICY = "architecture/technology-selection-and-polyglot-policy.md"
LANGUAGE = "architecture/primary-language-decision.md"
LEDGER = "references/runtime-arxiv-search-ledger-2026-08-28.md"
ECOSYSTEM = "references/rust-runtime-ecosystem-snapshot-2026-08-28.md"

EXPECTED_ARXIV_IDS = (
    "2606.30553", "2607.02529", "2009.03066", "2505.00136", "1511.08540",
    "2312.16977", "2510.11751", "2601.13341", "1608.02896", "1511.04926",
    "2608.02974", "2607.13705", "2607.00623", "2307.15930", "2002.05896",
    "2309.17183", "2412.15385", "2512.09902", "1705.07254", "2002.04436",
    "2006.08211", "2309.16405", "2604.19958", "1409.5327", "1911.02430",
    "1606.02942", "2101.00267", "2312.15123", "2512.16056", "1701.04519",
    "1502.03276", "1503.06857", "2408.12702", "1912.05658", "2602.01563",
    "2408.08343", "2509.07157", "2509.07158", "1510.05218",
)


def normalized(text: str) -> str:
    return re.sub(r"\s+", " ", text.lower()).strip()


def read(bundle: Path, relative: str, errors: list[str]) -> str:
    path = bundle / relative
    try:
        return path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        errors.append(f"missing or unreadable runtime-selection card {relative}: {exc}")
        return ""


def require(text: str, relative: str, phrases: dict[str, str], errors: list[str]) -> None:
    haystack = normalized(text)
    for phrase, label in phrases.items():
        if normalized(phrase) not in haystack:
            errors.append(f"{relative} lacks {label}: {phrase}")


def check_research(bundle: Path, errors: list[str]) -> None:
    text = read(bundle, RESEARCH, errors)
    ledger = read(bundle, LEDGER, errors)
    require(text, RESEARCH, {
        "Greenfield mode": "operating mode",
        "14 unique": "screen-one count",
        "20 unique": "screen-two count",
        "10 unique": "screen-three count",
        "39 unique verified arXiv records": "deduplicated total",
        "Five finalists were read **abstract-only in isolated reader turns**": "read level and isolation",
        "Tokio 1.x with a RataHQ-owned supervisor": "single recommendation",
        "Provably Fair Cooperative Scheduling": "fairness finalist",
        "Tailoring Stateless Model Checking": "schedule-testing finalist",
        "Admission Control with Response Time Objectives": "admission finalist",
        "RepliCore": "stable-visibility finalist",
        "Verifying Correctness of Shared Channels": "resource-model finalist",
        "Load-bearing risk": "risk record",
        "Open thread": "unresolved question",
    }, errors)
    require(ledger, LEDGER, {
        "39/39 unique arXiv IDs accounted for": "complete candidate accounting",
        "5 finalists, 12 supporting/trap records, and 22 excluded records": "disposition totals",
        "search_arxiv.py": "deterministic client",
        "--no-widen": "fixed search behavior",
        "five already present and five new": "cross-screen deduplication",
    }, errors)
    for paper_id in EXPECTED_ARXIV_IDS:
        if ledger.count(f"`{paper_id}`") != 1:
            errors.append(f"{LEDGER} must contain arXiv ID {paper_id} exactly once")
    rows = [
        line for line in ledger.splitlines()
        if re.match(r"^\| \d+ \| `\d{4}\.\d{4,5}` \|", line)
    ]
    dispositions = {
        "finalist": sum("**Finalist**" in row for row in rows),
        "supporting": sum("Supporting" in row for row in rows),
        "excluded": sum("Excluded:" in row for row in rows),
    }
    if len(rows) != 39:
        errors.append(f"{LEDGER} must contain exactly 39 candidate rows")
    if dispositions != {"finalist": 5, "supporting": 12, "excluded": 22}:
        errors.append(
            f"{LEDGER} disposition rows must total 5 finalists, 12 supporting, "
            f"and 22 excluded; found {dispositions}"
        )


def check_decision(bundle: Path, errors: list[str]) -> None:
    text = read(bundle, DECISION, errors)
    require(text, DECISION, {
        "Tokio 1.x as the one asynchronous runtime": "selected runtime",
        "Axum over Tower as the initial HTTP adapter": "selected HTTP stack",
        "Tokio 1.53.1": "dated Tokio baseline",
        "Tokio-util 0.7.19": "supervision utility baseline",
        "Axum 0.8.9": "Axum baseline",
        "Tower 0.5.3": "Tower baseline",
        "Tower HTTP 0.7.0": "Tower HTTP baseline",
        "supervised cooperative concurrency with durable effects": "execution model",
        "Supervisor": "owned supervision module",
        "A dropped `JoinHandle`": "detached-task prohibition",
        "Handler code does not spawn required post-response work": "durable work boundary",
        "HTTP disconnect": "disconnect semantics",
        "Inside an authoritative transaction": "transaction cancellation boundary",
        "Generic Tower timeout or retry middleware is prohibited around authoritative mutations": "timeout/retry boundary",
        "Tower `Buffer` is prohibited on authoritative command paths": "opaque queue prohibition",
        "early refusal, not hidden buffering": "admission policy",
        "started `spawn_blocking` job cannot be aborted": "blocking boundary",
        "Shutdown is a state machine": "shutdown protocol",
        "Forced termination is an expected fault": "restart correctness",
        "Executable acceptance gates": "future proof packet",
        "Reassessment and expiry": "review triggers",
    }, errors)


def check_ecosystem(bundle: Path, errors: list[str]) -> None:
    decision = read(bundle, DECISION, errors)
    ecosystem = read(bundle, ECOSYSTEM, errors)
    require(decision, DECISION, {
        "Actix Web 4.15.0": "Actix counter-candidate",
        "Poem 3.1.12": "Poem counter-candidate",
        "Smol 2.0.2": "Smol alternative",
        "async-std 1.13.2": "async-std rejection",
        "discontinued in favor of Smol": "async-std source disposition",
        "Glommio 0.9.0": "specialized runtime rejection",
        "`tracing` 0.1.44": "tracing candidate",
        "`loom` 0.7.2": "concurrency model-test candidate",
        "`turmoil` 0.7.2": "network simulation candidate",
        "No actor framework, workflow engine": "framework nonselection",
    }, errors)
    require(ecosystem, ECOSYSTEM, {
        "Rust runtime and HTTP ecosystem snapshot — 2026-08-28": "dated ecosystem snapshot",
        "Tokio 1.53.1": "Tokio official source",
        "Tokio-util 0.7.19": "Tokio-util official source",
        "Axum 0.8.9": "Axum official source",
        "Tower 0.5.3": "Tower official source",
        "Tower HTTP 0.7.0": "Tower HTTP official source",
        "tracing-subscriber 0.3.23": "tracing subscriber source",
        "| async-std | [1.13.2]": "deprecated alternative source",
        "Versions are dated observations, not pins": "source boundary",
    }, errors)


def check_boundary(bundle: Path, errors: list[str]) -> None:
    decision = read(bundle, DECISION, errors)
    policy = read(bundle, POLICY, errors)
    language = read(bundle, LANGUAGE, errors)
    require(decision, DECISION, {
        "does not authorize implementation": "implementation boundary",
        "production-readiness row beyond `documented`": "readiness boundary",
        "does not select replica count, container/orchestrator, ingress, TLS termination, cloud, region topology, or process placement": "unselected topology",
        "No framework extractor, extension, task local, status code, middleware order, or trace span as authority": "framework authority boundary",
        "No naked `tokio::spawn`": "spawn boundary",
        "No unbounded MPSC channel": "resource boundary",
        "No client disconnect treated as cancellation, rejection, rollback": "transport/domain boundary",
        "No actor, workflow, broker, microservice, alternate runtime": "scope boundary",
    }, errors)
    require(policy, POLICY, {
        "selects Tokio 1.x as the one async runtime": "integrated runtime choice",
        "Axum over Tower as the initial HTTP adapter": "integrated HTTP choice",
        "does not authorize implementation": "planning-only policy",
    }, errors)
    require(language, LANGUAGE, {
        "later [runtime, HTTP, and worker execution decision]": "forward runtime link",
        "selects Tokio and Axum without changing the language decision": "noncontradictory stage update",
    }, errors)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle", type=Path)
    parser.add_argument(
        "--check", choices=("research", "decision", "ecosystem", "boundary", "all"), default="all"
    )
    args = parser.parse_args()
    errors: list[str] = []

    if args.check in {"research", "all"}:
        check_research(args.bundle, errors)
    if args.check in {"decision", "all"}:
        check_decision(args.bundle, errors)
    if args.check in {"ecosystem", "all"}:
        check_ecosystem(args.bundle, errors)
    if args.check in {"boundary", "all"}:
        check_boundary(args.bundle, errors)

    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1

    if args.check in {"research", "all"}:
        print("RUNTIME RESEARCH: complete")
    if args.check in {"decision", "all"}:
        print("ASYNC RUNTIME DECISION: Tokio")
        print("HTTP ADAPTER DECISION: Axum over Tower")
        print("EXECUTION MODEL: supervised cooperative concurrency with durable effects")
    if args.check in {"ecosystem", "all"}:
        print("RUNTIME ECOSYSTEM: dispositioned")
    if args.check in {"boundary", "all"}:
        print("IMPLEMENTATION STATUS: not authorized")
    if args.check == "all":
        print("RUNTIME DOCUMENTATION: complete")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
