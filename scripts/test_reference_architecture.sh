#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
BUNDLE="$REPO/knowledge"
GATE_CHECK=/Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs
TEST_ROOT=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-reference-architecture-gates.XXXXXX")
trap 'rm -rf -- "$TEST_ROOT"' EXIT HUP INT TERM

cd "$REPO"

bash scripts/test_production_docs.sh >"$TEST_ROOT/production.out"
grep -Fq 'ALL_PRODUCTION_DOCUMENTATION_GATES_OK' "$TEST_ROOT/production.out"

python3 scripts/okf_lint.py "$BUNDLE" --check-index-coverage >"$TEST_ROOT/lint.out"
grep -Fq 'INDEX COVERAGE: complete' "$TEST_ROOT/lint.out"
grep -Fq 'OKF 0.2 VALID' "$TEST_ROOT/lint.out"

python3 scripts/check_reference_architecture.py "$BUNDLE" --check all >"$TEST_ROOT/reference.out"
grep -Fq 'REFERENCE ARCHITECTURE DOCUMENTATION: complete' "$TEST_ROOT/reference.out"
grep -Fq 'SEMANTIC REVIEW: immutable human review required' "$TEST_ROOT/reference.out"
bash scripts/test_reference_architecture_checks.sh >"$TEST_ROOT/reference-tests.out"
grep -Fq 'REFERENCE_ARCHITECTURE_CHECK_TESTS_OK' "$TEST_ROOT/reference-tests.out"
python3 scripts/test_reference_architecture_review_checks.py >"$TEST_ROOT/review-checker-tests.out" 2>&1
grep -Fq 'OK' "$TEST_ROOT/review-checker-tests.out"

node "$GATE_CHECK" --status \
    gates/reference-architecture/leaf-foundations-modules.md \
    gates/reference-architecture/leaf-state-derivation.md \
    gates/reference-architecture/leaf-privacy-projection.md \
    gates/reference-architecture/leaf-research-validation.md >"$TEST_ROOT/gates.out"
grep -Fq 'ALL MET (' "$TEST_ROOT/gates.out"

if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' "$BUNDLE" --glob '!**/references/**' >"$TEST_ROOT/placeholders.out"; then
    echo 'unfinished placeholder language found' >&2
    cat "$TEST_ROOT/placeholders.out" >&2
    exit 1
fi

git diff --check
printf '%s\n' 'ALL_REFERENCE_ARCHITECTURE_GATES_OK'
