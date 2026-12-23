#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
BUNDLE="$REPO/knowledge"
GATE_CHECK="$REPO/scripts/check_gate_status.py"
TEST_ROOT=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-all-gates.XXXXXX")
trap 'rm -rf -- "$TEST_ROOT"' EXIT HUP INT TERM

cd "$REPO"

for gate in gates/*.md; do
    grep -Fq 'Historical gate record:' "$gate"
    grep -Fxq 'historical: true' "$gate"
done

python3 scripts/check_gate_wiring.py --wiring-only >"$TEST_ROOT/wiring.out"
grep -Fq 'GATE WIRING: noncircular' "$TEST_ROOT/wiring.out"

# SEC-RISK-03: engine secrets use subtle::ConstantTimeEq and base64 uses URL_SAFE_NO_PAD.
python3 scripts/check_security_primitives.py >"$TEST_ROOT/security-primitives.out"
grep -Fq 'SECURITY_PRIMITIVES_OK' "$TEST_ROOT/security-primitives.out"

# Validate the successor AI-review rule and refusal cases, without treating test
# evidence as an actual campaign approval or requiring a review before local development.
python3 scripts/check_standing_successor_ai_review.py --policy-only >"$TEST_ROOT/ai-review-policy.out"
grep -Fxq 'STANDING_SUCCESSOR_AI_REVIEW_POLICY_VALID' "$TEST_ROOT/ai-review-policy.out"
python3 scripts/test_standing_successor_ai_review.py >"$TEST_ROOT/ai-review-tests.out" 2>&1

# Both production admission profiles and the active AI policy are exercised in CI.
# Preparation success is not a release decision; deployment uses --require-admitted.
# The self-test reports lapsed evidence on stderr, which stays visible here.
python3 scripts/production-admission/check_documents.py --governance >"$TEST_ROOT/production-policy.out"
python3 scripts/production-admission/check_evidence_packet.py --self-test >"$TEST_ROOT/production-evidence.out"
python3 scripts/production-admission/test_check_evidence_packet.py >"$TEST_ROOT/production-v1-tests.out" 2>&1
python3 scripts/production-admission/test_ai_admission.py >"$TEST_ROOT/production-ai-tests.out" 2>&1

# The backup and removals-copy scripts' own regressions, against fake tools (Linux only, like them).
python3 scripts/development/test_backup_postgres.py >"$TEST_ROOT/backup-tests.out" 2>&1
python3 scripts/development/test_copy_removals.py >"$TEST_ROOT/removals-copy-tests.out" 2>&1

python3 scripts/check_final_review.py review-evidence.json >"$TEST_ROOT/review.out"
grep -Fq 'FINAL REVIEW ARTIFACT: verified' "$TEST_ROOT/review.out"

python3 scripts/check_gate_wiring.py --current-status >"$TEST_ROOT/root-gates.out"
grep -Fq 'SUBSTANTIVE ROOT GATES: all marked' "$TEST_ROOT/root-gates.out"

python3 "$GATE_CHECK" --status \
    gates/review-rectification/leaf-governance-reliance.md \
    gates/review-rectification/leaf-standing-disclosure.md \
    gates/review-rectification/leaf-semantics-propagation.md \
    gates/review-rectification/leaf-integration.md >"$TEST_ROOT/gates.out"
grep -Fq 'ALL MET (' "$TEST_ROOT/gates.out"

python3 scripts/okf_lint.py "$BUNDLE" --check-index-coverage >"$TEST_ROOT/lint.out"
grep -Fq 'OKF 0.2 VALID' "$TEST_ROOT/lint.out"
grep -Fq 'INDEX COVERAGE: complete' "$TEST_ROOT/lint.out"

bash scripts/test_okf_lint.sh >"$TEST_ROOT/lint-tests.out"
grep -Fq 'OKF_LINTER_TESTS_OK' "$TEST_ROOT/lint-tests.out"

python3 scripts/check_rebase.py "$BUNDLE" >"$TEST_ROOT/rebase.out"
grep -Fq 'REBASE COVERAGE: complete (36/36)' "$TEST_ROOT/rebase.out"
grep -Fq 'CORE JOB-MARKET LEAKS: 0' "$TEST_ROOT/rebase.out"

python3 scripts/check_scenarios.py "$BUNDLE/trust/stress-scenarios.md" >"$TEST_ROOT/scenarios.out"
grep -Fq 'SCENARIOS: 37/37 present' "$TEST_ROOT/scenarios.out"
grep -Fq 'STRUCTURED FIELDS: complete' "$TEST_ROOT/scenarios.out"
grep -Fq 'REQUIRED THREATS: complete' "$TEST_ROOT/scenarios.out"
grep -Fq 'TEXTUAL OUTCOME ANCHORS: 14/14 present' "$TEST_ROOT/scenarios.out"
grep -Fq 'SEMANTIC REVIEW: human immutable review required' "$TEST_ROOT/scenarios.out"

python3 scripts/check_review_rectification.py "$BUNDLE" --check all >"$TEST_ROOT/rectification.out"
grep -Fq 'REVIEW RECTIFICATION SHAPES: present' "$TEST_ROOT/rectification.out"

bash scripts/test_rebase_checks.sh >"$TEST_ROOT/rebase-tests.out"
grep -Fq 'REBASE_CHECK_TESTS_OK' "$TEST_ROOT/rebase-tests.out"

# Frozen review artifacts: byte/hash-pinned evidence under knowledge/references/.
# A readability sweep (2026-09-07) broke two of these while their stand-alone
# scripts were wired nowhere, so they run here where CI keeps them honest.
python3 scripts/check_standing_successor_v3_review.py >"$TEST_ROOT/successor-v3.out"
grep -Fq 'STANDING SUCCESSOR V3 REVIEW: verified rejection' "$TEST_ROOT/successor-v3.out"

python3 scripts/check_integration_protocol_repair.py "$BUNDLE" --check review >"$TEST_ROOT/integration-review.out"
grep -Fq 'REJECTED INTEGRATION REVIEWS: exact artifacts reconciled' "$TEST_ROOT/integration-review.out"

python3 scripts/check_standing_propagation_decision.py "$BUNDLE" --check all >"$TEST_ROOT/propagation-decision.out"
grep -Fq 'STANDING PROPAGATION DECISION: complete' "$TEST_ROOT/propagation-decision.out"

python3 scripts/check_standing_successor_review.py standing-successor-review-evidence.json >"$TEST_ROOT/successor-review.out"
grep -Fq 'STANDING SUCCESSOR REVIEW: verified rejection' "$TEST_ROOT/successor-review.out"

# Research-oracle contract suite: the standing-* scripts are opt-in and wired nowhere, so
# the crate's own tests run here where CI keeps them honest. The two-channel replay already
# bit-rotted once when the sealed-v7 serialization changed underneath it.
cargo test --release --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml

# git grep exits 1 for "nothing found"; any other failure means the search did not run.
if git grep -nIE --untracked 'TODO|TBD|FIXME|placeholder|coming soon|fill this' -- "$BUNDLE" ':(exclude,glob)**/references/**' >"$TEST_ROOT/placeholders.out"; then
    echo 'unfinished placeholder language found' >&2
    cat "$TEST_ROOT/placeholders.out" >&2
    exit 1
else
    status=$?
    if [ "$status" -ne 1 ]; then
        echo "placeholder search failed: git grep exited $status" >&2
        exit 1
    fi
fi
python3 scripts/check_markdown_links.py >"$TEST_ROOT/links.out"
grep -Fq 'MARKDOWN LINKS: all relative targets resolve' "$TEST_ROOT/links.out"


git diff --check
printf '%s\n' 'ALL_CURRENT_GATES_OK'
