#!/usr/bin/env python3
"""Check the bounded authentication/cryptography research and decision.

These textual alarms verify that the selected conceptual packet remains intact.
They do not prove protocol conformance, cryptographic security, implementation,
dependency fitness, deployment safety, or production readiness.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path


RESEARCH = "prior-art/authentication-and-cryptography-research.md"
DECISION = "architecture/authentication-and-cryptographic-stack-decision.md"
AUTH_CONTRACT = "architecture/authentication-session-and-recovery.md"
CUSTODY = "operations/cryptographic-key-and-secret-custody.md"
POLICY = "architecture/technology-selection-and-polyglot-policy.md"
LEDGER = "references/authentication-arxiv-search-ledger-2026-08-28.md"
ECOSYSTEM = "references/rust-authentication-crypto-ecosystem-snapshot-2026-08-28.md"

EXPECTED_ARXIV_IDS = (
    "1601.01229", "2301.12496", "1808.10624", "1801.07983", "2307.16607",
    "2103.02579", "1901.08960", "2001.10461", "2501.14397", "2110.01005",
    "2603.10056", "2601.06554", "2402.12864", "2604.20826", "2412.03277",
    "2105.12477", "2305.16758", "2412.02349", "2411.08781", "2606.13425",
    "2404.01808", "2606.13445", "2604.12428", "2205.10608", "2603.06969",
    "2603.22442", "2606.16223",
)


def normalized(text: str) -> str:
    return re.sub(r"\s+", " ", text.lower()).strip()


def read(bundle: Path, relative: str, errors: list[str]) -> str:
    path = bundle / relative
    try:
        return path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        errors.append(f"missing or unreadable authentication/crypto card {relative}: {exc}")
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
        "Greenfield. The repository contains frozen semantic constraints": "operating mode",
        "27 unique verified arXiv records": "unique candidate total",
        "6 finalists, 7 supporting/trap records, and 14 exclusions": "disposition total",
        "Six finalists were read **full-text in three isolated reader turns**": "full-read isolation",
        "A Comprehensive Formal Security Analysis of OAuth 2.0": "OAuth formal finalist",
        "Cerberus": "OAuth implementation finalist",
        "Evaluation of Account Recovery Strategies": "recovery finalist",
        "CTRAPS": "CTAP finalist",
        "Toward a Common Understanding of Cryptographic Agility": "agility finalist",
        "An Assessment Framework for Application-Level Cryptographic Agility": "crypto API finalist",
        "OAuth 2.1 draft 15": "draft-status distinction",
        "validated-credential authority inflation": "load-bearing risk",
        "This is one path, not a menu": "single recommendation",
        "First executable step": "reversible first step",
        "Open thread": "unresolved decisions",
    }, errors)
    require(ledger, LEDGER, {
        "27/27 unique arXiv IDs accounted for": "complete accounting",
        "6 finalists, 7 supporting/trap records, 14 exclusions": "ledger dispositions",
        "search_arxiv.py": "deterministic client",
        "--no-widen": "fixed search behavior",
        "preserved as a thin screen": "zero-result preservation",
        "single direct follow-up": "bounded follow-up",
        "Full-text isolation record": "reader isolation record",
    }, errors)
    for paper_id in EXPECTED_ARXIV_IDS:
        if ledger.count(f"`{paper_id}`") != 1:
            errors.append(f"{LEDGER} must contain arXiv ID {paper_id} exactly once")
    rows = [
        line for line in ledger.splitlines()
        if re.match(r"^\| \d+ \| `\d{4}\.\d{4,5}` \|", line)
    ]
    dispositions = {
        "finalist": sum("**Finalist" in row for row in rows),
        "supporting": sum("Supporting" in row for row in rows),
        "excluded": sum("Excluded:" in row for row in rows),
    }
    if len(rows) != 27:
        errors.append(f"{LEDGER} must contain exactly 27 candidate rows")
    if dispositions != {"finalist": 6, "supporting": 7, "excluded": 14}:
        errors.append(
            f"{LEDGER} disposition rows must total 6 finalists, 7 supporting, "
            f"and 14 excluded; found {dispositions}"
        )


def check_decision(bundle: Path, errors: list[str]) -> None:
    text = read(bundle, DECISION, errors)
    require(text, DECISION, {
        "OpenID Connect Core 1.0 Authorization Code Flow with PKCE `S256`": "federated profile",
        "WebAuthn Level 3 passkeys with user verification": "first-party profile",
        "high-entropy opaque cookie handle": "browser session profile",
        "authoritative server-side session state in PostgreSQL": "authoritative session state",
        "mutual TLS or `private_key_jwt`": "confidential-client methods",
        "opaque, short-lived, revocable tokens by default": "access-token profile",
        "rustls 0.23.x with its AWS-LC provider": "TLS/provider baseline",
        "purpose, operation, stable key handle, version and policy intent": "custody interface",
        "Envelope encryption": "envelope selection",
        "one canonical `SubjectId` per actual human": "canonical human referent",
        "None proves global human uniqueness": "identity-proof limit",
        "RFC 9700 is normative": "OAuth authority status",
        "OAuth 2.1 draft 15 is a monitored consolidation only": "draft boundary",
        "random and non-global": "WebAuthn handle privacy",
        "Attestation is `none` by default": "attestation profile",
        "preferred availability mechanism is multiple pre-enrolled passkeys": "recovery preference",
        "Security questions": "weak recovery prohibition",
        "256-bit random opaque handle": "session entropy",
        "HMAC-SHA-256": "keyed verifier",
        "Long-lived personal tokens and general JWT bearer tokens are not selected": "JWT/token boundary",
        "mTLS certificate-bound tokens": "sender constraint profile",
        "DPoP is the counter-candidate": "public-client counter-candidate",
        "Client Credentials is permitted only through the separate subjectless workload variant": "workload grant variant",
        "authenticates the client but grants no authority by itself": "client-authentication boundary",
        "requires one explicit current `WorkloadMandateDecision` and `WorkloadAuthorizationGrant`": "workload mandate/grant authority",
        "no fake/null `SubjectId`": "no synthetic workload human",
        "TLS 0-RTT is disabled": "replay-sensitive transport boundary",
        "Rotation, algorithm succession and provider migration are distinct": "crypto migration separation",
        "Executable acceptance gates": "future proof packet",
        "does not authorize implementation": "implementation boundary",
        "Reassessment and expiry": "expiry trigger",
    }, errors)


def check_ecosystem(bundle: Path, errors: list[str]) -> None:
    decision = read(bundle, DECISION, errors)
    snapshot = read(bundle, ECOSYSTEM, errors)
    require(decision, DECISION, {
        "`openidconnect` 4.0.1 over `oauth2` 5.0.0": "OIDC candidate",
        "`webauthn-rs` 0.5.5": "WebAuthn candidate",
        "`tower-sessions` 0.15.0": "session counter-candidate",
        "`rustls` 0.23.43 + `aws-lc-rs` 1.18.0": "TLS provider versions",
        "`secrecy` 0.10.3 + `zeroize` 1.9.0": "secret candidates",
        "`argon2` 0.6.0": "conditional password candidate",
        "Generic JWT/JOSE crate": "generic JWT disposition",
        "KMS/HSM/vault SDK": "custody vendor disposition",
    }, errors)
    require(snapshot, ECOSYSTEM, {
        "Rust authentication and cryptography ecosystem snapshot — 2026-08-28": "dated snapshot",
        "Own source contains a FIXME": "OAuth crate limitation",
        "`danger-allow-state-serialisation`": "WebAuthn feature caveat",
        "Default memory store is not production persistence": "session-store caveat",
        "additive Cargo features can restore options": "TLS feature caveat",
        "C/assembly FFI": "AWS-LC boundary",
        "Best-effort hygiene only": "zeroization boundary",
        "No generic JWT/JOSE crate is selected": "JWT nonselection",
        "Versions are dated observations, not pins": "version boundary",
    }, errors)


def check_boundary(bundle: Path, errors: list[str]) -> None:
    decision = read(bundle, DECISION, errors)
    auth = read(bundle, AUTH_CONTRACT, errors)
    custody = read(bundle, CUSTODY, errors)
    policy = read(bundle, POLICY, errors)
    require(decision, DECISION, {
        "An OIDC `sub`, passkey credential, certificate subject, client ID, key, session or token proves only its declared control fact": "bounded proof",
        "No authentication success treated as personhood": "authority avoid rule",
        "No provider email/name/phone": "linking avoid rule",
        "No self-contained JWT whose stale claims bypass current PostgreSQL policy": "current-state boundary",
        "No custom random generator, hash, AEAD, signature": "no bespoke crypto",
        "KMS/HSM/vendor and exact data-at-rest algorithm profile remain a later deployment decision": "unselected provider/profile",
        "Passing authorizes only the next dependency review, not production": "gate limit",
    }, errors)
    require(auth, AUTH_CONTRACT, {
        "later [authentication and cryptographic stack decision]": "forward decision link",
        "opaque PostgreSQL-backed sessions and access tokens": "integrated session selection",
        "does not choose an identity-as-a-service vendor": "remaining boundary",
    }, errors)
    require(custody, CUSTODY, {
        "later [authentication and cryptographic stack decision]": "forward custody link",
        "intent-level `CryptoCustody`": "integrated custody selection",
        "does not choose the KMS/HSM/vault": "remaining custody boundary",
    }, errors)
    require(policy, POLICY, {
        "The fourth selects bounded OIDC and WebAuthn profiles": "integrated fourth selection",
        "identity/KMS vendors, authorization-server product": "unselected vendor/implementation",
        "These decisions do not authorize implementation": "planning boundary",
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
        print("AUTHENTICATION AND CRYPTO RESEARCH: complete")
    if args.check in {"decision", "all"}:
        print("HUMAN AUTHENTICATION: OIDC code plus PKCE and WebAuthn passkeys")
        print("SESSION MODEL: opaque PostgreSQL-backed keyed-verifier state")
        print("WORKLOAD AUTHENTICATION: mTLS or private_key_jwt")
        print("TLS BASELINE: rustls with AWS-LC")
        print("CRYPTO CUSTODY: purpose-level versioned port")
    if args.check in {"ecosystem", "all"}:
        print("AUTHENTICATION AND CRYPTO ECOSYSTEM: dispositioned")
    if args.check in {"boundary", "all"}:
        print("IMPLEMENTATION STATUS: not authorized")
    if args.check == "all":
        print("AUTHENTICATION AND CRYPTO DOCUMENTATION: complete")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
