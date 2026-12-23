#!/usr/bin/env bash
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
GATE_REFUSAL_PREFIX=PRODUCTION_CONSUMER_READINESS_REFUSED
READINESS="$REPO_ROOT/operations/production-consumer-v1.md"

validate_readiness() {
    local file=$1
    [ -f "$file" ] || return 1
    local required
    for required in \
        '^## Readiness truth and release dependencies$' \
        'only closed when its' \
        'leaf-service-state' \
        'leaf-client-auth' \
        'leaf-postgres' \
        'leaf-consumer-service' \
        'leaf-api' \
        'leaf-process' \
        'leaf-operations' \
        'leaf-review' \
        'node-authority' \
        'node-consumer' \
        'node-release' \
        'G119' \
        'G122' \
        'which is not a low value' \
        'not a universal score' \
        'Hidden control and collusion remain observationally' \
        'Real environment deployment evidence' \
        'Governed production custody and reviewed approval' \
        'Provider/ingress integration' \
        'AI security and privacy review' \
        'external assurance is optional' \
        'zero unresolved Blockers and Majors' \
        '\-\-require-admitted' \
        'Governed release admission' \
        'separately authorized contextual-orientation release' \
        'prevent a claim of actual production admission'; do
        rg -q -- "$required" "$file" || return 1
    done
}

validate_readiness "$READINESS" || fail 'readiness boundary or dependency list is incomplete'

tmp_dir=$(mktemp -d)
trap 'rm -rf -- "$tmp_dir"' EXIT
sed '/Provider\/ingress integration/d' "$READINESS" >"$tmp_dir/no-ingress.md"
! validate_readiness "$tmp_dir/no-ingress.md" || fail 'missing external dependency mutation was accepted'

# Live trust opinions are served, so the retired refusal must not come back as current fact.
if rg -n 'propagation-not-authorized' "$READINESS"; then
    fail 'readiness document says the live trust opinions are not authorized'
fi

if rg -n -i '(is|are|now|fully)[[:space:]-]+production[- ]ready|production admission (is|has been) (approved|complete)' \
    "$READINESS"; then
    fail 'readiness document overclaims production admission'
fi

printf 'PRODUCTION_CONSUMER_READINESS_OK\n'
