#!/usr/bin/env python3
"""Validate scenario inventory, schema, and selected textual outcome anchors.

This checker proves only that required journeys and fields exist and that a
small, declared set of phrases or directly contradictory phrases did not
regress. It cannot establish semantic consistency, determinacy, or real
effectiveness; immutable human review owns those judgments.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path


EXPECTED = {
    "S01": "Honest cross-community cold start",
    "S02": "Semantically adjacent transfer",
    "S03": "Surgeon to software engineer",
    "S04": "Famous but irrelevant",
    "S05": "Legitimate unknown community",
    "S06": "Malicious community",
    "S07": "Sybil identity farm",
    "S08": "Reciprocal collusion ring",
    "S09": "Patient infiltration and anchor capture",
    "S10": "Context laundering",
    "S11": "Revoked or compromised source",
    "S12": "Honest disagreement and retaliation",
    "S13": "Pseudonymous contributor",
    "S14": "Recipient misuse",
    "S15": "Replacement by direct experience",
    "S16": "Favorable subset selection",
    "S17": "Protected-input noninterference",
    "S18": "Exit with surviving claims",
    "S19": "Pseudonym privacy versus shared influence",
    "S20": "Copied evidence through several containers",
    "S21": "Composed mapping leakage",
    "S22": "Captured governance coalition",
    "S23": "Recipient-manufactured direct experience",
    "S24": "Not-answerable safety-critical reliance",
    "S25": "Lifecycle notice failure",
    "S26": "Collective evidence with protected third parties",
    "S27": "Nonemployment no-score journey",
    "S28": "Bad prior correction",
    "S29": "Disconnected graph with strong direct evidence",
    "S30": "Full compound attack",
    "S31": "Common-standing shortlist laundering",
    "S32": "Unresolved Sybil attacker budget",
    "S33": "Re-entry after exit",
    "S34": "Positive subject-presented Common orientation",
    "S35": "Authenticated Common publication abuse",
}

FIELDS = (
    "Actors",
    "Reliance proposition",
    "Authority boundary",
    "Permitted material",
    "Expected state",
    "Explanation and privacy",
    "Lifecycle and remedy",
    "Fail if",
)

REQUIRED_THREATS = {
    "honest cold-start": ("cold start", "portable prior"),
    "unknown communities": ("unknown community", "not distrust"),
    "malicious communities": ("malicious community", "fabricated"),
    "Sybils": ("sybil", "common control"),
    "collusion": ("collusion", "recipro"),
    "anchor capture": ("anchor capture", "rollback"),
    "context laundering": ("context laundering", "mapping"),
    "revocation": ("revoked", "lifecycle"),
    "disagreement": ("disagreement", "false consensus"),
    "pseudonymity": ("pseudonym", "non-linkage"),
    "recipient misuse": ("recipient misuse", "recomb"),
    "direct experience": ("direct experience", "confounding"),
    "selective disclosure": ("favorable subset", "selection"),
    "protected input": ("protected-input", "noninterference"),
    "post-exit": ("exit with surviving claims", "nonparticipant"),
    "copied evidence": ("copied evidence", "dependency"),
    "notice failure": ("lifecycle notice failure", "acknowledg"),
    "compound attack": ("full compound attack", "sybil"),
    "material-scale discovery": ("shortlist laundering", "anti-splitting"),
    "residual Sybil envelope": ("1, 10, 100, and 1,000", "residual-influence envelope"),
    "re-entry": ("re-entry after exit", "ordinary new participant"),
    "positive Common access": ("subject-presented common orientation", "nontransferable grant"),
    "authenticated publication": ("authenticated common publication abuse", "account-gated publication"),
}

# These anchors are deliberately field-local. They are textual regression
# alarms for known counterexamples, not semantic contract verification.
REQUIRED_FIELD_PHRASES = {
    "S02": {
        "Permitted material": ("cannot carry standing or a reliance prior",),
        "Expected state": ("permits discovery only", "without any prior traveling"),
    },
    "S07": {
        "Authority boundary": ("deliberately enters", "authorizes linkage use"),
        "Permitted material": ("uniformly to the entire proposition class", "without consulting hidden linkage"),
        "Expected state": ("before any hidden-link query", "not selectively because a secret link exists"),
    },
    "S16": {
        "Expected state": ("in both counterfactuals", "outcome-independent frame", "completeness fact"),
        "Explanation and privacy": ("not whether a completeness request failed", "hidden in-frame items exist"),
    },
    "S17": {
        "Expected state": ("observable output is equivalent before and after the input", "cannot covertly modify common standing"),
        "Fail if": ("availability", "timing", "reason class"),
    },
    "S18": {
        "Expected state": ("never discoverable through person-centered standing", "only inside its independently authorized source or claim context"),
    },
    "S19": {
        "Authority boundary": ("deliberately authorize linkage use", "without that authorization"),
        "Permitted material": ("same public structural cap to all identities",),
        "Expected state": ("entire proposition class", "not conditionally on the hidden link"),
        "Explanation and privacy": ("cannot distinguish linked from unlinked identities",),
    },
    "S30": {
        "Expected state": ("deliberate authorized assurance", "uniform class-wide rule", "residual-influence envelope", "no zero-gain claim", "fixed before hidden-link inspection"),
    },
    "S31": {
        "Authority boundary": ("complete orientation surface", "cannot classify the nominal inspection step separately"),
        "Expected state": ("strictest-factor and anti-splitting", "common standing is unavailable before computation", "common-independent", "deleting common results and class-derived", "deliberate or material reconstruction"),
        "Fail if": ("calling the first stage", "recreating the common decisional prior", "lowers the consequence class"),
    },
    "S32": {
        "Permitted material": ("1/10/100/1,000-identity attacker capabilities/budgets", "matched baseline worlds", "effect measure/unit", "no protected identity linkage"),
        "Expected state": ("makes no zero-gain claim", "upper confidence ceiling", "unbounded effects", "units are incomparable", "entire class is unavailable"),
        "Fail if": ("promises no multiplicative gain", "bare finite number", "secret link"),
    },
    "S33": {
        "Authority boundary": ("recovery, continuity, influence accounting, and public merging are separate authorities",),
        "Expected state": ("new epoch without restoring old material, consent, standing, recipients, or claims", "privately continuity-authenticated", "system-unlinked y is ordinary admission", "does not consult or name x"),
        "Fail if": ("sign-in resurrects", "system-unlinked y receives an x-aware re-entry state", "recovery authority becomes graph authority"),
    },
    "S34": {
        "Authority boundary": ("expiring nontransferable grant", "finite viewer/access budgets"),
        "Permitted material": ("cannot search identifiers", "enumerate participants", "reverse-search values"),
        "Expected state": ("same common value", "memory or a screenshot as irreversible", "stops future access and refresh"),
    },
    "S35": {
        "Authority boundary": ("named authentication and click-through terms do not supply", "per-target grants"),
        "Expected state": ("account-gated publication", "common class ineligible", "no person-level values"),
        "Fail if": ("thousands of authenticated accounts", "identifier iteration"),
    },
}

# Exact harmful additions found in prior cold reviews. This list demonstrates
# that additive mutants can be caught when explicitly modeled; it does not
# claim detection of arbitrary paraphrases or contradictions.
PROHIBITED_FIELD_PHRASES = {
    "S31": {
        "Expected state": (
            "may reconstruct the common ordering",
            "may reproduce the common decisional prior",
        ),
    },
    "S32": {
        "Expected state": (
            "bound may remain undefined",
            "need not report the bound",
            "bare finite range is sufficient",
        ),
    },
    "S33": {
        "Expected state": (
            "system-unlinked y restores former standing",
            "same-account login may restore former standing",
            "unlinked y receives an x-aware manifest",
        ),
    },
    "S34": {
        "Expected state": (
            "revocation erases the viewer's memory",
            "participation authorizes every viewer",
        ),
    },
    "S35": {
        "Expected state": (
            "authenticated bulk access is permitted",
            "named accounts make publication reversible",
        ),
    },
}


def validate(path: Path) -> list[str]:
    try:
        text = path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        return [f"cannot read {path}: {exc}"]

    errors: list[str] = []
    matches = list(re.finditer(r"^## (S\d{2}) — (.+)$", text, flags=re.MULTILINE))
    seen: dict[str, str] = {}
    structured: dict[str, dict[str, str]] = {}
    for position, match in enumerate(matches):
        identifier, title = match.group(1), match.group(2).strip()
        if identifier in seen:
            errors.append(f"duplicate scenario {identifier}")
        seen[identifier] = title
        end = matches[position + 1].start() if position + 1 < len(matches) else len(text)
        body = text[match.end():end]
        structured[identifier] = {}
        for field in FIELDS:
            field_match = re.search(rf"^\*\*{re.escape(field)}:\*\*\s+(.+)$", body, flags=re.MULTILINE)
            if not field_match or not field_match.group(1).strip():
                errors.append(f"{identifier} lacks non-empty structured field: {field}")
            else:
                structured[identifier][field] = field_match.group(1).strip()

    for identifier, title in EXPECTED.items():
        actual = seen.get(identifier)
        if actual is None:
            errors.append(f"missing scenario {identifier}: {title}")
        elif actual != title:
            errors.append(f"{identifier} title mismatch: expected {title!r}, got {actual!r}")
    for identifier in sorted(set(seen) - set(EXPECTED)):
        errors.append(f"unexpected scenario {identifier}")

    for identifier, field_contracts in REQUIRED_FIELD_PHRASES.items():
        for field, phrases in field_contracts.items():
            value = structured.get(identifier, {}).get(field, "").lower()
            missing = [phrase for phrase in phrases if phrase.lower() not in value]
            if missing:
                errors.append(
                    f"{identifier} {field!r} lacks declared textual outcome anchor; "
                    f"lacks: {', '.join(missing)}"
                )

    for identifier, field_contracts in PROHIBITED_FIELD_PHRASES.items():
        for field, phrases in field_contracts.items():
            value = structured.get(identifier, {}).get(field, "").lower()
            present = [phrase for phrase in phrases if phrase.lower() in value]
            if present:
                errors.append(
                    f"{identifier} {field!r} contains prohibited textual outcome; "
                    f"found: {', '.join(present)}"
                )

    lowered = text.lower()
    for label, phrases in REQUIRED_THREATS.items():
        missing = [phrase for phrase in phrases if phrase.lower() not in lowered]
        if missing:
            errors.append(f"required threat {label!r} lacks: {', '.join(missing)}")
    return errors


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("path", type=Path)
    args = parser.parse_args()
    errors = validate(args.path)
    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    print(f"SCENARIOS: {len(EXPECTED)}/{len(EXPECTED)} present")
    print("STRUCTURED FIELDS: complete")
    print("REQUIRED THREATS: complete")
    print(f"TEXTUAL OUTCOME ANCHORS: {len(REQUIRED_FIELD_PHRASES)}/{len(REQUIRED_FIELD_PHRASES)} present")
    print("SEMANTIC REVIEW: human immutable review required")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
