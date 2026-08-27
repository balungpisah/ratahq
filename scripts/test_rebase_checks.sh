#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
BUNDLE=$(CDPATH= cd -- "$SCRIPT_DIR/../knowledge" && pwd)
TEST_ROOT=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-rebase-test.XXXXXX")
trap 'rm -rf -- "$TEST_ROOT"' EXIT HUP INT TERM

python3 "$SCRIPT_DIR/check_rebase.py" "$BUNDLE" >"$TEST_ROOT/rebase.out"
grep -Fq 'REBASE COVERAGE: complete (36/36)' "$TEST_ROOT/rebase.out"
grep -Fq 'CORE JOB-MARKET LEAKS: 0' "$TEST_ROOT/rebase.out"

python3 "$SCRIPT_DIR/check_scenarios.py" "$BUNDLE/trust/stress-scenarios.md" >"$TEST_ROOT/scenarios.out"
grep -Fq 'SCENARIOS: 15/15 present' "$TEST_ROOT/scenarios.out"
grep -Fq 'REQUIRED THREATS: complete' "$TEST_ROOT/scenarios.out"

cp -R "$BUNDLE" "$TEST_ROOT/broken"
printf '\nExternal job-market applications are the core.\n' >>"$TEST_ROOT/broken/vision/problem.md"
if python3 "$SCRIPT_DIR/check_rebase.py" "$TEST_ROOT/broken" >"$TEST_ROOT/leak.out" 2>"$TEST_ROOT/leak.err"; then
    echo 'job-first regression was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'core job-market leak' "$TEST_ROOT/leak.err"

sed -i.bak '/^## S15 /,$d' "$TEST_ROOT/broken/trust/stress-scenarios.md"
if python3 "$SCRIPT_DIR/check_scenarios.py" "$TEST_ROOT/broken/trust/stress-scenarios.md" >"$TEST_ROOT/scenario-bad.out" 2>"$TEST_ROOT/scenario-bad.err"; then
    echo 'missing scenario was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'missing scenario S15' "$TEST_ROOT/scenario-bad.err"

printf '%s\n' 'REBASE_CHECK_TESTS_OK'
