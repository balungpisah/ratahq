#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
gate_check="/Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs"
test_root="$(mktemp -d "${TMPDIR:-/tmp}/ratahq-successor-review.XXXXXX")"
trap 'rm -rf "$test_root"' EXIT HUP INT TERM

cd "$repo_dir"

python3 -m py_compile \
  scripts/check_standing_successor_review.py \
  scripts/test_standing_successor_review_checks.py
python3 scripts/check_standing_successor_review.py standing-successor-review-evidence.json >"$test_root/review.out"
grep -Fq 'STANDING SUCCESSOR REVIEW: verified rejection' "$test_root/review.out"
grep -Fq 'FINDINGS: 6 Blocker, 6 Major, 1 Minor, 4 Note' "$test_root/review.out"
grep -Fq 'HELD-OUT EXECUTION: unauthorized' "$test_root/review.out"
python3 scripts/test_standing_successor_review_checks.py >"$test_root/mutations.out"
grep -Fq 'STANDING_SUCCESSOR_REVIEW_CHECK_TESTS_OK 10 mutations' "$test_root/mutations.out"

node "$gate_check" --status \
  gates/standing-successor-cold-review/leaf-prior-art-audit.md \
  gates/standing-successor-cold-review/leaf-code-audit.md \
  gates/standing-successor-cold-review/leaf-protocol-audit.md >"$test_root/leaves.out"
grep -Fq 'ALL MET (14 met)' "$test_root/leaves.out"

bash scripts/test_standing_comparator_readiness.sh >"$test_root/readiness.out"
grep -Fq 'ALL_STANDING_COMPARATOR_READINESS_GATES_OK' "$test_root/readiness.out"

python3 scripts/okf_lint.py knowledge --check-index-coverage >"$test_root/okf.out"
grep -Fq 'OKF 0.2 VALID' "$test_root/okf.out"
grep -Fq 'INDEX COVERAGE: complete' "$test_root/okf.out"

test "$(find experiments/standing-propagation-oracle/fixtures -maxdepth 1 -type f -iname '*pilot-v2*report*' -print)" = ""
git diff --check

echo ALL_STANDING_SUCCESSOR_COLD_REVIEW_GATES_OK
