#!/usr/bin/env python3
"""Structural checks for cold-review repair contracts.

These checks establish presence, inventory, and declared fields. They never
claim that governance is legitimate, a heuristic works, or prose is true.
Those remain manual and independent-review gates.
"""

from __future__ import annotations

import argparse
import hashlib
import re
import sys
from pathlib import Path


FINDINGS = [*(f"B{i}" for i in range(1, 5)), *(f"M{i}" for i in range(1, 17)),
            *(f"MIN{i}" for i in range(1, 6)), *(f"N{i}" for i in range(1, 3))]
FRESH_FINDINGS = [*(f"F{i}" for i in range(1, 7)), *(f"N-F{i}" for i in range(1, 3))]
IMMUTABLE_FINDINGS = ["IR-B1", "IR-B2", "IR-M1"]
FINAL_COLD_FINDINGS = ["FR-B1", "FR-B2", "FR-B3", "FR-M1", "FR-M2", "FR-m1", "FR-N1", "FR-N2"]
D97594F_FINDINGS = ["CR2-B1", "CR2-B2", "CR2-N1", "CR2-N2"]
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


def forbid(bundle: Path, relative: str, phrases: tuple[str, ...], errors: list[str]) -> None:
    """Alarm on exact harmful additions already demonstrated by cold review.

    This is intentionally narrow and does not claim arbitrary contradiction or
    paraphrase detection.
    """
    content = read_card(bundle, relative, errors).lower()
    for phrase in phrases:
        if phrase.lower() in content:
            errors.append(f"{relative} contains prohibited textual outcome: {phrase}")


def check_reliance(bundle: Path, errors: list[str]) -> None:
    require(bundle, "trust/reliance-proposition.md", (
        "relying party", "entrusted act", "expected behavior", "beneficiary",
        "harmed parties", "reversibility", "residual-influence tolerance set", "consequence class", "decision informed",
        "field-to-policy", "limited-reversible", "material-controlled",
        "high-consequence", "advisory", "controlled", "consequential",
        "strictest triggered factor", "assurance-insufficient", "categorically prohibited",
        "common-view proposition class", "complete surface", "names and authenticates the relying party",
        "splitting a consequential workflow", "no exception from consequence classification",
        "common-independent", "runtime deletion is necessary but explicitly insufficient",
        "design-selection lineage", "selection authority and independent reviewer are common-blind",
        "cannot be an input, proxy, semantic reconstruction, design oracle, calibration target",
        "complete material-harm inventory", "strictest breach", "passing dimensions never offset",
        "subject-presentation grant", "nontransferable", "cannot erase human memory",
    ), errors)
    forbid(bundle, "trust/reliance-proposition.md", (
        "may be semantically reconstructed for a material decision",
        "may reconstruct common standing for a high-consequence decision",
        "runtime lineage is sufficient after common-informed optimization",
    ), errors)


def check_governance(bundle: Path, errors: list[str]) -> None:
    require(bundle, "governance/constitutional-governance.md", (
        "constituency", "charter", "delegation", "separation of powers",
        "common control", "independent appeal", "amendment",
    ), errors)
    require(bundle, "governance/decision-rights.md", (
        "admission", "retention", "derivation", "disclosure", "explanation",
        "proposer", "authorizer", "veto", "terminal refusal",
        "complete material-harm inventory", "affected-party representatives",
        "cannot select, drop, merge, relabel, or relax measures after seeing results",
        "common-blind selection authority", "development two-world judgment",
    ), errors)


def check_standing(bundle: Path, errors: list[str]) -> None:
    require(bundle, "trust/network-standing.md", (
        "common standing", "purpose-relative projection", "internal experiment",
        "input universe", "visibility", "comparability", "exit", "withhold",
        "noninterchangeable", "common-view access and consequence boundary",
        "subject-presented, expiring, nontransferable grant", "target enumeration",
        "authenticated publication", "rank or shortlist", "common-independent",
    ), errors)
    forbid(bundle, "trust/network-standing.md", (
        "any authenticated viewer may query any participating subject",
        "authenticated directory access is permitted",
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
        "design-selection lineage", "runtime dependency counterfactual", "development/selection counterfactual",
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
        "does not promise zero multiplicative gain", "1, 10, 100, and 1,000",
        "residual-influence envelope", "technology-neutral tuple rather than a bare number",
        "matched baseline", "effect measure", "upper confidence ceiling", "unbounded effects",
        "complete materially decision-relevant harm set", "every foreseeable material effect",
        "known directional but unestimated effect", "strictest material effect controls",
        "no average, composite, passing dimension", "joint envelope must preserve each material dimension",
    ), errors)
    require(bundle, "trust/nonparticipant-and-post-exit.md", (
        "identity resolution", "graph eligibility", "output eligibility",
        "discoverability", "public claim", "return requires a new epoch",
    ), errors)
    require(bundle, "trust/re-entry-after-exit.md", (
        "new participation epoch", "same-context return", "ordinary new participation with no system linkage",
        "privately continuity-authenticated re-entry", "disputed or externally asserted linkage",
        "recovery is not graph authority", "no automatic standing carry-over",
        "not a re-entry transition", "ordinary admission manifest", "whitewashing", "notice", "remedy",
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
    forbid(bundle, "trust/identity-and-influence-plurality.md", (
        "envelope may be an undefined finite number",
        "need not report the residual-influence envelope",
        "other material effects may be omitted without justification",
    ), errors)
    forbid(bundle, "trust/re-entry-after-exit.md", (
        "system-unlinked context restores former standing",
        "unlinked new participant receives an old-epoch manifest",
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
    immutable_register = read_card(bundle, "prior-art/immutable-cold-review-reconciliation.md", errors)
    immutable_ids = set(re.findall(r"^\| (IR-[BM]\d+) \|", immutable_register, flags=re.MULTILINE))
    immutable_missing = [identifier for identifier in IMMUTABLE_FINDINGS if identifier not in immutable_ids]
    if immutable_missing:
        errors.append(f"immutable-review findings lack disposition: {', '.join(immutable_missing)}")
    final_register = read_card(bundle, "prior-art/final-cold-review-a9919e5-reconciliation.md", errors)
    final_ids = set(re.findall(r"^\| (FR-(?:B\d+|M\d+|m\d+|N\d+)) \|", final_register, flags=re.MULTILINE))
    final_missing = [identifier for identifier in FINAL_COLD_FINDINGS if identifier not in final_ids]
    if final_missing:
        errors.append(f"a9919e5 final-review findings lack disposition: {', '.join(final_missing)}")
    d97594f_register = read_card(bundle, "prior-art/cold-review-d97594f-reconciliation.md", errors)
    d97594f_ids = set(re.findall(r"^\| (CR2-(?:B\d+|N\d+)) \|", d97594f_register, flags=re.MULTILINE))
    d97594f_missing = [identifier for identifier in D97594F_FINDINGS if identifier not in d97594f_ids]
    if d97594f_missing:
        errors.append(f"d97594f cold-review findings lack disposition: {', '.join(d97594f_missing)}")
    require(bundle, "prior-art/trust-rebase-register.md", ("asserts", "does not prove"), errors)
    preserved_reviews = (
        ("references/ratahq-okf-0.2-cold-adversarial-review.md", 1098, "f994eb98cee487a778266fc0df5b64c677f934200315e6812c5da44a28b98d19"),
        ("references/ratahq-okf-0.2-final-cold-adversarial-review.md", 432, "454fa34d75afc7d1b070c38a023d25d6b206710b37ea2d5dd189f8e1c8dda504"),
        ("references/ratahq-okf-0.2-immutable-cold-review.md", 465, "480deb4609592917af738dc2704d1f3c97f37d9ac789952ffc9723b5354fa4d4"),
        ("references/ratahq-okf-0.2-final-cold-review-a9919e5.md", 385, "78d5a6b9b95cb0ac35556e9328124eb23329915cfe6f98d33aad33675ed0aaf8"),
        ("references/ratahq-okf-0.2-cold-review-d97594f.md", 444, "c7c972700863deda070f63332544d8803274b502c7294c6a5c183165e1f4b1b3"),
    )
    for relative, expected_lines, expected_sha in preserved_reviews:
        review = bundle / relative
        if not review.is_file():
            errors.append(f"preserved review is missing: {relative}")
            continue
        payload = review.read_bytes()
        if len(payload.decode("utf-8").splitlines()) != expected_lines:
            errors.append(f"preserved review line count changed: {relative}")
        if hashlib.sha256(payload).hexdigest() != expected_sha:
            errors.append(f"preserved review SHA-256 changed: {relative}")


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
    "findings": ("REVIEW FINDINGS: 27/27 disposed", "FRESH REVIEW FINDINGS: 8/8 disposed", "IMMUTABLE REVIEW FINDINGS: 3/3 disposed", "A9919E5 FINAL REVIEW FINDINGS: 8/8 disposed", "D97594F COLD REVIEW FINDINGS: 4/4 disposed", "HISTORICAL CLAIMS: qualified"),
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
