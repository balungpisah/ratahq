#!/usr/bin/env python3
"""Deterministic structural gate for the Raya rating-form evaluation card.

This checker establishes that the decision packet names every required issue.
It does not prove the packet's semantic correctness or validate the candidate.
"""

from __future__ import annotations

import argparse
import re
import sys
import time
from pathlib import Path

from _gate_common import repo_root


REPO = repo_root()
CARD = REPO / "knowledge" / "rating" / "raya-rating-form-evaluation.md"
INDEX = REPO / "knowledge" / "index.md"

CRITERIA = (
    "Interpretability",
    "Context fidelity",
    "Uncertainty honesty",
    "Recency behavior",
    "Evidence drillability",
    "Calibration or consistency",
    "Attack resistance",
    "Fairness and access",
    "Contestability",
    "Decision usefulness",
    "Gaming pressure",
    "Misuse resistance",
    "Stability and sensitivity",
)

FORM_PARTS = (
    "Four counts per domain",
    "Categorical standing",
    "Growth against the subject's own past",
    "Quiet / dim / warm / bright monthly glow",
    "Names, not numbers, in the flow",
)

ATTACK_TERMS = (
    "fake identity",
    "Sybil",
    "reciprocal",
    "volume farming",
    "misrepresented assistance",
    "compromised sources",
    "dispute",
    "repeated",
    "stale",
    "manipulated cohorts",
    "compelled disclosure",
    "rating laundering",
)


def refuse(message: str) -> int:
    print(f"RAYA_RATING_FORM_EVALUATION_REFUSED: {message}", file=sys.stderr)
    return 1


def require(text: str, phrase: str, label: str) -> str | None:
    if phrase.casefold() not in text.casefold():
        return f"missing {label}: {phrase!r}"
    return None


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--timeout",
        type=float,
        required=True,
        help="positive wall-clock budget in seconds",
    )
    args = parser.parse_args()
    if args.timeout <= 0:
        return refuse("--timeout must be positive")
    started = time.monotonic()

    if not CARD.is_file():
        return refuse(f"missing card: {CARD.relative_to(REPO)}")
    text = CARD.read_text(encoding="utf-8")
    index = INDEX.read_text(encoding="utf-8")

    required_frontmatter = (
        "type: Decision",
        "status: draft",
        "mechanism_maturity: candidate",
        "evidence_level: reasoned",
    )
    for phrase in required_frontmatter:
        if error := require(text, phrase, "frontmatter boundary"):
            return refuse(error)

    decision = re.search(
        r"\*\*Adopt §8 .*? as a candidate .*?not as a selected, validated, "
        r"or production-authorized rating form\.\*\*",
        text,
        re.DOTALL,
    )
    if decision is None:
        return refuse("candidate-only adopt decision is absent or ambiguous")

    for part in FORM_PARTS:
        if error := require(text, part, "§8 form part"):
            return refuse(error)

    positions: list[int] = []
    for number, criterion in enumerate(CRITERIA, start=1):
        marker = f"{number}. **{criterion}.**"
        position = text.find(marker)
        if position < 0:
            return refuse(f"criterion {number} is not explicitly evaluated: {criterion}")
        positions.append(position)
    if positions != sorted(positions):
        return refuse("the thirteen numbered criteria are not in canonical order")

    required_baseline_and_boundary = (
        "No-rating baseline",
        "Concise evidence-summary baseline",
        "Candidate adoption authorizes evaluation, not display in a consequential workflow",
        "preregister the exact reliance proposition",
        "both baselines",
        "laboratory pass",
        "would not be final validation",
    )
    for phrase in required_baseline_and_boundary:
        if error := require(text, phrase, "selection-evidence boundary"):
            return refuse(error)

    required_semantics = (
        "whole-person score",
        "permitted receipt in reach",
        "supporting, challenging, and limiting claims",
        "domain endorsement status",
        "not Common standing",
        "not-rateable",
        "protected inputs must have no outward effect",
        "may not drive sorting, search rank, recommendation, access, or alerts",
    )
    for phrase in required_semantics:
        if error := require(text, phrase, "rating semantic constraint"):
            return refuse(error)

    for term in ATTACK_TERMS:
        if error := require(text, term, "attack-model pressure"):
            return refuse(error)

    gaming_start = text.find("11. **Gaming pressure.**")
    misuse_start = text.find("12. **Misuse resistance.**")
    gaming = text[gaming_start:misuse_start]
    for phrase in (
        "cheaper than improving real contribution",
        "minimum cost of inflating each element",
        "No cap or threshold is selected here",
    ):
        if error := require(gaming, phrase, "gaming-pressure analysis"):
            return refuse(error)

    index_entry = "(rating/raya-rating-form-evaluation.md)"
    if index.count(index_entry) != 1:
        return refuse("knowledge index must contain exactly one evaluation-card entry")

    if time.monotonic() - started > args.timeout:
        return refuse(f"checker exceeded explicit {args.timeout:g}s timeout")

    print("Raya §8: five parts inventoried")
    print("Evaluation criteria: 13/13 explicit, including gaming pressure")
    print("Baselines: no rating and concise evidence summary present")
    print("Decision: adopt as candidate only; final validation remains open")
    print("RAYA_RATING_FORM_EVALUATION_OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
