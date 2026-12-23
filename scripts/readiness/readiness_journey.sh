#!/bin/sh
# Walks the readiness journey of docs/readiness.md and prints its table. In CI the table
# also goes to the job summary.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/../.." && pwd)
log=$(mktemp)
trap 'rm -f "$log"' EXIT

status=0
(cd "$REPO/engine" && cargo test --locked -p ratahq-api --lib the_readiness_journey -- --nocapture) >"$log" 2>&1 || status=$?
cat "$log"
[ "$status" -eq 0 ] || exit "$status"

# Cargo succeeds when a filter matches no test, so the headline must be there.
if ! headline=$(grep -E '^(NOT )?READY: [0-9]+ of [0-9]+$' "$log"); then
    echo "READINESS_JOURNEY_FAILED: the test printed no headline, so it did not run" >&2
    exit 1
fi
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    { echo "$headline"; echo; grep '^|' "$log"; } >>"$GITHUB_STEP_SUMMARY"
fi
echo "READINESS_JOURNEY_OK ($headline)"
