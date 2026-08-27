#!/usr/bin/env python3
"""Check trust-rebase coverage and prevent legacy job-first framing in core cards."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path


PRE_REBASE = {
    "vision/north-star.md", "vision/problem.md", "vision/product-boundary.md",
    "vision/founding-laws.md", "vision/vocabulary.md", "vision/economic-alignment.md",
    "passport/living-passport.md", "passport/three-clocks.md",
    "passport/person-controlled-disclosure.md", "passport/job-market-integration.md",
    "passport/passport-admission.md", "passport/purpose-profile-and-materiality.md",
    "passport/recipient-duties.md", "passport/coverage-and-unobserved-contribution.md",
    "passport/identity-plurality.md", "passport/retention-erasure-and-exit.md",
    "evidence/activity-spectrum.md", "evidence/evidence-kinds.md",
    "evidence/authority-and-claims.md", "evidence/claim-lifecycle.md",
    "evidence/collective-contribution.md", "evidence/attribution-and-assistance.md",
    "evidence/community-authority.md", "evidence/semantic-portability.md",
    "evidence/dispute-due-process.md", "rating/admissible-rating-questions.md",
    "rating/rating-principles.md", "rating/rating-vocabulary.md",
    "rating/progressive-disclosure.md", "rating/attack-model.md",
    "rating/rating-form-open-question.md", "prior-art/grid-lineage.md",
    "prior-art/raya-lineage.md", "prior-art/first-consumer-lessons.md",
    "prior-art/inheritance-register.md", "prior-art/cold-review-reconciliation.md",
}

REQUIRED = {
    "vision/north-star.md", "trust/trust-model.md", "trust/trust-ledger.md",
    "trust/typed-trust-graph.md", "trust/trust-outputs.md",
    "trust/network-standing.md", "trust/recipient-relative-trust.md",
    "trust/evidence-sufficiency.md", "trust/technology-affordances-and-limits.md",
    "trust/visibility-and-derivation-authority.md",
    "trust/trust-anchors-and-governance.md",
    "trust/markov-propagation-hypothesis.md",
    "trust/direct-experience-transition.md", "trust/edge-application-contract.md",
    "trust/stress-scenarios.md", "ontology/semantic-routing.md",
    "ontology/esco-vocabulary-pack.md", "ontology/cross-vocabulary-mappings.md",
    "applications/job-market.md", "prior-art/trust-propagation-research.md",
    "prior-art/esco-grid-lineage.md", "prior-art/trust-rebase-register.md",
}

CORE_DIRS = {"vision", "trust", "ontology", "evidence", "passport", "rating"}
LEGACY_JOB_FIRST = {
    "external job-market applications",
    "job marketplace",
    "hiring decision",
    "living cv",
    "overall employability",
    "applicant-tracking",
}


def validate(bundle: Path) -> tuple[list[str], int, int]:
    errors: list[str] = []
    missing_required = sorted(path for path in REQUIRED if not (bundle / path).is_file())
    errors.extend(f"missing required rebase card: {path}" for path in missing_required)

    register = bundle / "prior-art/trust-rebase-register.md"
    register_text = register.read_text(encoding="utf-8") if register.is_file() else ""
    classified = set(re.findall(r"\| `([^`]+\.md)` \|", register_text))
    missing_classifications = sorted(PRE_REBASE - classified)
    extra_classifications = sorted(classified - PRE_REBASE)
    errors.extend(f"pre-rebase concept lacks disposition: {path}" for path in missing_classifications)
    errors.extend(f"unexpected pre-rebase disposition: {path}" for path in extra_classifications)

    leaks = 0
    for path in sorted(bundle.rglob("*.md")):
        relative = path.relative_to(bundle)
        if not relative.parts or relative.parts[0] not in CORE_DIRS:
            continue
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            lowered = line.lower()
            for phrase in LEGACY_JOB_FIRST:
                if phrase in lowered:
                    errors.append(f"core job-market leak: {relative}:{number}: {phrase}")
                    leaks += 1

    if "Trust earned somewhere should help a person begin somewhere new" not in (bundle / "vision/north-star.md").read_text(encoding="utf-8"):
        errors.append("north-star sentence missing")
    return errors, len(classified & PRE_REBASE), leaks


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle", type=Path)
    args = parser.parse_args()
    errors, classified, leaks = validate(args.bundle)
    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    print(f"REBASE COVERAGE: complete ({classified}/{len(PRE_REBASE)})")
    print(f"CORE JOB-MARKET LEAKS: {leaks}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
