#!/usr/bin/env python3
"""Check the conceptual multi-application integration protocol packet.

These are documentation alarms, not runtime protocol, security, compatibility,
interoperability, deployment, or production-readiness proof.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path


RESEARCH = "prior-art/api-event-and-versioning-research.md"
DECISION = "architecture/multi-application-integration-protocol-decision.md"
CONTRACT = "architecture/application-api-and-event-contract.md"
AUTH = "architecture/authentication-and-cryptographic-stack-decision.md"
POLICY = "architecture/technology-selection-and-polyglot-policy.md"
LEDGER = "references/integration-protocol-arxiv-search-ledger-2026-08-28.md"
ECOSYSTEM = "references/rust-api-event-ecosystem-snapshot-2026-08-28.md"

EXPECTED_ARXIV_IDS = (
    "1912.09686", "2008.12808", "2407.14361", "1811.04659", "2504.16833",
    "2204.12148", "2007.10405", "1901.01538", "2511.18038", "2606.10465",
    "2607.04325", "2501.08598", "2512.04096", "1208.5620", "1911.11286",
    "2603.14690", "2604.04890", "2109.12185", "2608.03836", "1907.06250",
    "2410.15533", "2312.06893", "2403.13629", "2504.17106", "2103.10169",
    "1410.2803", "2209.05833", "2003.04761", "2012.07380", "1907.13012",
    "2009.05632", "1906.07535", "2404.05598", "1809.08319", "2108.11139",
    "2504.05738", "2005.08708", "2604.15465",
)


def normalized(text: str) -> str:
    return re.sub(r"\s+", " ", text.lower()).strip()


def read(bundle: Path, relative: str, errors: list[str]) -> str:
    try:
        return (bundle / relative).read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        errors.append(f"missing or unreadable integration card {relative}: {exc}")
        return ""


def require(text: str, relative: str, phrases: dict[str, str], errors: list[str]) -> None:
    haystack = normalized(text)
    for phrase, label in phrases.items():
        if normalized(phrase) not in haystack:
            errors.append(f"{relative} lacks {label}: {phrase}")


def check_research(bundle: Path, errors: list[str]) -> None:
    research = read(bundle, RESEARCH, errors)
    ledger = read(bundle, LEDGER, errors)
    require(research, RESEARCH, {
        "Mode:** Greenfield": "operating mode",
        "38 unique verified arXiv records": "unique total",
        "6 finalists, 10 supporting/trap records and 22 exclusions": "disposition total",
        "agent-reported full-text reads with synthesis-only provenance": "qualified isolation evidence",
        "QuickREST": "contract finalist",
        "Deprecation of RESTful APIs": "deprecation finalist",
        "Empirical Study of GraphQL Schemas": "GraphQL schema finalist",
        "Principled Approach to GraphQL Query Cost Analysis": "GraphQL cost finalist",
        "LogPlayer": "delivery finalist",
        "Delivery, consistency, and determinism": "consistency finalist",
        "transport authority inflation": "load-bearing risk",
        "This is one coherent path, not a menu": "single path",
        "First executable step": "first step",
        "Open thread": "unresolved facts",
    }, errors)
    require(ledger, LEDGER, {
        "38/38 unique arXiv IDs accounted for": "complete accounting",
        "6 finalists, 10 supporting/trap records, 22 exclusions": "ledger totals",
        "--no-widen": "fixed screens",
        "0 + 0": "zero-result preservation",
        "one direct term broadening": "bounded follow-up",
        "Isolated-reader evidence record": "isolation record",
    }, errors)
    for paper_id in EXPECTED_ARXIV_IDS:
        if ledger.count(f"`{paper_id}`") != 1:
            errors.append(f"{LEDGER} must contain arXiv ID {paper_id} exactly once")
    rows = [line for line in ledger.splitlines() if re.match(r"^\| \d+ \| `\d{4}\.\d{4,5}` \|", line)]
    dispositions = {
        "finalist": sum("**Finalist" in row for row in rows),
        "supporting": sum("Supporting:" in row for row in rows),
        "excluded": sum("Excluded:" in row for row in rows),
    }
    if len(rows) != 38:
        errors.append(f"{LEDGER} must contain exactly 38 candidate rows")
    if dispositions != {"finalist": 6, "supporting": 10, "excluded": 22}:
        errors.append(f"{LEDGER} disposition mismatch: {dispositions}")


def check_decision(bundle: Path, errors: list[str]) -> None:
    text = read(bundle, DECISION, errors)
    require(text, DECISION, {
        "OpenAPI 3.1.2 with JSON Schema 2020-12": "HTTP/schema profile",
        "every external application-API request resolves one exact registered application": "scoped application request shell",
        "Every application-mediated durable record carries the immutable": "scoped application record shell",
        "application/tenant/environment coordinates": "application record coordinates",
        "Canonical person, source, constitutional, root/genesis and continuing control-obligation records retain their own authority shape": "non-application authority exception",
        "one internal RataHQ `SubjectId` denotes one actual human": "human referent",
        "many explicit participation epochs and application memberships": "many application memberships",
        "rejected independent `InstallationId` model": "installation rejection",
        "applications receive only the current relation's `ApplicationMembershipHandle`": "handle isolation",
        "narrow OAuth 2.0 authorization server and resource server for RataHQ APIs": "narrow AS role",
        "does not operate a general identity provider or OpenID Provider": "OIDC-provider prohibition",
        "Authorization Code with PKCE `S256`": "code/PKCE",
        "mandatory pushed authorization requests": "PAR requirement",
        "rich authorization details": "RAR requirement",
        "Idempotency-Key": "command key",
        "semantic request fingerprints": "semantic fingerprint",
        "timeout or disconnect never implies rollback": "unknown commit",
        "application/problem+json": "problem profile",
        "CloudEvents 1.0.2 structured JSON": "event envelope",
        "AsyncAPI 3.1.0": "event description",
        "at least once": "delivery guarantee",
        "no exactly-once or global-order promise": "false promise prohibition",
        "RFC 9530 `Content-Digest`": "content digest",
        "RFC 9421 HTTP Message Signatures": "signature profile",
        "Ed25519": "signature spike",
        "ordinary-data reconciliation": "reconciliation",
        "`/api/v1`": "major line",
        "Every deprecation names a replacement": "deprecation lifecycle",
        "Generated SDKs are thin transport adapters": "SDK boundary",
        "does not authorize implementation": "implementation boundary",
        "Executable acceptance gates": "verification packet",
        "Reassessment and first step": "expiry and next action",
    }, errors)


def check_ecosystem(bundle: Path, errors: list[str]) -> None:
    decision = read(bundle, DECISION, errors)
    snapshot = read(bundle, ECOSYSTEM, errors)
    require(decision, DECISION, {
        "`serde` 1.0.229": "Serde candidate",
        "`jsonschema` 0.52.0": "validator candidate",
        "`utoipa` 5.5.0": "OpenAPI candidate",
        "`schemars` 1.2.2": "schema counter-check",
        "`openapi-to-rust` 0.14.0": "codegen candidate",
        "`cloudevents-sdk` 0.9.0": "CloudEvents candidate",
        "`roas-asyncapi` 0.4.0": "AsyncAPI candidate",
        "`http-api-problem` 0.60.0": "problem candidate",
        "`httpsig` 0.0.26 + `http-content-digest` 0.2.0": "signature candidates",
        "`oauth2` 5.0.0": "OAuth boundary",
        "AsyncAPI code generation": "unselected generator",
    }, errors)
    require(snapshot, ECOSYSTEM, {
        "Versions are dated observations, not pins": "version limit",
        "OpenAPI 3.2.0 is current": "dialect tension",
        "default HTTP/file resolution": "validator SSRF boundary",
        "does not expose 3.2": "Utoipa limit",
        "Low pre-1.0 version": "signature maturity",
        "No Rust authorization-server framework is selected": "AS implementation open",
        "No crate simultaneously supplies": "owned semantics",
    }, errors)


def check_boundary(bundle: Path, errors: list[str]) -> None:
    decision = read(bundle, DECISION, errors)
    contract = read(bundle, CONTRACT, errors)
    auth = read(bundle, AUTH, errors)
    policy = read(bundle, POLICY, errors)
    require(decision, DECISION, {
        "sole `ApplicationMembershipHandle`": "OAuth handle boundary",
        "Authentication, application-membership binding and OAuth authorization are separate ceremonies": "link/grant separation",
        "The canonical internal event ID is never disclosed": "event authority",
        "No canonical Subject ID": "identifier prohibition",
        "No generated SDK": "generator prohibition",
        "Passing authorizes only dependency and implementation planning": "first-step limit",
    }, errors)
    require(contract, CONTRACT, {
        "later [multi-application integration protocol decision]": "contract integration",
        "selects OpenAPI 3.1.2/JSON Schema 2020-12 REST/JSON": "selected profile link",
        "does not authorize implementation or production": "contract stage limit",
    }, errors)
    require(auth, AUTH, {
        "later [multi-application integration protocol decision]": "auth integration",
        "narrow OAuth authorization server": "resolved AS role",
        "neither a general OpenID Provider nor a public identity service": "AS boundary",
    }, errors)
    require(policy, POLICY, {
        "The fifth selects OpenAPI 3.1.2/JSON Schema 2020-12 REST/JSON": "fifth selection",
        "authorization-server product": "remaining implementation",
        "These decisions do not authorize implementation": "stage boundary",
    }, errors)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--check", choices=("research", "decision", "ecosystem", "boundary", "all"), default="all")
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
        print("INTEGRATION PROTOCOL RESEARCH: complete")
    if args.check in {"decision", "all"}:
        print("PUBLIC CONTRACT: OpenAPI 3.1.2 REST JSON")
        print("DELEGATION: narrow OAuth AS with PAR RAR PKCE")
        print("COMMANDS: durable idempotent operation receipts")
        print("EVENTS: signed at-least-once CloudEvents with catch-up")
        print("EVOLUTION: explicit major and deprecation lifecycle")
    if args.check in {"ecosystem", "all"}:
        print("INTEGRATION ECOSYSTEM: dispositioned")
    if args.check in {"boundary", "all"}:
        print("INTEGRATION IMPLEMENTATION: not authorized")
    if args.check == "all":
        print("INTEGRATION PROTOCOL DOCUMENTATION: complete")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
