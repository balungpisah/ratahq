#!/usr/bin/env bash
set -Eeuo pipefail

REPO_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
CONTRACT="$REPO_ROOT/api/production-consumer-v1"

fail() {
    printf 'PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: %s\n' "$*" >&2
    exit 1
}

python3 "$REPO_ROOT/scripts/check_public_contract.py" "$CONTRACT" || exit 1

python3 - "$CONTRACT" <<'PY' || exit 1
import json
import pathlib
import sys

contract = pathlib.Path(sys.argv[1])
openapi = json.loads((contract / "openapi.json").read_text(encoding="utf-8"))
typed = json.loads(
    (contract / "schemas" / "typed-claim-request.schema.json").read_text(encoding="utf-8")
)
projection = json.loads(
    (contract / "schemas" / "passport-projection-response.schema.json").read_text(encoding="utf-8")
)

for retired in ("/trust/operations", "/trust/operations/{operation_id}"):
    if retired in openapi["paths"]:
        raise SystemExit(
            f"PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: retired public route remains: {retired}"
        )

required = set(typed.get("required", []))
properties = typed.get("properties", {})
for field in ("signal_type", "category"):
    if field not in required or field not in properties:
        raise SystemExit(
            f"PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: canonical typed-claim field is absent: {field}"
        )
for field in ("raya_act", "rung"):
    if field in required or field in properties:
        raise SystemExit(
            f"PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: retired typed-claim field remains: {field}"
        )
if typed.get("additionalProperties") is not False:
    raise SystemExit(
        "PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: typed claims do not refuse unknown fields"
    )
if "value" not in properties or "incentive_context" not in properties:
    raise SystemExit(
        "PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: contextual signal metadata is absent"
    )

projection_properties = projection.get("properties", {})
projection_required = set(projection.get("required", []))
for field in ("signals", "counts_by_type", "next_cursor"):
    if field not in projection_properties or field not in projection_required:
        raise SystemExit(
            f"PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: lossless Passport field is absent: {field}"
        )
if "counts_by_domain" in projection_properties:
    raise SystemExit(
        "PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: retired fixed-domain counts remain"
    )
if projection.get("additionalProperties") is not False or projection_required != set(projection_properties):
    raise SystemExit(
        "PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: Passport top-level shape is not closed"
    )
counts = projection_properties["counts_by_type"].get("additionalProperties", {}).get("$ref")
if counts != "#/$defs/signalTypeCounts":
    raise SystemExit(
        "PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: counts_by_type values are not schema-bound"
    )
count_shape = projection.get("$defs", {}).get("signalTypeCounts", {})
if (
    count_shape.get("additionalProperties") is not False
    or set(count_shape.get("required", [])) != {"active", "disputed"}
    or set(count_shape.get("properties", {})) != {"active", "disputed"}
):
    raise SystemExit(
        "PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: signal-type count shape drift"
    )

paths = openapi["paths"]
typed_operation = paths["/contribution/typed-claims"]["post"]
typed_schema_ref = typed_operation["requestBody"]["content"]["application/json"]["schema"].get("$ref")
if typed_schema_ref != "schemas/typed-claim-request.schema.json":
    raise SystemExit(
        "PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: typed-claim route is not schema-bound"
    )
projection_schema_ref = paths["/passport/subjects/{subject}/projection"]["get"]["responses"]["200"]["content"]["application/json"]["schema"].get("$ref")
if projection_schema_ref != "schemas/passport-projection-response.schema.json":
    raise SystemExit(
        "PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: Passport route is not schema-bound"
    )

expected_headers = {
    "#/components/parameters/IdempotencyKey",
    "#/components/parameters/ExpectedParticipationEpoch",
    "#/components/parameters/OwnerPresentationGrantId",
}
if {parameter.get("$ref") for parameter in typed_operation["parameters"]} != expected_headers:
    raise SystemExit(
        "PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: typed-claim command headers drift"
    )
owner_header = openapi["components"]["parameters"].get("OwnerPresentationGrantId", {})
if (
    owner_header.get("name") != "Owner-Presentation-Grant-Id"
    or owner_header.get("in") != "header"
    or owner_header.get("required") is not True
):
    raise SystemExit(
        "PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: distinct required owner grant header is absent"
    )
for route, path_item in paths.items():
    for method, operation in path_item.items():
        if method not in {"get", "post", "put", "patch", "delete"} or route == "/token":
            continue
        if operation.get("security") != [{"workloadBearer": []}]:
            raise SystemExit(
                "PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: "
                f"authenticated workload requirement drift at {method.upper()} {route}"
            )
PY

run_exact_test() {
    local package=$1
    local target=$2
    local test_name=$3
    local output
    if ! output=$(cargo test --quiet --locked --manifest-path "$REPO_ROOT/engine/Cargo.toml" \
        -p "$package" --test "$target" "$test_name" -- --exact 2>&1); then
        printf '%s\n' "$output" >&2
        fail "behavioral test failed: $package/$target::$test_name"
    fi
    printf '%s\n' "$output"
    case "$output" in
        *"test result: ok. 1 passed; 0 failed; 0 ignored;"*) ;;
        *) fail "behavioral test did not execute exactly one non-ignored case: $package/$target::$test_name" ;;
    esac
}

run_exact_test ratahq-service consumer_service_journey \
    management_onboards_and_consumers_cannot_widen_authority
run_exact_test ratahq-api raya_contribution_seam wire_ceremony
run_exact_test ratahq-api raya_contribution_seam \
    platform_signals_are_lossless_and_paginate_by_stable_claim_id

printf 'PRODUCTION_CONTRIBUTION_AUTHORITY_OK\n'
