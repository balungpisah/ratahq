"""Write the trust-opinion and platform-handle routes' JSON Schemas (Draft 2020-12) and fixtures
from the Rust wire shapes (`ratahq_service::TrustOpinionRequest`, `TrustOpinionAnswer`,
`PlatformHandleAnswer`).

Usage: python3 scripts/production-consumer/generate-trust-opinion-contract.py api/production-consumer-v1
(then regenerate SHA256SUMS as the contract README describes)

The published-opinion fixture is the worked vector of docs/plans/2026-11-10-trust-math-v2.md §9
as `engine/ratahq-api/src/trust_http_tests.rs` pins it. The platform-handle fixture is computed here
from the published derivation (a third implementation beside the Rust contract crate and the Elixir
SDK, both of which test against it).
"""
import hashlib
import json
import pathlib
import struct
import sys

ROOT = pathlib.Path(sys.argv[1])
URN = "urn:ratahq:production-consumer-v1:"
DIALECT = "https://json-schema.org/draft/2020-12/schema"
CONTRIBUTION = URN + "contribution-common#/$defs/"
EVIDENCE = URN + "evidence-common#/$defs/"

HANDLE = {"type": "string", "pattern": "^[0-9a-f]{32}$"}
DECIMAL = {
    "type": "string",
    "pattern": "^(0|[1-9][0-9]*)\\.[0-9]{2,9}$",
    "description": "A value on the release's decimal grid (2..9 places), exactly as the engine publishes it. Favourable evidence, expected trust and the lower bound are rounded down; unfavourable evidence and uncertainty up — the direction that claims less trust.",
}
COUNT = {"type": "integer", "minimum": 0}
# Written only when true, so a reader never sees `false`.
IS_PLATFORM = {
    "const": True,
    "description": "Present only when true: this referee, or a member along this path, is the application's own platform handle and not a person.",
}
WITHHOLDING = [
    "no-evidence",
    "insufficient-evidence",
    "no-reachable-referee",
    "target-unknown",
    "resource-budget-exceeded",
    "release-unavailable",
    "viewer-control-unknown",
    "no-platform-attestation",
]
ABSTENTIONS = WITHHOLDING[:5] + [
    "arithmetic-unavailable",
    "release-unavailable",
    "viewer-control-unknown",
    "no-platform-attestation",
]
# Answers computed from nothing: one abstention, no counts, no explanation.
UNCOMPUTED = ["release-unavailable", "viewer-control-unknown", "no-platform-attestation"]
DEFAULTS_ID = "ratahq-trust-defaults/1"
# sha256 of the compact JSON of `ratahq-trust-defaults/1`, pinned in
# engine/ratahq-service/src/trust_release.rs.
DEFAULTS_DIGEST = "sha256:d72131c852ac5d05b8e4e0516a3569709bd473fd1c177007b8e72c4766ee95f8"
VALUES = ["favourable", "unfavourable", "evidence", "expected", "lower_bound", "uncertainty", "band"]


def absent(*names):
    return {"not": {"anyOf": [{"required": [name]} for name in names]}}


request = {
    "$schema": DIALECT,
    "$id": URN + "trust-opinion-request",
    "description": "POST /passport/trust-opinion: the live trust opinion about one member (`subject`) in one context, from the community (the platform handle under the built-in defaults, or the configured release's anchors) or from one viewer. Any context id that appears in the calling application's evidence is served; no release or declaration is needed. The grant coordinates are the passport projection's: the subject's standalone owner-presentation grant to this recipient, for this purpose, over a period that contains the requested one and the serving time.",
    "type": "object",
    "additionalProperties": False,
    "required": [
        "subject",
        "context_id",
        "view",
        "owner_presentation_grant_id",
        "purpose",
        "recipient",
        "period",
    ],
    "properties": {
        "subject": {**HANDLE, "description": "The target's membership handle in the calling application. The application's platform handle is never a target: it is refused like a non-member."},
        "context_id": {"$ref": EVIDENCE + "identifier"},
        "view": {"enum": ["community", "personal"]},
        "viewer": {**HANDLE, "description": "Required for `personal`, refused for `community`: an Active membership of the calling application (never the platform handle). A viewer whose continuity-roster entry declares a disposition other than established is answered with the abstention `viewer-control-unknown`; a viewer the roster does not name is provisional and is served."},
        "owner_presentation_grant_id": {
            "type": "string",
            "minLength": 22,
            "maxLength": 128,
            "pattern": "^[A-Za-z0-9_-]+$",
        },
        "purpose": {"$ref": CONTRIBUTION + "purpose"},
        "recipient": {"$ref": CONTRIBUTION + "text512"},
        "period": {"$ref": CONTRIBUTION + "period"},
        "explain": {"type": "boolean", "default": False},
    },
    "allOf": [
        {
            "if": {"properties": {"view": {"const": "personal"}}},
            "then": {"required": ["viewer"]},
            "else": absent("viewer"),
        }
    ],
}

class_evidence = {
    "type": "object",
    "additionalProperties": False,
    "required": ["class", "polarity", "amount"],
    "properties": {
        "class": {"enum": ["outcome-verified", "activity-attested", "vouch", "hearsay", "interaction"]},
        "polarity": {"enum": ["favourable", "unfavourable"]},
        "amount": DECIMAL,
    },
}

explanation = {
    "type": "object",
    "additionalProperties": False,
    "required": ["referees", "omitted"],
    "properties": {
        "withheld_because": {"type": "array", "minItems": 1, "items": {"enum": WITHHOLDING}},
        "referees": {
            "type": "array",
            "items": {
                "type": "object",
                "additionalProperties": False,
                "required": ["member", "referee_weight", "weight", "evidence"],
                "properties": {
                    "member": HANDLE,
                    "is_platform": IS_PLATFORM,
                    "referee_weight": DECIMAL,
                    "weight": DECIMAL,
                    "evidence": {"type": "array", "items": class_evidence},
                    "path": {
                        "type": "object",
                        "additionalProperties": False,
                        "required": ["members", "mass"],
                        "properties": {
                            "members": {"type": "array", "minItems": 1, "items": HANDLE},
                            "is_platform": IS_PLATFORM,
                            "mass": DECIMAL,
                        },
                    },
                },
            },
        },
        "omitted": COUNT,
    },
    "allOf": [
        {
            "if": {"required": ["withheld_because"]},
            "then": {"properties": {"referees": {"maxItems": 0}, "omitted": {"const": 0}}},
        }
    ],
}

answer = {
    "type": "object",
    "additionalProperties": False,
    "required": ["subject", "area", "view", "abstentions", "lineage"],
    "properties": {
        "subject": HANDLE,
        "area": {"$ref": EVIDENCE + "identifier"},
        "view": {"enum": ["community", "personal"]},
        "viewer": HANDLE,
        "favourable": DECIMAL,
        "unfavourable": DECIMAL,
        "evidence": DECIMAL,
        "expected": DECIMAL,
        "lower_bound": DECIMAL,
        "uncertainty": DECIMAL,
        "band": {"enum": ["none", "weak", "moderate", "strong"]},
        "contributing_referees": COUNT,
        "distinct_dependencies": COUNT,
        "abstentions": {"type": "array", "uniqueItems": True, "items": {"enum": ABSTENTIONS}},
        "disputed_excluded": {
            **COUNT,
            "description": "Disputed records about this answer's subject that were left out, including records that replace a disputed one, directly or in turn, while its dispute is open.",
        },
        "lineage": {
            "type": "object",
            "additionalProperties": False,
            "required": ["method_id", "parameter_source"],
            "properties": {
                "method_id": {"const": "ratahq-evidence-flow-trust/1"},
                "parameter_source": {
                    "enum": ["default", "release"],
                    "description": "`default`: no release is configured for this application and context, and the built-in parameter set `ratahq-trust-defaults/1` served, with the platform handle as the one anchor and verifier. `release`: the configured release served (or, with `release-unavailable`, could not).",
                },
                "parameter_set_id": {"const": DEFAULTS_ID},
                "release_digest": {"$ref": EVIDENCE + "digest"},
                "parameter_digest": {"$ref": EVIDENCE + "digest"},
                "evidence_journal_head": COUNT,
                "evaluated_at_unix_seconds": {
                    **COUNT,
                    "description": "Present only when the parameter set configures time decay (the defaults do): the instant the graph was evaluated at, the last second of the current decay bucket (bucket start + bucket_seconds - 1).",
                },
            },
            "allOf": [
                {
                    "if": {"properties": {"parameter_source": {"const": "default"}}},
                    "then": {"allOf": [{"required": ["parameter_set_id"]}, absent("release_digest")]},
                    "else": {"allOf": [{"required": ["release_digest"]}, absent("parameter_set_id")]},
                }
            ],
        },
        "explanation": explanation,
    },
    "allOf": [
        {
            "description": "An abstention that withholds the values leaves every value absent, never zero.",
            "if": {"properties": {"abstentions": {"contains": {"enum": WITHHOLDING}}}},
            "then": absent(*VALUES),
            "else": {"required": ["favourable", "unfavourable", "evidence", "expected", "uncertainty", "band"]},
        },
        {
            "description": "`arithmetic-unavailable` withholds the lower bound alone.",
            "if": {"properties": {"abstentions": {"contains": {"const": "arithmetic-unavailable"}}}},
            "then": absent("lower_bound"),
        },
        {
            "description": "A resource ceiling stopped the computation: nothing was counted, and an absent count is not a zero.",
            "if": {"properties": {"abstentions": {"contains": {"const": "resource-budget-exceeded"}}}},
            "then": absent("contributing_referees", "distinct_dependencies"),
        },
        {
            "description": "Nothing is computed for a configured release that cannot serve, for a viewer whose control is unknown, or for a community view under the defaults that the platform handle never seeded.",
            "if": {"properties": {"abstentions": {"contains": {"enum": UNCOMPUTED}}}},
            "then": {
                "allOf": [
                    absent("contributing_referees", "distinct_dependencies", "disputed_excluded", "explanation"),
                    {"properties": {"abstentions": {"maxItems": 1}}},
                ]
            },
        },
        {
            "if": {"properties": {"view": {"const": "personal"}}},
            "then": {"required": ["viewer"]},
            "else": absent("viewer"),
        },
    ],
}

response = {
    "$schema": DIALECT,
    "$id": URN + "trust-opinion-response",
    "description": "One live trust opinion: favourable and unfavourable evidence, expected trust, its careful lower bound, uncertainty and strength band, or typed abstentions. It is one part of the passport, separate from the direct-evidence projection, and never merged into one number with it.",
    "type": "object",
    "additionalProperties": False,
    "required": ["result"],
    "properties": {"result": {"$ref": "#/$defs/answer"}},
    "$defs": {"answer": answer},
}

ANCHOR = "8f3a7c2e91b04d6aa5c1e0f27b9d3c44"
REFEREE = "1b6e0d4f8a2c47e9b3f5a1c09d7e2b68"
TARGET = "c47e2a9b05d13f86e1a4b7c2d9f0e358"
SILENT = "5d2c8e1f7a094b3ce6a1f2d48b70c935"
RELEASE = "sha256:" + "4" * 64
PARAMETERS = "sha256:" + "7" * 64
PERIOD = {"starts_at_unix_seconds": 1699999000, "ends_at_unix_seconds": 1700001000}


def request_fixture(**changes):
    body = {
        "subject": TARGET,
        "context_id": "context-delivery",
        "view": "community",
        "owner_presentation_grant_id": "owner-grant-example-0001",
        "purpose": "standing_evidence",
        "recipient": "example://member/one",
        "period": PERIOD,
        "explain": True,
    }
    body.update(changes)
    return body


lineage = {
    "method_id": "ratahq-evidence-flow-trust/1",
    "parameter_source": "release",
    "release_digest": RELEASE,
    "parameter_digest": PARAMETERS,
    "evidence_journal_head": 23,
}
published = {
    "result": {
        "subject": TARGET,
        "area": "context-delivery",
        "view": "community",
        "favourable": "0.4999",
        "unfavourable": "0.1667",
        "evidence": "0.6666",
        "expected": "0.5624",
        "lower_bound": "0.1198",
        "uncertainty": "0.7501",
        "band": "weak",
        "contributing_referees": 1,
        "distinct_dependencies": 4,
        "abstentions": [],
        "disputed_excluded": 0,
        "lineage": lineage,
        "explanation": {
            "referees": [
                {
                    "member": REFEREE,
                    "referee_weight": "0.1666",
                    "weight": "0.6666",
                    "evidence": [
                        {"class": "activity-attested", "polarity": "favourable", "amount": "1.0000"},
                        {"class": "vouch", "polarity": "favourable", "amount": "2.0000"},
                        {"class": "vouch", "polarity": "unfavourable", "amount": "1.0000"},
                    ],
                    "path": {"members": [ANCHOR, REFEREE], "mass": "0.0833"},
                }
            ],
            "omitted": 0,
        },
    }
}
withheld = {
    "result": {
        "subject": TARGET,
        "area": "context-delivery",
        "view": "personal",
        "viewer": SILENT,
        "contributing_referees": 0,
        "distinct_dependencies": 0,
        "abstentions": ["no-reachable-referee"],
        "disputed_excluded": 0,
        "lineage": lineage,
        "explanation": {"withheld_because": ["no-reachable-referee"], "referees": [], "omitted": 0},
    }
}
unavailable = {
    "result": {
        "subject": TARGET,
        "area": "context-delivery",
        "view": "community",
        "abstentions": ["release-unavailable"],
        "lineage": {
            "method_id": "ratahq-evidence-flow-trust/1",
            "parameter_source": "release",
            "release_digest": RELEASE,
        },
    }
}
PLATFORM = "86dbafadf89fac849a392392f5015f83"
default_lineage = {
    "method_id": "ratahq-evidence-flow-trust/1",
    "parameter_source": "default",
    "parameter_set_id": DEFAULTS_ID,
    "parameter_digest": DEFAULTS_DIGEST,
    "evidence_journal_head": 23,
    "evaluated_at_unix_seconds": 1700351999,
}
no_platform_attestation = {
    "result": {
        "subject": TARGET,
        "area": "context-delivery",
        "view": "community",
        "abstentions": ["no-platform-attestation"],
        "lineage": default_lineage,
    }
}
# A real zero-configuration answer (`a_zero_configuration_opinion_answers_its_exact_body` in
# engine/ratahq-api/src/trust_http_tests.rs pins its numbers): the worked vector's records under
# the defaults plus two platform observations (of the referee and of the target).
default_published = {
    "result": {
        "subject": TARGET,
        "area": "context-delivery",
        "view": "community",
        "favourable": "1.1093",
        "unfavourable": "0.0313",
        "evidence": "1.1406",
        "expected": "0.6716",
        "lower_bound": "0.3294",
        "uncertainty": "0.6369",
        "band": "weak",
        "contributing_referees": 2,
        "distinct_dependencies": 5,
        "abstentions": [],
        "disputed_excluded": 0,
        "lineage": default_lineage,
        "explanation": {
            "referees": [
                {
                    "member": PLATFORM,
                    "is_platform": True,
                    "referee_weight": "1.0000",
                    "weight": "1.0000",
                    "evidence": [
                        {"class": "outcome-verified", "polarity": "favourable", "amount": "1.0000"}
                    ],
                    "path": {"members": [PLATFORM], "is_platform": True, "mass": "0.2500"},
                },
                {
                    "member": REFEREE,
                    "referee_weight": "0.0624",
                    "weight": "0.1406",
                    "evidence": [
                        {"class": "activity-attested", "polarity": "favourable", "amount": "0.7500"},
                        {"class": "vouch", "polarity": "favourable", "amount": "1.0000"},
                        {"class": "vouch", "polarity": "unfavourable", "amount": "0.5000"},
                    ],
                    "path": {"members": [PLATFORM, REFEREE], "is_platform": True, "mass": "0.0156"},
                },
            ],
            "omitted": 0,
        },
    }
}
default_with_release_digest = json.loads(json.dumps(default_published))
default_with_release_digest["result"]["lineage"]["release_digest"] = RELEASE
without_parameter_source = json.loads(json.dumps(published))
del without_parameter_source["result"]["lineage"]["parameter_source"]
no_platform_attestation_with_counts = json.loads(json.dumps(no_platform_attestation))
no_platform_attestation_with_counts["result"]["contributing_referees"] = 0
no_lower_bound = json.loads(json.dumps(published))
no_lower_bound["result"]["abstentions"] = ["arithmetic-unavailable"]
del no_lower_bound["result"]["lower_bound"]
zero_for_withheld = json.loads(json.dumps(withheld))
zero_for_withheld["result"]["expected"] = "0.0000"
lower_bound_beside_arithmetic = json.loads(json.dumps(published))
lower_bound_beside_arithmetic["result"]["abstentions"] = ["arithmetic-unavailable"]
number_as_float = json.loads(json.dumps(published))
number_as_float["result"]["expected"] = 0.5624
unavailable_with_counts = json.loads(json.dumps(unavailable))
unavailable_with_counts["result"]["contributing_referees"] = 0
exceeded = {
    "result": {
        "subject": TARGET,
        "area": "context-delivery",
        "view": "community",
        "abstentions": ["resource-budget-exceeded"],
        "disputed_excluded": 0,
        "lineage": lineage,
        "explanation": {"withheld_because": ["resource-budget-exceeded"], "referees": [], "omitted": 0},
    }
}
exceeded_with_counts = json.loads(json.dumps(exceeded))
exceeded_with_counts["result"]["contributing_referees"] = 0
exceeded_with_counts["result"]["distinct_dependencies"] = 0
viewer_unknown = {
    "result": {
        "subject": TARGET,
        "area": "context-delivery",
        "view": "personal",
        "viewer": SILENT,
        "abstentions": ["viewer-control-unknown"],
        "lineage": lineage,
    }
}
viewer_unknown_with_counts = json.loads(json.dumps(viewer_unknown))
viewer_unknown_with_counts["result"]["disputed_excluded"] = 0

fixtures = {
    "positive/trust-opinion-request.json": request_fixture(),
    "positive/trust-opinion-request-personal.json": request_fixture(view="personal", viewer=ANCHOR),
    "positive/trust-opinion-response.json": published,
    "positive/trust-opinion-response-withheld.json": withheld,
    "positive/trust-opinion-response-release-unavailable.json": unavailable,
    "positive/trust-opinion-response-arithmetic-unavailable.json": no_lower_bound,
    "positive/trust-opinion-response-resource-budget-exceeded.json": exceeded,
    "positive/trust-opinion-response-viewer-control-unknown.json": viewer_unknown,
    "negative/trust-opinion-request-unknown-field.json": request_fixture(score=1),
    "negative/trust-opinion-request-community-viewer.json": request_fixture(viewer=ANCHOR),
    "negative/trust-opinion-request-personal-without-viewer.json": request_fixture(view="personal"),
    "negative/trust-opinion-request-unknown-view.json": request_fixture(view="global"),
    "negative/trust-opinion-response-zero-for-withheld.json": zero_for_withheld,
    "negative/trust-opinion-response-lower-bound-beside-arithmetic.json": lower_bound_beside_arithmetic,
    "negative/trust-opinion-response-number-as-float.json": number_as_float,
    "negative/trust-opinion-response-release-unavailable-with-counts.json": unavailable_with_counts,
    "negative/trust-opinion-response-resource-budget-exceeded-with-counts.json": exceeded_with_counts,
    "negative/trust-opinion-response-viewer-control-unknown-with-counts.json": viewer_unknown_with_counts,
    "positive/trust-opinion-response-default.json": default_published,
    "positive/trust-opinion-response-no-platform-attestation.json": no_platform_attestation,
    "negative/trust-opinion-response-default-with-release-digest.json": default_with_release_digest,
    "negative/trust-opinion-response-without-parameter-source.json": without_parameter_source,
    "negative/trust-opinion-response-no-platform-attestation-with-counts.json": no_platform_attestation_with_counts,
}


def platform_handle(tenant_id, application_id):
    """The published derivation: SHA-256 over the length-prefixed fields (u64 big-endian length,
    then bytes) of the domain `ratahq-platform-handle/1`, the tenant id and the application id;
    the first 16 bytes as 32 lowercase hex digits."""
    message = b"".join(
        struct.pack(">Q", len(field.encode())) + field.encode()
        for field in ("ratahq-platform-handle/1", tenant_id, application_id)
    )
    return hashlib.sha256(message).hexdigest()[:32]


assert platform_handle("tenant-example", "application-example") == PLATFORM
platform_handle_response = {
    "$schema": DIALECT,
    "$id": URN + "platform-handle-response",
    "description": "GET /evidence/platform-handle: the calling application's platform handle, the reserved handle through which the platform speaks as itself in its own evidence (as an actor only). Derived, never provisioned: the first 16 bytes, as 32 lowercase hex digits, of SHA-256 over the length-prefixed fields (each: u64 big-endian byte length, then the bytes) `ratahq-platform-handle/1`, tenant_id, application_id.",
    "type": "object",
    "additionalProperties": False,
    "required": ["result"],
    "properties": {
        "result": {
            "type": "object",
            "additionalProperties": False,
            "required": ["platform_handle", "tenant_id", "application_id"],
            "properties": {
                "platform_handle": HANDLE,
                "tenant_id": {"$ref": EVIDENCE + "identifier"},
                "application_id": {"$ref": EVIDENCE + "identifier"},
            },
        }
    },
}
platform_fixture = {
    "result": {
        "platform_handle": PLATFORM,
        "tenant_id": "tenant-example",
        "application_id": "application-example",
    }
}
platform_uppercase = json.loads(json.dumps(platform_fixture))
platform_uppercase["result"]["platform_handle"] = PLATFORM.upper()
platform_extra = json.loads(json.dumps(platform_fixture))
platform_extra["result"]["membership"] = "platform"
fixtures.update(
    {
        "positive/platform-handle-response.json": platform_fixture,
        "negative/platform-handle-response-uppercase.json": platform_uppercase,
        "negative/platform-handle-response-unknown-field.json": platform_extra,
    }
)


def write(path, document):
    path.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")


write(ROOT / "schemas" / "trust-opinion-request.schema.json", request)
write(ROOT / "schemas" / "trust-opinion-response.schema.json", response)
write(ROOT / "schemas" / "platform-handle-response.schema.json", platform_handle_response)
for name, document in fixtures.items():
    write(ROOT / "fixtures" / name, document)
