#!/usr/bin/env bash
# Every documented integration example runs, and sends what the contract and the server accept.
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
GATE_REFUSAL_PREFIX=DOCUMENTED_EXAMPLES_REFUSED

target=$(cd "$REPO_ROOT/engine" && cargo metadata --locked --no-deps --format-version 1 \
    | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')
(cd "$REPO_ROOT/engine" && cargo build --locked -p ratahq-consumer-client -p ratahq-cli) || \
    fail 'the command-line clients do not build'
PATH="$target/debug:$PATH" python3 "$SCRIPT_DIR/documented-examples/check.py"
"$SCRIPT_DIR/run-named-test.sh" ratahq-api lib \
    consumer::documented_examples_tests::every_documented_request_is_well_formed
echo DOCUMENTED_EXAMPLES_OK
