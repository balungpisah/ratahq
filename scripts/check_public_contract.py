#!/usr/bin/env python3
"""Validate the production-consumer public contract artifacts."""

from __future__ import annotations

import importlib.metadata
import json
import pathlib
import re
import sys
from collections.abc import Iterator
from typing import Any


def iter_refs(value: Any) -> Iterator[str]:
    if isinstance(value, dict):
        for key, child in value.items():
            if key == "$ref" and isinstance(child, str):
                yield child
            yield from iter_refs(child)
    elif isinstance(value, list):
        for child in value:
            yield from iter_refs(child)


# Nested objects the first contract published without a field list. Closing one is a contract
# decision of its own; a new one is refused.
KNOWN_OPEN_OBJECTS = {
    # What the browser takes and returns for a passkey: WebAuthn defines the fields.
    "subject-passkey-start-response.schema.json#/properties/options",
    "subject-passkey-confirmation-request.schema.json#/properties/credential",
    "subject-passkey-add-request.schema.json#/properties/credential",
    # A claim's value is the platform's own typed content.
    "passport-projection-response.schema.json#/$defs/typedContributionClaim/properties/value",
    "typed-claim-request.schema.json#/properties/value",
    "identity-proposal-operation-response.schema.json#/properties/result/properties/merge_record/oneOf/1/properties/bindings/items/properties/outcome",
    "identity-proposal-operation-response.schema.json#/properties/result/properties/merge_record/oneOf/1/properties/memberships/items/properties/outcome",
    "reliability-derivation-response.schema.json#/properties/content/properties/parameter_set",
    "reliability-derivation-response.schema.json#/properties/content/properties/input_records/items/properties/record",
    "reliability-derivation-response.schema.json#/properties/content/properties/key",
    "reliability-derivation-response.schema.json#/properties/content/properties/stewardship/properties/eligible_records/items",
    "reliability-derivation-response.schema.json#/properties/content/properties/adverse_material/properties/corroborated_records/items",
    "reliability-derivation-response.schema.json#/properties/content/properties/replay_input",
    "room-moderation-projection-response.schema.json#/properties/content/properties/policy",
    "room-moderation-projection-response.schema.json#/properties/content/properties/replay_input",
}


# A property schema with none of these accepts any value.
TYPED_BY = {"type", "$ref", "const", "enum", "allOf", "anyOf", "oneOf"}


def open_objects(schema: Any, pointer: str = "") -> Iterator[str]:
    """Every object a schema accepts without closing its field list, untyped values included."""
    if schema is True:
        yield pointer
    if not isinstance(schema, dict):
        return
    kind = schema.get("type")
    if (kind == "object" or isinstance(kind, list) and "object" in kind) and schema.get(
        "additionalProperties", True
    ) is True:
        yield pointer
    # `if`, `then`, `else` and `not` restrict an object that is closed where it is declared.
    for keyword in ("items", "additionalProperties"):
        yield from open_objects(schema.get(keyword), f"{pointer}/{keyword}")
    for keyword in ("allOf", "anyOf", "oneOf"):
        for index, child in enumerate(schema.get(keyword, [])):
            yield from open_objects(child, f"{pointer}/{keyword}/{index}")
    for keyword in ("properties", "$defs"):
        for name, child in schema.get(keyword, {}).items():
            if isinstance(child, dict) and not child.keys() & TYPED_BY:
                yield f"{pointer}/{keyword}/{name}"
            yield from open_objects(child, f"{pointer}/{keyword}/{name}")


def refuse_unpublished_bodies(openapi: dict[str, Any], schemas: dict[str, Any]) -> None:
    """Every operation names a published, closed schema for what it reads and answers."""

    def refuse(where: str, detail: str) -> None:
        raise SystemExit(f"PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: {detail} at {where}")

    def published(where: str, content: Any, media: str) -> None:
        reference = (
            content.get(media, {}).get("schema", {}).get("$ref", "")
            if isinstance(content, dict) and set(content) == {media}
            else ""
        )
        schema = schemas.get(reference.removeprefix("schemas/"))
        if not reference.startswith("schemas/") or schema is None:
            refuse(where, "body without a published schema")
        if schema.get("$ref", "").startswith("#/$defs/"):
            schema = schema["$defs"][schema["$ref"].removeprefix("#/$defs/")]
        if schema.get("type") != "object" or schema.get("additionalProperties") is not False:
            refuse(where, f"body schema {reference} is not a closed object")

    for path, path_item in openapi["paths"].items():
        for method, operation in path_item.items():
            where = f"{method.upper()} {path}"
            if "requestBody" in operation:
                published(where, operation["requestBody"].get("content"), "application/json")
            for status, response in operation.get("responses", {}).items():
                if "$ref" in response:
                    name = response["$ref"].removeprefix("#/components/responses/")
                    response = openapi["components"]["responses"].get(name, {})
                if status in {"204", "303"}:
                    if "content" in response:
                        refuse(f"{where} {status}", "unexpected body")
                elif status.startswith("2"):
                    published(f"{where} {status}", response.get("content"), "application/json")
                else:
                    published(
                        f"{where} {status}", response.get("content"), "application/problem+json"
                    )

    found = {
        f"{name}#{pointer}" for name, schema in schemas.items() for pointer in open_objects(schema)
    }
    if found != KNOWN_OPEN_OBJECTS:
        raise SystemExit(
            "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: objects without a closed field list "
            f"(new={sorted(found - KNOWN_OPEN_OBJECTS)}, closed={sorted(KNOWN_OPEN_OBJECTS - found)})"
        )


def main(root: pathlib.Path) -> None:
    try:
        import jsonschema
        from referencing import Registry, Resource
    except Exception as exc:
        raise SystemExit(
            f"PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: python jsonschema unavailable: {exc}"
        ) from exc

    version = importlib.metadata.version("jsonschema")
    if tuple(map(int, version.split(".")[:2])) < (4, 26):
        raise SystemExit(
            f"PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: jsonschema >=4.26 required, found {version}"
        )

    schemas = root / "schemas"
    documents = {
        path.resolve(): json.loads(path.read_text(encoding="utf-8"))
        for path in root.rglob("*.json")
    }
    for path, document in documents.items():
        if path.parent == schemas:
            jsonschema.Draft202012Validator.check_schema(document)

    resources: list[tuple[str, Resource[Any]]] = []
    known_ids: set[str] = set()
    for path, document in documents.items():
        if not isinstance(document, dict) or "$schema" not in document:
            continue
        resource = Resource.from_contents(document)
        resources.append((path.as_uri(), resource))
        identifier = document.get("$id")
        if isinstance(identifier, str):
            known_ids.add(identifier)
            resources.append((identifier, resource))
    registry = Registry().with_resources(resources)

    for path, document in documents.items():
        for ref in iter_refs(document):
            if ref.startswith("#"):
                continue
            if ref.startswith("urn:ratahq:production-consumer-v1:"):
                identifier = ref.split("#", 1)[0]
                if identifier not in known_ids:
                    raise SystemExit(
                        f"PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: missing local URN $ref {ref!r}"
                    )
                continue
            target = (path.parent / ref.split("#", 1)[0]).resolve()
            if "://" in ref or not target.is_relative_to(root) or target not in documents:
                raise SystemExit(
                    "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: "
                    f"unsafe or missing $ref {ref!r} in {path.relative_to(root)}"
                )

    fixture_schemas = {
        "token-request": "token-request.schema.json",
        "token-response": "token-response.schema.json",
        "management-onboarding-request": "management-onboarding-request.schema.json",
        "client-lifecycle-request": "client-lifecycle-request.schema.json",
        "application-lifecycle-request": "application-lifecycle-request.schema.json",
        "application-lifecycle-operation-response": "application-lifecycle-operation-response.schema.json",
        "onboarding-operation-response": "onboarding-operation-response.schema.json",
        "lifecycle-operation-response": "lifecycle-operation-response.schema.json",
        "problem": "problem.schema.json",
        "typed-claim-request": "typed-claim-request.schema.json",
        "registration-filing-request": "registration-filing-request.schema.json",
        "registration-decision-request": "registration-decision-request.schema.json",
        "registration-filing-operation-response": "registration-filing-operation-response.schema.json",
        "registration-decision-operation-response": "registration-decision-operation-response.schema.json",
        "identity-resolution-case-open-request": "identity-resolution-case-open-request.schema.json",
        "identity-adjudication-request": "identity-adjudication-request.schema.json",
        "identity-adjudication-operation-response": "identity-adjudication-operation-response.schema.json",
        "identity-person-state-response": "identity-person-state-response.schema.json",
        "identity-merge-proposal-request": "identity-merge-proposal-request.schema.json",
        "identity-split-proposal-request": "identity-split-proposal-request.schema.json",
        "identity-proposal-response": "identity-proposal-response.schema.json",
        "identity-proposal-operation-response": "identity-proposal-operation-response.schema.json",
        "identity-proposal-decision-request": "identity-proposal-decision-request.schema.json",
        "identity-return-proposal-request": "identity-return-proposal-request.schema.json",
        "identity-return-approval-request": "identity-return-approval-request.schema.json",
        "identity-return-candidate-response": "identity-return-candidate-response.schema.json",
        "identity-return-response": "identity-return-response.schema.json",
        "identity-return-operation-response": "identity-return-operation-response.schema.json",
        "identity-return-notice-response": "identity-return-notice-response.schema.json",
        "subject-return-code-response": "subject-return-code-response.schema.json",
        "subject-return-objection-request": "subject-return-objection-request.schema.json",
        "subject-return-objection-response": "subject-return-objection-response.schema.json",
        "subject-open-leaves-response": "subject-open-leaves-response.schema.json",
        "subject-open-leave-decision-request": "subject-open-leave-decision-request.schema.json",
        "subject-open-leave-decision-response": "subject-open-leave-decision-response.schema.json",
        "identity-provider-route-request": "identity-provider-route-request.schema.json",
        "identity-provider-route-keys-request": "identity-provider-route-keys-request.schema.json",
        "identity-provider-route-withdraw-request": "identity-provider-route-withdraw-request.schema.json",
        "identity-provider-route-response": "identity-provider-route-response.schema.json",
        "identity-provider-route-operation-response": "identity-provider-route-operation-response.schema.json",
        "subject-login-request": "subject-login-request.schema.json",
        "subject-invitation-request": "subject-invitation-request.schema.json",
        "subject-login-start-response": "subject-login-start-response.schema.json",
        "subject-session-response": "subject-session-response.schema.json",
        "membership-enrol-request": "membership-enrol-request.schema.json",
        "membership-enrolment-response": "membership-enrolment-response.schema.json",
        "membership-response": "membership-response.schema.json",
        "membership-invitation-request": "membership-invitation-request.schema.json",
        "membership-invitation-operation-response": "membership-invitation-operation-response.schema.json",
        "subject-step-up-request": "subject-step-up-request.schema.json",
        "subject-link-request": "subject-link-request.schema.json",
        "subject-unlink-request": "subject-unlink-request.schema.json",
        "subject-unlink-response": "subject-unlink-response.schema.json",
        "subject-action-operation-response": "subject-action-operation-response.schema.json",
        "subject-bindings-response": "subject-bindings-response.schema.json",
        "subject-record-response": "subject-record-response.schema.json",
        "subject-recovery-codes-response": "subject-recovery-codes-response.schema.json",
        "subject-recovery-attempt-request": "subject-recovery-attempt-request.schema.json",
        "subject-recovery-attempt-response": "subject-recovery-attempt-response.schema.json",
        "subject-passkeys-response": "subject-passkeys-response.schema.json",
        "subject-passkey-start-response": "subject-passkey-start-response.schema.json",
        "subject-passkey-confirmation-start-request": "subject-passkey-confirmation-start-request.schema.json",
        "subject-passkey-confirmation-request": "subject-passkey-confirmation-request.schema.json",
        "subject-passkey-confirmation-response": "subject-passkey-confirmation-response.schema.json",
        "subject-passkey-add-request": "subject-passkey-add-request.schema.json",
        "subject-passkey-operation-response": "subject-passkey-operation-response.schema.json",
        "evidence-record-request": "evidence-record-request.schema.json",
        "evidence-record-response": "evidence-record-response.schema.json",
        "evidence-transition-request": "evidence-transition-request.schema.json",
        "evidence-transition-response": "evidence-transition-response.schema.json",
        "trust-opinion-request": "trust-opinion-request.schema.json",
        "trust-opinion-response": "trust-opinion-response.schema.json",
        "platform-handle-response": "platform-handle-response.schema.json",
        "membership-claim-link-response": "membership-claim-link-response.schema.json",
        "subject-claim-preview-response": "subject-claim-preview-response.schema.json",
        "subject-claim-accept-request": "subject-claim-accept-request.schema.json",
        "subject-claim-accept-response": "subject-claim-accept-response.schema.json",
        "subject-claim-contest-request": "subject-claim-contest-request.schema.json",
        "subject-accounts-response": "subject-accounts-response.schema.json",
        "subject-account-unlink-preview-response": "subject-account-unlink-preview-response.schema.json",
        "subject-account-unlink-request": "subject-account-unlink-request.schema.json",
        "subject-leave-request": "subject-leave-request.schema.json",
        "subject-grants-response": "subject-grants-response.schema.json",
        "subject-grant-create-request": "subject-grant-create-request.schema.json",
        "subject-grant-narrow-request": "subject-grant-narrow-request.schema.json",
        "subject-grant-withdraw-request": "subject-grant-withdraw-request.schema.json",
        "subject-grant-operation-response": "subject-grant-operation-response.schema.json",
        "subject-grant-withdraw-response": "subject-grant-withdraw-response.schema.json",
        "access-response": "access-response.schema.json",
    }

    def max_utf8_bytes(validator: Any, maximum: int, instance: Any, schema: Any) -> Iterator[Any]:
        if isinstance(instance, str):
            try:
                size = len(instance.encode("utf-8"))
            except UnicodeEncodeError:
                yield jsonschema.ValidationError("text is not valid UTF-8")
                return
            if size > maximum:
                yield jsonschema.ValidationError(f"text exceeds {maximum} UTF-8 bytes")

    contract_validator = jsonschema.validators.extend(
        jsonschema.Draft202012Validator, {"x-maxUtf8Bytes": max_utf8_bytes}
    )
    validators = {
        name: contract_validator(
            documents[(schemas / schema_name).resolve()], registry=registry
        )
        for name, schema_name in fixture_schemas.items()
    }
    for category, should_pass in (("positive", True), ("boundary", True), ("negative", False)):
        for fixture in sorted((root / "fixtures" / category).glob("*.json")):
            prefix = next(
                (name for name in fixture_schemas if fixture.name.startswith(name)), None
            )
            if prefix is None:
                raise SystemExit(
                    f"PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: unmapped fixture {fixture}"
                )
            valid = not list(validators[prefix].iter_errors(documents[fixture.resolve()]))
            if valid != should_pass:
                raise SystemExit(
                    "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: "
                    f"fixture expectation failed: {fixture.relative_to(root)}"
                )

    openapi = documents[(root / "openapi.json").resolve()]
    if openapi.get("openapi") != "3.1.2" or openapi.get("servers") != [{"url": "/api/v1"}]:
        raise SystemExit(
            "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: OpenAPI version/server drift"
        )
    if any(path.startswith("/v1") for path in openapi["paths"]):
        raise SystemExit(
            "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: undocumented /v1 alias"
        )

    refuse_unpublished_bodies(
        openapi,
        {path.name: document for path, document in documents.items() if path.parent == schemas},
    )

    components = openapi.get("components", {})
    if components.get("securitySchemes", {}).get("workloadBearer") != {
        "type": "http",
        "scheme": "bearer",
    }:
        raise SystemExit(
            "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: workload bearer scheme drift"
        )
    # End-person sessions are a host-only cookie, never a bearer token.
    if components.get("securitySchemes", {}).get("subjectSession") != {
        "type": "apiKey",
        "in": "cookie",
        "name": "__Host-ratahq-subject",
    }:
        raise SystemExit(
            "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: subject session scheme drift"
        )
    subject_session_routes = {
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
    }
    for route, path_item in openapi["paths"].items():
        for method, operation in path_item.items():
            if method not in {"get", "post", "put", "patch", "delete"}:
                continue
            public_routes = {
                "/token",
                "/registration-status/challenge",
                "/registration-status",
            }
            subject_public_routes = {
                "/subject/login",
                "/subject/invitations/redeem",
                "/subject/login/callback",
                "/subject/recovery/attempts",
                "/subject/returns/request",
                "/subject/returns/request-code",
                "/subject/returns/complete",
                "/subject/returns/object",
            }
            if route in subject_public_routes:
                expected_security = []
            elif route in subject_session_routes:
                expected_security = [{"subjectSession": []}]
            else:
                expected_security = None if route in public_routes else [{"workloadBearer": []}]
            if operation.get("security") != expected_security:
                raise SystemExit(
                    "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: "
                    f"authorization requirement drift at {method.upper()} {route}"
                )
            if (
                route not in public_routes
                and route != "/subject/login/callback"
                and "401" not in operation.get("responses", {})
            ):
                raise SystemExit(
                    "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: "
                    f"authenticated operation lacks 401 response at {method.upper()} {route}"
                )

    header = components["parameters"]["IdempotencyKey"]["schema"]
    if header != {
        "type": "string",
        "minLength": 22,
        "maxLength": 128,
        "pattern": "^[A-Za-z0-9_-]+$",
    }:
        raise SystemExit(
            "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: idempotency profile drift"
        )
    owner_header = components["parameters"]["OwnerPresentationGrantId"]
    if (
        owner_header.get("name") != "Owner-Presentation-Grant-Id"
        or owner_header.get("in") != "header"
        or owner_header.get("required") is not True
    ):
        raise SystemExit(
            "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: owner presentation grant header drift"
        )
    if owner_header.get("schema") != header:
        raise SystemExit(
            "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: opaque owner grant syntax profile drift"
        )

    problem_registry = documents[(root / "problem-types.json").resolve()]
    codes = problem_registry.get("codes")
    if (
        not isinstance(codes, list)
        or not codes
        or not all(isinstance(code, str) and code for code in codes)
        or len(codes) != len(set(codes))
    ):
        raise SystemExit(
            "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: invalid problem code registry"
        )
    problem_rs = root.parents[1] / "engine" / "ratahq-contract" / "src" / "problem.rs"
    if problem_rs.is_file():
        source = problem_rs.read_text(encoding="utf-8")
        match = re.search(
            r"pub const CONSUMER_PROBLEM_CODES:\s*&\[\(&str,\s*u16\)\]\s*=\s*&\[(.*?)\];",
            source,
            re.DOTALL,
        )
        if not match:
            raise SystemExit(
                "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: CONSUMER_PROBLEM_CODES missing in shared problem.rs"
            )
        runtime_codes = set(re.findall(r'\("([^"]+)",\s*\d+\)', match.group(1)))
        contract_codes = set(codes)
        if runtime_codes != contract_codes:
            missing = sorted(runtime_codes - contract_codes)
            extra = sorted(contract_codes - runtime_codes)
            raise SystemExit(
                "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: "
                f"problem-types.json drift vs CONSUMER_PROBLEM_CODES (missing={missing}, extra={extra})"
            )
    if problem_registry.get("type_template") != "{public_issuer}/problems/v1/{code}":
        raise SystemExit(
            "PRODUCTION_CONSUMER_PUBLIC_CONTRACT_REFUSED: governed problem template drift"
        )


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: check_public_contract.py <contract-root>")
    main(pathlib.Path(sys.argv[1]).resolve())
