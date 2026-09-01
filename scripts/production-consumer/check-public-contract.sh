#!/usr/bin/env bash
set -Eeuo pipefail

REPO_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
CONTRACT="$REPO_ROOT/api/production-consumer-v1"

fail() { printf 'PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: %s\n' "$*" >&2; exit 1; }

python3 - "$CONTRACT" "$REPO_ROOT/engine/ratahq-api/src/consumer.rs" <<'PY' || exit 1
import importlib.metadata, json, pathlib, re, sys
try:
    import jsonschema
    from referencing import Registry, Resource
except Exception as exc:
    raise SystemExit(f"PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: python jsonschema unavailable: {exc}")
version = importlib.metadata.version("jsonschema")
if tuple(map(int, version.split('.')[:2])) < (4, 26):
    raise SystemExit(f"PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: jsonschema >=4.26 required, found {version}")

root, consumer_path = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2])
schemas = root / "schemas"
documents = {path.resolve(): json.loads(path.read_text()) for path in root.rglob("*.json")}
for path, document in documents.items():
    if path.parent == schemas:
        jsonschema.Draft202012Validator.check_schema(document)

def refs(value):
    if isinstance(value, dict):
        for key, child in value.items():
            if key == "$ref": yield child
            yield from refs(child)
    elif isinstance(value, list):
        for child in value: yield from refs(child)

for path, document in documents.items():
    for ref in refs(document):
        if ref.startswith("#"): continue
        if ref.startswith("urn:ratahq:production-consumer-v1:"):
            identifier = ref.split('#', 1)[0]
            if not any(isinstance(candidate, dict) and candidate.get("$id") == identifier for candidate in documents.values()):
                raise SystemExit(f"PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: missing local URN $ref {ref!r}")
            continue
        target = (path.parent / ref.split('#', 1)[0]).resolve()
        if "://" in ref or not target.is_relative_to(root) or target not in documents:
            raise SystemExit(f"PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: unsafe or missing $ref {ref!r} in {path.relative_to(root)}")

mapping = {
 "token-request":"token-request.schema.json",
 "token-response":"token-response.schema.json",
 "management-onboarding-request":"management-onboarding-request.schema.json",
 "client-lifecycle-request":"client-lifecycle-request.schema.json",
 "trust-submission-request":"trust-submission-request.schema.json",
 "onboarding-operation-response":"onboarding-operation-response.schema.json",
 "lifecycle-operation-response":"lifecycle-operation-response.schema.json",
 "trust-operation-response":"trust-operation-response.schema.json",
 "problem":"problem.schema.json",
}
for category, should_pass in (("positive", True), ("boundary", True), ("negative", False)):
    for fixture in sorted((root / "fixtures" / category).glob("*.json")):
        prefix = next((name for name in mapping if fixture.name.startswith(name)), None)
        if prefix is None: raise SystemExit(f"unmapped fixture {fixture}")
        schema_path = schemas / mapping[prefix]
        registry = Registry()
        for candidate, document in documents.items():
            if isinstance(document, dict) and "$schema" in document:
                resource = Resource.from_contents(document)
                registry = registry.with_resource(candidate.as_uri(), resource)
                if "$id" in document: registry = registry.with_resource(document["$id"], resource)
        validator = jsonschema.Draft202012Validator(
            documents[schema_path.resolve()],
            registry=registry,
        )
        valid = not list(validator.iter_errors(documents[fixture.resolve()]))
        if valid != should_pass:
            raise SystemExit(f"PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: fixture expectation failed: {fixture.relative_to(root)}")

trust_schema = documents[(schemas / "trust-operation-response.schema.json").resolve()]
registry = Registry()
for candidate, document in documents.items():
    if isinstance(document, dict) and "$schema" in document:
        resource = Resource.from_contents(document)
        registry = registry.with_resource(candidate.as_uri(), resource)
        if "$id" in document: registry = registry.with_resource(document["$id"], resource)
trust_validator = jsonschema.Draft202012Validator(trust_schema, registry=registry)
abstained = documents[(root / "fixtures" / "positive" / "trust-operation-response.json").resolve()]
available = json.loads(json.dumps(abstained))
channel = available["result"]["contextual_orientation"]
channel["coverage"] = {"eligible_subject_count": 1, "oriented_subject_count": 1}
channel["lineage"]["candidate_id"] = "social-r1of2-d1-l4-trim2--confidence-n4-delta1of20"
channel["lineage"]["technical_advancement_package_sha256"] = "sha256:" + "a" * 64
channel["lineage"]["external_authorization_id"] = "external-release:test"
channel["lineage"]["method_release"] = "method-release:test"
channel["lineage"]["parameter_set_id"] = "parameter-set:test"
channel["outcome"] = {"status": "available", "orientations": {"alice": {
    "orientation": "supportive", "confidence": "moderate", "graph_evidence_sufficiency": "adequate"
}}}
if list(trust_validator.iter_errors(available)):
    raise SystemExit("PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: typed available contextual outcome is invalid")
unauthorized_available = json.loads(json.dumps(available))
unauthorized_available["result"]["contextual_orientation"]["lineage"]["external_authorization_id"] = None
if not list(trust_validator.iter_errors(unauthorized_available)):
    raise SystemExit("PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: available outcome lacked external authorization")
legacy = json.loads(json.dumps(abstained))
legacy["result"]["abstention_reason"] = "propagation-not-authorized"
if not list(trust_validator.iter_errors(legacy)):
    raise SystemExit("PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: legacy root abstention field was accepted")

openapi = documents[(root / "openapi.json").resolve()]
if openapi.get("openapi") != "3.1.2" or openapi.get("servers") != [{"url":"/api/v1"}]:
    raise SystemExit("PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: OpenAPI version/server drift")
if any(path.startswith("/v1") for path in openapi["paths"]):
    raise SystemExit("PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: undocumented /v1 alias")
header = openapi["components"]["parameters"]["IdempotencyKey"]["schema"]
if header != {"type":"string","minLength":22,"maxLength":128,"pattern":"^[A-Za-z0-9_-]+$"}:
    raise SystemExit("PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: idempotency profile drift")

consumer = consumer_path.read_text()
block = consumer.split("pub const CONSUMER_PROBLEM_CODES",1)[1].split("pub(crate) fn consumer_problem_status",1)[0]
pairs = re.findall(r'\("([a-z0-9_-]+)",\s*([0-9]{3})\)', block)
implemented = {code for code, _ in pairs}
if len(pairs) != len(implemented) or any(not 400 <= int(status) <= 599 for _, status in pairs):
    raise SystemExit("PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: duplicate or invalid runtime problem tuple")
registry = documents[(root / "problem-types.json").resolve()]
registered = set(registry["codes"])
if implemented != registered:
    raise SystemExit(f"PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: registry mismatch missing={sorted(implemented-registered)} extra={sorted(registered-implemented)}")
if registry.get("type_template") != "{public_issuer}/problems/v1/{code}":
    raise SystemExit("PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: governed problem template drift")
PY

(cd "$REPO_ROOT" && shasum -a 256 -c api/production-consumer-v1/SHA256SUMS >/dev/null) \
  || fail 'contract artifact checksum mismatch'

if rg -q '\.nest\("/v1"|route\("/v1"' "$REPO_ROOT/engine/ratahq-api/src/consumer.rs"; then
  fail 'undocumented /v1 compatibility alias is exposed'
fi
if rg -q 'pub idempotency_key' "$REPO_ROOT/engine/ratahq-api/src/dto.rs"; then
  fail 'consequential body exposes idempotency_key'
fi
printf 'PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK\n'
