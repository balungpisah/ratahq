"""Write the evidence intake JSON Schemas (Draft 2020-12) from the Rust wire shapes.

Usage: python3 scripts/production-consumer/generate-evidence-schemas.py api/production-consumer-v1
(then regenerate SHA256SUMS as the contract README describes)
"""
import json
import pathlib
import sys

ROOT = pathlib.Path(sys.argv[1]) / "schemas"
URN = "urn:ratahq:production-consumer-v1:"
DIALECT = "https://json-schema.org/draft/2020-12/schema"
COMMON = URN + "common#/$defs/"
EV = URN + "evidence-common#/$defs/"


def ref(name):
    return {"$ref": EV + name}


def obj(required, properties, description=None, optional=()):
    schema = {
        "type": "object",
        "additionalProperties": False,
        "required": list(required),
        "properties": properties,
    }
    if description:
        schema = {"description": description, **schema}
    return schema


def nullable(schema):
    return {"oneOf": [schema, {"type": "null"}]}


def text(description):
    return {
        "type": "string",
        "minLength": 1,
        "pattern": "\\S",
        "x-maxUtf8Bytes": 1024,
        "description": description,
    }


common = {
    "$schema": DIALECT,
    "$id": URN + "evidence-common",
    "description": "Shared shapes of the evidence intake routes. Every `content` object is signed over its canonical bytes: compact JSON (no insignificant whitespace) with members in the order of each object's `properties`, set-valued arrays (`contexts`) sorted ascending and unique, absent optional members written as `null`, integers in plain decimal, and strings escaped exactly so: `\\\"` and `\\\\`, `\\b` `\\f` `\\n` `\\r` `\\t`, every other U+0000..U+001F as `\\u00xx` with lowercase hex, and nothing else — `/` and every non-ASCII character are written as their literal UTF-8 bytes.",
    "$defs": {
        "identifier": {
            "type": "string",
            "minLength": 1,
            "maxLength": 128,
            "pattern": "^[A-Za-z0-9._:-]+$",
            "description": "Evidence identifier grammar: 1..128 bytes of ASCII alphanumeric, `-`, `_`, `.`, `:`.",
        },
        "namespacedIdentifier": {
            "type": "string",
            "minLength": 3,
            "maxLength": 128,
            "pattern": "^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?:[A-Za-z0-9._:-]+$",
            "description": "An identifier inside the submitting application's namespace: `<application_id>:<local part>`. The service refuses any other prefix with `evidence-scope-refused`.",
        },
        "handle": {
            "type": "string",
            "minLength": 1,
            "maxLength": 128,
            "pattern": "^[A-Za-z0-9._:-]+$",
            "description": "Application-scoped membership handle. Every handle a record or transition names (actor, subject, boundary target, corroboration source) must be an Active membership of the submitting application; an unknown, foreign or inactive handle is refused alike with `membership-not-admitted`.",
        },
        "unsigned64": {"type": "integer", "minimum": 0, "maximum": 18446744073709551615},
        "digest": {"$ref": COMMON + "digest"},
        "signatureHex": {
            "type": "string",
            "pattern": "^[0-9a-f]{128}$",
            "description": "The Ed25519 signature over the wire's canonical content bytes, 64 bytes as lowercase hex. Its `sha256:` digest is the wire's `signature_sha256`.",
        },
        "deliveryKey": {
            "type": "string",
            "minLength": 22,
            "maxLength": 128,
            "pattern": "^[A-Za-z0-9_-]+$",
            "description": "The signed delivery key. It must equal the request's `Idempotency-Key` header exactly.",
        },
        "visibility": {"enum": ["application-local", "personal", "purpose-bound-recipient", "restricted-safety"]},
        "portability": {"enum": ["application-local", "portable-passport-evidence", "personal", "restricted-safety"]},
        "contextRef": obj(
            ["context_id", "vocabulary_pack_id", "vocabulary_pack_version"],
            {
                "context_id": ref("identifier"),
                "vocabulary_pack_id": ref("identifier"),
                "vocabulary_pack_version": ref("unsigned64"),
            },
        ),
        "envelope": obj(
            [
                "tenant_id",
                "application_id",
                "actor_handle",
                "idempotency_key",
                "key_epoch",
                "contexts",
                "visibility",
                "portability",
                "occurred_at",
                "expires_at",
            ],
            {
                "tenant_id": {"$ref": COMMON + "identifier", "description": "Must equal the authenticated workload's tenant."},
                "application_id": {"$ref": COMMON + "identifier", "description": "Must equal the authenticated workload's application."},
                "actor_handle": ref("handle"),
                "idempotency_key": ref("deliveryKey"),
                "key_epoch": {**ref("unsigned64"), "description": "The signing client's current key epoch: 1 at registration, raised by one at each key rotation. Any other value is `evidence-signature-refused`."},
                "contexts": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": 4,
                    "uniqueItems": True,
                    "items": ref("contextRef"),
                    "description": "A set: sorted ascending by (context_id, vocabulary_pack_id, vocabulary_pack_version) in the signed bytes.",
                },
                "visibility": ref("visibility"),
                "portability": ref("portability"),
                "occurred_at": ref("unsigned64"),
                "expires_at": {**ref("unsigned64"), "description": "Exclusive end of the record's lifecycle; must exceed `occurred_at`, and ingestion must fall inside [occurred_at, expires_at)."},
            },
        ),
        "recordKind": {"enum": ["event", "assessment", "outcome", "resolution", "boundary-action", "safety-report", "portable-claim"]},
        "recordRef": obj(["kind", "id"], {"kind": ref("recordKind"), "id": ref("identifier")}),
        "lifecycleStatus": {"enum": ["active", "disputed", "corrected", "withdrawn", "revoked", "erased"]},
        "deliveryOutcome": {"enum": ["accepted", "duplicate-delivery"]},
        "provenance": obj(
            ["channel", "observation_opportunity_id"],
            {
                "channel": {
                    "enum": ["consumer-declaration"],
                    "description": "A platform's evidence is what the platform declares, so `consumer-declaration` is the only channel a workload submission carries; any other value is `400 malformed-request`.",
                },
                "observation_opportunity_id": ref("identifier"),
            },
            "The source application is stamped from the authenticated workload and is not a request field.",
        ),
        "authority": obj(
            ["purposes", "conflicts", "independence_dependencies"],
            {
                "purposes": {"type": "array", "minItems": 1, "maxItems": 8, "uniqueItems": True, "items": ref("identifier")},
                "conflicts": {"type": "array", "maxItems": 8, "uniqueItems": True, "items": ref("identifier")},
                "independence_dependencies": {
                    "type": "array",
                    "maxItems": 16,
                    "uniqueItems": True,
                    "items": ref("namespacedIdentifier"),
                    "description": "Each must be the record's own upstream fact or one the ledger already holds.",
                },
            },
            "Purposes and conflicts are disjoint.",
        ),
        "protectedReference": obj(
            ["content_sha256"],
            {"content_sha256": ref("digest")},
            "A digest-only reference to content the submitting platform keeps; the custodian is stamped as the authenticated application.",
        ),
        "retention": {"enum": ["retained-until-expiry", "erasure-obligated"]},
    },
}


def wire_schema(name, schema_version, content, description):
    return {
        "$schema": DIALECT,
        "$id": URN + name,
        "description": description,
        "type": "object",
        "additionalProperties": False,
        "required": ["schema_version", "content", "signature_sha256", "content_digest"],
        "properties": {
            "schema_version": {"const": schema_version},
            "content": content,
            "signature_sha256": ref("digest"),
            "content_digest": {**ref("digest"), "description": "`sha256:` of the canonical content bytes."},
        },
    }


wires = {
    "evidence-typed-interaction-event": wire_schema(
        "evidence-typed-interaction-event",
        "ratahq-typed-interaction-event/1",
        obj(
            ["event_id", "envelope", "subject_handle", "room_id", "event_type", "upstream_fact"],
            {
                "event_id": ref("namespacedIdentifier"),
                "envelope": ref("envelope"),
                "subject_handle": ref("handle"),
                "room_id": ref("identifier"),
                "event_type": ref("identifier"),
                "upstream_fact": ref("namespacedIdentifier"),
            },
        ),
        "One typed interaction event (`record.kind` `event`).",
    ),
    "evidence-assessment": wire_schema(
        "evidence-assessment",
        "ratahq-assessment/1",
        obj(
            ["assessment_id", "envelope", "subject_handle", "meaning", "direction", "upstream_fact"],
            {
                "assessment_id": ref("namespacedIdentifier"),
                "envelope": ref("envelope"),
                "subject_handle": {**ref("handle"), "description": "Must differ from the envelope's actor_handle."},
                "meaning": {"enum": ["observation", "inferred-capability", "collaboration-willingness"]},
                "direction": {"enum": ["favorable", "adverse"]},
                "upstream_fact": ref("namespacedIdentifier"),
            },
        ),
        "One assessment (`record.kind` `assessment`).",
    ),
    "evidence-outcome": wire_schema(
        "evidence-outcome",
        "ratahq-outcome/1",
        obj(
            ["outcome_id", "envelope", "subject_handle", "outcome_type", "upstream_fact"],
            {
                "outcome_id": ref("namespacedIdentifier"),
                "envelope": ref("envelope"),
                "subject_handle": {**ref("handle"), "description": "Must differ from the envelope's actor_handle."},
                "outcome_type": ref("identifier"),
                "upstream_fact": ref("namespacedIdentifier"),
                "assessed_record": nullable(ref("namespacedIdentifier")),
            },
        ),
        "One outcome (`record.kind` `outcome`). `assessed_record` may be omitted; it is signed as `null` when absent.",
    ),
    "evidence-resolution": wire_schema(
        "evidence-resolution",
        "ratahq-resolution/1",
        obj(
            ["resolution_id", "envelope", "assessment_id", "outcome_id", "bearing", "finding_justification"],
            {
                "resolution_id": ref("namespacedIdentifier"),
                "envelope": ref("envelope"),
                "assessment_id": ref("namespacedIdentifier"),
                "outcome_id": ref("namespacedIdentifier"),
                "bearing": {"enum": ["corroborates", "contradicts", "inconclusive"]},
                "finding_justification": text("Nonblank; at most 1024 bytes once trimmed."),
            },
        ),
        "One resolution (`record.kind` `resolution`). Its assessment and outcome must be Active records this application stored, and its actor must differ from both of theirs.",
    ),
    "evidence-boundary-action": wire_schema(
        "evidence-boundary-action",
        "ratahq-boundary-action/1",
        obj(
            ["boundary_action_id", "envelope", "target_handle", "action"],
            {
                "boundary_action_id": ref("namespacedIdentifier"),
                "envelope": ref("envelope"),
                "target_handle": ref("handle"),
                "action": {"enum": ["block", "mute", "allow", "deny"]},
            },
        ),
        "One boundary action (`record.kind` `boundary-action`). Its envelope visibility and portability must both be `personal`.",
    ),
    "evidence-safety-report": wire_schema(
        "evidence-safety-report",
        "ratahq-safety-report/1",
        obj(
            ["safety_report_id", "envelope", "subject_handle", "justification", "corroborations"],
            {
                "safety_report_id": ref("namespacedIdentifier"),
                "envelope": ref("envelope"),
                "subject_handle": ref("handle"),
                "justification": text("Nonblank; at most 1024 bytes once trimmed."),
                "corroborations": {
                    "type": "array",
                    "maxItems": 4,
                    "items": obj(["source_handle", "evidence_sha256"], {"source_handle": ref("handle"), "evidence_sha256": ref("digest")}),
                    "description": "Distinct sources, none equal to the reporting actor; signed in the order given.",
                },
            },
        ),
        "One safety report (`record.kind` `safety-report`). Its envelope visibility and portability must both be `restricted-safety`.",
    ),
    "evidence-portable-claim": wire_schema(
        "evidence-portable-claim",
        "ratahq-portable-claim/1",
        obj(
            ["portable_claim_id", "envelope", "subject_handle", "purpose", "meaning"],
            {
                "portable_claim_id": ref("namespacedIdentifier"),
                "envelope": ref("envelope"),
                "subject_handle": {**ref("handle"), "description": "Must differ from the envelope's actor_handle."},
                "purpose": ref("identifier"),
                "meaning": {"enum": ["direct-observation", "bounded-capability-assessment", "collaboration-willingness", "registered-claim-type"]},
                "registered_meaning_id": nullable(ref("identifier")),
            },
        ),
        "One portable claim (`record.kind` `portable-claim`). Its envelope portability must be `portable-passport-evidence`; `registered_meaning_id` is present exactly when `meaning` is `registered-claim-type`, and is signed as `null` when absent.",
    ),
    "evidence-lifecycle-transition": wire_schema(
        "evidence-lifecycle-transition",
        "ratahq-evidence-lifecycle-transition/1",
        obj(
            [
                "transition_id",
                "actor_handle",
                "idempotency_key",
                "key_epoch",
                "target",
                "kind",
                "predecessor_digest",
                "occurred_at",
                "expires_at",
            ],
            {
                "transition_id": ref("namespacedIdentifier"),
                "actor_handle": ref("handle"),
                "idempotency_key": ref("deliveryKey"),
                "key_epoch": {**ref("unsigned64"), "description": "The signing client's current key epoch: 1 at registration, raised by one at each key rotation. Any other value is `evidence-signature-refused`."},
                "target": {**ref("recordRef"), "description": "A record this application stored; its id is in the application's namespace."},
                "kind": {"enum": ["correction", "withdrawal", "dispute", "appeal", "revocation", "erasure", "re-entry"]},
                "predecessor_digest": {**ref("digest"), "description": "The target record's content digest."},
                "justification": nullable(text("Nonblank; at most 1024 bytes once trimmed.")),
                "successor": nullable(obj(["record", "content_digest"], {"record": ref("recordRef"), "content_digest": ref("digest")})),
                "occurred_at": ref("unsigned64"),
                "expires_at": ref("unsigned64"),
            },
        ),
        "One lifecycle transition. Correction requires a stored successor; every other kind forbids one. `justification` and `successor` may be omitted and are signed as `null` when absent.",
    ),
}

kinds = [
    ("event", "evidence-typed-interaction-event"),
    ("assessment", "evidence-assessment"),
    ("outcome", "evidence-outcome"),
    ("resolution", "evidence-resolution"),
    ("boundary-action", "evidence-boundary-action"),
    ("safety-report", "evidence-safety-report"),
    ("portable-claim", "evidence-portable-claim"),
]

record_request = {
    "$schema": DIALECT,
    "$id": URN + "evidence-record-request",
    "description": "POST /evidence/records: one signed evidence record of any of the seven kinds, signed by the submitting workload client's registered Ed25519 key.",
    "type": "object",
    "additionalProperties": False,
    "required": ["record", "signature_hex", "provenance", "authority", "protected_references", "retention"],
    "properties": {
        "record": {
            "oneOf": [
                obj(["kind", "wire"], {"kind": {"const": kind}, "wire": {"$ref": URN + schema}})
                for kind, schema in kinds
            ]
        },
        "signature_hex": ref("signatureHex"),
        "provenance": ref("provenance"),
        "authority": ref("authority"),
        "protected_references": {"type": "array", "maxItems": 8, "items": ref("protectedReference")},
        "retention": ref("retention"),
    },
}

transition_request = {
    "$schema": DIALECT,
    "$id": URN + "evidence-transition-request",
    "description": "POST /evidence/transitions: one signed lifecycle transition of a record this application stored.",
    "type": "object",
    "additionalProperties": False,
    "required": ["transition", "signature_hex", "provenance"],
    "properties": {
        "transition": {"$ref": URN + "evidence-lifecycle-transition"},
        "signature_hex": ref("signatureHex"),
        "provenance": ref("provenance"),
    },
}

record_response = {
    "$schema": DIALECT,
    "$id": URN + "evidence-record-response",
    "type": "object",
    "additionalProperties": False,
    "required": ["result"],
    "properties": {
        "result": obj(
            ["record", "content_digest", "outcome", "ingested_at_unix_seconds"],
            {
                "record": ref("recordRef"),
                "content_digest": ref("digest"),
                "outcome": ref("deliveryOutcome"),
                "ingested_at_unix_seconds": {**ref("unsigned64"), "description": "Ledger-stamped ingestion time of the stored record; a duplicate delivery answers the original stamp."},
            },
        )
    },
}

transition_response = {
    "$schema": DIALECT,
    "$id": URN + "evidence-transition-response",
    "type": "object",
    "additionalProperties": False,
    "required": ["result"],
    "properties": {
        "result": obj(
            ["transition_id", "record", "content_digest", "outcome", "lifecycle_status", "ingested_at_unix_seconds"],
            {
                "transition_id": ref("namespacedIdentifier"),
                "record": ref("recordRef"),
                "content_digest": ref("digest"),
                "outcome": ref("deliveryOutcome"),
                "lifecycle_status": ref("lifecycleStatus"),
                "ingested_at_unix_seconds": {**ref("unsigned64"), "description": "Ledger-stamped ingestion time of the stored transition; a duplicate delivery answers the original stamp."},
            },
        )
    },
}

documents = {
    "evidence-common": common,
    **wires,
    "evidence-record-request": record_request,
    "evidence-transition-request": transition_request,
    "evidence-record-response": record_response,
    "evidence-transition-response": transition_response,
}
for name, document in documents.items():
    (ROOT / f"{name}.schema.json").write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")
print(len(documents))
