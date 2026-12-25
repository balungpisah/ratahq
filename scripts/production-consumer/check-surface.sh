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
    "/management/applications/{application_id}/claims/{claim_id}/dispute-state": "get",
    "/management/applications/{application_id}/lifecycle": "post",
    "/management/clients/{client_id}/lifecycle": "post",
    "/management/operations/{operation_id}": "get",
    "/management/client-lifecycle-operations/{operation_id}": "get",
    "/contribution/typed-claims": "post",
    "/contribution/lifecycle-events": "post",
    "/passport/subjects/{subject}/projection": "get",
    "/passport/grants": "post",
    "/passport/grants/{grant_id}": "get",
    "/passport/grants/{grant_id}/withdraw": "post",
    "/passport/grants/{grant_id}/supersede": "post",
    "/passport/grants/{grant_id}/narrow": "post",
    "/passport/reliability-derivation": "post",
    "/passport/room-moderation-projection": "post",
    "/passport/trust-opinion": "post",
    "/evidence/records": "post",
    "/evidence/transitions": "post",
    "/evidence/platform-handle": "get",
    "/access": "get",
    "/memberships": "post",
    "/memberships/{handle}": "get",
    "/contribution/claims/{claim_id}/dispute-state": "get",
    "/registration-requests": "post",
    "/management/registration-requests": "get",
    "/management/registration-requests/{request_id}": "get",
    "/management/registration-requests/{request_id}/approve": "post",
    "/management/registration-requests/{request_id}/refuse": "post",
    "/management/identity/persons/{subject}": "get",
    "/management/identity/persons/{subject}/resolution-cases": "post",
    "/management/identity/persons/{subject}/resolution-cases/{case}/close": "post",
    "/management/identity/persons/{subject}/canonicalize": "post",
    "/management/identity/persons/{subject}/compromise": "post",
    "/management/identity/merge-proposals": "post",
    "/management/identity/merge-proposals/{proposal_id}": "get",
    "/management/identity/merge-proposals/{proposal_id}/approve": "post",
    "/management/identity/merge-proposals/{proposal_id}/withdraw": "post",
    "/management/identity/merge-proposals/{proposal_id}/refuse": "post",
    "/management/identity/split-proposals": "post",
    "/management/identity/split-proposals/{proposal_id}": "get",
    "/management/identity/split-proposals/{proposal_id}/approve": "post",
    "/management/identity/split-proposals/{proposal_id}/withdraw": "post",
    "/management/identity/split-proposals/{proposal_id}/refuse": "post",
    "/management/identity/persons/{subject}/return": "get",
    "/management/identity/return-proposals": "post",
    "/management/identity/return-proposals/{proposal_id}": "get",
    "/management/identity/return-proposals/{proposal_id}/approve": "post",
    "/management/identity/return-proposals/{proposal_id}/withdraw": "post",
    "/management/identity/return-proposals/{proposal_id}/refuse": "post",
    "/management/identity/returns/{return_id}": "get",
    "/management/identity/returns/{return_id}/notice": "post",
    "/management/identity/returns/{return_id}/notice/recorded": "post",
    "/management/identity/returns/{return_id}/stop": "post",
    "/management/identity/applications/{application}/provider-routes": "post",
    "/management/identity/applications/{application}/provider-routes/{route}": "get",
    "/management/identity/applications/{application}/provider-routes/{route}/keys": "post",
    "/management/identity/applications/{application}/provider-routes/{route}/withdraw": "post",
    "/memberships/{handle}/invitations": "post",
    "/memberships/{handle}/claim-links": "post",
    "/subject/login": "post",
    "/subject/invitations/redeem": "post",
    "/subject/login/callback": "get",
    "/subject/session": "get",
    "/subject/logout": "post",
    "/subject/step-up": "post",
    "/subject/record": "get",
    "/subject/bindings": "get",
    "/subject/bindings/link": "post",
    "/subject/bindings/unlink": "post",
    "/subject/accounts": "get",
    "/subject/accounts/{account}/unlink": {"get", "post"},
    "/subject/accounts/{account}/leave": "post",
    "/subject/accounts/{account}/close-departure": "post",
    "/subject/memberships/current/leave": "post",
    "/subject/memberships/current/close-departure": "post",
    "/subject/recovery-codes": "post",
    "/subject/recovery/attempts": "post",
    "/subject/recovery/contest": "post",
    "/subject/passkeys": {"get", "post"},
    "/subject/passkeys/start": "post",
    "/subject/passkeys/confirmation/start": "post",
    "/subject/passkeys/confirmation": "post",
    "/subject/passkeys/{passkey}/removal": "post",
    "/subject/passkeys/{passkey}/removal/cancel": "post",
    "/subject/returns/request": "post",
    "/subject/returns/request-code": "get",
    "/subject/returns/complete": "post",
    "/subject/returns/object": "post",
    "/subject/open-leaves": "get",
    "/subject/open-leaves/{membership_handle}/decision": "post",
    "/subject/claims/preview": "post",
    "/subject/claims/accept": "post",
    "/subject/claims/{claim_id}/contest": "post",
    "/subject/grants": {"get", "post"},
    "/subject/grants/{grant_id}/narrow": "post",
    "/subject/grants/{grant_id}/withdraw": "post",
    "/management/identity/persons/{subject}/recovery/complete": "post",
}
expected = set(expected_methods)
documented = set(openapi.get("paths", {}))
if documented != expected:
    raise SystemExit(
        "PRODUCTION_CONSUMER_SURFACE_REFUSED: OpenAPI path set drift: "
        f"missing={sorted(expected-documented)} extra={sorted(documented-expected)}"
    )

# POST read routes are registered through `register_post_read(router, &mut admissions, "path",
# method(handler))` so their admission class is chosen beside the handler.
POST_READ = r'register_post_read\(\s*\w+\s*,\s*&mut\s+\w+\s*,\s*"([^"]+)"'
routes = set(re.findall(r'\.route\(\s*"([^"]+)"', source)) | set(re.findall(POST_READ, source))
if routes != expected:
    raise SystemExit(
        "PRODUCTION_CONSUMER_SURFACE_REFUSED: router path set drift: "
        f"missing={sorted(expected-routes)} extra={sorted(routes-expected)}"
    )

for path, expected_method_spec in expected_methods.items():
    methods = expected_method_spec if isinstance(expected_method_spec, set) else {expected_method_spec}
    documented_methods = set(openapi["paths"][path]) & {"get", "post", "put", "patch", "delete", "head", "options", "trace"}
    if documented_methods != methods:
        raise SystemExit(
            f"PRODUCTION_CONSUMER_SURFACE_REFUSED: OpenAPI methods drift at {path}: {sorted(documented_methods)}"
        )
    for method in sorted(methods):
        operation = openapi["paths"].get(path, {}).get(method)
        if operation is None:
            raise SystemExit(
                f"PRODUCTION_CONSUMER_SURFACE_REFUSED: OpenAPI method drift: {method.upper()} {path}"
            )
        route_pattern = rf'\.route\(\s*"{re.escape(path)}"\s*,\s*(?:[a-z]+\([^)]*\)\s*\.\s*)*{method}\s*\('
        post_read_pattern = (
            rf'register_post_read\(\s*\w+\s*,\s*&mut\s+\w+\s*,\s*"{re.escape(path)}"\s*,\s*{method}\s*\('
        )
        if (
            re.search(route_pattern, source, flags=re.DOTALL) is None
            and re.search(post_read_pattern, source, flags=re.DOTALL) is None
        ):
            raise SystemExit(
                f"PRODUCTION_CONSUMER_SURFACE_REFUSED: router method drift: {method.upper()} {path}"
            )

        is_public = path in {
            "/token",
            "/registration-status/challenge",
            "/registration-status",
            "/subject/login",
            "/subject/invitations/redeem",
            "/subject/login/callback",
            "/subject/recovery/attempts",
            "/subject/returns/request",
            "/subject/returns/request-code",
            "/subject/returns/complete",
            "/subject/returns/object",
        }
        if path in {
            "/subject/session",
            "/subject/logout",
            "/subject/step-up",
            "/subject/record",
            "/subject/bindings",
            "/subject/bindings/link",
            "/subject/bindings/unlink",
            "/subject/accounts",
            "/subject/accounts/{account}/unlink",
            "/subject/accounts/{account}/leave",
            "/subject/accounts/{account}/close-departure",
            "/subject/memberships/current/leave",
            "/subject/memberships/current/close-departure",
            "/subject/recovery-codes",
            "/subject/recovery/contest",
            "/subject/passkeys",
            "/subject/passkeys/start",
            "/subject/passkeys/confirmation/start",
            "/subject/passkeys/confirmation",
            "/subject/passkeys/{passkey}/removal",
            "/subject/passkeys/{passkey}/removal/cancel",
            "/subject/open-leaves",
            "/subject/open-leaves/{membership_handle}/decision",
            "/subject/claims/preview",
            "/subject/claims/accept",
            "/subject/claims/{claim_id}/contest",
            "/subject/grants",
            "/subject/grants/{grant_id}/narrow",
            "/subject/grants/{grant_id}/withdraw",
        }:
            expected_security = [{"subjectSession": []}]
        else:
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
