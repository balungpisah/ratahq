#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
BUNDLE="$REPO/knowledge"
GATE_CHECK="$REPO/scripts/check_gate_status.py"
TEST_ROOT=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-production-gates.XXXXXX")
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

bash scripts/test_all_gates.sh >"$TEST_ROOT/foundation.out"
grep -Fq 'ALL_CURRENT_GATES_OK' "$TEST_ROOT/foundation.out"

python3 scripts/okf_lint.py "$BUNDLE" --check-index-coverage >"$TEST_ROOT/lint.out"
grep -Fq 'INDEX COVERAGE: complete' "$TEST_ROOT/lint.out"
grep -Fq 'OKF 0.2 VALID' "$TEST_ROOT/lint.out"

python3 scripts/check_production_readiness.py "$BUNDLE" --check all >"$TEST_ROOT/readiness.out"
grep -Fq 'PRODUCTION READINESS DOCUMENTATION: complete' "$TEST_ROOT/readiness.out"
bash scripts/test_production_readiness_checks.sh >"$TEST_ROOT/readiness-tests.out"
grep -Fq 'PRODUCTION_READINESS_CHECK_TESTS_OK' "$TEST_ROOT/readiness-tests.out"

python3 "$GATE_CHECK" --status \
    gates/production-readiness/leaf-platform-identity.md \
    gates/production-readiness/leaf-security-data-governance.md \
    gates/production-readiness/leaf-delivery-operations.md \
    gates/production-readiness/leaf-integration.md >"$TEST_ROOT/gates.out"
grep -Fq 'ALL MET (' "$TEST_ROOT/gates.out"

python3 scripts/check_production_review.py production-review-evidence.json >"$TEST_ROOT/review.out"
grep -Fq 'PRODUCTION DOCUMENTATION REVIEW: verified' "$TEST_ROOT/review.out"
grep -Fq 'REVIEW BLOCKERS: 0' "$TEST_ROOT/review.out"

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

printf '%s\n' 'ALL_PRODUCTION_DOCUMENTATION_GATES_OK'
