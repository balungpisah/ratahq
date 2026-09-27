#!/usr/bin/env bash
set -Eeuo pipefail

REPO_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
CONSUMER="$REPO_ROOT/engine/ratahq-api/src/consumer.rs"
OPENAPI="$REPO_ROOT/api/production-consumer-v1/openapi.json"

fail() {
    printf 'PRODUCTION_CONSUMER_SURFACE_REFUSED: %s\n' "$*" >&2
    exit 1
}

python3 - "$CONSUMER" "$OPENAPI" <<'PY' || exit 1
import json
import pathlib
import re
import sys

source_path = pathlib.Path(sys.argv[1])
openapi_path = pathlib.Path(sys.argv[2])
source = source_path.read_text(encoding="utf-8")
openapi = json.loads(openapi_path.read_text(encoding="utf-8"))

expected = {
    "/token",
    "/management/applications",
    "/management/clients/{client_id}/lifecycle",
    "/management/operations/{operation_id}",
    "/management/client-lifecycle-operations/{operation_id}",
    "/contribution/typed-claims",
    "/contribution/lifecycle-events",
    "/passport/subjects/{subject}/projection",
    "/contribution/claims/{claim_id}/dispute-state",
    "/registration-requests",
    "/management/registration-requests",
    "/management/registration-requests/{request_id}",
    "/management/registration-requests/{request_id}/approve",
    "/management/registration-requests/{request_id}/refuse",
}
documented = set(openapi.get("paths", {}))
if documented != expected:
    raise SystemExit(
        "PRODUCTION_CONSUMER_SURFACE_REFUSED: OpenAPI path set drift: "
        f"missing={sorted(expected-documented)} extra={sorted(documented-expected)}"
    )

routes = set(re.findall(r'\.route\(\s*"([^"]+)"', source))
if routes != expected:
    raise SystemExit(
        "PRODUCTION_CONSUMER_SURFACE_REFUSED: router path set drift: "
        f"missing={sorted(expected-routes)} extra={sorted(routes-expected)}"
    )
nests = re.findall(r'\.nest\(\s*"([^"]+)"', source)
if nests != ["/api/v1"]:
    raise SystemExit(
        f"PRODUCTION_CONSUMER_SURFACE_REFUSED: expected only /api/v1 nest, found {nests}"
    )
if openapi.get("servers") != [{"url": "/api/v1"}]:
    raise SystemExit("PRODUCTION_CONSUMER_SURFACE_REFUSED: OpenAPI server drift")

for forbidden in (
    "ratahq_engine::",
    "sqlx::",
    "PostgresStore",
    "MaintenanceToken::",
    "put_manifest(",
    "put_artifact(",
    "operator_router",
):
    if forbidden in source:
        raise SystemExit(
            f"PRODUCTION_CONSUMER_SURFACE_REFUSED: forbidden direct seam {forbidden!r}"
        )

for path in documented | routes:
    lowered = path.lower()
    if path.startswith("/v1") or any(
        word in lowered for word in ("maintenance", "operator", "score", "artifact", "experiment")
    ):
        raise SystemExit(
            f"PRODUCTION_CONSUMER_SURFACE_REFUSED: forbidden consumer route {path!r}"
        )
PY

printf 'PRODUCTION_CONSUMER_SURFACE_OK\n'
