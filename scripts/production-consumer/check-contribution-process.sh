#!/usr/bin/env bash
set -Eeuo pipefail

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPOSITORY_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/../.." && pwd)

legacy_targets=(
    "$REPOSITORY_ROOT/engine/ratahq-api/tests/consumer_boundary_process.rs"
    "$REPOSITORY_ROOT/engine/ratahq-api/tests/production_consumer_process.rs"
    "$REPOSITORY_ROOT/engine/ratahq-consumer-client"
    "$REPOSITORY_ROOT/engine/ratahq-shell"
)

if rg -n '/api/v1/trust/operations|/demo/trust/operations|trust-submission-request' \
    "${legacy_targets[@]}"; then
    printf 'PRODUCTION_CONTRIBUTION_PROCESS_REFUSED: retired route remains in a process/client surface\n' >&2
    exit 1
fi

for required in \
    '/api/v1/contribution/typed-claims' \
    '/api/v1/contribution/lifecycle-events' \
    '/api/v1/contribution/claims/' \
    '/api/v1/passport/subjects/'; do
    rg -Fq "$required" \
        "$REPOSITORY_ROOT/engine/ratahq-api/tests/consumer_boundary_process.rs" \
        "$REPOSITORY_ROOT/engine/ratahq-api/tests/production_consumer_process.rs" || {
        printf 'PRODUCTION_CONTRIBUTION_PROCESS_REFUSED: process coverage lacks %s\n' "$required" >&2
        exit 1
    }
done

RATAHQ_PROCESS_GATE_MODE=contribution "$SCRIPT_DIR/process-journey.sh"
printf 'PRODUCTION_CONTRIBUTION_PROCESS_OK\n'
