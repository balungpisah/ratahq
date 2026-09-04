#!/usr/bin/env bash
set -Eeuo pipefail

REPO_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
CONTRACT="$REPO_ROOT/api/production-consumer-v1"

fail() {
    printf 'PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: %s\n' "$*" >&2
    exit 1
}

python3 - "$CONTRACT" "$REPO_ROOT/engine/ratahq-api/src/consumer.rs" "$REPO_ROOT/engine/ratahq-api/src/dto.rs" <<'PY' || exit 1
import json, pathlib, sys

contract = pathlib.Path(sys.argv[1])
consumer = pathlib.Path(sys.argv[2]).read_text()
dto = pathlib.Path(sys.argv[3]).read_text()
openapi = json.loads((contract / "openapi.json").read_text())
for retired in ("/trust/operations", "/trust/operations/{operation_id}"):
    if retired in openapi["paths"] or retired in consumer:
        raise SystemExit(f"PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: retired public route remains: {retired}")

for symbol in ("ConsumerSubmissionRequest", "SnapshotRequest"):
    if symbol in dto:
        raise SystemExit(f"PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: retired request adapter remains: {symbol}")

for path in sorted((contract / "schemas").glob("*request.schema.json")):
    document = json.loads(path.read_text())
    encoded = json.dumps(document, sort_keys=True)
    for forbidden in ('"affirmative"', '"adverse"'):
        if forbidden in encoded:
            raise SystemExit(f"PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: submitted pair count in {path.name}: {forbidden}")
    if '"owner_presentation_grant_id"' in encoded:
        raise SystemExit(f"PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: owner grant was silently added to Raya body schema {path.name}")

for path in sorted((contract / "fixtures").rglob("*request*.json")):
    encoded = json.dumps(json.loads(path.read_text()), sort_keys=True)
    for forbidden in ('"affirmative"', '"adverse"'):
        if forbidden in encoded:
            raise SystemExit(f"PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: submitted pair count fixture {path.name}: {forbidden}")

for route, item in openapi["paths"].items():
    for method, operation in item.items():
        if isinstance(operation, dict) and "requestBody" in operation:
            encoded = json.dumps(operation["requestBody"], sort_keys=True)
            for forbidden in ('"affirmative"', '"adverse"'):
                if forbidden in encoded:
                    raise SystemExit(f"PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: inline pair input at {method.upper()} {route}")

projection = json.loads((contract / "schemas" / "passport-projection-response.schema.json").read_text())
counts = projection["$defs"]["derivedCounts"]
if set(counts["required"]) != {"affirmation", "attestation", "endorsement", "participation"}:
    raise SystemExit("PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: derived output count vocabulary drift")
if "counts_by_domain" not in projection["properties"]:
    raise SystemExit("PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: owner-bound derived output is absent")
for path in sorted((contract / "schemas").glob("*.schema.json")):
    encoded = json.dumps(json.loads(path.read_text()), sort_keys=True)
    if any(name in encoded for name in ('"affirmation"', '"attestation"', '"endorsement"', '"participation"')) and path.name != "passport-projection-response.schema.json" and path.name != "typed-claim-request.schema.json":
        raise SystemExit(f"PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: derived count vocabulary escaped output schema: {path.name}")

typed_parameters = openapi["paths"]["/contribution/typed-claims"]["post"]["parameters"]
if {parameter.get("$ref") for parameter in typed_parameters} != {
    "#/components/parameters/IdempotencyKey",
    "#/components/parameters/ExpectedParticipationEpoch",
    "#/components/parameters/OwnerPresentationGrantId",
}:
    raise SystemExit("PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: typed claim command headers drift")
owner_header = openapi["components"]["parameters"].get("OwnerPresentationGrantId", {})
if owner_header.get("name") != "Owner-Presentation-Grant-Id" or owner_header.get("in") != "header" or owner_header.get("required") is not True:
    raise SystemExit("PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: distinct required owner grant header is absent")
if "consent_grant_id: self.entitlement" in dto:
    raise SystemExit("PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: Raya entitlement was conflated with owner consent")
if "consent_grant_id: owner_presentation_grant_id" not in dto or "OwnerPresentationGrantId" not in consumer:
    raise SystemExit("PRODUCTION_CONTRIBUTION_AUTHORITY_REFUSED: distinct owner consent binding is not wired")
PY

cargo test --quiet --locked --manifest-path "$REPO_ROOT/engine/Cargo.toml" \
    -p ratahq-service --test raya_contribution_authority \
    typed_claims_are_authoritative_and_pair_counts_are_derived -- --exact

printf 'PRODUCTION_CONTRIBUTION_AUTHORITY_OK\n'
