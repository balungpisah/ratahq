#!/usr/bin/env bash
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
CONTRACT="$REPO_ROOT/api/production-consumer-v1"

python3 - "$CONTRACT" <<'PY'
import json, pathlib, sys

contract = pathlib.Path(sys.argv[1])
schema = json.loads((contract / "schemas/lifecycle-event-request.schema.json").read_text())
if schema.get("required") != ["event"] or set(schema.get("properties", {})) != {"event"}:
    raise SystemExit("PRODUCTION_CONTRIBUTION_LIFECYCLE_WIRE_REFUSED: body is not event-only")

openapi = json.loads((contract / "openapi.json").read_text())
operation = openapi["paths"]["/contribution/lifecycle-events"]["post"]
refs = {parameter.get("$ref") for parameter in operation["parameters"]}
if refs != {
    "#/components/parameters/IdempotencyKey",
    "#/components/parameters/ExpectedParticipationEpoch",
}:
    raise SystemExit("PRODUCTION_CONTRIBUTION_LIFECYCLE_WIRE_REFUSED: command headers drift")
example = operation["requestBody"]["content"]["application/json"]["examples"]["dispute"]["value"]
if set(example) != {"event"}:
    raise SystemExit("PRODUCTION_CONTRIBUTION_LIFECYCLE_WIRE_REFUSED: OpenAPI example contains transport time or epoch")

PY

"$SCRIPT_DIR/run-named-test.sh" ratahq-service lib \
    consumer::claims::lifecycle_wire_tests::lifecycle_fingerprint_excludes_service_receipt_time
"$SCRIPT_DIR/run-named-test.sh" ratahq-api test contribution_contract wire_ceremony

printf 'PRODUCTION_CONTRIBUTION_LIFECYCLE_WIRE_OK\n'
