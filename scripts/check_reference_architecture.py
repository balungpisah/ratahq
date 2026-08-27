#!/usr/bin/env python3
"""Check structural contracts for the research-backed reference architecture.

This checker validates named architecture surfaces and selected contradiction
alarms. It does not establish semantic correctness, research validity, privacy,
attack resistance, or implementation readiness; those require immutable human
review and later empirical evidence.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path


FOUNDATIONS = (
    "architecture/architecture-principles.md",
    "architecture/authority-state-and-computation-planes.md",
    "architecture/module-interface-catalog.md",
    "architecture/control-metadata-bootstrap-and-recovery.md",
)
STATE = (
    "architecture/authoritative-state-and-lifecycle.md",
    "architecture/derivation-view-and-rebuild.md",
    "architecture/consistency-and-failure-model.md",
    "architecture/recipient-assurance-evidence-and-lifecycle.md",
)
PRIVACY = (
    "architecture/information-flow-and-disclosure-enforcement.md",
    "architecture/projection-and-selective-disclosure.md",
    "architecture/contextual-explanation-contract.md",
)
RESEARCH = (
    "prior-art/reference-architecture-research.md",
    "architecture/architecture-decision-and-validation-program.md",
    "trust/architecture-stress-scenarios.md",
)
ALL_CARDS = FOUNDATIONS + STATE + PRIVACY + RESEARCH

STATUS_FIELDS = (
    "normative_stability:",
    "mechanism_maturity:",
    "evidence_level:",
)


def normalized(text: str) -> str:
    return re.sub(r"\s+", " ", text.lower()).strip()


def read(bundle: Path, relative: str, errors: list[str]) -> str:
    path = bundle / relative
    try:
        return path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        errors.append(f"missing or unreadable reference-architecture card {relative}: {exc}")
        return ""


def require(text: str, phrases: dict[str, str], relative: str, errors: list[str]) -> None:
    lower = normalized(text)
    for phrase, label in phrases.items():
        if normalized(phrase) not in lower:
            errors.append(f"{relative} lacks {label}: {phrase}")


def check_inventory(bundle: Path, errors: list[str]) -> None:
    for relative in ALL_CARDS:
        text = read(bundle, relative, errors)
        if not text:
            continue
        for field in STATUS_FIELDS:
            if field not in text:
                errors.append(f"{relative} lacks status field: {field[:-1]}")


def check_modules(bundle: Path, errors: list[str]) -> None:
    principles = read(bundle, FOUNDATIONS[0], errors)
    planes = read(bundle, FOUNDATIONS[1], errors)
    catalog = read(bundle, FOUNDATIONS[2], errors)
    bootstrap = read(bundle, FOUNDATIONS[3], errors)
    require(principles, {
        "provenance-first": "selected architecture path",
        "deterministic full rebuild": "rebuild principle",
        "safe refusal": "safe-refusal principle",
        "logical module": "topology-neutral module principle",
        "source-supported": "source evidence label",
        "ratahq synthesis": "synthesis evidence label",
        "untested intuition": "intuition evidence label",
    }, FOUNDATIONS[0], errors)
    require(planes, {
        "authority plane": "authority plane",
        "authoritative state plane": "authoritative state plane",
        "derivation plane": "derivation plane",
        "projection and disclosure plane": "projection plane",
        "accountability plane": "accountability plane",
        "forbidden reverse": "forbidden reverse flows",
        "ingest-to-reaction": "complete flow journey",
        "rootcontrolbundle": "bootstrap root",
        "owner-assigned base labels": "owner-assigned bootstrap labels",
        "root release authority": "root semantic authority",
        "rootrelease": "root transition ownership",
        "one-use genesis capability": "bounded genesis capability",
        "eligibilityselectionspecification": "pre-selection authorization",
        "eligibilitysnapshotrecord": "realized eligibility record",
    }, FOUNDATIONS[1], errors)
    require(catalog, {
        "small interface": "deep-module interface field",
        "owned state": "deep-module ownership field",
        "hidden complexity": "deep-module depth field",
        "must not decide": "forbidden decision field",
        "typed outcomes": "typed outcome field",
        "consistency promise": "consistency interface field",
        "interface test surface": "test seam field",
        "roottransitioncontext": "root transition context",
        "eligibilityselectionspecification": "selection-phase interface",
        "eligibilitysnapshotrecord": "selection result interface",
    }, FOUNDATIONS[2], errors)
    module_sections = re.split(r"(?m)^## \d+\. .+ module\s*$", catalog)[1:]
    if len(module_sections) != 13:
        errors.append(
            f"{FOUNDATIONS[2]} has {len(module_sections)} numbered module contracts; expected 13"
        )
    for number, section in enumerate(module_sections, start=1):
        for field in (
            "Small interface:", "Owned state:", "Hidden complexity:",
            "Must not decide:", "Typed outcomes:", "Consistency promise:",
            "Interface test surface:",
        ):
            if field.lower() not in section.lower():
                errors.append(f"module contract {number} lacks field: {field}")
    require(bootstrap, {
        "rootcontrolbundle": "independently verified bootstrap root",
        "basecontrollabel": "owner-assigned base label",
        "controlaccesscontext": "bounded control context",
        "fixed purposes": "exhaustive system purposes",
        "observable budgets": "non-enumerating observables",
        "acyclic evaluation sequence": "acyclic bootstrap sequence",
        "bootstrap audit": "bootstrap audit",
        "enforcementsnapshot": "recovery enforcement snapshot",
        "quarantine": "quarantined recovery",
        "cannot authorize": "control permit non-substitution",
        "root release authority": "constituted root authority",
        "roottransitioncontext": "root lifecycle transition context",
        "genesiscapability": "one-use genesis capability",
        "genesis handoff": "irreversible ordinary-operation handoff",
        "root invalidation watermark": "root lifecycle invalidation",
        "rollback": "root rollback refusal",
    }, FOUNDATIONS[3], errors)


def check_state(bundle: Path, errors: list[str]) -> None:
    authority = read(bundle, STATE[0], errors)
    derivation = read(bundle, STATE[1], errors)
    consistency = read(bundle, STATE[2], errors)
    assurance = read(bundle, STATE[3], errors)
    require(authority, {
        "root release and genesis transition": "root/genesis authoritative aggregate",
        "eligibilityselectionspecification": "selection authorization inventory",
        "eligibilitysnapshotrecord": "realized selection inventory",
        "authoritative aggregate inventory": "aggregate inventory",
        "command contract": "command contract",
        "causal record": "causal history",
        "correction": "correction lifecycle",
        "dispute": "dispute lifecycle",
        "revocation": "revocation lifecycle",
        "source loss": "source-loss lifecycle",
        "erasure": "erasure behavior",
        "merge and split": "merge/split lifecycle",
        "unlink": "unlink lifecycle",
        "policy change": "policy-change lifecycle",
        "exit": "exit lifecycle",
        "tombstone": "tombstone behavior",
        "must not be immortal": "non-immortal payload rule",
    }, STATE[0], errors)
    require(derivation, {
        "eligibilityselectionspecification": "immutable pre-selection specification",
        "selectionauthorization": "pre-selection authorization",
        "eligibilitysnapshotrecord": "immutable realized selection record",
        "derivation specification": "immutable pre-run specification",
        "run authorization": "pre-run authorization",
        "derivation run record": "immutable post-run record",
        "result manifest": "post-run result manifest",
        "eligibility snapshot": "eligibility snapshot",
        "typed graph view": "typed graph view",
        "dependency index": "dependency index",
        "invalidation": "invalidation",
        "full rebuild": "full rebuild",
        "incremental maintenance": "incremental maintenance",
        "correctness oracle": "rebuild oracle",
        "equivalence": "incremental/full equivalence",
        "watermark": "view watermarks",
    }, STATE[1], errors)
    require(consistency, {
        "aggregate ordering": "aggregate ordering",
        "cross-aggregate": "cross-aggregate consistency",
        "idempotency": "idempotency",
        "unknown commit": "unknown commit behavior",
        "watermark": "watermarks",
        "cancellation": "cancellation behavior",
        "backpressure": "backpressure behavior",
        "restore": "restore validation",
    }, STATE[2], errors)
    require(assurance, {
        "assurance requirement": "policy-owned requirement",
        "recipient assurance record": "authoritative evidence record",
        "recipient assurance decision": "proposition-specific decision",
        "projection and delivery receipt": "observational receipt",
        "submittedunassessed": "unassessed lifecycle state",
        "assurance watermark": "assurance watermark",
        "invalidation watermark": "assurance invalidation watermark",
        "self-approval": "material self-approval prohibition",
        "independent": "independent assessment",
    }, STATE[3], errors)


def check_privacy(bundle: Path, errors: list[str]) -> None:
    flow = read(bundle, PRIVACY[0], errors)
    projection = read(bundle, PRIVACY[1], errors)
    explanation = read(bundle, PRIVACY[2], errors)
    require(flow, {
        "authorization and flow control": "authorization/flow composition",
        "secrecy": "secrecy labels",
        "integrity": "integrity labels",
        "declassification": "declassification",
        "endorsement": "endorsement",
        "delegation": "delegation",
        "conflict": "conflict separation",
        "enforcement limit": "enforcement limits",
        "human memory": "post-delivery limit",
        "control metadata bootstrap": "non-circular bootstrap",
        "basecontrollabel": "bootstrap label root",
    }, PRIVACY[0], errors)
    require(projection, {
        "authoritative claim": "authoritative claim distinction",
        "projection package": "projection package",
        "verifier presentation": "verifier presentation",
        "receipt": "receipt",
        "notice": "notice",
        "selective-disclosure adapter": "replaceable disclosure adapter",
        "predicate": "predicate disclosure",
        "unlinkability": "unlinkability limits",
        "correlation": "correlation surfaces",
        "freshness": "freshness",
        "revocation": "revocation",
        "replay": "replay resistance",
        "verifier": "verifier binding",
        "crypto agility": "cryptographic agility",
        "offline": "offline use",
        "non-cryptographic": "non-cryptographic baseline",
    }, PRIVACY[1], errors)
    require(explanation, {
        "usage context": "usage context",
        "faithfulness": "faithfulness",
        "uncertainty": "uncertainty",
        "counterfactual": "counterfactual limits",
        "protected detail": "protected details",
        "comprehension": "comprehension evaluation",
        "refusal": "explanation refusal",
    }, PRIVACY[2], errors)


def check_research(bundle: Path, errors: list[str]) -> None:
    synthesis = read(bundle, RESEARCH[0], errors)
    decision = read(bundle, RESEARCH[1], errors)
    require(synthesis, {
        "greenfield": "operating mode",
        "decision packet": "decision packet",
        "twelve-year": "search window",
        "46 unique candidates": "historical screened-source accounting",
        "not independently reproducible": "search provenance limitation",
        "six exact finalist": "inspectable evidence boundary",
        "two-wave": "isolated-read mode",
        "source-supported": "source evidence label",
        "ratahq synthesis": "synthesis evidence label",
        "untested intuition": "intuition evidence label",
        "selected path": "selected path",
        "runner-up": "alternate disposition",
        "load-bearing risk": "load-bearing risk",
        "open empirical thread": "unresolved evidence question",
    }, RESEARCH[0], errors)
    for paper in (
        "1506.04391v3", "2004.05297v2", "2207.09950v2",
        "2401.08196v1", "2206.10847v3", "2211.01179v3",
    ):
        if paper.lower() not in synthesis.lower():
            errors.append(f"{RESEARCH[0]} lacks exact finalist: {paper}")
    require(decision, {
        "decision packet": "architecture decision packet",
        "candidate comparison": "candidate comparison",
        "thin-slice": "thin-slice evidence",
        "reversibility": "reversibility",
        "acceptance": "acceptance rule",
        "rejection": "rejection rule",
        "expiry": "evidence expiry",
        "does not authorize implementation": "pre-implementation boundary",
    }, RESEARCH[1], errors)


def check_scenarios(bundle: Path, errors: list[str]) -> None:
    relative = RESEARCH[2]
    text = read(bundle, relative, errors)
    ids = re.findall(r"(?m)^## (AR-\d{2}):", text)
    expected_ids = {f"AR-{number:02d}" for number in range(1, 39)}
    found_ids = set(ids)
    if found_ids != expected_ids:
        missing = sorted(expected_ids - found_ids)
        extra = sorted(found_ids - expected_ids)
        if missing:
            errors.append(f"architecture stress suite lacks stable IDs: {', '.join(missing)}")
        if extra:
            errors.append(f"architecture stress suite has unexpected IDs: {', '.join(extra)}")
    duplicates = sorted({scenario for scenario in ids if ids.count(scenario) > 1})
    if duplicates:
        errors.append(f"architecture stress suite duplicates IDs: {', '.join(duplicates)}")
    sections = re.split(r"(?m)^## AR-\d{2}:.*$", text)[1:]
    for number, section in enumerate(sections, start=1):
        for field in (
            "Setup:", "Attack or failure:", "Required invariant:",
            "Observable outcome:", "Forbidden shortcut:", "Evidence gate:",
        ):
            if field.lower() not in section.lower():
                errors.append(f"architecture stress scenario {number} lacks field: {field}")
    lower = normalized(text)
    for threat in (
        "authority bypass", "cross-tenant", "hidden-link", "declassification",
        "stale", "partial", "rebuild", "restore", "selective disclosure",
        "correlation", "explanation", "malicious method", "unknown commit",
        "control-metadata bootstrap", "recipient-assurance evidence",
        "critical audit sink", "protected-capacity starvation",
        "adapter exfiltrates", "mixed-version schema",
        "empty-system genesis", "eligibility selection",
    ):
        if threat not in lower:
            errors.append(f"architecture stress suite lacks threat family: {threat}")


def check_contradictions(bundle: Path, errors: list[str]) -> None:
    combined = normalized("\n".join(read(bundle, relative, errors) for relative in ALL_CARDS))
    for phrase in (
        "graph is the source of truth",
        "graph is authoritative",
        "credential proves truth",
        "signature proves truth",
        "authentication proves personhood",
        "blockchain is required",
        "microservices are required",
        "incremental maintenance is the correctness oracle",
        "authentication proves a subjectid is a unique human",
    ):
        if phrase in combined:
            errors.append(f"reference architecture contains prohibited outcome: {phrase}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle", type=Path)
    parser.add_argument(
        "--check",
        choices=("modules", "state", "privacy", "research", "scenarios", "all"),
        default="all",
    )
    args = parser.parse_args()
    errors: list[str] = []

    if args.check == "all":
        check_inventory(args.bundle, errors)
    if args.check in {"modules", "all"}:
        check_modules(args.bundle, errors)
    if args.check in {"state", "all"}:
        check_state(args.bundle, errors)
    if args.check in {"privacy", "all"}:
        check_privacy(args.bundle, errors)
    if args.check in {"research", "all"}:
        check_research(args.bundle, errors)
    if args.check in {"scenarios", "all"}:
        check_scenarios(args.bundle, errors)
    check_contradictions(args.bundle, errors)

    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1

    labels = {
        "modules": "REFERENCE ARCHITECTURE MODULES: complete",
        "state": "REFERENCE ARCHITECTURE STATE MODEL: complete",
        "privacy": "REFERENCE ARCHITECTURE PRIVACY AND PROJECTION: complete",
        "research": "REFERENCE ARCHITECTURE RESEARCH: complete",
        "scenarios": "REFERENCE ARCHITECTURE SCENARIOS: complete",
    }
    if args.check == "all":
        print(f"REFERENCE ARCHITECTURE CARDS: complete ({len(ALL_CARDS)}/{len(ALL_CARDS)})")
        for label in labels.values():
            print(label)
        print("SEMANTIC REVIEW: immutable human review required")
        print("REFERENCE ARCHITECTURE DOCUMENTATION: complete")
    else:
        print(labels[args.check])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
