#!/usr/bin/env bash
# Run exactly one named Rust test and refuse Cargo's successful zero-test outcome.
set -Eeuo pipefail

REPO_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)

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

output=$(mktemp "${TMPDIR:-/tmp}/ratahq-named-test.XXXXXX")
trap 'rm -f -- "$output"' EXIT HUP INT TERM

set +e
(
    cd "$REPO_ROOT/engine"
    CARGO_TERM_COLOR=never cargo test --locked -p "$package" "${cargo_target[@]}" \
        "$test_name" -- --exact --nocapture
) 2>&1 | tee "$output"
status=${PIPESTATUS[0]}
set -e

if [ "$status" -ne 0 ]; then
    echo "PRODUCTION_CONSUMER_NAMED_TEST_REFUSED: $test_name exited $status" >&2
    exit "$status"
fi

grep -Fqx "test $test_name ... ok" "$output" || {
    echo "PRODUCTION_CONSUMER_NAMED_TEST_REFUSED: $test_name did not execute successfully" >&2
    exit 1
}
grep -Eq '^test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; [0-9]+ filtered out;' "$output" || {
    echo "PRODUCTION_CONSUMER_NAMED_TEST_REFUSED: $test_name did not produce an exact one-test summary" >&2
    exit 1
}

echo "PRODUCTION_CONSUMER_NAMED_TEST_OK: $test_name"
