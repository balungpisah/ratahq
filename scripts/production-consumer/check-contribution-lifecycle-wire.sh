#!/usr/bin/env bash
set -Eeuo pipefail

REPO_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
CONTRACT="$REPO_ROOT/api/production-consumer-v1"

python3 - "$CONTRACT" "$REPO_ROOT/engine/ratahq-api/src/dto.rs" \
    "$REPO_ROOT/engine/ratahq-service/src/consumer.rs" <<'PY'
import json, pathlib, sys

contract = pathlib.Path(sys.argv[1])
dto = pathlib.Path(sys.argv[2]).read_text()
service = pathlib.Path(sys.argv[3]).read_text()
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

dto_block = dto.split("pub struct SubmitLifecycleEventRequest", 1)[1].split("pub struct PassportProjectionQuery", 1)[0]
for forbidden in ("created_at_unix_seconds", "expected_participation_epoch"):
    fields = dto_block.split("impl SubmitLifecycleEventRequest", 1)[0]
    if forbidden in fields:
        raise SystemExit(f"PRODUCTION_CONTRIBUTION_LIFECYCLE_WIRE_REFUSED: public DTO exposes {forbidden}")
if "lifecycle_fingerprint(&command)" not in service:
    raise SystemExit("PRODUCTION_CONTRIBUTION_LIFECYCLE_WIRE_REFUSED: semantic fingerprint helper is not wired")
PY

cargo test --quiet --locked --manifest-path "$REPO_ROOT/engine/Cargo.toml" \
    -p ratahq-service --lib \
    consumer::lifecycle_wire_tests::lifecycle_fingerprint_excludes_service_receipt_time -- --exact
cargo test --quiet --locked --manifest-path "$REPO_ROOT/engine/Cargo.toml" \
    -p ratahq-api --test raya_contribution_seam wire_ceremony -- --exact

printf 'PRODUCTION_CONTRIBUTION_LIFECYCLE_WIRE_OK\n'
