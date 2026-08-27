#!/usr/bin/env python3
"""Validate scenario inventory, schema, and declared semantic contracts.

This checker proves that every required journey has a structured contract. A
small set of exact invariants also guards the contradictions already found by
cold review. A human review must still judge coherence and real effectiveness.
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
    "residual Sybil bound": ("1, 10, 100, and 1,000", "amplification bound"),
    "re-entry": ("re-entry after exit", "new participation epoch"),
}

# These are deliberately field-local. A phrase in ``Fail if`` must not satisfy
# a required ``Expected state`` invariant. They encode only settled laws that a
# previous cold review successfully falsified; they are not a proxy for broad
# conceptual review.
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
        "Expected state": ("deliberate authorized assurance", "uniform class-wide rule", "tested residual amplification bound", "no zero-gain claim", "fixed before hidden-link inspection"),
    },
    "S31": {
        "Authority boundary": ("complete discovery surface", "cannot classify the nominal inspection step separately"),
        "Expected state": ("strictest-factor and anti-splitting", "common standing is unavailable before computation", "including the decision not to inspect someone"),
        "Fail if": ("calling the first stage", "lowers the consequence class"),
    },
    "S32": {
        "Permitted material": ("1/10/100/1,000-identity attacker budgets", "no protected identity linkage"),
        "Expected state": ("makes no zero-gain claim", "finite supported amplification bound at each tested budget", "no claim beyond the largest tested", "entire proposition class is unavailable"),
        "Fail if": ("promises no multiplicative gain", "secret link"),
    },
    "S33": {
        "Authority boundary": ("recovery, continuity, influence accounting, and public merging are separate authorities",),
        "Expected state": ("new epoch without restoring old material, consent, standing, recipients, or claims", "new-context return leaves x post-exit", "recovery-only link authenticates access but cannot affect standing"),
        "Fail if": ("sign-in resurrects", "recovery authority becomes graph authority"),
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
                    f"{identifier} {field!r} violates declared semantic contract; "
                    f"lacks: {', '.join(missing)}"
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
    print(f"SEMANTIC CONTRACTS: {len(REQUIRED_FIELD_PHRASES)}/{len(REQUIRED_FIELD_PHRASES)} guarded")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
