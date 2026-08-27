#!/usr/bin/env python3
"""Textual and cross-card alarms for the identity/integration repair.

These checks prove only that a declared inventory of current normative consumers
contains the reviewed contracts and no known contradiction sentinel. They do not
prove biological uniqueness, semantic coherence, protocol correctness, security,
interoperability, implementation, deployment, or production fitness. Independent
exact-commit review remains the semantic-closure gate.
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
AUTH_CRYPTO = "architecture/authentication-and-cryptographic-stack-decision.md"
SESSION = "architecture/authentication-session-and-recovery.md"
AUTHORITATIVE_STATE = "architecture/authoritative-state-and-lifecycle.md"
AUTHORITY_PLANES = "architecture/authority-state-and-computation-planes.md"
SYSTEM_MAP = "architecture/system-context-and-module-map.md"
MODULE_CATALOG = "architecture/module-interface-catalog.md"
PERSISTENCE = "architecture/authoritative-persistence-and-transaction-decision.md"
CONSISTENCY = "architecture/consistency-and-failure-model.md"
SCENARIOS = "trust/architecture-stress-scenarios.md"
REENTRY = "trust/re-entry-after-exit.md"
VOCABULARY = "vision/vocabulary.md"
DATA_GOVERNANCE = "operations/data-governance-residency-and-lifecycle.md"
RESEARCH = "prior-art/api-event-and-versioning-research.md"
LEDGER = "references/integration-protocol-arxiv-search-ledger-2026-08-28.md"

OLD_RECONCILIATION = "prior-art/integration-protocol-review-b9a542c-reconciliation.md"
OLD_REVIEW = "references/ratahq-okf-0.2-integration-protocol-cold-review-b9a542c.md"
OLD_REVIEW_SHA256 = "55d2493b7366f82fbd4548efd4ecf3b3f3438e481a96d2bb3edd2b4ffd947103"
OLD_REVIEW_COMMIT = "b9a542c6e27ffdd468ac398b2468b723027e353f"
OLD_FINDINGS = ("IP-B01", "IP-M01", "IP-M02", "IP-M03", "IP-M04", "IP-M05", "IP-M06", "IP-m01")
OLD_NOTES = ("IP-N01", "IP-N02", "IP-N03", "IP-N04")

FIP_RECONCILIATION = "prior-art/identity-integration-review-3a7db4e-reconciliation.md"
FIP_REVIEW = "references/ratahq-okf-0.2-identity-integration-cold-review-3a7db4e.md"
FIP_REVIEW_SHA256 = "102dfae0ba246db0523005905c6831d00a94f5fdf7cf10ea9f06a9ed3279525f"
FIP_REVIEW_COMMIT = "3a7db4e8adccf1b8c579157e127cd1e3dbebe3f0"
FIP_FINDINGS = ("FIP-B01", "FIP-M01", "FIP-M02", "FIP-M03", "FIP-M04", "FIP-m01", "FIP-m02", "FIP-m03")
FIP_NOTES = ("FIP-N01", "FIP-N02", "FIP-N03", "FIP-N04", "FIP-N05")

RIR_RECONCILIATION = "prior-art/final-identity-integration-review-7f2351b-reconciliation.md"
RIR_REVIEW = "references/ratahq-okf-0.2-final-identity-integration-cold-review-7f2351b.md"
RIR_REVIEW_SHA256 = "3d3fdb40d9b62db6357a92632f7f6507d0815c202d5faad663ea724b0b3c4a04"
RIR_REVIEW_COMMIT = "7f2351bbbef5028b0c7a2d5f62111573f28aa3e1"
RIR_FINDINGS = ("RIR-M01", "RIR-M02", "RIR-M03", "RIR-M04", "RIR-m01", "RIR-m02", "RIR-m03")
RIR_NOTES = ("RIR-N01", "RIR-N02", "RIR-N03", "RIR-N04", "RIR-N05")


# FIP-M04's declared reviewable inventory. A card that starts making one of
# these normative claims must be added here in the same change.
NORMATIVE_CONSUMERS: dict[str, tuple[str, ...]] = {
    "operation-state": (
        OPERATION, DECISION, CONTRACT, SYSTEM_MAP, MODULE_CATALOG,
        PERSISTENCE, CONSISTENCY, SCENARIOS, AUTHORITATIVE_STATE,
    ),
    "oauth-principal-variants": (
        OAUTH, AUTH_CRYPTO, DECISION, CONTRACT, SYSTEM_MAP, MODULE_CATALOG,
        AUTHORITATIVE_STATE,
    ),
    "membership-and-application-owner": (
        IDENTITY, SESSION, REGISTRY, DECISION, VOCABULARY,
        AUTHORITATIVE_STATE, MODULE_CATALOG, AUTHORITY_PLANES, REENTRY,
    ),
    "event-enrollment": (EVENT, EVOLUTION, CONTRACT, DECISION),
    "event-gap-and-cursor": (EVENT, EVOLUTION, CONTRACT, DECISION, PERSISTENCE),
    "control-notice-profile": (EVENT, CONTRACT, EVOLUTION, DATA_GOVERNANCE, DECISION),
}

ACTIVE_ROOTS = (
    "vision", "architecture", "passport", "trust", "evidence", "rating",
    "ontology", "applications", "governance", "operations",
)


def normalized(text: str) -> str:
    return re.sub(r"\s+", " ", text.lower()).strip()


def read(bundle: Path, relative: str, errors: list[str]) -> str:
    try:
        return (bundle / relative).read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        errors.append(f"missing or unreadable repair card {relative}: {exc}")
        return ""


def read_repo(bundle: Path, relative: str, errors: list[str]) -> str:
    try:
        return (bundle.parent / relative).read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        errors.append(f"missing or unreadable repository artifact {relative}: {exc}")
        return ""


def require(text: str, relative: str, phrases: dict[str, str], errors: list[str]) -> None:
    haystack = normalized(text)
    for phrase, label in phrases.items():
        if normalized(phrase) not in haystack:
            errors.append(f"{relative} lacks {label}: {phrase}")


def forbid(text: str, relative: str, phrases: tuple[str, ...], label: str, errors: list[str]) -> None:
    haystack = normalized(text)
    for phrase in phrases:
        if normalized(phrase) in haystack:
            errors.append(f"{relative} contains {label}: {phrase}")


def inventory_texts(bundle: Path, name: str, errors: list[str]) -> dict[str, str]:
    return {relative: read(bundle, relative, errors) for relative in NORMATIVE_CONSUMERS[name]}


def active_markdown(bundle: Path):
    for root_name in ACTIVE_ROOTS:
        root = bundle / root_name
        if root.exists():
            yield from root.rglob("*.md")


def discover_token_consumers(
    bundle: Path,
    tokens: tuple[str, ...],
    inventory_name: str,
    label: str,
    errors: list[str],
) -> None:
    """Alarm when a high-signal normative token appears outside its reviewed inventory.

    This is deliberately an occurrence alarm, not a claim that every semantic
    consumer can be found textually. Independent review remains required.
    """
    declared = set(NORMATIVE_CONSUMERS[inventory_name])
    for path in active_markdown(bundle):
        text = path.read_text(encoding="utf-8")
        if any(token in text for token in tokens):
            relative = str(path.relative_to(bundle))
            if relative not in declared:
                errors.append(
                    f"{relative} contains {label} marker but is absent from "
                    f"the reviewed {inventory_name} inventory"
                )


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
    forbidden = (
        "identity context is not a claim of one biological human",
        "a person may retain multiple deliberately unlinked contexts",
        "one subjectid names one identity context, not necessarily one human",
        "multiple deliberately unlinked identity contexts remain legitimate",
    )
    for path in active_markdown(bundle):
        body = normalized(path.read_text(encoding="utf-8"))
        for phrase in forbidden:
            if phrase in body:
                errors.append(f"{path.relative_to(bundle)} retains superseded identity doctrine: {phrase}")


def check_membership(bundle: Path, errors: list[str]) -> None:
    texts = inventory_texts(bundle, "membership-and-application-owner", errors)
    identity, registry = texts[IDENTITY], texts[REGISTRY]
    require(identity, IDENTITY, {
        "one person may have memberships in many applications": "many memberships per human",
        "one active membership binds exactly one `SubjectId` to exactly one `ApplicationId`": "membership cardinality",
        "one (`SubjectId`, `ApplicationId`) pair has at most one active membership": "pair uniqueness",
        "one active exact `ExternalPrincipalRef` or `ApplicationAccountRef` resolves to at most one `SubjectId`": "principal uniqueness",
        "OAuth and direct signup both enter one explicit `create-or-bind-membership` ceremony": "shared signup/binding lifecycle",
        "internal canonical `MembershipId`": "canonical internal membership name",
        "Applications never receive `MembershipId`": "internal membership nondisclosure",
        "`ApplicationMembershipHandle` scoped to that one `ApplicationId`": "public membership handle",
        "that application's one immutable owning `TenantId`": "membership owner immutability",
        "tenant-change successor application requires an expressly rebound membership": "successor membership rule",
        "There is no normative `InstallationId` aggregate": "installation rejection",
        "## Normative ApplicationMembership lifecycle": "normative membership lifecycle",
        "Identity is the sole lifecycle owner": "singular lifecycle owner",
        "The complete membership state set is": "closed state inventory",
        "pair-reserving states": "pair-reserving state class",
        "The only legal state transitions are": "legal transition inventory",
        "reactivate** is only `suspended -> active|restricted`": "reactivation boundary",
        "Create** is disjoint": "create/reactivate separation",
        "always creates a successor with fresh ID, handle, epochs, proofs, grants, subscriptions, and projections": "terminal successor rule",
        "cannot reactivate; the old membership contributes no authority": "terminal non-reactivation",
        "Every accepted material transition advances `membership_epoch`": "membership epoch advance",
        "also advances `binding_epoch`": "binding epoch advance",
        "dependency manifest must exhaustively": "dependent-authority fencing",
        "Restore reconciles the highest authoritative person/membership/binding/application epochs and all tombstones before serving": "restore reconciliation",
        "cannot lower an epoch, turn a terminal state pair-reserving": "restore terminal non-resurrection",
    }, errors)
    require(texts[VOCABULARY], VOCABULARY, {
        "opaque internal `MembershipId`": "canonical membership vocabulary",
        "`ApplicationMembershipHandle` exposed only when one application": "public handle vocabulary",
    }, errors)
    require(registry, REGISTRY, {
        "exactly one immutable owning tenant for the full lifetime of its `ApplicationId`": "identifier-lifetime owner immutability",
        "An application identifier is never moved to a different tenant": "no owner mutation",
        "registers a successor `ApplicationId` under the new tenant": "successor application transition",
        "old identifiers, grants, tokens, handles, subscriptions and idempotency coordinates never become valid for the successor": "predecessor non-authority",
        "tenant change always creates a successor `ApplicationId`; it never mutates `ApplicationId -> TenantId`": "tenant-change exact rule",
    }, errors)
    require(texts[AUTHORITATIVE_STATE], AUTHORITATIVE_STATE, {
        "Every `ApplicationId` belongs immutably to exactly one canonical non-null `TenantId`": "state inventory immutability",
        "A tenant change creates a new successor `ApplicationId`": "state inventory succession",
    }, errors)
    require(texts[DECISION], DECISION, {
        "Every `ApplicationId` resolves to exactly one owning `TenantId`": "integration tenant cardinality",
        "A product offered to several tenants registers a distinct tenant-owned `ApplicationId` per tenant": "multi-tenant product representation",
        "rejected independent `InstallationId` model": "integration installation rejection",
        "`MembershipId`": "integration internal membership name",
        "`ApplicationMembershipHandle`": "integration public membership handle",
        "Identity—not Registry—is the singular owner of the `ApplicationMembership` aggregate": "decision singular membership owner",
        "exact pair-reserving states are `provisional`, `active`, `restricted`, `suspended`, and `leaving`": "decision pair-reserving states",
        "Only `suspended` may reactivate": "decision reactivation boundary",
        "A terminal ID/handle never becomes current": "decision terminal non-reuse",
        "post-terminal rejoin creates a fresh successor membership and handle": "decision successor rule",
    }, errors)
    require(texts[AUTHORITY_PLANES], AUTHORITY_PLANES, {
        "registry owns tenant and application registration": "planes registry scope",
        "it owns no human `ApplicationMembership` or membership mutation": "planes Registry non-ownership",
        "identity owns `SubjectId`, the `ApplicationMembership` aggregate keyed by `MembershipId`": "planes Identity ownership",
        "every person, membership, and binding lifecycle transition": "planes lifecycle ownership",
    }, errors)
    require(texts[MODULE_CATALOG], MODULE_CATALOG, {
        "It owns no human `ApplicationMembership`": "catalog Registry non-ownership",
        "complete `ApplicationMembership` aggregate keyed by internal `MembershipId`": "catalog Identity ownership",
        "monotonic membership/binding epochs": "catalog epochs",
        "disjoint suspend/reactivate versus terminal successor creation": "catalog create/reactivate separation",
        "Only a nonterminal `suspended` membership may reactivate": "catalog reactivation boundary",
        "Terminal membership IDs/handles never become current": "catalog terminal non-reuse",
    }, errors)
    require(texts[AUTHORITATIVE_STATE], AUTHORITATIVE_STATE, {
        "Identity is the only writer": "state singular membership writer",
        "One pair-reserving `ApplicationMembership` binds one `SubjectId` to one `ApplicationId`": "state pair reservation",
        "Registry owns no human membership": "state Registry non-ownership",
        "terminated`, `superseded`, and `tombstoned` are terminal": "state terminal states",
        "A post-terminal rejoin creates a fresh successor": "state successor rule",
        "terminal membership cannot return to a pair-reserving state": "state restore non-resurrection",
    }, errors)
    require(texts[SESSION], SESSION, {
        "consumes, but never mutates, Identity's normative membership state and epochs": "session consumes Identity state",
        "A `suspended -> active|restricted` reactivation is an Identity command": "session reactivation boundary",
        "terminal states cannot reactivate": "session terminal non-reactivation",
        "Every membership or binding epoch change rejects an old authentication fact": "session epoch invalidation",
        "A successor membership": "session successor boundary",
        "no session is rebound": "session no-rebind rule",
    }, errors)
    require(texts[REENTRY], REENTRY, {
        "always a new successor `ApplicationMembership` with a fresh `MembershipId` and `ApplicationMembershipHandle`": "re-entry successor identity",
        "it is never membership reactivation": "re-entry non-reactivation",
        "Exit-terminal memberships never reactivate": "re-entry terminal non-resurrection",
        "Membership **reactivation** is reserved for the reversible `suspended -> active|restricted` transition": "re-entry reactivation boundary",
        "Old identifiers remain protected historical coordinates": "re-entry predecessor fencing",
    }, errors)
    discover_token_consumers(
        bundle, ("ApplicationMembership",),
        "membership-and-application-owner", "ApplicationMembership", errors,
    )
    for path in active_markdown(bundle):
        if "ApplicationMembershipId" in path.read_text(encoding="utf-8"):
            errors.append(f"{path.relative_to(bundle)} invents forbidden membership type ApplicationMembershipId")
    for relative, text in texts.items():
        forbid(text, relative, (
            "`ApplicationId -> TenantId` may change",
            "the same `ApplicationId` moves to the new tenant",
            "transfer reuses the existing `ApplicationId`",
            "predecessor credentials remain valid for the successor",
            "registry owns human `applicationmembership`",
            "registry and identity co-own `applicationmembership`",
            "registry is a second writer for `applicationmembership`",
            "create and reactivate are the same operation",
            "terminated membership may reactivate",
            "terminal membership handle may be reused",
            "restore may reactivate a terminal membership",
            "restore may resurrect a terminated membership",
        ), "mutable application-owner semantics", errors)
    combined = normalized("\n".join(texts.values()))
    for phrase in (
        "one application may have many tenant installations",
        "application/tenant/installation/environment/client",
        "caller-selected tenant",
        "oauth callback proves a new human",
    ):
        if phrase in combined:
            errors.append(f"membership/application model contains prohibited shortcut: {phrase}")

    require(texts[DECISION], DECISION, {
        "every external application-API request resolves one exact registered application": "scoped external request shell",
        "Every application-mediated durable record carries the immutable application/tenant/environment coordinates": "scoped mediated-record shell",
        "only the client, principal, membership, grant or recipient coordinates applicable to its owner and operation": "applicable optional coordinates",
        "Canonical person, source, constitutional, root/genesis and continuing control-obligation records retain their own authority shape": "non-application authority shapes",
    }, errors)
    consistency = read(bundle, CONSISTENCY, errors)
    require(consistency, CONSISTENCY, {
        "one-human canonical intent with explicit provisional/suspected-duplicate/merge/split dispositions": "restore one-human dispositions",
        "exact external-principal and membership uniqueness": "restore membership uniqueness",
        "cross-application handle/alias non-correlation": "restore scoped-handle privacy",
    }, errors)
    forbid(texts[DECISION], DECISION, (
        "every request and durable record carries application, tenant, environment, client and grant",
        "every durable record requires a clientid and grant",
    ), "universal application-shell slogan", errors)
    forbid(consistency, CONSISTENCY, (
        "subjectid plurality/non-correlation",
        "subjectid plurality and non-correlation",
        "restore verifies subjectid plurality",
    ), "superseded restore doctrine", errors)


def check_operation_oauth(bundle: Path, errors: list[str]) -> None:
    operations = inventory_texts(bundle, "operation-state", errors)
    oauths = inventory_texts(bundle, "oauth-principal-variants", errors)
    operation, oauth = operations[OPERATION], oauths[OAUTH]
    require(operation, OPERATION, {
        "exactly one canonical **`Operation` aggregate**": "singular operation",
        "sole owner": "operation owner",
        "One normative state model": "normative lifecycle",
        "`registered`": "registered phase",
        "`evaluating`": "evaluating phase",
        "`effect-commit-pending`": "irreversible-boundary phase",
        "`effect-committed`": "committed phase",
        "`post-effect`": "post-effect phase",
        "`reconciling`": "reconciling phase",
        "`terminal`": "terminal phase",
        "`not-attempted`": "not-attempted knowledge",
        "`not-committed`": "not-committed knowledge",
        "`commit-in-flight`": "commit-in-flight knowledge",
        "`external-effect-unknown(effect-id)`": "external-effect uncertainty",
        "`indeterminate(recovery-reference)`": "indeterminate knowledge",
        "`rejected-before-effect(reason)`": "rejected final outcome",
        "`cancelled-before-effect`": "cancelled final outcome",
        "`superseded-before-effect(successor-operation)`": "superseded final outcome",
        "`expired-before-effect`": "expired final outcome",
        "The canonical operation resource exposes `phase`, `effect_knowledge`, `final_outcome`": "canonical public fields",
        "`accepted`, `blocked`, and `partially-complete` are not independent Operation states": "rival-state rejection",
        "`cancellation-requested` is the sole canonical cancellation annotation": "canonical cancellation annotation",
        "minimum non-reconstructive Operation tombstone": "operation tombstone",
        "target aggregate revision": "transaction/domain link",
    }, errors)
    require(operations[DECISION], DECISION, {
        "does not restate an Operation enum or transition table": "no decision-local enum",
        "sole authority for the exact `phase`, `effect_knowledge`, `final_outcome`": "operation authority link",
        "partial completion is a derived parent-batch summary rather than a writable Operation state": "batch projection",
    }, errors)
    require(operations[CONTRACT], CONTRACT, {
        "authoritative `phase`, `effect_knowledge`, `final_outcome`": "API canonical fields",
        "compact `status`, when needed, is only the total derived projection": "API projection rule",
        "`partially-complete` is permitted only as the derived summary": "API batch-only partial",
        "canonical `cancellation-requested` annotation": "API cancellation annotation",
    }, errors)
    require(operations[SYSTEM_MAP], SYSTEM_MAP, {
        "one authoritative command `Operation` aggregate": "system-map singular operation",
        "phase/effect/final result": "system-map canonical dimensions",
        "rival status derived from HTTP/queue/worker state": "system-map rival rejection",
    }, errors)
    require(operations[MODULE_CATALOG], MODULE_CATALOG, {
        "one authoritative `Operation` aggregate": "module-catalog singular operation",
        "phase, effect knowledge, final outcome": "module-catalog canonical dimensions",
        "neither keeps a rival operation status": "module-catalog rival rejection",
    }, errors)
    require(operations[PERSISTENCE], PERSISTENCE, {
        "one authoritative [`Operation`]": "persistence singular operation",
        "canonical phase, effect knowledge and final outcome": "persistence canonical dimensions",
        "one writable operation/idempotency authority": "persistence singular writer",
        "map into the canonical Operation fields rather than becoming a second state machine": "persistence observation mapping",
    }, errors)
    require(operations[CONSISTENCY], CONSISTENCY, {
        "one canonical [`Operation`]": "consistency singular operation",
        "sole owner of this aggregate": "consistency singular owner",
        "does not persist a rival operation status": "consistency rival rejection",
    }, errors)
    require(operations[SCENARIOS], SCENARIOS, {
        "canonical `cancellation-requested` annotation": "scenario canonical cancellation",
        "not a phase, final outcome or compact status": "scenario annotation classification",
    }, errors)
    require(operations[AUTHORITATIVE_STATE], AUTHORITATIVE_STATE, {
        "Application command `Operation` | Application command, query, and event": "state Operation owner row",
        "One aggregate owns idempotency, phase, effect knowledge and final outcome": "state singular Operation",
        "HTTP, polling, worker and batch labels are projections only": "state rival-state rejection",
        "Operation's `phase`, `effect_knowledge`, and optional terminal `final_outcome`": "state canonical dimensions",
        "not a separate `accepted/running/failed` protocol state": "state no second lifecycle",
    }, errors)
    rival_operation = (
        "`commit-unknown`",
        "`post-commit-processing`",
        "`awaiting-external-effect`",
        "`cancellation-requested-after-effect`",
        "authoritative Operation phases are `admission`",
        "authoritative phases are `admission`, `reserved`, `committing`",
        "`commit-unknown`, `committed`, `post-commit-processing`",
        "`awaiting-external-effect`, `external-effect-unknown`, and `terminal`",
        "Operation states are `accepted`, `running`, `blocked`, `partially-complete`",
        "operation resource states are `accepted`, `running`, `blocked`",
        "canonical status cancellation-requested-after-effect",
    )
    for relative, text in operations.items():
        forbid(text, relative, rival_operation, "rival Operation vocabulary", errors)

    require(oauth, OAUTH, {
        "exactly two disjoint authorization families": "two principal families",
        "human delegation": "human variant",
        "subjectless workload authority": "workload variant",
        "`WorkloadPrincipal`": "workload principal aggregate",
        "`WorkloadMandateDecision`": "workload mandate aggregate",
        "`WorkloadAuthorizationGrant`": "workload grant aggregate",
        "`ClientCredentialsTransaction`": "client-credentials transaction aggregate",
        "`WorkloadMandateDecision` | Authority, policy, and grants": "workload mandate owner row",
        "`WorkloadAuthorizationGrant` | Authority, policy, and grants | The subjectless variant": "workload grant owner row",
        "`ClientCredentialsTransaction` | Authority, policy, and grants": "client-credentials owner row",
        "`AccessTokenRecord`": "tagged access-token aggregate",
        "`human-delegation(AuthorizationGrantId, SubjectId)`": "human token tag",
        "`workload-authority(WorkloadAuthorizationGrantId, WorkloadPrincipalId)`": "workload token tag",
        "Authority, policy, and grants module** owns every authorization transaction": "OAuth aggregate owner",
        "Tenant and application registry owns client and workload-principal registration": "registry boundary",
        "Resource/domain owners alone own the authoritative API action": "effect owner",
        "Workload authorization grant | `active`, `restricted`, `suspended`, `contested`, `incident-held`": "workload grant lifecycle",
        "Subjectless-workload issuance and current-authority cuts": "workload cut section",
        "Mandate and grant creation": "mandate/grant cut",
        "Client-credentials token request and issuance": "issuance cut",
        "Workload-token introspection and revocation": "introspection/revocation cut",
        "Workload protected read/effect": "protected-effect cut",
        "zero refresh families": "zero workload refresh cardinality",
        "No refresh token is issued": "no workload refresh issuance",
        "cannot convert, exchange, refresh or restore into each other": "variant non-conversion",
        "no `SubjectId`, nullable subject field, synthetic human": "no fake or nullable human",
        "that human's explicit `ConsentDecision`": "human consent-only authority",
        "ordinary human OAuth profile has no guardian, institutional or other substituted-consent mandate": "undefined human mandate refusal",
        "Human authorization transaction | `par-accepted`": "human transaction lifecycle row",
        "`completed` means the one authorization code was redeemed": "successful terminal disposition",
        "no terminal transaction can issue a code": "terminal no-code rule",
        "compare-and-set its `AuthorizationTransaction` from `code-issued` to terminal `completed`": "atomic parent completion",
        "A transaction can produce at most one code over its whole retained lifetime": "lifetime one-code invariant",
        "A restored `completed` transaction remains completed": "restore completed invariant",
        "every consumed code slot remain unusable": "restore code-slot invariant",
    }, errors)
    require(oauths[AUTH_CRYPTO], AUTH_CRYPTO, {
        "separate subjectless workload variant": "authentication workload variant",
        "`WorkloadMandateDecision` and `WorkloadAuthorizationGrant`": "authentication workload authority",
        "no fake/null `SubjectId`": "authentication no fake subject",
        "human consent or refresh family and cannot convert into human delegation": "authentication refresh/conversion refusal",
        "human OAuth authorization-server profile is consent-only": "authentication human consent-only",
        "terminates its parent `AuthorizationTransaction` as `completed`": "authentication successful completion",
        "terminal no-resurrection/no-second-code rules": "authentication no-second-code",
    }, errors)
    require(oauths[DECISION], DECISION, {
        "non-human profile is Client Credentials for a registered confidential client acting only under a pre-existing subjectless workload mandate and grant": "decision workload variant",
        "one explicit current subjectless workload grant": "decision explicit workload authority",
        "Workload tokens are short-lived and never receive refresh tokens": "decision no workload refresh",
        "Neither grant or token variant can convert or exchange into the other": "decision non-conversion",
        "introspection and every protected read/effect": "decision workload effect cut",
        "selected human-delegation profile is consent-only": "decision human consent-only",
        "`ConsentDecision` is the only selected human authority source": "decision exact human authority source",
        "makes its parent transaction terminal `completed`": "decision successful completion",
        "one code slot is permanently consumed and restore cannot issue a second code": "decision no-second-code",
    }, errors)
    require(oauths[CONTRACT], CONTRACT, {
        "exactly one applicable principal variant": "request principal union",
        "subjectless workload principal/grant": "request workload variant",
        "Client authentication alone is never authorization": "client-auth non-authority",
        "no fake/null `SubjectId` or membership": "contract no fake subject",
        "disjoint principal variants cannot convert": "contract non-conversion",
    }, errors)
    require(oauths[MODULE_CATALOG], MODULE_CATALOG, {
        "subjectless workload seam": "module workload seam",
        "`WorkloadMandateDecision`, `WorkloadAuthorizationGrant`, `ClientCredentialsTransaction`": "module workload aggregates",
        "zero workload refresh": "module no refresh",
        "fake/null-human rejection": "module fake-human refusal",
        "principal-variant conversion refusal": "module conversion refusal",
        "complete consent-only human OAuth-AS": "module human consent-only",
        "atomic successful `completed`/`redeemed` disposition": "module successful completion",
        "non-reusable one-code-slot history": "module no-second-code",
    }, errors)
    require(oauths[SYSTEM_MAP], SYSTEM_MAP, {
        "subjectless workload principals": "system-map workload principal",
        "subjectless workload mandates/grants/client-credentials transactions": "system-map workload authority",
        "disjoint human/workload OAuth transitions": "system-map variant separation",
        "canonical human's exact `ConsentDecision`": "system-map exact human consent",
        "issues one-use codes": "system-map one-code ceremony",
        "terminates the human authorization transaction as `completed`": "system-map successful completion",
    }, errors)
    require(oauths[AUTHORITATIVE_STATE], AUTHORITATIVE_STATE, {
        "workload scope binds a non-human `WorkloadPrincipal` and contains no subject or membership": "state workload subjectlessness",
        "Workload tokens have no refresh family or conversion to human delegation": "state refresh/conversion refusal",
    }, errors)
    rival_oauth = (
        "`WorkloadAccessTokenRecord`",
        "workload grants use a nullable `SubjectId`",
        "workload tokens bind a synthetic `SubjectId`",
        "workload requests require `SubjectId = null`",
        "client authentication alone creates a workload permit",
        "workload access tokens may receive refresh tokens",
        "workload grants may convert into human grants",
        "human grants may convert into workload grants",
        "human delegation uses consent/mandate",
        "human consent or mandate supports its authorizationgrant",
        "human mandate is an unnamed authority source",
        "a completed transaction may issue another code",
        "restore may return a completed transaction to code-issued",
    )
    for relative, text in oauths.items():
        forbid(text, relative, rival_oauth, "OAuth principal-role contradiction", errors)
    discover_token_consumers(
        bundle,
        ("ConsentDecision", "no-second-code", "one-code-slot"),
        "oauth-principal-variants", "human OAuth authority/lifecycle", errors,
    )


def check_event_evolution(bundle: Path, errors: list[str]) -> None:
    enrollment = inventory_texts(bundle, "event-enrollment", errors)
    gaps = inventory_texts(bundle, "event-gap-and-cursor", errors)
    notices = inventory_texts(bundle, "control-notice-profile", errors)
    require(enrollment[EVENT], EVENT, {
        "The canonical `DomainEventId` is an internal audit and outbox coordinate": "internal event identity",
        "It is never placed in a public envelope": "internal ID nondisclosure",
        "CloudEvents uniqueness is the tuple **(`source`, `id`)**": "CloudEvents uniqueness scope",
        "Two-recipient fan-out": "non-correlation fixture",
        "`subscription_id`": "subscription coordinate",
        "`delivery_id`": "delivery coordinate",
        "Exact HTTP message-signature profile": "signature profile",
        "Public target reconstruction": "target reconstruction",
        "classified at connection time": "connection-time address check",
        "redirects are never followed": "redirect prohibition",
        "Independent lifecycle/control-notice channel": "separate notice channel",
        "expired-unacknowledged": "notice expiry/remedy state",
    }, errors)
    require(enrollment[EVOLUTION], EVOLUTION, {
        "Problem type or machine error code": "error compatibility",
        "Retry and backoff": "retry compatibility",
        "Event acknowledgement": "ack compatibility",
        "Privacy or authority tightening": "security-tightening classification",
        "Deprecation and emergency retirement": "emergency retirement",
        "There is no indefinite per-operation, per-event, or per-person compatibility history": "finite record history",
        "A non-reconstructive tombstone contains no canonical `SubjectId`": "non-reconstruction contract",
    }, errors)
    enrollment_requirements = {
        EVENT: {
            "resolves it once against a governed catalog version and freezes the resulting explicit set and digest": "frozen event set",
            "A type defined later is never added automatically": "no future auto-enrollment",
            "no future-category enrollment capability is selected": "categorical enrollment decision",
        },
        EVOLUTION: {
            "wildcard resolves once to a versioned explicit approved set and never means future automatic enrollment": "evolution categorical rule",
            "Wildcard never denotes a live category": "no live wildcard",
            "No future-category enrollment capability is selected": "no future enrollment",
        },
        CONTRACT: {
            "Wildcard syntax is resolved once to that versioned explicit set and then frozen": "contract frozen wildcard",
            "a type defined later never joins automatically": "contract no future enrollment",
            "neither wildcard nor version negotiation auto-enrolls them": "contract negotiation refusal",
        },
        DECISION: {
            "Wildcard syntax resolves once against a governed catalog version and freezes that set and digest": "decision frozen wildcard",
            "A later-defined type is never enrolled automatically": "decision no future enrollment",
            "no future-category enrollment capability is selected": "decision categorical rule",
        },
    }
    for relative, phrases in enrollment_requirements.items():
        require(enrollment[relative], relative, phrases, errors)
    for relative, text in enrollment.items():
        forbid(text, relative, (
            "unless the contract already declared a safe wildcard class",
            "wildcard subscriptions automatically receive later event types",
            "future event types may join the frozen set automatically",
            "a wildcard denotes a live event category",
            "version negotiation may auto-enroll new event types",
        ), "future event auto-enrollment", errors)

    gap_requirements = {
        EVENT: {
            "public resource revision | Optional positive integer emitted as `ratahqrevision`": "resource revision",
            "Opaque random `ratahqstream` plus positive integer `ratahqsequence`, which must appear together": "stream and contiguous sequence",
            "there is no global order": "no global order",
            "Bound to application, subscription revision, approved event-set digest": "scoped cursor",
            "per-stream `contiguous_watermark`": "contiguous watermark",
            "must not advance over a missing, quarantined, or unresolved position": "no advance across gap",
            "returns a bounded page": "bounded catch-up",
            "`current-state` supplies": "current-state closure",
            "`tombstone` closes": "tombstone closure",
            "`unavailable` closes": "unavailable closure",
            "exact current binding": "current cursor binding",
            "under current authority": "current reconciliation authority",
        },
        CONTRACT: {
            "subscription-scoped public resource `ratahqrevision`": "contract resource revision",
            "`ratahqstream` and contiguous `ratahqsequence`": "contract stream/sequence",
            "there is no global order": "contract no global order",
            "opaque cursor plus per-stream contiguous watermarks and bounded typed items": "contract cursor/watermark",
            "neither server nor receiver advances the affected watermark": "contract no gap advance",
            "`current-state`, minimized `tombstone`, or non-enumerating `unavailable`": "contract terminal closure",
            "currently authorized": "contract current authorization",
        },
        DECISION: {
            "subscription-scoped public resource revision": "decision resource revision",
            "random stream alias and contiguous sequence together": "decision stream/sequence",
            "no global order exists": "decision no global order",
            "opaque cursor bound to the application, subscription revision": "decision scoped cursor",
            "per-stream contiguous watermarks": "decision watermarks",
            "neither server nor receiver advances that watermark": "decision no gap advance",
            "returns bounded pages": "decision bounded catch-up",
            "`current-state`, minimized `tombstone`, or non-enumerating `unavailable`": "decision terminal closure",
            "require current application/subscription/grant/purpose/resource/field/policy authority": "decision current authorization",
        },
        EVOLUTION: {
            "public resource revision, declared stream/sequence, cursor binding, contiguous-watermark, gap": "evolution observable coordinates",
            "There is no global order": "evolution no global order",
            "a cursor never advances across an unresolved gap": "evolution no gap advance",
            "retained catch-up is bounded and checked under current authorization": "evolution bounded authorized catch-up",
            "current-state, tombstone, or unavailable result": "evolution closure",
        },
        PERSISTENCE: {
            "a sequence gap blocks contiguous watermark advancement": "persistence no gap advance",
            "periodic durable scan closes missed-notification gaps": "persistence recovery scan",
        },
    }
    for relative, phrases in gap_requirements.items():
        require(gaps[relative], relative, phrases, errors)
    for relative, text in gaps.items():
        forbid(text, relative, (
            "event sequence provides a global order",
            "webhook arrival order is authoritative",
            "the cursor may advance across an unresolved gap",
            "unbounded catch-up is permitted",
            "historical authorization is sufficient for catch-up",
            "erased payload may be reconstructed for catch-up",
            "resource and stream coordinates are shared across subscriptions",
        ), "gap/cursor reconciliation contradiction", errors)

    notice_requirements = {
        EVENT: {
            "application delivery module is the sole owner and writer of a `ControlNoticeChannel`": "notice-channel singular owner",
            "generated independently of every `subscription_id`": "notice identity independence",
            "binds it immutably to exactly one `ApplicationId`, one environment, and one internal `FormerRecipientBindingId`": "immutable notice-channel binding",
            "registered independently of every ordinary application OAuth grant or client credential": "independent controller binding",
            "A retired channel and its `notice_channel_id` never reactivate or get reassigned": "terminal channel rule",
            "one stable, independently random, recipient-scoped `notice_id`": "stable notice identity",
            "Every HTTP attempt gets a fresh independently random `delivery_id`": "fresh notice attempt identity",
            "A control notice never uses the ordinary `ratahq-subscription-id` header": "ordinary-subscription routing rejection",
            "The signature label is exactly `ratahq-control-notice`": "notice signature label",
            "Notice-level durable inbox deduplication is (`source`, `notice_channel_id`, `notice_id`)": "notice inbox identity",
            "Attempt-level replay evidence is (`source`, `notice_channel_id`, `delivery_id`)": "notice attempt replay identity",
            "restore first reapplies channel and obligation expiry": "notice restore reconciliation",
            "never revives a retired channel or ordinary authority": "notice restore non-resurrection",
        },
        CONTRACT: {
            "independently owned `notice_channel_id`, stable `notice_id`, and fresh `delivery_id`": "contract notice identities",
            "distinct `ratahq-control-notice` profile": "contract distinct signature profile",
            "must omit `ratahq-subscription-id`": "contract subscription-header rejection",
            "control notices by (`source`, `notice_channel_id`, `notice_id`)": "contract notice inbox",
            "presence of exactly one of `ratahq-subscription-id` and `ratahq-notice-channel-id`": "contract shared-endpoint routing",
            "bound immutably to one application, environment, and former recipient": "contract channel binding",
            "restore without data-authority resurrection": "contract restore non-resurrection",
        },
        EVOLUTION: {
            "Control-notice channel or acknowledgement": "evolution notice compatibility row",
            "can never silently fall back to `subscription_id` or an ordinary data grant": "evolution routing/authority rejection",
            "immutable application/environment/former-recipient binding": "evolution channel binding",
            "exact signed-component order and tag": "evolution exact signature profile",
            "shared-endpoint discrimination": "evolution inbox routing",
            "restore behavior": "evolution restore contract",
        },
        DATA_GOVERNANCE: {
            "application delivery module owns that `ControlNoticeChannel`": "governance channel owner",
            "binds immutably to one application, environment, and former-recipient relation": "governance immutable binding",
            "independently of every `subscription_id`, grant, client, event, and disclosure receipt": "governance independent identity",
            "stable notice identity, fresh-attempt evidence": "governance notice/attempt identity",
            "Restore reapplies channel/obligation expiry": "governance restore reconciliation",
            "cannot revive a retired channel or ordinary data authority": "governance restore non-resurrection",
        },
        DECISION: {
            "application-delivery-owned `ControlNoticeChannel`": "decision channel owner",
            "bound immutably to application, environment and one internal former-recipient binding": "decision immutable binding",
            "unpredictable `notice_channel_id`, stable `notice_id`, fresh attempt `delivery_id`": "decision notice identities",
            "dedicated signed `ratahq-control-notice` profile": "decision signature profile",
            "`ratahq-subscription-id` is forbidden": "decision ordinary-subscription rejection",
            "Receiver inbox identity is (`source`, `notice_channel_id`, `notice_id`)": "decision inbox identity",
            "without making delivery unsigned": "decision signed fallback",
            "reviving ordinary authority": "decision restore non-resurrection",
        },
    }
    for relative, phrases in notice_requirements.items():
        require(notices[relative], relative, phrases, errors)
    for relative, text in notices.items():
        forbid(text, relative, (
            "control notices may be unsigned",
            "control notice uses `ratahq-subscription-id`",
            "control notice is routed through the ordinary subscription",
            "control notice is routed through `subscription_id`",
            "notice inbox is keyed only by `notice_id`",
            "notice channel may be rebound to another recipient",
            "restore may revive a retired notice channel",
            "restore may revive ordinary data authority",
        ), "control-notice identity/profile contradiction", errors)
    discover_token_consumers(
        bundle,
        ("ControlNoticeChannel", "notice_channel_id", "ratahq-notice-channel-id"),
        "control-notice-profile", "control-notice identity/profile", errors,
    )


def verify_review_artifact(
    review: str,
    relative: str,
    expected_sha: str,
    expected_lines: int,
    commit: str,
    verdict: str,
    count_phrases: tuple[str, ...],
    ids: tuple[str, ...],
    errors: list[str],
) -> None:
    if not review:
        return
    digest = hashlib.sha256(review.encode("utf-8")).hexdigest()
    if digest != expected_sha:
        errors.append(f"{relative} SHA-256 mismatch: {digest}")
    if len(review.splitlines()) != expected_lines:
        errors.append(f"{relative} must contain exactly {expected_lines} lines")
    require(review, relative, {commit: "exact reviewed commit", verdict: "rejected verdict"}, errors)
    for phrase in count_phrases:
        if phrase not in review:
            errors.append(f"{relative} lacks exact finding-count evidence: {phrase}")
    for finding_id in ids:
        count = len(re.findall(rf"^### {re.escape(finding_id)} —", review, flags=re.MULTILINE))
        if count != 1:
            errors.append(f"{relative} must contain exactly one heading for {finding_id}")


def verify_reconciliation(
    reconciliation: str,
    relative: str,
    ids: tuple[str, ...],
    line_count: int,
    digest: str,
    verdict: str,
    errors: list[str],
) -> None:
    require(reconciliation, relative, {
        f"{line_count} lines": "report line count",
        digest: "report SHA-256",
        verdict: "rejected verdict",
    }, errors)
    for finding_id in ids:
        if reconciliation.count(f"| {finding_id} |") != 1:
            errors.append(f"{relative} must disposition {finding_id} in exactly one table row")


def check_review(bundle: Path, errors: list[str]) -> None:
    old_recon = read(bundle, OLD_RECONCILIATION, errors)
    old_review = read(bundle, OLD_REVIEW, errors)
    fip_recon = read(bundle, FIP_RECONCILIATION, errors)
    fip_review = read(bundle, FIP_REVIEW, errors)
    rir_recon = read(bundle, RIR_RECONCILIATION, errors)
    rir_review = read(bundle, RIR_REVIEW, errors)
    verify_review_artifact(
        old_review, OLD_REVIEW, OLD_REVIEW_SHA256, 329, OLD_REVIEW_COMMIT,
        "not coherent enough to serve as the stable base",
        ("| Blocker | 1 | IP-B01 |", "| Major | 6 | IP-M01 through IP-M06 |",
         "| Minor | 1 | IP-m01 |", "| Note | 4 | IP-N01 through IP-N04 |"),
        OLD_FINDINGS + OLD_NOTES, errors,
    )
    verify_reconciliation(
        old_recon, OLD_RECONCILIATION, OLD_FINDINGS + OLD_NOTES, 329,
        OLD_REVIEW_SHA256, "Not ready for further technology selection", errors,
    )
    verify_review_artifact(
        fip_review, FIP_REVIEW, FIP_REVIEW_SHA256, 682, FIP_REVIEW_COMMIT,
        "Not ready to proceed to the next architecture phase",
        ("| Blocker | 1 | `FIP-B01` |", "| Major | 4 | `FIP-M01` through `FIP-M04` |",
         "| Minor | 3 | `FIP-m01` through `FIP-m03` |",
         "| Note / non-finding | 5 | `FIP-N01` through `FIP-N05` |"),
        FIP_FINDINGS + FIP_NOTES, errors,
    )
    verify_reconciliation(
        fip_recon, FIP_RECONCILIATION, FIP_FINDINGS + FIP_NOTES, 682,
        FIP_REVIEW_SHA256, "Not ready to proceed to the next architecture phase", errors,
    )
    verify_review_artifact(
        rir_review, RIR_REVIEW, RIR_REVIEW_SHA256, 708, RIR_REVIEW_COMMIT,
        "Not ready for the next conceptual-architecture phase",
        ("| Blocker | 0 | none |", "| Major | 4 | `RIR-M01` through `RIR-M04` |",
         "| Minor | 3 | `RIR-m01` through `RIR-m03` |",
         "| Note / non-finding | 5 | `RIR-N01` through `RIR-N05` |"),
        RIR_FINDINGS + RIR_NOTES, errors,
    )
    verify_reconciliation(
        rir_recon, RIR_RECONCILIATION, RIR_FINDINGS + RIR_NOTES, 708,
        RIR_REVIEW_SHA256, "Not ready for the next conceptual-architecture phase", errors,
    )
    plan = read_repo(bundle, "PLAN.md", errors)
    review_gate = read_repo(bundle, "gates/integration-protocol-repair/leaf-review-evidence.md", errors)
    forbid(plan, "PLAN.md", ("application/tenant/install/client resolution",), "unmarked superseded installation wording", errors)
    forbid(review_gate, "gates/integration-protocol-repair/leaf-review-evidence.md", ("each appear exactly once",), "overstated total-occurrence claim", errors)
    forbid(rir_recon, RIR_RECONCILIATION, (
        "inventories cover every current consumer",
        "checker covers every current consumer",
        "all semantic consumers are textually discoverable",
        "exhaustive semantic proof",
        "checker proves semantic closure",
    ), "consumer-coverage or semantic-proof overclaim", errors)
    research, ledger = read(bundle, RESEARCH, errors), read(bundle, LEDGER, errors)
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
        print("APPLICATION MEMBERSHIP MODEL: structurally consistent across declared consumers")
    if args.check in {"operation-oauth", "all"}:
        print("OPERATION AND OAUTH MODELS: structurally consistent across declared consumers")
    if args.check in {"event-evolution", "all"}:
        print("EVENT AND EVOLUTION MODEL: structurally consistent across declared consumers")
    if args.check in {"review", "all"}:
        print("REJECTED INTEGRATION REVIEWS: exact artifacts reconciled")
    if args.check == "all":
        print("INTEGRATION PROTOCOL TEXTUAL/STRUCTURAL ALARMS: pass (not semantic proof)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
