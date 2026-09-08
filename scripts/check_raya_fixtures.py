#!/usr/bin/env python3
"""Validate the Raya contribution handshake fixture corpus."""

from __future__ import annotations

import argparse
import json
import sys
from collections import Counter
from pathlib import Path

from _gate_common import repo_root
from typing import Any
from urllib.parse import parse_qs, unquote, urlsplit

from jsonschema import Draft202012Validator, FormatChecker
from referencing import Registry, Resource


ROOT = repo_root()
FIXTURES = ROOT / "api/production-consumer-v1/fixtures/raya"
SCHEMAS = ROOT / "api/production-consumer-v1/schemas"
OPENAPI = ROOT / "api/production-consumer-v1/openapi.json"
EXPECTED_FIXTURES = tuple(f"F{index}" for index in range(1, 9))
OWNER_GRANT = "raya-owner-grant-contribution-2026"
PASSPORT_FIELDS = {"signals", "counts_by_type", "next_cursor"}
RETIRED_PASSPORT_FIELDS = {"counts_by_domain"}
TOP_LEVEL_PERSON_SCORE_FIELDS = {
    "score",
    "rating",
    "rank",
    "standing",
    "headline",
    "reputation",
    "person_score",
    "trust_score",
    "reputation_score",
}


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


def unix_period(value: Any) -> tuple[int, int] | None:
    if not isinstance(value, dict):
        return None
    start = value.get("starts_at_unix_seconds")
    end = value.get("ends_at_unix_seconds")
    if isinstance(start, int) and isinstance(end, int) and start <= end:
        return start, end
    return None


def periods_overlap(left: tuple[int, int], right: tuple[int, int]) -> bool:
    return left[0] <= right[1] and right[0] <= left[1]


def unix_instant_in_period(instant: Any, period: tuple[int, int]) -> bool:
    return isinstance(instant, int) and period[0] <= instant <= period[1]


def validate_structure(problems: Problems) -> dict[str, dict[str, Any]]:
    actual_dirs = tuple(sorted(path.name for path in FIXTURES.iterdir() if path.is_dir()))
    problems.require(
        actual_dirs == EXPECTED_FIXTURES,
        f"fixture directories are {actual_dirs!r}",
    )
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
            problems.require(
                isinstance(expected, dict) and isinstance(expected.get("status"), int),
                f"{name} step lacks expected status",
            )
            problems.require(
                isinstance(expected, dict) and bool(expected.get("state")),
                f"{name} step lacks expected state",
            )
            response = expected.get("response") if isinstance(expected, dict) else None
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
            problems.require(
                isinstance(headers, dict)
                and isinstance(headers.get("Authorization"), str)
                and headers["Authorization"].startswith("Bearer "),
                f"{name} step lacks the authenticated bearer header",
            )
            if step.get("method") == "POST":
                problems.require(
                    isinstance(headers, dict) and bool(headers.get("Idempotency-Key")),
                    f"{name} POST lacks Idempotency-Key",
                )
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
    problems.require(
        f7.get("expected_claim_submissions") == 0,
        "F7 does not require zero submissions",
    )
    problems.require(
        f7.get("ratahq_submission_path") is None,
        "F7 names a RataHQ submission path",
    )
    problems.require(f7.get("steps") == [], "F7 contains a RataHQ submission step")
    absence_probe = f7.get("absence_probe", {})
    problems.require(
        isinstance(absence_probe, dict)
        and absence_probe.get("method") == "GET"
        and isinstance(absence_probe.get("headers"), dict)
        and str(absence_probe["headers"].get("Authorization", "")).startswith("Bearer "),
        "F7 absence probe is not an authenticated GET",
    )
    problems.require(
        (FIXTURES / "F8/request.http").is_file(),
        "F8 lacks owner-presented GET artifact",
    )
    return metadata


def schema_registry(problems: Problems) -> tuple[dict[str, Any], Registry]:
    schemas: dict[str, Any] = {}
    resources: list[tuple[str, Resource[Any]]] = []
    for path in sorted(SCHEMAS.glob("*.schema.json")):
        schema = load_json(path, problems)
        if not isinstance(schema, dict):
            continue
        try:
            Draft202012Validator.check_schema(schema)
        except Exception as exc:
            problems.items.append(f"{path.relative_to(ROOT)} is not a valid schema: {exc}")
            continue
        schemas[path.name] = schema
        resource = Resource.from_contents(schema)
        resources.append((path.resolve().as_uri(), resource))
        identifier = schema.get("$id")
        if isinstance(identifier, str):
            resources.append((identifier, resource))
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
    validator = Draft202012Validator(
        schema,
        registry=registry,
        format_checker=FormatChecker(),
    )
    for error in sorted(validator.iter_errors(instance), key=lambda item: list(item.absolute_path)):
        location = ".".join(str(part) for part in error.absolute_path) or "<root>"
        problems.items.append(
            f"{label} violates {schema_name} at {location}: {error.message}"
        )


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


def event_from(value: Any) -> dict[str, Any]:
    if isinstance(value, dict) and isinstance(value.get("event"), dict):
        return value["event"]
    return {}


def validate_lifecycle_and_context_semantics(
    metadata: dict[str, dict[str, Any]],
    requests: dict[Path, Any],
    problems: Problems,
) -> None:
    def request(relative: str) -> dict[str, Any]:
        value = requests.get((FIXTURES / relative).resolve())
        return value if isinstance(value, dict) else {}

    f1_ayu = request("F1/request-ayu.json")
    f1_bima = request("F1/request-bima.json")
    problems.require(
        len({f1_ayu.get("subject"), f1_bima.get("subject")}) == 2,
        "F1 does not carry two distinct subjects",
    )
    problems.require(
        f1_ayu.get("context_ref") == f1_bima.get("context_ref")
        and f1_ayu.get("signal_type") == f1_bima.get("signal_type")
        and f1_ayu.get("category") == f1_bima.get("category"),
        "F1 paired observations do not share their declared context and type",
    )

    f4_vouch = request("F4/request-vouch.json")
    f4_verify = request("F4/request-verify.json")
    f4_finality = event_from(request("F4/request-finality.json"))
    problems.require(
        bool(f4_vouch.get("receipt"))
        and f4_verify.get("subject") == f4_vouch.get("receipt")
        and f4_finality.get("target_claim_id") == f4_vouch.get("receipt"),
        "F4 verification and Finality are not bound to the admitted vouch",
    )
    problems.require(
        f4_vouch.get("context_ref") == f4_verify.get("context_ref"),
        "F4 verification context differs from its vouch",
    )
    problems.require(
        f4_finality.get("kind") == "Finality",
        "F4 lifecycle step is not Finality",
    )

    f5_role = request("F5/request-role.json")
    f5_review = request("F5/request-accept-lpj.json")
    f5_variant = request("F5/request-flow-outcome.json")
    f5 = metadata.get("F5", {})
    problems.require(
        f5.get("closed_loop_claims") == ["request-role.json", "request-accept-lpj.json"],
        "F5 does not identify its two closed-loop request artifacts",
    )
    problems.require(
        f5.get("separate_reviewed_outcome_variant") == "request-flow-outcome.json",
        "F5 does not identify its separate reviewed-outcome variant",
    )
    problems.require(
        f5_role.get("subject") == f5_review.get("subject")
        and f5_role.get("context_ref") == f5_review.get("context_ref")
        and f5_role.get("intended_use") == f5_review.get("intended_use"),
        "F5 closed-loop claims do not share subject, context, and intended use",
    )
    problems.require(
        f5_variant.get("context_ref") == f5_role.get("context_ref")
        and f5_variant.get("receipt")
        not in {f5_role.get("receipt"), f5_review.get("receipt")},
        "F5 reviewed-outcome variant is not separately identified in the same context",
    )

    f6_dispute = event_from(request("F6/request-dispute.json"))
    f6_revoke = event_from(request("F6/request-revocation.json"))
    problems.require(
        f6_dispute.get("target_claim_id") == f4_vouch.get("receipt")
        and f6_revoke.get("target_claim_id") == f4_vouch.get("receipt"),
        "F6 lifecycle branch is not bound to its seeded claim",
    )
    problems.require(
        f6_dispute.get("kind") == "Dispute" and f6_revoke.get("kind") == "Revocation",
        "F6 lifecycle branch is not Dispute followed by Revocation",
    )


def validate_passport_fixture(
    metadata: dict[str, dict[str, Any]],
    requests: dict[Path, Any],
    problems: Problems,
) -> None:
    f8 = load_json(FIXTURES / "F8/response.json", problems)
    if not isinstance(f8, dict):
        return
    step = metadata.get("F8", {}).get("steps", [{}])[0]
    if not isinstance(step, dict):
        return
    raw_path = step.get("path", "")
    parsed = urlsplit(raw_path)
    query = parse_qs(parsed.query, keep_blank_values=True)
    required_bindings = {
        "owner_presentation_grant_id",
        "purpose",
        "recipient",
        "period_starts_at_unix_seconds",
        "period_ends_at_unix_seconds",
    }
    problems.require(
        all(len(query.get(name, [])) == 1 for name in required_bindings),
        "F8 GET lacks an unambiguous Passport binding",
    )
    try:
        encoded_subject = parsed.path.split("/subjects/", 1)[1].rsplit("/projection", 1)[0]
    except IndexError:
        encoded_subject = ""
    problems.require(unquote(encoded_subject) == f8.get("subject"), "F8 subject path binding differs")
    scalar_bindings = {
        "owner_presentation_grant_id": f8.get("owner_presentation_grant_id"),
        "purpose": f8.get("purpose"),
        "recipient": f8.get("recipient"),
    }
    for name, expected in scalar_bindings.items():
        problems.require(query.get(name) == [str(expected)], f"F8 {name} query binding differs")
    period = f8.get("period", {})
    if isinstance(period, dict):
        for query_name, field_name in (
            ("period_starts_at_unix_seconds", "starts_at_unix_seconds"),
            ("period_ends_at_unix_seconds", "ends_at_unix_seconds"),
        ):
            problems.require(
                query.get(query_name) == [str(period.get(field_name))],
                f"F8 {query_name} query binding differs",
            )

    request_http = (FIXTURES / "F8/request.http").read_text(encoding="utf-8").splitlines()
    problems.require(
        bool(request_http) and request_http[0] == f"GET {raw_path} HTTP/1.1",
        "F8 HTTP request path differs from metadata",
    )
    problems.require(
        any(line.startswith("Authorization: Bearer ") for line in request_http[1:]),
        "F8 HTTP artifact lacks its bearer authorization header",
    )

    submitted_by_receipt = {
        body["receipt"]: body
        for body in requests.values()
        if isinstance(body, dict)
        and isinstance(body.get("receipt"), str)
        and "signal_type" in body
    }
    signals = f8.get("signals", [])
    if not isinstance(signals, list):
        return
    claim_ids: list[str] = []
    derived_counts: dict[str, Counter[str]] = {}
    for signal in signals:
        if not isinstance(signal, dict) or not isinstance(signal.get("claim"), dict):
            continue
        claim = signal["claim"]
        claim_id = claim.get("claim_id")
        if isinstance(claim_id, str):
            claim_ids.append(claim_id)
        source = submitted_by_receipt.get(claim_id)
        problems.require(source is not None, f"F8 projects unknown fixture claim {claim_id!r}")
        if isinstance(source, dict):
            envelope = claim.get("envelope", {})
            problems.require(
                claim.get("signal_type") == source.get("signal_type")
                and claim.get("category") == source.get("category"),
                f"F8 changes canonical signal identity for {claim_id}",
            )
            problems.require(
                claim.get("value") == source.get("value")
                and claim.get("incentive_context") == source.get("incentive_context"),
                f"F8 changes contextual value or incentive metadata for {claim_id}",
            )
            problems.require(
                isinstance(envelope, dict)
                and envelope.get("subject") == source.get("subject") == f8.get("subject")
                and envelope.get("activity_context") == source.get("context_ref")
                and envelope.get("audience_purpose") == source.get("intended_use"),
                f"F8 loses subject, context, or purpose binding for {claim_id}",
            )
            query_period = unix_period(f8.get("period"))
            consent_period = unix_period(
                envelope.get("consent_period") if isinstance(envelope, dict) else None
            )
            problems.require(
                query_period is not None
                and consent_period is not None
                and periods_overlap(query_period, consent_period)
                and unix_instant_in_period(
                    envelope.get("activity_at_unix_seconds"), consent_period
                )
                and isinstance(envelope.get("consent_grant_id"), str)
                and envelope.get("consent_grant_id")
                and isinstance(envelope.get("consent_recipient"), str)
                and envelope.get("consent_recipient"),
                f"F8 claim consent does not overlap the owner-presented query window for {claim_id}",
            )
        state = signal.get("state")
        finalized = signal.get("finalized")
        problems.require(
            (state == "final" and finalized is True)
            or (state in {"active", "disputed"} and finalized is False),
            f"F8 state/finalized relationship differs for {claim_id}",
        )
        signal_type = claim.get("signal_type")
        if isinstance(signal_type, str):
            counts = derived_counts.setdefault(signal_type, Counter(active=0, disputed=0))
            counts["disputed" if state == "disputed" else "active"] += 1

    problems.require(
        claim_ids == sorted(claim_ids) and len(claim_ids) == len(set(claim_ids)),
        "F8 signals are not uniquely ordered by stable claim_id",
    )
    expected_counts = {
        signal_type: {"active": counts["active"], "disputed": counts["disputed"]}
        for signal_type, counts in derived_counts.items()
    }
    problems.require(
        f8.get("counts_by_type") == expected_counts,
        "F8 counts_by_type does not describe the complete fixture selection",
    )
    problems.require(
        f8.get("next_cursor") is None,
        "F8 complete fixture selection unexpectedly advertises another page",
    )


def validate_fixture_documents(
    metadata: dict[str, dict[str, Any]],
    schemas: dict[str, Any],
    registry: Registry,
    problems: Problems,
) -> dict[Path, Any]:
    requests: dict[Path, Any] = {}
    seen_responses: set[Path] = set()
    for fixture, test in metadata.items():
        fixture_dir = FIXTURES / fixture
        for step in test.get("steps", []):
            if not isinstance(step, dict):
                continue
            request_schema, response_schema = schemas_for_step(step)
            problems.require(
                response_schema is not None,
                f"{fixture} has unknown API step {step.get('method')} {step.get('path')}",
            )
            body_name = step.get("body")
            if isinstance(body_name, str):
                body_path = resolve_artifact(fixture_dir, body_name)
                request_body = load_json(body_path, problems)
                requests[body_path] = request_body
                if request_schema:
                    validate_instance(
                        request_body,
                        request_schema,
                        str(body_path.relative_to(ROOT)),
                        schemas,
                        registry,
                        problems,
                    )
                if step.get("path") == "/api/v1/contribution/typed-claims" and isinstance(request_body, dict):
                    problems.require(
                        request_body.get("entitlement")
                        != step.get("headers", {}).get("Owner-Presentation-Grant-Id"),
                        f"{fixture} confuses platform entitlement with the owner grant",
                    )
            response_name = step.get("expected", {}).get("response")
            if isinstance(response_name, str):
                response_path = resolve_artifact(fixture_dir, response_name)
                response_body = load_json(response_path, problems)
                seen_responses.add(response_path)
                if response_schema:
                    validate_instance(
                        response_body,
                        response_schema,
                        str(response_path.relative_to(ROOT)),
                        schemas,
                        registry,
                        problems,
                    )

    owned_requests = {path.resolve() for path in FIXTURES.glob("F[1-6]/request*.json")}
    owned_responses = {
        path.resolve()
        for path in FIXTURES.glob("F[1-6]/response*.json")
    } | {(FIXTURES / "F8/response.json").resolve()}
    problems.require(
        owned_requests == set(requests),
        "one or more request bodies are unreferenced or unexpectedly referenced",
    )
    problems.require(
        owned_responses == seen_responses,
        "one or more response bodies are unreferenced or unexpectedly referenced",
    )
    return requests


def validate_openapi_examples(
    schemas: dict[str, Any],
    registry: Registry,
    problems: Problems,
) -> int:
    document = load_json(OPENAPI, problems)
    if not isinstance(document, dict):
        return 0
    relevant = {
        "/contribution/typed-claims",
        "/contribution/lifecycle-events",
        "/passport/subjects/{subject}/projection",
        "/contribution/claims/{claim_id}/dispute-state",
    }
    example_count = 0
    for path_name in sorted(relevant):
        operation_map = document.get("paths", {}).get(path_name, {})
        for method, operation in operation_map.items():
            if method not in {"get", "post"} or not isinstance(operation, dict):
                continue
            contents: list[tuple[str, dict[str, Any]]] = []
            request_content = operation.get("requestBody", {}).get("content", {})
            contents.extend(
                (f"{method.upper()} {path_name} request", media)
                for media in request_content.values()
            )
            for status, response in operation.get("responses", {}).items():
                if not isinstance(response, dict):
                    continue
                contents.extend(
                    (f"{method.upper()} {path_name} response {status}", media)
                    for media in response.get("content", {}).values()
                )
            for label, media in contents:
                schema_ref = media.get("schema", {}).get("$ref")
                if not isinstance(schema_ref, str) or not schema_ref.startswith("schemas/"):
                    continue
                schema_name = schema_ref.removeprefix("schemas/")
                for example_name, wrapper in media.get("examples", {}).items():
                    if not isinstance(wrapper, dict) or "value" not in wrapper:
                        continue
                    example_count += 1
                    validate_instance(
                        wrapper["value"],
                        schema_name,
                        f"OpenAPI {label} example {example_name}",
                        schemas,
                        registry,
                        problems,
                    )
    problems.require(example_count > 0, "no contribution OpenAPI examples were schema-validated")
    return example_count


def validate_response_contract(schemas: dict[str, Any], problems: Problems) -> None:
    projection = schemas.get("passport-projection-response.schema.json", {})
    properties = projection.get("properties", {}) if isinstance(projection, dict) else {}
    required = set(projection.get("required", [])) if isinstance(projection, dict) else set()
    problems.require(
        PASSPORT_FIELDS <= set(properties) and PASSPORT_FIELDS <= required,
        "Passport schema lacks signals, counts_by_type, or next_cursor",
    )
    problems.require(
        not (RETIRED_PASSPORT_FIELDS & set(properties)),
        "Passport schema retains retired fixed-domain counts",
    )
    problems.require(
        projection.get("additionalProperties") is False and required == set(properties),
        "Passport top-level schema is not a closed required shape",
    )
    problems.require(
        not (TOP_LEVEL_PERSON_SCORE_FIELDS & set(properties)),
        "Passport schema defines a top-level universal person score",
    )
    count_shape = projection.get("$defs", {}).get("signalTypeCounts", {})
    problems.require(
        count_shape.get("additionalProperties") is False
        and set(count_shape.get("required", [])) == {"active", "disputed"}
        and set(count_shape.get("properties", {})) == {"active", "disputed"},
        "Passport counts_by_type values are not closed active/disputed counts",
    )
    request_value = schemas.get("typed-claim-request.schema.json", {}).get("properties", {}).get("value")
    response_value = projection.get("$defs", {}).get("typedContributionClaim", {}).get("properties", {}).get("value")
    problems.require(
        request_value == {} and response_value == {},
        "contextual signal value is not preserved as arbitrary JSON",
    )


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
        print("RAYA_FIXTURE_STRUCTURE_OK: 8/8")
        return

    schemas, registry = schema_registry(problems)
    validate_response_contract(schemas, problems)
    requests = validate_fixture_documents(metadata, schemas, registry, problems)
    validate_lifecycle_and_context_semantics(metadata, requests, problems)
    validate_passport_fixture(metadata, requests, problems)
    example_count = validate_openapi_examples(schemas, registry, problems)
    problems.check()

    print("RAYA_CONTRACT_RESPONSE_OK")
    if args.contract:
        return
    print(f"RAYA_OPENAPI_EXAMPLES_OK: {example_count}/{example_count}")
    print("RAYA_RESPONSE_FIELDS_OK: 4/4")
    print("RAYA_FIXTURES_OK: 8/8")


if __name__ == "__main__":
    main()
