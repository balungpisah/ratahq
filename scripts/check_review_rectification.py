#!/usr/bin/env python3
"""Structural checks for cold-review repair contracts.

These checks establish presence, inventory, and declared fields. They never
claim that governance is legitimate, a heuristic works, or prose is true.
Those remain manual and independent-review gates.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path


FINDINGS = [*(f"B{i}" for i in range(1, 5)), *(f"M{i}" for i in range(1, 17)),
            *(f"MIN{i}" for i in range(1, 6)), *(f"N{i}" for i in range(1, 3))]
FRESH_FINDINGS = [*(f"F{i}" for i in range(1, 7)), *(f"N-F{i}" for i in range(1, 3))]
AXES = {
    "normative_stability": {"proposed", "mixed", "agreed", "historical", "superseded"},
    "mechanism_maturity": {"not_applicable", "unspecified", "candidate", "conceptually_selected", "architecture_ready"},
    "evidence_level": {"reasoned", "prior_art_supported", "consumer_testimony", "simulated", "field_tested", "independently_replicated"},
}


def read_card(bundle: Path, relative: str, errors: list[str]) -> str:
    path = bundle / relative
    if not path.is_file():
        errors.append(f"missing required card: {relative}")
        return ""
    return path.read_text(encoding="utf-8")


def require(bundle: Path, relative: str, phrases: tuple[str, ...], errors: list[str]) -> None:
    content = read_card(bundle, relative, errors).lower()
    for phrase in phrases:
        if phrase.lower() not in content:
            errors.append(f"{relative} lacks contract phrase: {phrase}")


def check_reliance(bundle: Path, errors: list[str]) -> None:
    require(bundle, "trust/reliance-proposition.md", (
        "relying party", "entrusted act", "expected behavior", "beneficiary",
        "harmed parties", "reversibility", "consequence class", "decision informed",
        "field-to-policy", "limited-reversible", "material-controlled",
        "high-consequence", "advisory", "controlled", "consequential",
        "strictest triggered factor", "assurance-insufficient", "categorically prohibited",
    ), errors)


def check_governance(bundle: Path, errors: list[str]) -> None:
    require(bundle, "governance/constitutional-governance.md", (
        "constituency", "charter", "delegation", "separation of powers",
        "common control", "independent appeal", "amendment",
    ), errors)
    require(bundle, "governance/decision-rights.md", (
        "admission", "retention", "derivation", "disclosure", "explanation",
        "proposer", "authorizer", "veto", "terminal refusal",
    ), errors)


def check_standing(bundle: Path, errors: list[str]) -> None:
    require(bundle, "trust/network-standing.md", (
        "common standing", "purpose-relative projection", "internal experiment",
        "input universe", "visibility", "comparability", "exit", "withhold",
        "noninterchangeable",
    ), errors)


def check_disclosure(bundle: Path, errors: list[str]) -> None:
    require(bundle, "trust/disclosure-selection.md", (
        "subject-curated", "frame-complete", "rule-bound sample", "illustrative",
        "representative", "permitted conclusion", "outcome-conditioned",
        "frame privacy and completeness authority", "outcome-independent",
        "completeness fact", "does not consult a protected universe",
    ), errors)
    require(bundle, "trust/visibility-and-derivation-authority.md", (
        "noninterference", "observable", "restricted process", "safe notice",
        "audit", "expiry", "remedy",
    ), errors)


def check_objects(bundle: Path, errors: list[str]) -> None:
    require(bundle, "trust/semantic-object-and-dependency-model.md", (
        "event", "observation", "claim", "artifact", "credential", "assessment",
        "trust assertion", "policy event", "mapping", "derivation", "dependency",
    ), errors)
    require(bundle, "trust/bounded-substantive-assessment.md", (
        "question", "interpreter", "method", "evidence", "conclusion", "uncertainty",
        "lifecycle", "contest", "rating",
    ), errors)
    require(bundle, "trust/negative-and-conflicting-signals.md", (
        "negative", "cautionary", "contradicted", "disputed", "missing",
        "resolved-unfavorable", "separate channel",
    ), errors)


def check_mappings(bundle: Path, errors: list[str]) -> None:
    require(bundle, "ontology/semantic-path-composition.md", (
        "composable", "terminal", "discovery", "direction", "purpose intersection",
        "incompatib", "cycle", "hop", "path approval", "prohibited transfer",
        "permitted transfer",
    ), errors)


def check_lifecycle(bundle: Path, errors: list[str]) -> None:
    require(bundle, "trust/identity-and-influence-plurality.md", (
        "common control", "probing", "residual sybil", "unavailable",
        "deliberately enters", "uniform structural limits", "before any hidden-link query",
    ), errors)
    require(bundle, "trust/nonparticipant-and-post-exit.md", (
        "identity resolution", "graph eligibility", "output eligibility",
        "discoverability", "public claim",
    ), errors)
    require(bundle, "trust/direct-experience-transition.md", (
        "independent validation", "exposure", "observation opportunity",
        "confounding", "external assessor",
    ), errors)
    require(bundle, "trust/recipient-assurance-and-remedy.md", (
        "technical", "contractual", "audit", "legal", "downstream",
        "sanction", "remedy", "consequence class", "advisory package",
        "controlled package", "consequential package", "assurance-insufficient",
        "categorically prohibited",
    ), errors)
    require(bundle, "trust/projection-lifecycle-delivery.md", (
        "live subscription", "expiring", "fixed historical snapshot", "acknowledged",
        "failed notice", "refresh", "stale-use liability",
    ), errors)


def check_research(bundle: Path, errors: list[str]) -> None:
    require(bundle, "prior-art/trust-propagation-research.md", (
        "source-supported", "ratahq synthesis", "untested intuition",
    ), errors)
    require(bundle, "trust/propagation-falsification-protocol.md", (
        "outcome", "baseline", "graph families", "attacker budget", "minimum useful",
        "rejection", "fairness", "leakage", "no propagation",
    ), errors)


def check_findings(bundle: Path, errors: list[str]) -> None:
    register = read_card(bundle, "prior-art/cold-adversarial-review-reconciliation.md", errors)
    ids = set(re.findall(r"^\| (B\d+|M\d+|MIN\d+|N\d+) \|", register, flags=re.MULTILINE))
    missing = [identifier for identifier in FINDINGS if identifier not in ids]
    if missing:
        errors.append(f"review findings lack disposition: {', '.join(missing)}")
    fresh_register = read_card(bundle, "prior-art/fresh-cold-review-reconciliation.md", errors)
    fresh_ids = set(re.findall(r"^\| (F\d+|N-F\d+) \|", fresh_register, flags=re.MULTILINE))
    fresh_missing = [identifier for identifier in FRESH_FINDINGS if identifier not in fresh_ids]
    if fresh_missing:
        errors.append(f"fresh-review findings lack disposition: {', '.join(fresh_missing)}")
    require(bundle, "prior-art/trust-rebase-register.md", ("asserts", "does not prove"), errors)
    review = bundle / "references/ratahq-okf-0.2-cold-adversarial-review.md"
    if not review.is_file() or len(review.read_text(encoding="utf-8").splitlines()) != 1098:
        errors.append("preserved cold review is missing or not 1,098 lines")
    fresh_review = bundle / "references/ratahq-okf-0.2-final-cold-adversarial-review.md"
    if not fresh_review.is_file() or len(fresh_review.read_text(encoding="utf-8").splitlines()) != 432:
        errors.append("preserved fresh cold review is missing or not 432 lines")


def frontmatter(content: str) -> dict[str, str]:
    if not content.startswith("---\n"):
        return {}
    end = content.find("\n---\n", 4)
    if end < 0:
        return {}
    result: dict[str, str] = {}
    for line in content[4:end].splitlines():
        match = re.fullmatch(r"([A-Za-z_][A-Za-z0-9_-]*):\s*([^#]+?)\s*", line)
        if match:
            result[match.group(1)] = match.group(2).strip('"\'')
    return result


def check_status(bundle: Path, errors: list[str]) -> None:
    excluded = {"index.md", "log.md"}
    for path in sorted(bundle.rglob("*.md")):
        if path.name in excluded or path.relative_to(bundle).parts[0] == "references":
            continue
        relative = path.relative_to(bundle)
        metadata = frontmatter(path.read_text(encoding="utf-8"))
        for axis, allowed in AXES.items():
            value = metadata.get(axis)
            if value not in allowed:
                errors.append(f"{relative}: {axis} missing or invalid")
        if metadata.get("mechanism_maturity") == "architecture_ready":
            errors.append(f"{relative}: architecture_ready is premature before final review")
    require(bundle, "vision/vocabulary.md", (
        "graph coverage", "observation coverage", "source integration status",
        "disclosure scope", "profile satisfaction",
    ), errors)


CHECKS = {
    "reliance": check_reliance,
    "governance": check_governance,
    "standing": check_standing,
    "disclosure": check_disclosure,
    "objects": check_objects,
    "mappings": check_mappings,
    "lifecycle": check_lifecycle,
    "research": check_research,
    "findings": check_findings,
    "status": check_status,
}

OUTPUTS = {
    "reliance": ("RELIANCE PROPOSITION SHAPE: present",),
    "governance": ("GOVERNANCE CONTRACT SHAPE: present",),
    "standing": ("NETWORK STANDING MODE SHAPES: present",),
    "disclosure": ("DISCLOSURE CONTRACT SHAPE: present",),
    "objects": ("SEMANTIC OBJECT MODEL SHAPE: present", "ASSESSMENT OUTPUT SHAPE: present", "NEGATIVE SIGNAL CONTRACT SHAPE: present"),
    "mappings": ("SEMANTIC PATH ALGEBRA SHAPE: present",),
    "lifecycle": ("IDENTITY INFLUENCE SHAPE: present", "NONPARTICIPANT STATE SHAPE: present", "DIRECT EXPERIENCE SHAPE: present", "RECIPIENT ASSURANCE SHAPE: present", "DELIVERY FAILURE SHAPE: present"),
    "research": ("RESEARCH CLAIM LABELS: present", "FALSIFICATION CONTRACT SHAPE: present"),
    "findings": ("REVIEW FINDINGS: 27/27 disposed", "FRESH REVIEW FINDINGS: 8/8 disposed", "HISTORICAL CLAIMS: qualified"),
    "status": ("STATUS AXES: present", "COVERAGE VOCABULARY: present"),
}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--check", choices=["all", *CHECKS], default="all")
    args = parser.parse_args()
    selected = list(CHECKS) if args.check == "all" else [args.check]
    errors: list[str] = []
    for name in selected:
        CHECKS[name](args.bundle, errors)
    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    for name in selected:
        for output in OUTPUTS[name]:
            print(output)
    if args.check == "all":
        print("REVIEW RECTIFICATION SHAPES: present")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
