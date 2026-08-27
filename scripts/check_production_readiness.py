#!/usr/bin/env python3
"""Check structural coverage of the production-readiness knowledge expansion.

This checker proves inventory and named contract anchors. It cannot prove that
the architecture is correct or that an implementation is production-ready;
those require immutable human review and later runtime evidence.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path


PLATFORM = (
    "architecture/system-context-and-module-map.md",
    "architecture/tenant-and-application-registry.md",
    "architecture/identity-context-and-external-account-binding.md",
    "architecture/authentication-session-and-recovery.md",
    "architecture/authorization-and-policy-enforcement.md",
    "architecture/ledger-graph-and-projection-runtime.md",
    "architecture/application-api-and-event-contract.md",
    "architecture/technology-selection-and-polyglot-policy.md",
)
SECURITY_DATA = (
    "operations/security-and-privacy-engineering.md",
    "operations/cryptographic-key-and-secret-custody.md",
    "operations/data-governance-residency-and-lifecycle.md",
    "operations/audit-evidence-and-accountability.md",
    "operations/abuse-safety-and-incident-response.md",
    "operations/compliance-accessibility-and-assurance.md",
)
DELIVERY = (
    "operations/reliability-observability-and-capacity.md",
    "operations/deployment-configuration-and-change.md",
    "operations/disaster-recovery-and-continuity.md",
    "operations/verification-and-test-evidence.md",
    "operations/software-supply-chain-and-delivery.md",
    "operations/operational-ownership-and-support.md",
    "operations/production-readiness-checklist.md",
)
ALL_CARDS = PLATFORM + SECURITY_DATA + DELIVERY
COMMON_ANCHORS = (
    "required production evidence",
    "release-blocking failure",
    "technology-selection boundary",
)
READINESS_STATES = (
    "documented",
    "implemented",
    "integrated",
    "production-validated",
    "retired",
)
CHECKLIST_DOMAINS = (
    "product and governance",
    "architecture",
    "identity and access",
    "security and privacy",
    "data governance",
    "reliability and observability",
    "delivery and change",
    "verification",
    "operations and support",
    "compliance and accessibility",
    "disaster recovery and continuity",
    "supply chain",
    "retirement",
    "constituted bodies and appeals",
    "community and issuer onboarding",
    "human comprehension and localization",
    "commercial, billing, and entitlement separation",
    "propagation and rating enablement",
    "developer integration, documentation, and sandbox",
)
CHECKLIST_COLUMNS = (
    "Domain / capability",
    "Canonical card(s)",
    "Accountable owner",
    "Required evidence",
    "Gate",
    "Release-blocking failure / rollback",
    "State",
    "Exception",
    "Expiry",
    "Re-review",
)
EXPECTED_CAPABILITIES = (
    "Product and governance / purpose and consequence",
    "Product and governance / reliance and remedy",
    "Product and governance / constituted bodies and appeals",
    "Product and governance / community and issuer onboarding",
    "Product and governance / human comprehension and localization",
    "Product and governance / commercial, billing, and entitlement separation",
    "Architecture / system and trust boundaries",
    "Architecture / tenant onboarding and offboarding",
    "Identity and access / canonical human, membership, and conflict lifecycle",
    "Architecture / authentication and sessions",
    "Architecture / authorization and policy",
    "Architecture / ledger, graph, and projection runtime",
    "Architecture / propagation and rating enablement",
    "Architecture / application API and event contract",
    "Architecture / developer integration, documentation, and sandbox",
    "Security and privacy / engineering",
    "Security and privacy / cryptographic custody",
    "Security and privacy / admin and control-plane access",
    "Data governance / residency and lifecycle",
    "Data / import and export",
    "Data / audit accountability",
    "Reliability and observability / service and dependencies",
    "Reliability / observability and notification delivery",
    "Reliability / API and webhook health",
    "Reliability / quota, rate-limit, and overload",
    "Reliability / cost guardrails",
    "Delivery and change / deployment and configuration",
    "Delivery / migrations and compatibility",
    "Delivery / software supply chain",
    "Delivery / clean-environment developer setup",
    "Verification / layered test evidence",
    "Verification / adversarial, performance, migration, restore",
    "Operations and support / ownership, runbooks, on-call",
    "Operations and support / user, tenant, and status support",
    "Operations and support / abuse and incident response",
    "Operations and support / maintenance and access review",
    "Compliance and accessibility / privacy, contracts, records",
    "Continuity / backup, restore, and regional failure",
    "Continuity / dependency and provider exit",
    "Retirement / capability and system exit",
)


def normalized(text: str) -> str:
    return re.sub(r"\s+", " ", text.lower()).strip()


def read(bundle: Path, relative: str, errors: list[str]) -> str:
    path = bundle / relative
    try:
        return path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        errors.append(f"missing or unreadable card {relative}: {exc}")
        return ""


def check_domains(bundle: Path, errors: list[str]) -> None:
    for relative in ALL_CARDS:
        text = read(bundle, relative, errors)
        lower = normalized(text)
        if not text:
            continue
        for anchor in COMMON_ANCHORS:
            if anchor not in lower:
                errors.append(f"{relative} lacks readiness anchor: {anchor}")
        for field in (
            "normative_stability:", "mechanism_maturity:", "evidence_level:"
        ):
            if field not in text:
                errors.append(f"{relative} lacks status field: {field[:-1]}")


def check_identity(bundle: Path, errors: list[str]) -> None:
    binding = normalized(read(bundle, PLATFORM[2], errors))
    authentication = normalized(read(bundle, PLATFORM[3], errors))
    registry = normalized(read(bundle, PLATFORM[1], errors))
    required_binding = {
        "denotes exactly one actual human": "one-human referent",
        "one person may have memberships in many applications": "one-to-many application membership",
        "resolves to at most one `subjectid`": "active-key uniqueness",
        "provisional`, `suspected-duplicate`, and `contested`": "identity uncertainty states",
        "oauth and direct signup both enter one explicit": "shared create-or-bind lifecycle",
        "issuer": "issuer namespace",
        "namespace-scope-kind": "tagged namespace scope kind",
        "namespace-scope-id": "tagged namespace scope id",
        "callers cannot choose it": "provider-controlled scope selection",
        "system-created singleton tenant": "standalone application tenant",
        "provider subject": "provider subject",
        "namespace version": "namespace version",
        "merge": "merge lifecycle",
        "split": "split lifecycle",
        "unlink": "unlink lifecycle",
        "conflict": "conflict lifecycle",
        "tombstone": "tombstone lifecycle",
    }
    for phrase, label in required_binding.items():
        if phrase not in binding:
            errors.append(f"identity binding lacks {label}: {phrase}")
    for phrase in ("oauth", "oidc", "passkey", "adapter", "does not", "disclosure"):
        if phrase not in authentication:
            errors.append(f"authentication contract lacks: {phrase}")
    for phrase in ("community", "recipient", "payer", "constitutional authority"):
        if phrase not in registry:
            errors.append(f"application role separation lacks: {phrase}")
    for phrase in ("mandatory administrative and isolation namespace", "system-created singleton tenant"):
        if phrase not in registry:
            errors.append(f"tenant registry lacks canonical tenant rule: {phrase}")
    combined = " ".join((binding, authentication, registry))
    for phrase in (
        "oauth grants disclosure authority",
        "authentication proves biological personhood",
        "one subjectid may intentionally name a persona instead of a human",
        "one application may have many tenant installations",
        "email address is a stable external key",
    ):
        if phrase in combined:
            errors.append(f"identity contract contains prohibited outcome: {phrase}")


def check_checklist(bundle: Path, errors: list[str]) -> None:
    relative = "operations/production-readiness-checklist.md"
    raw_checklist = read(bundle, relative, errors)
    checklist = normalized(raw_checklist)
    matrix = raw_checklist.split("## Coverage matrix", 1)[-1].split("## Release decision", 1)[0]
    rows: list[list[str]] = []
    for line in matrix.splitlines():
        if not line.startswith("| ") or line.startswith("| ---"):
            continue
        cells = [cell.strip() for cell in line.split("|")[1:-1]]
        if cells and cells[0] == CHECKLIST_COLUMNS[0]:
            if tuple(cells) != CHECKLIST_COLUMNS:
                errors.append("readiness checklist header does not match the ten required columns")
            continue
        rows.append(cells)

    if len(rows) != len(EXPECTED_CAPABILITIES):
        errors.append(
            f"readiness checklist has {len(rows)} populated rows; "
            f"expected exactly {len(EXPECTED_CAPABILITIES)}"
        )

    seen: dict[str, int] = {}
    actual_keys: set[str] = set()
    for row_number, cells in enumerate(rows, start=1):
        if len(cells) != len(CHECKLIST_COLUMNS):
            errors.append(
                f"readiness checklist row {row_number} has {len(cells)} cells; "
                f"expected {len(CHECKLIST_COLUMNS)}"
            )
            continue
        for column, cell in zip(CHECKLIST_COLUMNS, cells):
            if not cell:
                errors.append(f"readiness checklist row {row_number} has blank {column}")
        key = normalized(cells[0])
        if key in seen:
            errors.append(
                f"readiness checklist duplicates capability {cells[0]!r} "
                f"at rows {seen[key]} and {row_number}"
            )
        else:
            seen[key] = row_number
        actual_keys.add(key)
        state = normalized(cells[6].strip("`"))
        if state not in READINESS_STATES:
            errors.append(
                f"readiness checklist row {row_number} has unknown state {cells[6]!r}"
            )

    expected_by_key = {normalized(capability): capability for capability in EXPECTED_CAPABILITIES}
    for key in sorted(set(expected_by_key) - actual_keys):
        errors.append(f"readiness checklist lacks expected capability: {expected_by_key[key]}")
    for key in sorted(actual_keys - set(expected_by_key)):
        errors.append(f"readiness checklist has unexpected capability: {key}")
    for state in READINESS_STATES:
        if state not in checklist:
            errors.append(f"readiness checklist lacks state: {state}")
    for domain in CHECKLIST_DOMAINS:
        if domain not in checklist:
            errors.append(f"readiness checklist lacks domain: {domain}")
    for column in (
        "accountable owner", "required evidence", "gate",
        "release-blocking failure", "state", "exception", "expiry", "re-review",
    ):
        if column not in checklist:
            errors.append(f"readiness checklist lacks field: {column}")
    if not re.search(r"documentation.{0,80}(?:is not|does not equal|cannot establish).{0,80}production", checklist):
        errors.append("readiness checklist does not reject documentation-only production claims")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--check", choices=("identity", "checklist", "domains", "all"), default="all")
    args = parser.parse_args()
    errors: list[str] = []

    if args.check in {"domains", "all"}:
        check_domains(args.bundle, errors)
    if args.check in {"identity", "all"}:
        check_identity(args.bundle, errors)
    if args.check in {"checklist", "all"}:
        check_checklist(args.bundle, errors)

    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    if args.check == "identity":
        print("IDENTITY AND TENANCY CONTRACT: complete")
    elif args.check == "checklist":
        print("PRODUCTION READINESS CHECKLIST: complete (exactly 40 unique, fully populated rows)")
        print("READINESS STATES: explicit")
    elif args.check == "domains":
        print(f"PRODUCTION READINESS DOMAINS: complete ({len(ALL_CARDS)}/{len(ALL_CARDS)} cards)")
    else:
        print(f"PRODUCTION READINESS DOMAINS: complete ({len(ALL_CARDS)}/{len(ALL_CARDS)} cards)")
        print("IDENTITY AND TENANCY CONTRACT: complete")
        print("PRODUCTION READINESS CHECKLIST: complete")
        print("READINESS STATES: explicit")
        print("PRODUCTION READINESS DOCUMENTATION: complete")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
