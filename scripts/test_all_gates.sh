#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
BUNDLE="$REPO/knowledge"
GATE_CHECK="$REPO/scripts/check_gate_status.py"
TEST_ROOT=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-all-gates.XXXXXX")
# Each step writes to a file here. A gate that stops shows the file of the step that stopped it.
finish() {
    status=$?
    trap - EXIT
    if [ "$status" -ne 0 ]; then
        last=$(ls -t -- "$TEST_ROOT" | head -n 1)
        printf '%s stopped with exit %s; last step output: %s\n' "$0" "$status" "${last:-none}" >&2
        [ -z "$last" ] || tail -n 60 -- "$TEST_ROOT/$last" >&2
    fi
    rm -rf -- "$TEST_ROOT"
    exit "$status"
}
trap finish EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

cd "$REPO"

for gate in gates/*.md; do
    grep -Fq 'Historical gate record:' "$gate"
    grep -Fxq 'historical: true' "$gate"
done

python3 scripts/check_gate_wiring.py --wiring-only >"$TEST_ROOT/wiring.out"
grep -Fq 'GATE WIRING: noncircular' "$TEST_ROOT/wiring.out"
python3 scripts/test_check_gate_wiring.py >"$TEST_ROOT/wiring-tests.out" 2>&1
python3 scripts/test_falsify_guards.py >"$TEST_ROOT/falsify-tests.out" 2>&1
python3 scripts/test_ci_alarm_decision.py >"$TEST_ROOT/alarm-tests.out" 2>&1
python3 scripts/test_workflow_hardening.py >"$TEST_ROOT/workflow-hardening-tests.out" 2>&1

# Every test and file that a gate or a workflow names must exist.
python3 scripts/check_gate_references.py >"$TEST_ROOT/references.out"
grep -Fq 'GATE_REFERENCES_OK' "$TEST_ROOT/references.out"
python3 scripts/test_check_gate_references.py >"$TEST_ROOT/references-tests.out" 2>&1

# The proxy forwards exactly the routes that the API and shell routers serve.
python3 scripts/development/test_edge_route_contract.py
python3 scripts/development/check-edge-route-contract.py --static >"$TEST_ROOT/edge-routes.out"
grep -Fxq 'DEVELOPMENT_EDGE_ROUTE_CONTRACT_STATIC_OK' "$TEST_ROOT/edge-routes.out"

# The database privileges in the manifest, deployment template and process gate must agree.
python3 scripts/check_contextual_passport.py --boundary >"$TEST_ROOT/boundary.out"
grep -Fxq 'CONTEXTUAL_PASSPORT_BOUNDARY_OK' "$TEST_ROOT/boundary.out"

# SEC-RISK-03: engine secrets use subtle::ConstantTimeEq and base64 uses URL_SAFE_NO_PAD.
python3 scripts/check_security_primitives.py >"$TEST_ROOT/security-primitives.out"
grep -Fq 'SECURITY_PRIMITIVES_OK' "$TEST_ROOT/security-primitives.out"

# Both production admission profiles are exercised in CI.
# Preparation success is not a release decision; deployment uses --require-admitted.
# The self-test reports lapsed evidence on stderr, which stays visible here.
python3 scripts/production-admission/check_documents.py --governance >"$TEST_ROOT/production-policy.out"
python3 scripts/production-admission/check_evidence_packet.py --self-test >"$TEST_ROOT/production-evidence.out"
python3 scripts/production-admission/test_check_evidence_packet.py >"$TEST_ROOT/production-v1-tests.out" 2>&1
python3 scripts/production-admission/test_ai_admission.py >"$TEST_ROOT/production-ai-tests.out" 2>&1

# The backup and removals-copy scripts' own regressions, against fake tools (Linux only, like them).
python3 scripts/development/test_backup_postgres.py >"$TEST_ROOT/backup-tests.out" 2>&1
python3 scripts/development/test_copy_removals.py >"$TEST_ROOT/removals-copy-tests.out" 2>&1
bash scripts/development/test-backup-restore-contract.sh >"$TEST_ROOT/backup-contract.out"
grep -Fxq 'BACKUP_CONTRACT_OK' "$TEST_ROOT/backup-contract.out"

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

bash scripts/check_diff_whitespace.sh >"$TEST_ROOT/diff.out"
grep -Fq 'DIFF_WHITESPACE_OK' "$TEST_ROOT/diff.out"

printf '%s\n' 'ALL_CURRENT_GATES_OK'
