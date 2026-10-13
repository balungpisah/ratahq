#!/usr/bin/env bash
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
GATE_REFUSAL_PREFIX=PRODUCTION_CONSUMER_SURFACE_REFUSED
CONSUMER="$REPO_ROOT/engine/ratahq-api/src/consumer.rs"
OPENAPI="$REPO_ROOT/api/production-consumer-v1/openapi.json"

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
    "/history",
    "/history/detail",
    "/management/history",
    "/management/history/{event_id}",
    "/management/clients",
    "/registration-status/challenge",
    "/registration-status",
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
expected_methods = {
    "/token": "post",
    "/history": "post",
    "/history/detail": "post",
    "/management/history": "get",
    "/management/history/{event_id}": "get",
    "/management/clients": "get",
    "/registration-status/challenge": "post",
    "/registration-status": "post",
    "/management/applications": "post",
    "/management/clients/{client_id}/lifecycle": "post",
    "/management/operations/{operation_id}": "get",
    "/management/client-lifecycle-operations/{operation_id}": "get",
    "/contribution/typed-claims": "post",
    "/contribution/lifecycle-events": "post",
    "/passport/subjects/{subject}/projection": "get",
    "/contribution/claims/{claim_id}/dispute-state": "get",
    "/registration-requests": "post",
    "/management/registration-requests": "get",
    "/management/registration-requests/{request_id}": "get",
    "/management/registration-requests/{request_id}/approve": "post",
    "/management/registration-requests/{request_id}/refuse": "post",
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

for path, method in expected_methods.items():
    operation = openapi["paths"].get(path, {}).get(method)
    if operation is None:
        raise SystemExit(
            f"PRODUCTION_CONSUMER_SURFACE_REFUSED: OpenAPI method drift: {method.upper()} {path}"
        )
    route_pattern = rf'\.route\(\s*"{re.escape(path)}"\s*,\s*{method}\s*\('
    if re.search(route_pattern, source, flags=re.DOTALL) is None:
        raise SystemExit(
            f"PRODUCTION_CONSUMER_SURFACE_REFUSED: router method drift: {method.upper()} {path}"
        )

    is_public = path in {"/token", "/registration-status/challenge", "/registration-status"}
    expected_security = [] if is_public else [{"workloadBearer": []}]
    if operation.get("security", []) != expected_security:
        raise SystemExit(
            f"PRODUCTION_CONSUMER_SURFACE_REFUSED: security drift: {method.upper()} {path} "
            f"expected={expected_security!r} found={operation.get('security', [])!r}"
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
