#!/usr/bin/env python3
"""Textual/cross-card alarms for the human-identity and integration repair.

These checks prove that reviewed contracts and contradiction sentinels are
present. They do not prove biological uniqueness, protocol correctness,
security, interoperability, implementation, deployment, or production fitness.
"""

from __future__ import annotations

import argparse
import hashlib
import re
import sys
from pathlib import Path


IDENTITY = "architecture/identity-context-and-external-account-binding.md"
REGISTRY = "architecture/tenant-and-application-registry.md"
DECISION = "architecture/multi-application-integration-protocol-decision.md"
OPERATION = "architecture/operation-receipt-and-effect-lifecycle.md"
OAUTH = "architecture/oauth-delegation-and-grant-lifecycle.md"
EVENT = "architecture/event-delivery-security-and-control-notices.md"
EVOLUTION = "architecture/api-schema-evolution-and-retention.md"
CONTRACT = "architecture/application-api-and-event-contract.md"
RESEARCH = "prior-art/api-event-and-versioning-research.md"
LEDGER = "references/integration-protocol-arxiv-search-ledger-2026-08-28.md"
RECONCILIATION = "prior-art/integration-protocol-review-b9a542c-reconciliation.md"
REVIEW = "references/ratahq-okf-0.2-integration-protocol-cold-review-b9a542c.md"
REVIEW_SHA256 = "55d2493b7366f82fbd4548efd4ecf3b3f3438e481a96d2bb3edd2b4ffd947103"


def normalized(text: str) -> str:
    return re.sub(r"\s+", " ", text.lower()).strip()


def read(bundle: Path, relative: str, errors: list[str]) -> str:
    try:
        return (bundle / relative).read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        errors.append(f"missing or unreadable repair card {relative}: {exc}")
        return ""


def require(text: str, relative: str, phrases: dict[str, str], errors: list[str]) -> None:
    haystack = normalized(text)
    for phrase, label in phrases.items():
        if normalized(phrase) not in haystack:
            errors.append(f"{relative} lacks {label}: {phrase}")


def check_identity(bundle: Path, errors: list[str]) -> None:
    identity = read(bundle, IDENTITY, errors)
    require(identity, IDENTITY, {
        "A canonical RataHQ `SubjectId` denotes exactly one actual human": "one-human referent",
        "one human is intended to have at most one active canonical `SubjectId`": "human uniqueness intent",
        "provisional`, `suspected-duplicate`, and `contested`": "epistemic uncertainty states",
        "a possible integrity defect to investigate and repair": "duplicate disposition",
        "never, by suspicion alone, evidence of fraud": "non-adverse uncertainty",
        "Canonical merge": "merge lifecycle",
        "Erroneous-merge split": "split lifecycle",
        "invalidates every graph view, projection, standing, rating": "derived invalidation",
        "presentation aliases": "pseudonym privacy",
        "does not authorize an ambient dossier": "anti-dossier boundary",
    }, errors)
    current_roots = (
        "vision", "architecture", "passport", "trust", "evidence", "rating",
        "ontology", "applications", "governance", "operations",
    )
    forbidden = (
        "identity context is not a claim of one biological human",
        "a person may retain multiple deliberately unlinked contexts",
        "one subjectid names one identity context, not necessarily one human",
        "multiple deliberately unlinked identity contexts remain legitimate",
    )
    for root_name in current_roots:
        root = bundle / root_name
        if not root.exists():
            continue
        for path in root.rglob("*.md"):
            body = normalized(path.read_text(encoding="utf-8"))
            for phrase in forbidden:
                if phrase in body:
                    errors.append(
                        f"{path.relative_to(bundle)} retains superseded identity doctrine: {phrase}"
                    )


def check_membership(bundle: Path, errors: list[str]) -> None:
    identity = read(bundle, IDENTITY, errors)
    registry = read(bundle, REGISTRY, errors)
    decision = read(bundle, DECISION, errors)
    require(identity, IDENTITY, {
        "one person may have memberships in many applications": "many memberships per human",
        "one active membership binds exactly one `SubjectId` to exactly one `ApplicationId`": "membership cardinality",
        "one (`SubjectId`, `ApplicationId`) pair has at most one active membership": "pair uniqueness",
        "one active exact `ExternalPrincipalRef` or `ApplicationAccountRef` resolves to at most one `SubjectId`": "principal uniqueness",
        "OAuth and direct signup both enter one explicit `create-or-bind-membership` ceremony": "shared signup/binding lifecycle",
        "Create provisional person": "provisional signup branch",
        "Quarantine possible duplicate": "duplicate quarantine branch",
        "There is no normative `InstallationId` aggregate": "installation rejection",
    }, errors)
    require(registry, REGISTRY, {
        "Every application record has": "registry record",
        "exactly one owning `TenantId`": "application tenant cardinality",
        "system-created singleton tenant": "standalone tenancy",
    }, errors)
    require(decision, DECISION, {
        "Every `ApplicationId` resolves to exactly one owning `TenantId`": "integration tenant cardinality",
        "A product offered to several tenants registers a distinct tenant-owned `ApplicationId` per tenant": "multi-tenant product representation",
        "rejected independent `InstallationId` model": "integration installation rejection",
        "OAuth binding and direct signup enter the same governed application-membership lifecycle": "integration membership lifecycle",
    }, errors)
    combined = normalized("\n".join((identity, registry, decision)))
    for phrase in (
        "one application may have many tenant installations",
        "application/tenant/installation/environment/client",
        "caller-selected tenant",
        "oauth callback proves a new human",
    ):
        if phrase in combined:
            errors.append(f"membership/application model contains prohibited shortcut: {phrase}")


def check_operation_oauth(bundle: Path, errors: list[str]) -> None:
    operation = read(bundle, OPERATION, errors)
    oauth = read(bundle, OAUTH, errors)
    require(operation, OPERATION, {
        "exactly one canonical **`Operation` aggregate**": "singular operation",
        "sole owner": "operation owner",
        "One normative state model": "normative lifecycle",
        "effect-commit-pending": "irreversible boundary phase",
        "external-effect-unknown": "external uncertainty",
        "There is no `cancelled-after-effect`": "post-effect cancellation prohibition",
        "`accepted`, `blocked`, and `partially-complete` are not independent Operation states": "rival state rejection",
        "minimum non-reconstructive Operation tombstone": "operation erasure/tombstone",
        "target aggregate revision": "transaction/domain link",
    }, errors)
    require(oauth, OAUTH, {
        "owns the complete OAuth delegation lifecycle": "OAuth lifecycle owner",
        "`OAuthClient`": "client aggregate",
        "`AuthorizationTransaction` including PAR": "PAR aggregate",
        "`ConsentDecision`": "consent aggregate",
        "`AuthorizationGrant`": "grant aggregate",
        "`AuthorizationCode`": "code aggregate",
        "`AccessTokenRecord`": "token aggregate",
        "`RefreshTokenFamily`": "refresh aggregate",
        "PAR acceptance": "PAR revalidation cut",
        "Rendering and approval": "approval revalidation cut",
        "Authorization-code issuance and redemption": "code cut",
        "Access-token issuance and refresh": "token/refresh cut",
        "Introspection": "introspection cut",
        "6. **Protected effect:** the resource/domain owner validates": "effect cut",
        "OIDC relying-party and OAuth authorization-server separation": "role separation",
        "Human duplicate/merge/split correction": "identity correction disposition",
    }, errors)


def check_event_evolution(bundle: Path, errors: list[str]) -> None:
    event = read(bundle, EVENT, errors)
    evolution = read(bundle, EVOLUTION, errors)
    require(event, EVENT, {
        "The canonical `DomainEventId` is an internal audit and outbox coordinate": "internal event identity",
        "It is never placed in a public envelope": "internal ID nondisclosure",
        "CloudEvents uniqueness is the tuple **(`source`, `id`)**": "CloudEvents uniqueness scope",
        "Two-recipient fan-out": "non-correlation fixture",
        "`subscription_id`": "subscription coordinate",
        "`delivery_id`": "delivery coordinate",
        "Exact HTTP message-signature profile": "signature profile",
        "Public target reconstruction": "target reconstruction",
        "Signing metadata, rotation, revocation, and compromise": "key metadata lifecycle",
        "Hostile destination and SSRF contract": "endpoint validation",
        "classified at connection time": "connection-time address check",
        "redirects are never followed": "redirect prohibition",
        "Independent lifecycle/control-notice channel": "separate notice channel",
        "Ordinary event quota exhaustion": "protected notice capacity",
        "expired-unacknowledged": "notice expiry/remedy state",
    }, errors)
    require(evolution, EVOLUTION, {
        "Problem type or machine error code": "error compatibility",
        "Retry and backoff": "retry compatibility",
        "Event acknowledgement": "ack compatibility",
        "Event subscription negotiation": "event opt-in",
        "Privacy or authority tightening": "security-tightening classification",
        "Deprecation and emergency retirement": "emergency retirement",
        "There is no indefinite per-operation, per-event, or per-person compatibility history": "finite record history",
        "A non-reconstructive tombstone contains no canonical `SubjectId`": "non-reconstruction contract",
    }, errors)


def check_review(bundle: Path, errors: list[str]) -> None:
    recon = read(bundle, RECONCILIATION, errors)
    review = read(bundle, REVIEW, errors)
    research = read(bundle, RESEARCH, errors)
    ledger = read(bundle, LEDGER, errors)
    if review:
        digest = hashlib.sha256(review.encode("utf-8")).hexdigest()
        if digest != REVIEW_SHA256:
            errors.append(f"{REVIEW} SHA-256 mismatch: {digest}")
        if len(review.splitlines()) != 329:
            errors.append(f"{REVIEW} must contain exactly 329 lines")
        if "b9a542c6e27ffdd468ac398b2468b723027e353f" not in review:
            errors.append(f"{REVIEW} does not bind the exact reviewed commit")
    for finding in ("IP-B01", "IP-M01", "IP-M02", "IP-M03", "IP-M04", "IP-M05", "IP-M06", "IP-m01"):
        if recon.count(f"| {finding} |") != 1:
            errors.append(f"{RECONCILIATION} must disposition {finding} exactly once")
    for note in ("IP-N01", "IP-N02", "IP-N03", "IP-N04"):
        if recon.count(f"| {note} |") != 1:
            errors.append(f"{RECONCILIATION} must retain {note} exactly once")
    require(research, RESEARCH, {
        "agent-reported full-text reads with synthesis-only provenance": "honest reader evidence",
        "raw reader transcripts, PDF digests and page spans were not retained": "missing-artifact disclosure",
        "38 unique verified arXiv records": "exact candidate accounting",
    }, errors)
    require(ledger, LEDGER, {
        "agent reported full text": "qualified reader rows",
        "raw transcript/page record absent": "reader limitation rows",
        "38/38 unique arXiv IDs accounted for": "exact ledger accounting",
    }, errors)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle", type=Path)
    parser.add_argument(
        "--check",
        choices=("identity", "membership", "operation-oauth", "event-evolution", "review", "all"),
        default="all",
    )
    args = parser.parse_args()
    errors: list[str] = []
    if args.check in {"identity", "all"}:
        check_identity(args.bundle, errors)
    if args.check in {"membership", "all"}:
        check_membership(args.bundle, errors)
    if args.check in {"operation-oauth", "all"}:
        check_operation_oauth(args.bundle, errors)
    if args.check in {"event-evolution", "all"}:
        check_event_evolution(args.bundle, errors)
    if args.check in {"review", "all"}:
        check_review(args.bundle, errors)
    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    if args.check in {"identity", "all"}:
        print("HUMAN IDENTITY MODEL: complete")
    if args.check in {"membership", "all"}:
        print("APPLICATION MEMBERSHIP MODEL: complete")
    if args.check in {"operation-oauth", "all"}:
        print("OPERATION AND OAUTH LIFECYCLES: complete")
    if args.check in {"event-evolution", "all"}:
        print("EVENT AND EVOLUTION MODEL: complete")
    if args.check in {"review", "all"}:
        print("INTEGRATION REPAIR REVIEW RECORD: reconciled")
    if args.check == "all":
        print("INTEGRATION PROTOCOL SEMANTIC REPAIR: complete")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
