#!/usr/bin/env python3
"""Validate the Raya contribution handshake fixture corpus."""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

from jsonschema import Draft202012Validator, FormatChecker
from referencing import Registry, Resource


ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "api/production-consumer-v1/fixtures/raya"
SCHEMAS = ROOT / "api/production-consumer-v1/schemas"
OPENAPI = ROOT / "api/production-consumer-v1/openapi.json"
SEAM = ROOT / "knowledge/applications/raya-contribution-seam.md"
EXPECTED_FIXTURES = tuple(f"F{index}" for index in range(1, 9))
OWNER_GRANT = "raya-owner-grant-contribution-2026"
COUNT_FIELDS = {"affirmation", "attestation", "endorsement", "participation"}
COVERAGE_STATES = {
    "observed-activity",
    "declared-inactivity",
    "not-observed",
    "not-integrated",
    "not-disclosed",
    "unknown",
}
FORBIDDEN_HEADLINE_FIELDS = {
    "score",
    "rating",
    "rank",
    "standing",
    "headline",
    "total",
    "reputation",
}

EXPECTED_RESPONSE_PATHS = {
    "typed-claim admission": {
        "result.operation_id",
        "result.claim_id",
        "result.participation_epoch",
        "result.state",
    },
    "lifecycle admission": {
        "result.operation_id",
        "result.event_id",
        "result.claim_id",
        "result.participation_epoch",
        "result.state",
    },
    "dispute-state read": {
        "claim_id",
        "participation_epoch",
        "state",
        "lifecycle_event_ids",
    },
    "owner-presented projection": {
        "subject",
        "owner_presentation_grant_id",
        "purpose",
        "recipient",
        "period.starts_at_unix_seconds",
        "period.ends_at_unix_seconds",
        "counts_by_domain.<domain>.affirmation",
        "counts_by_domain.<domain>.attestation",
        "counts_by_domain.<domain>.endorsement",
        "counts_by_domain.<domain>.participation",
        "coverage_states",
    },
}

RESPONSE_INVENTORY = (
    "typed-claim admission: result.operation_id, result.claim_id, "
    "result.participation_epoch, result.state",
    "lifecycle admission: result.operation_id, result.event_id, result.claim_id, "
    "result.participation_epoch, result.state",
    "dispute-state read: claim_id, participation_epoch, state, lifecycle_event_ids[]",
    "owner-presented projection: subject, owner_presentation_grant_id, purpose, recipient, "
    "period.starts_at_unix_seconds, period.ends_at_unix_seconds, "
    "counts_by_domain.<domain>.affirmation|attestation|endorsement|participation, "
    "coverage_states[]",
)


class Problems:
    def __init__(self) -> None:
        self.items: list[str] = []

    def require(self, condition: bool, message: str) -> None:
        if not condition:
            self.items.append(message)

    def check(self) -> None:
        if self.items:
            for item in self.items:
                print(f"RAYA_FIXTURE_ERROR: {item}", file=sys.stderr)
            raise SystemExit(1)


def load_json(path: Path, problems: Problems) -> Any:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        problems.items.append(f"{path.relative_to(ROOT)} is not readable JSON: {exc}")
        return None


def resolve_artifact(fixture_dir: Path, name: str) -> Path:
    path = (fixture_dir / name).resolve()
    if FIXTURES.resolve() not in path.parents:
        raise ValueError(f"artifact escapes Raya fixture root: {name}")
    return path


def walk_keys(value: Any) -> set[str]:
    keys: set[str] = set()
    if isinstance(value, dict):
        for key, child in value.items():
            keys.add(key)
            keys.update(walk_keys(child))
    elif isinstance(value, list):
        for child in value:
            keys.update(walk_keys(child))
    return keys


def normalize_inventory_path(path: str) -> str:
    """Normalize display-only array suffixes without weakening exact field paths."""
    return path.removesuffix("[]")


def parse_response_inventory(problems: Problems) -> dict[str, set[str]]:
    report_path = FIXTURES / "response-fields.md"
    try:
        report = report_path.read_text(encoding="utf-8")
    except OSError as exc:
        problems.items.append(f"{report_path.relative_to(ROOT)} is not readable: {exc}")
        return {}
    parsed: dict[str, set[str]] = {}
    row_pattern = re.compile(r"^\|\s*([^|]+?)\s*\|\s*(.*?)\s*\|$")
    for line in report.splitlines():
        match = row_pattern.match(line)
        if not match:
            continue
        surface = match.group(1).strip()
        if surface in {"Surface", "---"} or set(surface) == {"-"}:
            continue
        tokens = re.findall(r"`([^`]+)`", match.group(2))
        fields: set[str] = set()
        shorthand_base: str | None = None
        for token in tokens:
            normalized = normalize_inventory_path(token)
            if normalized.startswith("."):
                if shorthand_base is None:
                    problems.items.append(
                        f"response inventory surface {surface} uses shorthand {token} without a base"
                    )
                    continue
                normalized = f"{shorthand_base}{normalized}"
            elif "." in normalized:
                shorthand_base = normalized.rsplit(".", 1)[0]
            else:
                shorthand_base = None
            fields.add(normalized)
        parsed[surface] = fields
    problems.require(
        set(parsed) == set(EXPECTED_RESPONSE_PATHS),
        f"response inventory surfaces drift: {sorted(parsed)}",
    )
    for surface, expected in EXPECTED_RESPONSE_PATHS.items():
        actual = parsed.get(surface, set())
        problems.require(
            actual == expected,
            f"response inventory fields drift for {surface}: {sorted(actual)}",
        )
    return parsed


def forbidden_person_field(name: str) -> bool:
    normalized = re.sub(r"[^a-z0-9]+", "_", name.lower()).strip("_")
    tokens = set(normalized.split("_"))
    return bool(tokens & FORBIDDEN_HEADLINE_FIELDS) or any(
        phrase in normalized
        for phrase in ("whole_person", "person_score", "trust_score", "reputation_score")
    )


def reject_forbidden_instance_fields(
    value: Any, label: str, problems: Problems, path: str = ""
) -> None:
    if isinstance(value, dict):
        for key, child in value.items():
            child_path = f"{path}.{key}" if path else key
            if (
                forbidden_person_field(key)
                and isinstance(child, (int, float))
                and not isinstance(child, bool)
            ):
                problems.items.append(
                    f"{label} exposes forbidden headline/whole-person numeric field {child_path}"
                )
            reject_forbidden_instance_fields(child, label, problems, child_path)
    elif isinstance(value, list):
        for index, child in enumerate(value):
            reject_forbidden_instance_fields(child, label, problems, f"{path}[{index}]")


def reject_forbidden_schema_fields(
    value: Any, label: str, problems: Problems, path: str = ""
) -> None:
    if not isinstance(value, dict):
        return
    properties = value.get("properties", {})
    if isinstance(properties, dict):
        for key, child in properties.items():
            child_path = f"{path}.{key}" if path else key
            if forbidden_person_field(key):
                problems.items.append(
                    f"{label} defines forbidden headline/whole-person response field {child_path}"
                )
            reject_forbidden_schema_fields(child, label, problems, child_path)
    for keyword in ("$defs", "allOf", "anyOf", "oneOf", "items", "additionalProperties"):
        child = value.get(keyword)
        if isinstance(child, dict):
            reject_forbidden_schema_fields(child, label, problems, path)
        elif isinstance(child, list):
            for item in child:
                reject_forbidden_schema_fields(item, label, problems, path)


def response_fixture_paths() -> list[Path]:
    fixture_root = ROOT / "api/production-consumer-v1/fixtures"
    paths = set(fixture_root.rglob("*response*.json"))
    problem_fixture = fixture_root / "positive/problem.json"
    if problem_fixture.is_file():
        paths.add(problem_fixture)
    return sorted(paths)


def validate_structure(problems: Problems) -> dict[str, dict[str, Any]]:
    actual_dirs = tuple(sorted(path.name for path in FIXTURES.iterdir() if path.is_dir()))
    problems.require(actual_dirs == EXPECTED_FIXTURES, f"fixture directories are {actual_dirs!r}")
    metadata: dict[str, dict[str, Any]] = {}
    for name in EXPECTED_FIXTURES:
        fixture_dir = FIXTURES / name
        test_path = fixture_dir / "test.json"
        problems.require(test_path.is_file(), f"{name} lacks test.json")
        value = load_json(test_path, problems) if test_path.is_file() else None
        if not isinstance(value, dict):
            continue
        metadata[name] = value
        problems.require(value.get("fixture") == name, f"{name}/test.json fixture id differs")
        problems.require(bool(value.get("description")), f"{name}/test.json lacks description")
        steps = value.get("steps")
        problems.require(isinstance(steps, list), f"{name}/test.json steps is not an array")
        if not isinstance(steps, list):
            continue
        problems.require(
            [step.get("order") for step in steps if isinstance(step, dict)]
            == list(range(1, len(steps) + 1)),
            f"{name} step order is not consecutive from 1",
        )
        for step in steps:
            if not isinstance(step, dict):
                problems.items.append(f"{name} contains a non-object test step")
                continue
            for field in ("name", "method", "path", "headers", "expected"):
                problems.require(field in step, f"{name} step lacks {field}")
            expected = step.get("expected", {})
            problems.require(isinstance(expected.get("status"), int), f"{name} step lacks expected status")
            problems.require(bool(expected.get("state")), f"{name} step lacks expected state")
            response = expected.get("response")
            problems.require(isinstance(response, str), f"{name} step lacks response artifact")
            if isinstance(response, str):
                try:
                    response_path = resolve_artifact(fixture_dir, response)
                    problems.require(response_path.is_file(), f"{name} response is absent: {response}")
                except ValueError as exc:
                    problems.items.append(str(exc))
            body = step.get("body")
            if body is not None:
                problems.require(isinstance(body, str), f"{name} body reference is not a string")
                if isinstance(body, str):
                    try:
                        body_path = resolve_artifact(fixture_dir, body)
                        problems.require(body_path.is_file(), f"{name} request is absent: {body}")
                    except ValueError as exc:
                        problems.items.append(str(exc))
            headers = step.get("headers", {})
            problems.require("Authorization" in headers, f"{name} step lacks authenticated API header")
            if step.get("method") == "POST":
                problems.require("Idempotency-Key" in headers, f"{name} POST lacks Idempotency-Key")
            if step.get("path") == "/api/v1/contribution/typed-claims":
                problems.require(
                    headers.get("Expected-Participation-Epoch") == "1",
                    f"{name} claim lacks expected epoch 1",
                )
                problems.require(
                    headers.get("Owner-Presentation-Grant-Id") == OWNER_GRANT,
                    f"{name} claim lacks the distinct owner grant header",
                )
            if step.get("path") == "/api/v1/contribution/lifecycle-events":
                problems.require(
                    headers.get("Expected-Participation-Epoch") == "1",
                    f"{name} lifecycle event lacks expected epoch 1",
                )

    f7_files = {path.name for path in (FIXTURES / "F7").iterdir() if path.is_file()}
    problems.require("refusal.md" in f7_files, "F7 lacks refusal documentation")
    problems.require(
        not any(name.startswith(("request", "response")) for name in f7_files),
        "F7 contains a prohibited RataHQ request/response artifact",
    )
    f7 = metadata.get("F7", {})
    problems.require(f7.get("expected_claim_submissions") == 0, "F7 does not require zero submissions")
    problems.require(f7.get("ratahq_submission_path") is None, "F7 names a RataHQ submission path")
    problems.require(f7.get("steps") == [], "F7 contains a RataHQ submission step")

    f5 = metadata.get("F5", {})
    problems.require(
        f5.get("closed_loop_claims") == ["request-role.json", "request-accept-lpj.json"],
        "F5 does not identify exactly the two closed-loop claims",
    )
    problems.require(
        f5.get("separate_reviewed_outcome_variant") == "request-flow-outcome.json",
        "F5 does not keep flow_outcome separate",
    )

    request_artifacts = list(FIXTURES.glob("F[1-6]/request*.json"))
    response_artifacts = list(FIXTURES.glob("F[1-6]/response*.json")) + [FIXTURES / "F8/response.json"]
    problems.require(len(request_artifacts) == 12, f"expected 12 owned JSON request bodies, found {len(request_artifacts)}")
    problems.require(len(response_artifacts) == 15, f"expected 15 response bodies, found {len(response_artifacts)}")
    problems.require((FIXTURES / "F8/request.http").is_file(), "F8 lacks owner-presented GET artifact")
    return metadata


def schema_registry(problems: Problems) -> tuple[dict[str, Any], Registry]:
    schemas: dict[str, Any] = {}
    resources: list[tuple[str, Resource[Any]]] = []
    for path in sorted(SCHEMAS.glob("*.schema.json")):
        schema = load_json(path, problems)
        if not isinstance(schema, dict):
            continue
        schemas[path.name] = schema
        identifier = schema.get("$id")
        if isinstance(identifier, str):
            resources.append((identifier, Resource.from_contents(schema)))
    return schemas, Registry().with_resources(resources)


def validate_instance(
    instance: Any,
    schema_name: str,
    label: str,
    schemas: dict[str, Any],
    registry: Registry,
    problems: Problems,
) -> None:
    schema = schemas.get(schema_name)
    if not isinstance(schema, dict):
        problems.items.append(f"missing schema {schema_name} for {label}")
        return
    validator = Draft202012Validator(schema, registry=registry, format_checker=FormatChecker())
    for error in sorted(validator.iter_errors(instance), key=lambda item: list(item.absolute_path)):
        location = ".".join(str(part) for part in error.absolute_path) or "<root>"
        problems.items.append(f"{label} violates {schema_name} at {location}: {error.message}")


def schemas_for_step(step: dict[str, Any]) -> tuple[str | None, str | None]:
    path = step.get("path", "")
    method = step.get("method")
    if method == "POST" and path == "/api/v1/contribution/typed-claims":
        return "typed-claim-request.schema.json", "typed-claim-operation-response.schema.json"
    if method == "POST" and path == "/api/v1/contribution/lifecycle-events":
        return "lifecycle-event-request.schema.json", "lifecycle-event-operation-response.schema.json"
    if method == "GET" and "/dispute-state" in path:
        return None, "dispute-state-response.schema.json"
    if method == "GET" and "/passport/subjects/" in path:
        return None, "passport-projection-response.schema.json"
    return None, None


def validate_fixture_semantics(
    metadata: dict[str, dict[str, Any]],
    schemas: dict[str, Any],
    registry: Registry,
    problems: Problems,
) -> None:
    seen_bodies: set[Path] = set()
    for fixture, test in metadata.items():
        fixture_dir = FIXTURES / fixture
        for step in test.get("steps", []):
            request_schema, response_schema = schemas_for_step(step)
            problems.require(response_schema is not None, f"{fixture} has unknown API step {step.get('method')} {step.get('path')}")
            body_name = step.get("body")
            if isinstance(body_name, str):
                body_path = resolve_artifact(fixture_dir, body_name)
                request_body = load_json(body_path, problems)
                seen_bodies.add(body_path)
                if request_schema:
                    validate_instance(request_body, request_schema, str(body_path.relative_to(ROOT)), schemas, registry, problems)
                if step.get("path") == "/api/v1/contribution/typed-claims" and isinstance(request_body, dict):
                    problems.require(
                        request_body.get("entitlement") != step["headers"].get("Owner-Presentation-Grant-Id"),
                        f"{fixture} confuses entitlement with the owner grant",
                    )
            response_name = step.get("expected", {}).get("response")
            if isinstance(response_name, str):
                response_path = resolve_artifact(fixture_dir, response_name)
                response_body = load_json(response_path, problems)
                if response_schema:
                    validate_instance(response_body, response_schema, str(response_path.relative_to(ROOT)), schemas, registry, problems)
                problems.require(
                    not (walk_keys(response_body) & FORBIDDEN_HEADLINE_FIELDS),
                    f"{fixture} response contains a forbidden headline scalar name",
                )

    owned_bodies = {path.resolve() for path in FIXTURES.glob("F[1-6]/request*.json")}
    problems.require(owned_bodies <= seen_bodies, "one or more request bodies are not referenced by test metadata")

    f1_ayu = load_json(FIXTURES / "F1/request-ayu.json", problems)
    f1_bima = load_json(FIXTURES / "F1/request-bima.json", problems)
    problems.require(
        {f1_ayu.get("subject"), f1_bima.get("subject")} == {"raya://orang/ayu", "raya://orang/bima"},
        "F1 does not carry two distinct members",
    )
    problems.require(f1_ayu.get("rung") == f1_bima.get("rung") == "participation", "F1 is not co_work participation")

    f2 = load_json(FIXTURES / "F2/request.json", problems)
    problems.require(f2.get("raya_act") == "appreciate" and f2.get("rung") == "affirmation", "F2 mapping differs")
    problems.require(f2.get("vantage") == "direct", "F2 is not direct affirmation")

    f3 = load_json(FIXTURES / "F3/request.json", problems)
    problems.require(f3.get("assistance") == "assistant", "F3 lacks assistant attribution")
    problems.require(isinstance(f3.get("domain"), dict) and len(f3.get("evidence", [])) == 1, "F3 lacks domain or exactly one evidence URI")

    f4 = load_json(FIXTURES / "F4/request-vouch.json", problems)
    f4_final = load_json(FIXTURES / "F4/request-finality.json", problems)
    problems.require(f4.get("stake") == 2 and f4.get("rung") == "expert_voucher", "F4 is not a stake-2 vouch")
    problems.require(f4_final.get("event", {}).get("kind") == "Finality", "F4 verify does not map to Finality")

    f5_role = load_json(FIXTURES / "F5/request-role.json", problems)
    f5_lpj = load_json(FIXTURES / "F5/request-accept-lpj.json", problems)
    f5_flow = load_json(FIXTURES / "F5/request-flow-outcome.json", problems)
    problems.require(f5_role.get("rung") == "role", "F5 role half is not role")
    problems.require(
        f5_lpj.get("raya_act") == "accept_lpj" and f5_lpj.get("authority") == "human" and f5_lpj.get("outcome") == "accepted",
        "F5 human reviewed-outcome half differs",
    )
    problems.require(
        f5_flow.get("raya_act") == "flow_outcome" and f5_flow.get("authority") == "app" and f5_flow.get("outcome") == "completed",
        "F5 separate app flow_outcome differs",
    )

    f6_dispute = load_json(FIXTURES / "F6/request-dispute.json", problems)
    f6_revoke = load_json(FIXTURES / "F6/request-revocation.json", problems)
    problems.require(f6_dispute.get("event", {}).get("kind") == "Dispute", "F6 file_case is not Dispute")
    problems.require(
        f6_revoke.get("event", {}).get("kind") == "Revocation"
        and f6_revoke.get("event", {}).get("reason") == "proven-false-stake-returned",
        "F6 voided ruling is not the required Revocation",
    )

    f8 = load_json(FIXTURES / "F8/response.json", problems)
    counts = f8.get("counts_by_domain", {}) if isinstance(f8, dict) else {}
    problems.require(bool(counts), "F8 lacks domain counts")
    for domain, domain_counts in counts.items():
        problems.require(set(domain_counts) == COUNT_FIELDS, f"F8 domain {domain} lacks the exact four counts")
    problems.require(set(f8.get("coverage_states", [])) <= COVERAGE_STATES, "F8 uses a non-contract coverage name")
    problems.require(not (walk_keys(f8) & FORBIDDEN_HEADLINE_FIELDS), "F8 contains a headline scalar")
    request_http = (FIXTURES / "F8/request.http").read_text(encoding="utf-8")
    f8_step = metadata["F8"]["steps"][0]
    problems.require(request_http.splitlines()[0] == f"GET {f8_step['path']} HTTP/1.1", "F8 HTTP request path differs from metadata")
    for binding in ("owner_presentation_grant_id", "purpose", "recipient", "period_starts_at_unix_seconds", "period_ends_at_unix_seconds"):
        problems.require(f"{binding}=" in f8_step["path"], f"F8 GET lacks {binding} binding")


def validate_openapi_examples(
    schemas: dict[str, Any], registry: Registry, problems: Problems
) -> None:
    document = load_json(OPENAPI, problems)
    if not isinstance(document, dict):
        return
    paths = document.get("paths", {})
    relevant = {
        "/contribution/typed-claims",
        "/contribution/lifecycle-events",
        "/passport/subjects/{subject}/projection",
        "/contribution/claims/{claim_id}/dispute-state",
    }
    example_count = 0
    for path_name in sorted(relevant):
        operation_map = paths.get(path_name, {})
        for method, operation in operation_map.items():
            if method not in {"get", "post"}:
                continue
            contents: list[tuple[str, dict[str, Any]]] = []
            request_content = operation.get("requestBody", {}).get("content", {})
            contents.extend((f"{method.upper()} {path_name} request", media) for media in request_content.values())
            for status, response in operation.get("responses", {}).items():
                contents.extend((f"{method.upper()} {path_name} response {status}", media) for media in response.get("content", {}).values())
            for label, media in contents:
                schema_ref = media.get("schema", {}).get("$ref")
                if not isinstance(schema_ref, str) or not schema_ref.startswith("schemas/"):
                    continue
                schema_name = schema_ref.removeprefix("schemas/")
                for example_name, wrapper in media.get("examples", {}).items():
                    if "value" not in wrapper:
                        continue
                    example_count += 1
                    validate_instance(wrapper["value"], schema_name, f"OpenAPI {label} example {example_name}", schemas, registry, problems)
    problems.require(example_count == 12, f"expected 12 contribution OpenAPI examples, validated {example_count}")


def validate_inventory(schemas: dict[str, Any], problems: Problems) -> None:
    parse_response_inventory(problems)
    expected_top = {
        "typed-claim-operation-response.schema.json": {"result"},
        "lifecycle-event-operation-response.schema.json": {"result"},
        "dispute-state-response.schema.json": {"claim_id", "participation_epoch", "state", "lifecycle_event_ids"},
        "passport-projection-response.schema.json": {
            "subject", "owner_presentation_grant_id", "purpose", "recipient", "period", "counts_by_domain", "coverage_states"
        },
    }
    for name, fields in expected_top.items():
        actual = set(schemas[name].get("properties", {}))
        problems.require(actual == fields, f"response field inventory drift in {name}: {sorted(actual)}")
    typed_result = set(
        schemas["typed-claim-operation-response.schema.json"]["properties"]["result"]
        ["properties"]
    )
    lifecycle_result = set(
        schemas["lifecycle-event-operation-response.schema.json"]["properties"]["result"]
        ["properties"]
    )
    derived_counts = set(
        schemas["passport-projection-response.schema.json"]["$defs"]["derivedCounts"]
        ["properties"]
    )
    problems.require(
        typed_result == {"operation_id", "claim_id", "participation_epoch", "state"},
        f"typed-claim result inventory drift: {sorted(typed_result)}",
    )
    problems.require(
        lifecycle_result
        == {"operation_id", "event_id", "claim_id", "participation_epoch", "state"},
        f"lifecycle result inventory drift: {sorted(lifecycle_result)}",
    )
    problems.require(
        derived_counts == COUNT_FIELDS,
        f"projection count inventory drift: {sorted(derived_counts)}",
    )
    report = (FIXTURES / "response-fields.md").read_text(encoding="utf-8")
    for line in RESPONSE_INVENTORY:
        problems.require(line.split(":", 1)[0] in report, f"response inventory report lacks {line}")


def validate_response_contract(
    schemas: dict[str, Any], problems: Problems
) -> None:
    inventory = parse_response_inventory(problems)
    try:
        seam = SEAM.read_text(encoding="utf-8")
    except OSError as exc:
        problems.items.append(f"{SEAM.relative_to(ROOT)} is not readable: {exc}")
        return
    section_match = re.search(
        r"^## 4\.1 Closed response fields for the contribution wire\s*$"
        r"(?P<body>.*?)"
        r"^# 5\. Lifecycle word map\s*$",
        seam,
        flags=re.MULTILINE | re.DOTALL,
    )
    problems.require(section_match is not None, "seam §4.1 response contract is absent")
    if section_match is None:
        return
    seam_paths = {
        normalize_inventory_path(token)
        for token in re.findall(r"`([^`]+)`", section_match.group("body"))
    }
    inventory_paths = set().union(*inventory.values()) if inventory else set()
    missing = sorted(inventory_paths - seam_paths)
    problems.require(
        not missing,
        f"response inventory fields absent from seam §4.1: {missing}",
    )

    response_schema_paths = sorted(SCHEMAS.glob("*response.schema.json"))
    response_schema_paths.append(SCHEMAS / "problem.schema.json")
    for path in response_schema_paths:
        schema = schemas.get(path.name)
        if schema is not None:
            reject_forbidden_schema_fields(
                schema, str(path.relative_to(ROOT)), problems
            )

    openapi = load_json(OPENAPI, problems)
    if isinstance(openapi, dict):
        for path_name, path_item in openapi.get("paths", {}).items():
            for method, operation in path_item.items():
                if method not in {"get", "post", "put", "patch", "delete"}:
                    continue
                for status, response in operation.get("responses", {}).items():
                    for media in response.get("content", {}).values():
                        for example_name, wrapper in media.get("examples", {}).items():
                            if "value" in wrapper:
                                reject_forbidden_instance_fields(
                                    wrapper["value"],
                                    f"OpenAPI {method.upper()} {path_name} response {status} example {example_name}",
                                    problems,
                                )

    for path in response_fixture_paths():
        response = load_json(path, problems)
        reject_forbidden_instance_fields(
            response, str(path.relative_to(ROOT)), problems
        )


def print_inventory() -> None:
    print("RAYA_RESPONSE_FIELD_INVENTORY:")
    for line in RESPONSE_INVENTORY:
        print(f"- {line}")


def main() -> None:
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--structure", action="store_true")
    mode.add_argument("--contract", action="store_true")
    mode.add_argument("--all", action="store_true")
    args = parser.parse_args()
    problems = Problems()
    metadata = validate_structure(problems)
    if args.structure:
        problems.check()
        print_inventory()
        print("RAYA_FIXTURE_STRUCTURE_OK: 8/8")
        return
    schemas, registry = schema_registry(problems)
    validate_inventory(schemas, problems)
    validate_response_contract(schemas, problems)
    if args.contract:
        problems.check()
        print_inventory()
        print("RAYA_CONTRACT_RESPONSE_OK")
        return
    validate_fixture_semantics(metadata, schemas, registry, problems)
    validate_openapi_examples(schemas, registry, problems)
    problems.check()
    print_inventory()
    print("RAYA_CONTRACT_RESPONSE_OK")
    print("RAYA_OPENAPI_EXAMPLES_OK: 12/12")
    print("RAYA_RESPONSE_FIELDS_OK: 4/4")
    print("RAYA_FIXTURES_OK: 8/8")


if __name__ == "__main__":
    main()
