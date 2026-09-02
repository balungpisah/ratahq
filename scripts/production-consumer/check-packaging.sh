#!/usr/bin/env bash
set -Eeuo pipefail

REPO_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
DOCKERFILE="$REPO_ROOT/Dockerfile"
MANIFEST="$REPO_ROOT/deploy/kubernetes/ratahq.yaml"
SQL_TEMPLATE="$REPO_ROOT/deploy/sql/least-privilege.sql.example"
RUNBOOK="$REPO_ROOT/operations/production-consumer-v1.md"
API_SRC="$REPO_ROOT/engine/ratahq-api/src"
POSTGRES_SRC="$REPO_ROOT/engine/ratahq-store-postgres/src"

fail() {
    printf 'PRODUCTION_CONSUMER_PACKAGING_REFUSED: %s\n' "$*" >&2
    exit 1
}

require_text() {
    local file=$1 pattern=$2 label=$3
    rg -q -- "$pattern" "$file" || fail "$label"
}

[ -f "$REPO_ROOT/.dockerignore" ] || fail '.dockerignore missing'
[ -f "$DOCKERFILE" ] || fail 'Dockerfile missing'
[ -f "$MANIFEST" ] || fail 'Kubernetes manifest missing'
[ -f "$SQL_TEMPLATE" ] || fail 'least-privilege SQL missing'

require_text "$DOCKERFILE" '^FROM .+ AS builder$' 'multi-stage builder missing'
require_text "$DOCKERFILE" '^FROM debian:bookworm-slim AS runtime$' 'minimal runtime missing'
require_text "$DOCKERFILE" 'cargo build .*--locked.*--release.*--bin ratahq-api' 'locked release build missing'
require_text "$DOCKERFILE" '^USER 65532:65532$' 'non-root runtime user missing'
require_text "$DOCKERFILE" '^HEALTHCHECK ' 'container healthcheck missing'
require_text "$MANIFEST" 'runAsNonRoot: true' 'pod non-root policy missing'
require_text "$MANIFEST" 'readOnlyRootFilesystem: true' 'read-only root filesystem missing'
require_text "$MANIFEST" 'allowPrivilegeEscalation: false' 'privilege escalation denial missing'
require_text "$MANIFEST" 'drop: \["ALL"\]' 'capability drop missing'
require_text "$MANIFEST" 'path: /healthz' 'liveness endpoint missing'
require_text "$MANIFEST" 'path: /readyz' 'readiness endpoint missing'
require_text "$MANIFEST" 'terminationGracePeriodSeconds: 45' 'bounded termination missing'
require_text "$MANIFEST" 'RATAHQ_DATABASE_URL' 'database secret reference missing'
require_text "$MANIFEST" 'secretKeyRef:' 'database URL must come from Secret'
require_text "$SQL_TEMPLATE" '^REVOKE CREATE ON SCHEMA' 'schema create revocation missing'
require_text "$SQL_TEMPLATE" '^GRANT USAGE ON SCHEMA' 'runtime schema usage grant missing'
require_text "$SQL_TEMPLATE" '^REVOKE INSERT, UPDATE, DELETE ON TABLE .*_sqlx_migrations' \
    'runtime migration-table mutation revocation missing'
if rg -q 'GRANT .*ON ALL TABLES' "$SQL_TEMPLATE"; then
    fail 'runtime SQL grants broader DML than the supported store path'
fi
require_text "$RUNBOOK" 'ratahq-api --migrate-only' 'explicit migrate-only procedure missing'
require_text "$RUNBOOK" 'runtime-role URL' 'runtime/migration role separation missing'
rg -q 'healthz' "$API_SRC" || fail 'binary does not expose liveness used by packaging'
rg -q 'readyz' "$API_SRC" || fail 'binary does not expose readiness used by packaging'
rg -q 'check_runtime_readiness' "$API_SRC/main.rs" "$POSTGRES_SRC" || \
    fail 'readiness does not verify writable-primary and runtime privilege posture'
rg -q 'durable service became poisoned; restart required' "$API_SRC/main.rs" || \
    fail 'unresolved durable poison does not force supervisor restart'
rg -q -- 'migrate-only|migrate_only' "$API_SRC" || fail 'binary does not expose migrate-only mode'
rg -q 'connect_runtime|connect_without_migrations|connect_without_ddl' "$API_SRC" "$POSTGRES_SRC" || \
    fail 'normal serve does not use a migration-free runtime connection seam'
python3 - "$API_SRC/main.rs" <<'PY' || exit 1
import pathlib
import sys

source = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")

def valid_startup_order(candidate: str) -> bool:
    connect = candidate.find("PostgresStore::connect_runtime")
    readiness = candidate.find("store.check_runtime_readiness()", connect + 1)
    restore = candidate.find("PersistedService::start", connect + 1)
    return -1 not in (connect, readiness, restore) and connect < readiness < restore

if not valid_startup_order(source):
    raise SystemExit(
        "PRODUCTION_CONSUMER_PACKAGING_REFUSED: runtime privilege readiness is not before service restore"
    )
mutated = source.replace("store.check_runtime_readiness()", "store.runtime_check_removed()", 1)
if valid_startup_order(mutated):
    raise SystemExit(
        "PRODUCTION_CONSUMER_PACKAGING_REFUSED: startup-order mutation control did not fail"
    )
wait_start = source.find("async fn wait_for_stop")
wait_end = source.find("async fn wait_for_database_health", wait_start)
if wait_start < 0 or wait_end < 0 or "server_result = server" not in source[wait_start:wait_end]:
    raise SystemExit(
        "PRODUCTION_CONSUMER_PACKAGING_REFUSED: HTTP server completion is absent from the stop arbiter"
    )
PY
if sed -n '/^apiVersion: batch\/v1$/,/^---$/p' "$MANIFEST" | \
    rg -q 'RATAHQ_CONFIG_PATH|custody|genesis|bootstrap'; then
    fail 'migrate-only Job mounts service configuration or custody'
fi

# Deployment templates construct URLs from runtime-provided `$...` variables. Continue to reject
# literal URL passwords while allowing those secret references to remain in version control.
if rg -q '(postgres(ql)?://[^[:space:]]+:[^$[:space:]@][^[:space:]@]*@|BEGIN (RSA|OPENSSH|PRIVATE) KEY)' \
    "$REPO_ROOT/deploy" "$DOCKERFILE"; then
    fail 'deployment assets contain apparent live credentials'
fi

tmp_dir=$(mktemp -d)
trap 'rm -rf -- "$tmp_dir"' EXIT
sed 's/^USER 65532:65532$/USER root/' "$DOCKERFILE" >"$tmp_dir/root.Dockerfile"
if rg -q '^USER 65532:65532$' "$tmp_dir/root.Dockerfile"; then
    fail 'non-root mutation self-test is invalid'
fi
sed 's/readOnlyRootFilesystem: true/readOnlyRootFilesystem: false/' "$MANIFEST" >"$tmp_dir/writable.yaml"
if rg -q 'readOnlyRootFilesystem: true' "$tmp_dir/writable.yaml"; then
    fail 'read-only mutation self-test is invalid'
fi

cargo build --manifest-path "$REPO_ROOT/engine/Cargo.toml" --locked --release --bin ratahq-api

if command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; then
    docker build --check --file "$DOCKERFILE" "$REPO_ROOT"
fi

printf 'PRODUCTION_CONSUMER_PACKAGING_OK\n'
