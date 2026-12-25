#!/usr/bin/env bash
# Run exactly one named Rust test and refuse Cargo's successful zero-test outcome.
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
GATE_REFUSAL_PREFIX=PRODUCTION_CONSUMER_NAMED_TEST_REFUSED

usage() {
    echo 'usage: scripts/production-consumer/run-named-test.sh PACKAGE (lib | test TARGET | bin TARGET) TEST_NAME' >&2
    exit 64
}

[ "$#" -ge 3 ] || usage
package=$1
kind=$2
shift 2

case "$kind" in
    lib)
        [ "$#" -eq 1 ] || usage
        cargo_target=(--lib)
        test_name=$1
        ;;
    test)
        [ "$#" -eq 2 ] || usage
        cargo_target=(--test "$1")
        test_name=$2
        ;;
    bin)
        [ "$#" -eq 2 ] || usage
        cargo_target=(--bin "$1")
        test_name=$2
        ;;
    *) usage ;;
esac

# For a test target that needs features of its package, set RATAHQ_NAMED_TEST_FEATURES.
if [ -n "${RATAHQ_NAMED_TEST_FEATURES:-}" ]; then
    cargo_target+=(--features "$RATAHQ_NAMED_TEST_FEATURES")
fi

output=$(mktemp "${TMPDIR:-/tmp}/ratahq-named-test.XXXXXX")
trap 'rm -f -- "$output"' EXIT HUP INT TERM

set +e
(
    cd "$REPO_ROOT/engine"
    CARGO_TERM_COLOR=never cargo test --locked -p "$package" "${cargo_target[@]}" \
        "$test_name" -- --exact --nocapture --test-threads=1
) 2>&1 | tee "$output"
status=${PIPESTATUS[0]}
set -e

if [ "$status" -ne 0 ]; then
    echo "PRODUCTION_CONSUMER_NAMED_TEST_REFUSED: $test_name exited $status" >&2
    exit "$status"
fi

# Serial libtest output prints the name before executing the test. Uncaptured child
# logs can separate that prefix from the final `ok`; Cargo's status and exact summary
# below prove the started test passed, as in the whole-workspace gate.
awk -v prefix="test $test_name ... " 'index($0, prefix) == 1 { found = 1 } END { exit !found }' \
    "$output" || fail "$test_name did not execute"
grep -Eq '^test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; [0-9]+ filtered out;' "$output" || \
    fail "$test_name did not produce an exact one-test summary"

echo "PRODUCTION_CONSUMER_NAMED_TEST_OK: $test_name"
