#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
BUNDLE="$REPO/knowledge"
GATE_CHECK="$REPO/scripts/check_gate_status.py"
TEST_ROOT=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-production-gates.XXXXXX")
trap 'rm -rf -- "$TEST_ROOT"' EXIT HUP INT TERM

cd "$REPO"

# Current descriptions must agree with the handlers. Dated decisions keep their
# original status and record later implementations in a separate note.
python3 - <<'PYDOC'
from pathlib import Path

service = Path("engine/ratahq-service/src")
trust = (service / "trust_evidence.rs").read_text()
proposals = (service / "consumer/proposals.rs").read_text()
decision = Path("knowledge/passport/person-control-decisions-2026-12-23.md").read_text()
if "context the parameters map" in trust:
    raise SystemExit("trust evidence still describes context mapping")
if ".split_merge_at(" in proposals and "`split_merge`" in proposals.partition("use ")[0]:
    raise SystemExit("proposal documentation names the test-only split operation")
if "there are no passkeys" in decision and "/subject/passkeys" not in decision:
    raise SystemExit("the dated decision needs an update for the passkey routes")
PYDOC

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
