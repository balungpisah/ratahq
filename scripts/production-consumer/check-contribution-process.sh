#!/usr/bin/env bash
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
GATE_REFUSAL_PREFIX=PRODUCTION_CONTRIBUTION_PROCESS_REFUSED

legacy_targets=(
    "$REPO_ROOT/engine/ratahq-api/tests/consumer_boundary_process.rs"
    "$REPO_ROOT/engine/ratahq-api/tests/production_consumer_process.rs"
    "$REPO_ROOT/engine/ratahq-api/tests/process_support"
    "$REPO_ROOT/engine/ratahq-consumer-client"
    "$REPO_ROOT/engine/ratahq-shell"
)

if rg -n '/api/v1/trust/operations|/demo/trust/operations|trust-submission-request' \
    "${legacy_targets[@]}"; then
    fail 'retired route remains in a process/client surface'
fi

for required in \
    '/api/v1/contribution/typed-claims' \
    '/api/v1/contribution/lifecycle-events' \
    '/api/v1/contribution/claims/' \
    '/api/v1/passport/subjects/'; do
    rg -Fq "$required" \
        "$REPO_ROOT/engine/ratahq-api/tests/consumer_boundary_process.rs" \
        "$REPO_ROOT/engine/ratahq-api/tests/production_consumer_process.rs" \
        "$REPO_ROOT/engine/ratahq-api/tests/process_support" || \
        fail "process coverage lacks $required"
done

RATAHQ_PROCESS_GATE_MODE=contribution "$SCRIPT_DIR/process-journey.sh"
printf 'PRODUCTION_CONTRIBUTION_PROCESS_OK\n'
