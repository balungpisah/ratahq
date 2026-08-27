#!/usr/bin/env python3
"""Check the bounded primary-language research and decision documentation.

These checks are textual regression alarms. They do not prove Rust, any
dependency, a future implementation, or production operation fit RataHQ.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path


RESEARCH = "prior-art/primary-language-research.md"
DECISION = "architecture/primary-language-decision.md"
POLICY = "architecture/technology-selection-and-polyglot-policy.md"
LEDGER = "references/primary-language-arxiv-search-ledger-2026-08-27.md"

EXPECTED_ARXIV_IDS = (
    "2309.02983", "2607.01504", "2012.14086", "1904.08007", "1905.02258",
    "1904.12131", "1904.13195", "1904.08164", "1905.03061", "1904.12059",
    "1904.12068", "1904.12728", "1904.13093", "2502.19810", "2212.02754",
    "2607.21957", "2605.24036", "2605.01037", "2512.05224", "1608.03321",
    "1704.07234", "1812.03571", "2304.06395", "1901.10220", "1911.11894",
    "1806.02693",
)


def normalized(text: str) -> str:
    return re.sub(r"\s+", " ", text.lower()).strip()


def read(bundle: Path, relative: str, errors: list[str]) -> str:
    path = bundle / relative
    try:
        return path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        errors.append(f"missing or unreadable language-selection card {relative}: {exc}")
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
        "26 unique verified records": "bounded search count",
        "cs.PL": "programming-languages category",
        "cs.SE": "software-engineering category",
        "cs.DC": "distributed-systems category",
        "arXiv:2607.01504v1": "Rust finalist",
        "arXiv:1812.03571": "Clojure finalist",
        "arXiv:1608.03321": "BEAM finalist",
        "arXiv:1901.10220": "methodology finalist",
        "Abstract-only, isolated": "read-level and isolation record",
        "Rust's current stable release": "current Rust snapshot",
        "1.98.0": "current Rust version",
        "Clojure's current stable release": "current Clojure snapshot",
        "1.12.5": "current Clojure version",
        "v1.18.0": "current Gleam snapshot",
        "gleam_otp": "current Gleam OTP snapshot",
        "v1.3.0": "current Gleam OTP version",
        "Rust wins this packet": "single recommendation",
        "load-bearing risk": "risk record",
        "Open thread": "unresolved question",
    }, errors)
    require(ledger, LEDGER, {
        "26/26 unique arXiv IDs accounted for": "complete candidate accounting",
        "4 finalists, 11 supporting/trap records, and 11 excluded records": "disposition totals",
        "search_arxiv.py": "deterministic client",
        "--since-years 12": "bounded recent screen",
        "--since-years 0": "foundational screen",
        "Direct follow-up queries": "direct discovery record",
    }, errors)
    for paper_id in EXPECTED_ARXIV_IDS:
        if ledger.count(f"`{paper_id}`") != 1:
            errors.append(
                f"{LEDGER} must contain arXiv ID {paper_id} exactly once in the candidate table"
            )
    candidate_rows = [
        line for line in ledger.splitlines()
        if re.match(r"^\| \d+ \| `\d{4}\.\d{4,5}` \|", line)
    ]
    dispositions = {
        "finalist": sum("**Finalist**" in row for row in candidate_rows),
        "supporting": sum("Supporting" in row for row in candidate_rows),
        "excluded": sum("Excluded:" in row for row in candidate_rows),
    }
    if len(candidate_rows) != 26:
        errors.append(f"{LEDGER} must contain exactly 26 candidate table rows")
    if dispositions != {"finalist": 4, "supporting": 11, "excluded": 11}:
        errors.append(
            f"{LEDGER} disposition rows must total 4 finalists, 11 supporting, "
            f"and 11 excluded; found {dispositions}"
        )


def check_decision(bundle: Path, errors: list[str]) -> None:
    text = read(bundle, DECISION, errors)
    require(text, DECISION, {
        "Rust is RataHQ's one primary production language": "exact decision",
        "modular monolith": "initial topology",
        "one Cargo workspace": "workspace boundary",
        "Rust 1.98.0": "starting evaluation toolchain",
        "Rust 2024 edition": "edition",
        'unsafe_code = "forbid"': "safe first-party baseline",
        "Typed domain before framework types": "domain modeling rule",
        "Expected failure is data": "failure rule",
        "Pure deterministic kernel": "determinism rule",
        "Why not Gleam": "Gleam disposition",
        "Why not Clojure": "Clojure disposition",
        "Kani": "bounded verification candidate",
        "Reassessment and expiry": "review trigger",
    }, errors)


def check_boundary(bundle: Path, errors: list[str]) -> None:
    decision = read(bundle, DECISION, errors)
    policy = read(bundle, POLICY, errors)
    require(decision, DECISION, {
        "does not authorize implementation": "planning-only boundary",
        "does not make any production-readiness row advance beyond `documented`": "readiness boundary",
        "select a database, async runtime, web framework, queue, policy engine, identity provider, cryptographic suite, serialization format, cloud, container topology, or graph engine": "unselected stack",
        "A second production language requires the complete existing polyglot admission packet": "second-language refusal",
        "Domain-state fit": "domain gate",
        "Deterministic rebuild": "rebuild gate",
        "Concurrency and failure": "failure gate",
        "Ecosystem closure": "ecosystem gate",
        "Supply chain": "supply-chain gate",
        "Maintainer and operations": "operations gate",
    }, errors)
    require(policy, POLICY, {
        "selects Rust over Gleam and Clojure": "policy decision link",
        "one primary production language": "polyglot default",
        "measured capability gap": "polyglot admission threshold",
        "does not authorize implementation": "policy planning boundary",
    }, errors)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--check", choices=("research", "decision", "boundary", "all"), default="all")
    args = parser.parse_args()
    errors: list[str] = []

    if args.check in {"research", "all"}:
        check_research(args.bundle, errors)
    if args.check in {"decision", "all"}:
        check_decision(args.bundle, errors)
    if args.check in {"boundary", "all"}:
        check_boundary(args.bundle, errors)

    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1

    if args.check in {"research", "all"}:
        print("PRIMARY LANGUAGE RESEARCH: complete")
    if args.check in {"decision", "all"}:
        print("PRIMARY LANGUAGE DECISION: Rust")
    if args.check in {"boundary", "all"}:
        print("POLYGLOT BOUNDARY: one primary")
        print("IMPLEMENTATION STATUS: not authorized")
    if args.check == "all":
        print("PRIMARY LANGUAGE DOCUMENTATION: complete")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
