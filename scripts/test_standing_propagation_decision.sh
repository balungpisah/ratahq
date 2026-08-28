#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bundle="$repo_dir/knowledge"
gate_check="/Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs"
test_root="$(mktemp -d "${TMPDIR:-/tmp}/ratahq-standing-gates.XXXXXX")"
trap 'rm -rf "$test_root"' EXIT HUP INT TERM

cd "$repo_dir"

python3 -m py_compile \
  scripts/check_standing_propagation_decision.py \
  scripts/check_standing_propagation_review.py \
  scripts/test_standing_propagation_review_checks.py
python3 -m json.tool standing-propagation-review-evidence.schema.json >/dev/null

python3 scripts/check_standing_propagation_decision.py "$bundle" --check all >"$test_root/decision.out"
grep -Fq 'STANDING PROPAGATION DECISION: complete' "$test_root/decision.out"
grep -Fq 'PRODUCTION TARGET: direct evidence/no propagation; no implemented surface claimed' "$test_root/decision.out"
grep -Fq 'STANDING PARAMETER FAMILIES: 22; external ModeScope; experimental starting states: 3' "$test_root/decision.out"
grep -Fq 'STANDING PROPAGATION SCENARIOS: 22' "$test_root/decision.out"
grep -Fq 'FIRST COLD REVIEW: 0 Blocker, 3 Major, 3 Minor, 4 Note; 10 dispositions reconciled' "$test_root/decision.out"
grep -Fq 'RENEWED COLD REVIEW: 0 Blocker, 2 Major, 1 Minor, 4 Note; 7 dispositions reconciled' "$test_root/decision.out"
grep -Fq 'FINAL COLD REVIEW: 0 Blocker, 0 Major, 0 Minor, 4 Note; ready for Stage 11 conceptual completion; 4 dispositions reconciled' "$test_root/decision.out"
grep -Fq 'FINAL REVIEW EVIDENCE: pending driver-owned reconciliation commit and tracked evidence JSON' "$test_root/decision.out"
grep -Fq 'IMPLEMENTATION STATUS: not authorized' "$test_root/decision.out"
grep -Fq 'EMPIRICAL STATUS: unvalidated' "$test_root/decision.out"

bash scripts/test_standing_propagation_decision_checks.sh >"$test_root/mutations.out"
grep -Fq 'STANDING_PROPAGATION_DECISION_CHECK_TESTS_OK' "$test_root/mutations.out"

# Exercise the review verifier's load-bearing semantics before the driver-owned
# cold-review artifact and exact commit evidence exist (I6/I7 remain separate).
python3 scripts/test_standing_propagation_review_checks.py >"$test_root/review-checks.out"
grep -Fq 'STANDING_PROPAGATION_REVIEW_CHECK_TESTS_OK' "$test_root/review-checks.out"

node "$gate_check" --status \
  gates/standing-propagation/leaf-research-selection.md \
  gates/standing-propagation/leaf-computation-parameters.md \
  gates/standing-propagation/leaf-release-governance.md \
  gates/standing-propagation/leaf-monitoring-simulation.md >"$test_root/leaves.out"
grep -Fq 'ALL MET (' "$test_root/leaves.out"

# The passing final report and reconciliation are structurally covered here,
# while driver-owned exact-commit evidence keeps I7 as the sole open gate.
if node "$gate_check" --status \
  gates/standing-propagation/node-integration-review.md >"$test_root/integration-node.out"; then
  echo "standing-propagation integration node unexpectedly fully closed before driver evidence" >&2
  exit 1
fi
grep -Fq 'UNMET I7 (unchecked)' "$test_root/integration-node.out"
grep -Fq 'UNMET: 1 (met: 6)' "$test_root/integration-node.out"

python3 scripts/okf_lint.py "$bundle" --check-index-coverage >"$test_root/lint.out"
grep -Fq 'OKF 0.2 VALID' "$test_root/lint.out"
grep -Fq 'INDEX COVERAGE: complete' "$test_root/lint.out"

# The identity/integration aggregate is the latest complete historical aggregate;
# it recursively replays technology selection, reference architecture,
# production documentation, the foundation suites, immutable prior reviews,
# destructive mutations, OKF/index coverage, placeholders, and diff hygiene.
bash scripts/test_integration_protocol_repair.sh >"$test_root/historical.out"
grep -Fq 'ALL_INTEGRATION_PROTOCOL_REPAIR_GATES_OK' "$test_root/historical.out"

if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' "$bundle" --glob '!**/references/**' >"$test_root/placeholders.out"; then
  echo "unfinished placeholder language found" >&2
  sed -n '1,120p' "$test_root/placeholders.out" >&2
  exit 1
fi

git diff --check

echo ALL_STANDING_PROPAGATION_GATES_OK
