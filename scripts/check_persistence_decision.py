#!/usr/bin/env python3
"""Check the bounded persistence research and conceptual decision.

These are textual regression alarms. They do not prove PostgreSQL, SQLx, a
schema, an implementation, or production operation fit RataHQ.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path


RESEARCH = "prior-art/persistence-and-transaction-research.md"
DECISION = "architecture/authoritative-persistence-and-transaction-decision.md"
POLICY = "architecture/technology-selection-and-polyglot-policy.md"
LANGUAGE = "architecture/primary-language-decision.md"
LEDGER = "references/persistence-arxiv-search-ledger-2026-08-27.md"
ECOSYSTEM = "references/persistence-rust-ecosystem-snapshot-2026-08-27.md"

EXPECTED_ARXIV_IDS = (
    "1208.4179", "2201.07993", "2403.17665", "1402.2237", "2509.08014",
    "2602.23571", "2608.00501", "1901.00228", "2307.08381", "1903.01919",
    "2606.17182", "2605.17401", "2210.08127", "2512.16146", "2201.00063",
    "2101.08626", "2104.01146", "2606.23752", "2012.05231", "2607.06471",
    "2511.03690", "1204.2203", "2308.13836", "2603.06365", "2201.07920",
    "2512.07038", "1807.11378", "2503.14611", "2109.14303", "2606.06240",
    "1910.13784", "2111.13499", "2605.27171", "2603.23375", "2601.15758",
    "2607.26520", "2510.00833", "2405.15474", "2408.07587", "2302.12448",
    "2601.09978", "2401.11018", "2104.03834", "2002.10635", "2210.07876",
    "2203.07320", "2512.23171", "2005.02205", "1506.06033", "2408.06063",
    "1711.09543", "2606.27979", "2604.20587", "2503.06284", "2504.14435",
    "1509.08443", "1901.03772", "2504.02344", "2305.14270", "2006.14346",
    "1612.03457", "1903.09106",
)


def normalized(text: str) -> str:
    return re.sub(r"\s+", " ", text.lower()).strip()


def read(bundle: Path, relative: str, errors: list[str]) -> str:
    path = bundle / relative
    try:
        return path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        errors.append(f"missing or unreadable persistence card {relative}: {exc}")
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
        "29 unique": "first screen count",
        "Result: **0**": "zero-result screen",
        "21 unique": "privacy/temporal screen count",
        "12 unique": "distributed-store screen count",
        "62 unique verified arXiv records": "deduplicated search total",
        "Six finalists were read abstract-only in isolated reader turns": "read level and isolation",
        "PostgreSQL relational current state plus append-addressable lifecycle history": "single recommendation",
        "full event sourcing": "event-sourcing comparison",
        "Machine-Checked Dual-Write Recovery": "dual-write evidence",
        "Forgotten @ Scale": "deletion evidence",
        "load-bearing risk": "risk record",
        "Open thread": "unresolved question",
    }, errors)
    require(ledger, LEDGER, {
        "62/62 unique arXiv IDs accounted for": "complete candidate accounting",
        "6 finalists, 28 supporting/trap records, and 28 excluded records": "disposition totals",
        "search_arxiv.py": "deterministic client",
        "--no-widen": "fixed query behavior",
        "four cross-category duplicates": "screen-four deduplication",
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
    if len(rows) != 62:
        errors.append(f"{LEDGER} must contain exactly 62 candidate rows")
    if dispositions != {"finalist": 6, "supporting": 28, "excluded": 28}:
        errors.append(
            f"{LEDGER} disposition rows must total 6 finalists, 28 supporting, "
            f"and 28 excluded; found {dispositions}"
        )


def check_decision(bundle: Path, errors: list[str]) -> None:
    text = read(bundle, DECISION, errors)
    require(text, DECISION, {
        "PostgreSQL as the initial authoritative database": "selected authority",
        "PostgreSQL 18.6": "dated evaluation baseline",
        "normalized relational current state plus append-addressable lifecycle history": "storage shape",
        "not full event sourcing": "event-sourcing boundary",
        "3. **Protected payload**": "erasable payload separation",
        "Operation receipt": "idempotency and unknown-commit resolution",
        "default evaluation profile for authoritative mutations is `SERIALIZABLE`": "isolation profile",
        "SQLSTATE `40001`": "serialization retry classification",
        "outcome is `UnknownCommit`": "commit ambiguity",
        "transaction-local reset-safe scope context": "pooled tenant context",
        "row-level security is a **defense in depth**": "RLS boundary",
        "FOR UPDATE SKIP LOCKED": "outbox claiming",
        "`LISTEN`/`NOTIFY` may wake a poller but is transient": "notification durability boundary",
        "receiver acceptance evidence": "external-effect information boundary",
        "WAL, physical replicas, and point-in-time archives are infrastructure recovery material": "WAL boundary",
        "Restored PostgreSQL bytes remain quarantined": "non-resurrecting restore",
        "Why not full event sourcing": "rejected event-sourcing alternative",
        "Why not distributed or multi-writer storage": "rejected distributed alternative",
        "Executable acceptance gates": "future proof packet",
        "Reassessment and expiry": "review triggers",
    }, errors)


def check_crates(bundle: Path, errors: list[str]) -> None:
    decision = read(bundle, DECISION, errors)
    ecosystem = read(bundle, ECOSYSTEM, errors)
    require(decision, DECISION, {
        "`sqlx` 0.9.0": "SQLx candidate version",
        "Preferred disposable-spike client": "SQLx disposition",
        "`proptest` 1.11.0": "property-test candidate",
        "`proptest-state-machine` 0.8.0": "state-machine candidate",
        "`testcontainers` 0.28.0": "container-test candidate",
        "`diesel` 2.3.12": "ORM counter-candidate",
        "`tokio-postgres` 0.7.18": "driver fallback",
        "`outbox-postgres` 0.3.0": "outbox reference",
        "Reference only; do not admit yet": "outbox refusal",
        "`eventcore`/`eventcore-postgres` 2.0.1": "event-sourcing reference",
        "`foundationdb` 0.11.0": "distributed-store rejection",
    }, errors)
    require(ecosystem, ECOSYSTEM, {
        "Persistence and Rust ecosystem snapshot — 2026-08-27": "dated snapshot",
        "PostgreSQL 18.6": "database version source",
        "| `sqlx` | [0.9.0]": "SQLx source",
        "| `diesel` | [2.3.12]": "Diesel source",
        "| `outbox-postgres` | [0.3.0]": "outbox source",
        "| `foundationdb` | [0.11.0]": "FoundationDB source",
        "not dependency pins, endorsements, security audits, or proof of RataHQ fit": "source boundary",
    }, errors)


def check_boundary(bundle: Path, errors: list[str]) -> None:
    decision = read(bundle, DECISION, errors)
    policy = read(bundle, POLICY, errors)
    language = read(bundle, LANGUAGE, errors)
    require(decision, DECISION, {
        "does not authorize implementation": "implementation boundary",
        "advancement of a production-readiness row beyond `documented`": "readiness boundary",
        "Read replicas, standby/failover products, regions, backup products, cloud services, connection proxies, object stores, search stores, graph engines, and external brokers remain unselected": "unselected physical stack",
        "one logical writable-primary authority": "authority topology",
        "No crate is accepted merely because it implements a named pattern": "dependency boundary",
    }, errors)
    require(policy, POLICY, {
        "selects PostgreSQL as the initial authoritative database": "integrated persistence choice",
        "rejects full event sourcing and premature distributed storage": "integrated alternative disposition",
        "These decisions do not authorize implementation": "planning-only policy",
    }, errors)
    require(language, LANGUAGE, {
        "later [authoritative persistence and transaction decision]": "forward decision link",
        "selects PostgreSQL without changing the language decision": "noncontradictory stage update",
        "External broker, policy engine, identity provider": "remaining unselected stack",
    }, errors)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle", type=Path)
    parser.add_argument(
        "--check",
        choices=("research", "decision", "crates", "boundary", "all"),
        default="all",
    )
    args = parser.parse_args()
    errors: list[str] = []

    if args.check in {"research", "all"}:
        check_research(args.bundle, errors)
    if args.check in {"decision", "all"}:
        check_decision(args.bundle, errors)
    if args.check in {"crates", "all"}:
        check_crates(args.bundle, errors)
    if args.check in {"boundary", "all"}:
        check_boundary(args.bundle, errors)

    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1

    if args.check in {"research", "all"}:
        print("PERSISTENCE RESEARCH: complete")
    if args.check in {"decision", "all"}:
        print("PERSISTENCE DECISION: PostgreSQL")
        print("TRANSACTION MODEL: relational current state plus lifecycle journal and outbox")
    if args.check in {"crates", "all"}:
        print("RUST PERSISTENCE CANDIDATES: dispositioned")
    if args.check in {"boundary", "all"}:
        print("IMPLEMENTATION STATUS: not authorized")
    if args.check == "all":
        print("PERSISTENCE DOCUMENTATION: complete")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
