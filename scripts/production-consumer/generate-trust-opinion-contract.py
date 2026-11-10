"""Write the trust-opinion route's JSON Schemas (Draft 2020-12) and fixtures from the Rust wire
shapes (`ratahq_service::TrustOpinionRequest`, `TrustOpinionAnswer`).

Usage: python3 scripts/production-consumer/generate-trust-opinion-contract.py api/production-consumer-v1
(then regenerate SHA256SUMS as the contract README describes)

The published-opinion fixture is the worked vector of docs/plans/2026-11-10-trust-math-v2.md §9
as `engine/ratahq-api/src/trust_http_tests.rs` pins it.
"""
import json
import pathlib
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
WITHHOLDING = [
    "no-evidence",
    "insufficient-evidence",
    "no-reachable-referee",
    "target-unknown",
    "resource-budget-exceeded",
    "release-unavailable",
    "viewer-control-unknown",
]
ABSTENTIONS = WITHHOLDING[:5] + ["arithmetic-unavailable", "release-unavailable", "viewer-control-unknown"]
# Answers computed from nothing: one abstention, no counts, no explanation.
UNCOMPUTED = ["release-unavailable", "viewer-control-unknown"]
VALUES = ["favourable", "unfavourable", "evidence", "expected", "lower_bound", "uncertainty", "band"]


def absent(*names):
    return {"not": {"anyOf": [{"required": [name]} for name in names]}}


request = {
    "$schema": DIALECT,
    "$id": URN + "trust-opinion-request",
    "description": "POST /passport/trust-opinion: the live trust opinion about one member (`subject`) in one context, from the community (the governed release's anchors) or from one viewer. The grant coordinates are the passport projection's: the subject's standalone owner-presentation grant to this recipient, for this purpose, over a period that contains the requested one and the serving time.",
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
        "subject": {**HANDLE, "description": "The target's membership handle in the calling application."},
        "context_id": {"$ref": EVIDENCE + "identifier"},
        "view": {"enum": ["community", "personal"]},
        "viewer": {**HANDLE, "description": "Required for `personal`, refused for `community`: an Active membership of the calling application. A viewer without an established continuity-roster entry is answered with the abstention `viewer-control-unknown`."},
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
                    "referee_weight": DECIMAL,
                    "weight": DECIMAL,
                    "evidence": {"type": "array", "items": class_evidence},
                    "path": {
                        "type": "object",
                        "additionalProperties": False,
                        "required": ["members", "mass"],
                        "properties": {
                            "members": {"type": "array", "minItems": 1, "items": HANDLE},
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
            "description": "Disputed records about this answer's subject that were left out.",
        },
        "lineage": {
            "type": "object",
            "additionalProperties": False,
            "required": ["method_id"],
            "properties": {
                "method_id": {"const": "ratahq-evidence-flow-trust/1"},
                "release_digest": {"$ref": EVIDENCE + "digest"},
                "parameter_digest": {"$ref": EVIDENCE + "digest"},
                "evidence_journal_head": COUNT,
                "evaluated_at_unix_seconds": {
                    **COUNT,
                    "description": "Present only when the release configures time decay: the instant the graph was evaluated at, the last second of the current decay bucket (bucket start + bucket_seconds - 1).",
                },
            },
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
            "description": "Nothing is computed without a serving release, or for a viewer whose control is unknown.",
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
        "area": "context-unreleased",
        "view": "community",
        "abstentions": ["release-unavailable"],
        "lineage": {"method_id": "ratahq-evidence-flow-trust/1"},
    }
}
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
}


def write(path, document):
    path.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")


write(ROOT / "schemas" / "trust-opinion-request.schema.json", request)
write(ROOT / "schemas" / "trust-opinion-response.schema.json", response)
for name, document in fixtures.items():
    write(ROOT / "fixtures" / name, document)
