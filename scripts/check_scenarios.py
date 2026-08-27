#!/usr/bin/env python3
"""Deterministically validate the conceptual trust stress-scenario suite."""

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
}

REQUIRED_THREATS = {
    "honest cold-start": ("cold start", "portable prior"),
    "unknown communities": ("unknown community", "never distrust"),
    "malicious communities": ("malicious community", "fabricated endorsements"),
    "Sybils": ("sybil", "topology alone"),
    "collusion": ("collusion", "reciprocity"),
    "anchor capture": ("anchor capture", "rollback"),
    "context laundering": ("context laundering", "mapping"),
    "revocation": ("revoked", "lifecycle notice"),
    "disagreement": ("disagreement", "false consensus"),
    "pseudonymity": ("pseudonymous", "non-linkage"),
    "recipient misuse": ("recipient misuse", "automated universal cutoff"),
    "direct experience": ("direct experience", "attenuates borrowed trust"),
}


def validate(path: Path) -> list[str]:
    errors: list[str] = []
    try:
        text = path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        return [f"cannot read {path}: {exc}"]

    headings = re.findall(r"^## (S\d{2}) — (.+)$", text, flags=re.MULTILINE)
    seen: dict[str, str] = {}
    for identifier, title in headings:
        if identifier in seen:
            errors.append(f"duplicate scenario {identifier}")
        seen[identifier] = title.strip()

    for identifier, title in EXPECTED.items():
        actual = seen.get(identifier)
        if actual is None:
            errors.append(f"missing scenario {identifier}: {title}")
        elif actual != title:
            errors.append(f"{identifier} title mismatch: expected {title!r}, got {actual!r}")
    for identifier in sorted(set(seen) - set(EXPECTED)):
        errors.append(f"unexpected scenario {identifier}")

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
    print("REQUIRED THREATS: complete")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
