#!/usr/bin/env bash
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
GATE_REFUSAL_PREFIX=PRODUCTION_CONSUMER_CONTRACT_REFUSED
API_SRC="$REPO_ROOT/engine/ratahq-api/src"
RUNBOOK="$REPO_ROOT/operations/production-consumer-v1.md"

for pattern in '/api/v1' '/healthz' '/readyz'; do
    rg -q -- "$pattern" "$API_SRC" "$RUNBOOK" || fail "public contract missing $pattern"
done
rg -q -- '/api/v1/passport/trust-opinion' "$RUNBOOK" || fail 'runbook does not cover trust opinions'
rg -q 'Idempotency-Key' "$REPO_ROOT/engine/ratahq-api/src/extract.rs" || \
    fail 'consequential request idempotency is not carried by the supported header'
rg -q 'RATAHQ_CONFIG_PATH' "$API_SRC" || fail 'versioned config is not wired'
rg -q 'RATAHQ_DATABASE_URL' "$API_SRC" || fail 'PostgreSQL configuration is not wired'
rg -q -- '--migrate-only|migrate-only' "$API_SRC" || fail 'migrate-only mode is not wired'
if rg -q 'RATAHQ_OPERATOR_TOKEN|InMemoryStore::new' "$API_SRC/main.rs"; then
    fail 'normal binary retains test/operator bypass'
fi

printf 'PRODUCTION_CONSUMER_CONTRACT_OK\n'
