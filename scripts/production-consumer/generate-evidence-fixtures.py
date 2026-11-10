"""Generate api/production-consumer-v1 evidence fixtures with canonical content bytes.

Usage: python3 scripts/production-consumer/generate-evidence-fixtures.py api/production-consumer-v1
(then regenerate SHA256SUMS as the contract README describes)

Canonical bytes = compact JSON of `content`, fields in Rust declaration order, sets sorted.
Strings are escaped exactly as the service's serializer escapes them (quote, backslash, the five
named controls, other controls as lowercase \\u00xx; slash and non-ASCII literal), which is what
`json.dumps(..., ensure_ascii=False)` writes.
Signatures use the illustrative test key seed [12]*32 (the in-process test consumer client).
"""
import copy
import hashlib
import json
import pathlib
import sys

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

ROOT = pathlib.Path(sys.argv[1])
KEY = Ed25519PrivateKey.from_private_bytes(bytes([12]) * 32)
APP = "application-example"
TENANT = "tenant-example"
ACTOR = "0123456789abcdef0123456789abcdef"
SUBJECT = "fedcba9876543210fedcba9876543210"
THIRD = "00112233445566778899aabbccddeeff"
FOURTH = "ffeeddccbbaa99887766554433221100"
NOW = 1798761600


def canonical(value):
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False).encode()


def sha(data):
    return "sha256:" + hashlib.sha256(data).hexdigest()


def ctx(context_id="moderation-context", pack="community-vocabulary", version=1):
    return {"context_id": context_id, "vocabulary_pack_id": pack, "vocabulary_pack_version": version}


def context_order(context):
    return (context["context_id"].encode(), context["vocabulary_pack_id"].encode(), context["vocabulary_pack_version"])


def envelope(actor, key, visibility="purpose-bound-recipient", portability="portable-passport-evidence", contexts=None):
    contexts = sorted(contexts or [ctx()], key=context_order)
    return {
        "tenant_id": TENANT,
        "application_id": APP,
        "actor_handle": actor,
        "idempotency_key": key,
        "key_epoch": 1,
        "contexts": contexts,
        "visibility": visibility,
        "portability": portability,
        "occurred_at": NOW - 600,
        "expires_at": NOW + 31536000,
    }


def wire(schema, content):
    content_bytes = canonical(content)
    signature = KEY.sign(content_bytes)
    return (
        {
            "schema_version": schema,
            "content": content,
            "signature_sha256": sha(signature),
            "content_digest": sha(content_bytes),
        },
        signature.hex(),
    )


def record_request(kind, schema, content, retention="retained-until-expiry"):
    signed, signature_hex = wire(schema, content)
    return {
        "record": {"kind": kind, "wire": signed},
        "signature_hex": signature_hex,
        "provenance": {"channel": "consumer-declaration", "observation_opportunity_id": "room-42-session-7"},
        "authority": {"purposes": ["moderation"], "conflicts": [], "independence_dependencies": []},
        "protected_references": [{"content_sha256": sha(b"platform-held message 42")}],
        "retention": retention,
    }


def write(category, name, value):
    path = ROOT / "fixtures" / category / f"{name}.json"
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


assessment = record_request(
    "assessment",
    "ratahq-assessment/1",
    {
        "assessment_id": f"{APP}:assessment-7f3a",
        "envelope": envelope(ACTOR, "Kq3yN0b2fGx7TzA1pLw9cE"),
        "subject_handle": SUBJECT,
        "meaning": "observation",
        "direction": "favorable",
        "upstream_fact": f"{APP}:exchange-42",
    },
)
write("positive", "evidence-record-request", assessment)

write("positive", "evidence-record-request-event", record_request(
    "event",
    "ratahq-typed-interaction-event/1",
    {
        "event_id": f"{APP}:event-9c1d",
        "envelope": envelope(ACTOR, "Ev7LmQ2pR9sT4uV6wX8yZ0"),
        "subject_handle": SUBJECT,
        "room_id": "room-42",
        "event_type": "helpful-answer",
        "upstream_fact": f"{APP}:exchange-42",
    },
))
write("positive", "evidence-record-request-outcome", record_request(
    "outcome",
    "ratahq-outcome/1",
    {
        "outcome_id": f"{APP}:outcome-2b44",
        "envelope": envelope(THIRD, "Oc4HjK6lM8nP0qR2sT4uV6"),
        "subject_handle": SUBJECT,
        "outcome_type": "exchange-completed",
        "upstream_fact": f"{APP}:exchange-42",
        "assessed_record": f"{APP}:assessment-7f3a",
    },
))
write("positive", "evidence-record-request-resolution", record_request(
    "resolution",
    "ratahq-resolution/1",
    {
        "resolution_id": f"{APP}:resolution-5e60",
        "envelope": envelope(FOURTH, "Rs1AbC3dE5fG7hI9jK1lM3"),
        "assessment_id": f"{APP}:assessment-7f3a",
        "outcome_id": f"{APP}:outcome-2b44",
        "bearing": "corroborates",
        "finding_justification": "the delivered exchange matches the assessed observation",
    },
))
write("positive", "evidence-record-request-boundary-action", record_request(
    "boundary-action",
    "ratahq-boundary-action/1",
    {
        "boundary_action_id": f"{APP}:boundary-0a91",
        "envelope": envelope(ACTOR, "Ba8NoP0qR2sT4uV6wX8yZ0", "personal", "personal"),
        "target_handle": SUBJECT,
        "action": "mute",
    },
))
write("positive", "evidence-record-request-safety-report", record_request(
    "safety-report",
    "ratahq-safety-report/1",
    {
        "safety_report_id": f"{APP}:safety-77c2",
        "envelope": envelope(ACTOR, "Sf2QrS4tU6vW8xY0zA2bC4", "restricted-safety", "restricted-safety"),
        "subject_handle": SUBJECT,
        "justification": "repeated unwanted contact after a block",
        "corroborations": [{"source_handle": THIRD, "evidence_sha256": sha(b"second report")}],
    },
    retention="erasure-obligated",
))
write("positive", "evidence-record-request-portable-claim", record_request(
    "portable-claim",
    "ratahq-portable-claim/1",
    {
        "portable_claim_id": f"{APP}:claim-3d18",
        "envelope": envelope(THIRD, "Pc5DeF7gH9iJ1kL3mN5oP7"),
        "subject_handle": SUBJECT,
        "purpose": "moderation",
        "meaning": "direct-observation",
        "registered_meaning_id": None,
    },
))
write("boundary", "evidence-record-request-four-contexts", record_request(
    "assessment",
    "ratahq-assessment/1",
    {
        "assessment_id": f"{APP}:assessment-4ctx",
        "envelope": envelope(
            ACTOR,
            "Bd6EfG8hI0jK2lM4nO6pQ8",
            contexts=[ctx("context-a"), ctx("context-b"), ctx("context-c"), ctx("context-d")],
        ),
        "subject_handle": SUBJECT,
        "meaning": "collaboration-willingness",
        "direction": "adverse",
        "upstream_fact": f"{APP}:exchange-43",
    },
))

# Free text with every escape the canonical bytes use, non-ASCII text, and several contexts
# whose order is decided by each key in turn (version 2 before 10: integers compare numerically).
TEXT = 'Said "stop" twice \\ left /room-42/\n\tthen wrote \r\b\f \u0001\u001f \u2014 Zoë, 安全, 🚫'
write("positive", "evidence-record-request-text-and-contexts", record_request(
    "safety-report",
    "ratahq-safety-report/1",
    {
        "safety_report_id": f"{APP}:safety-text",
        "envelope": envelope(
            ACTOR,
            "Tx4YzA6bC8dE0fG2hI4jK6",
            "restricted-safety",
            "restricted-safety",
            contexts=[
                ctx("context-b", "pack-a", 1),
                ctx("context-a", "pack-a", 10),
                ctx("context-a", "pack-b", 1),
                ctx("context-a", "pack-a", 2),
            ],
        ),
        "subject_handle": SUBJECT,
        "justification": TEXT,
        "corroborations": [{"source_handle": THIRD, "evidence_sha256": sha(TEXT.encode())}],
    },
    retention="erasure-obligated",
))

assessment_content = assessment["record"]["wire"]["content"]
assessment_digest = assessment["record"]["wire"]["content_digest"]


def transition_request(content):
    signed, signature_hex = wire("ratahq-evidence-lifecycle-transition/1", content)
    return {
        "transition": signed,
        "signature_hex": signature_hex,
        "provenance": {"channel": "consumer-declaration", "observation_opportunity_id": "member-settings-withdraw"},
    }


withdraw = transition_request({
    "transition_id": f"{APP}:withdraw-7f3a",
    "actor_handle": ACTOR,
    "idempotency_key": "Wd9XyZ1aB3cD5eF7gH9iJ1",
    "key_epoch": 1,
    "target": {"kind": "assessment", "id": f"{APP}:assessment-7f3a"},
    "kind": "withdrawal",
    "predecessor_digest": assessment_digest,
    "justification": None,
    "successor": None,
    "occurred_at": NOW - 60,
    "expires_at": NOW + 86400,
})
write("positive", "evidence-transition-request", withdraw)
write("positive", "evidence-transition-request-correction", transition_request({
    "transition_id": f"{APP}:correct-7f3a",
    "actor_handle": ACTOR,
    "idempotency_key": "Cr3KlM5nO7pQ9rS1tU3vW5",
    "key_epoch": 1,
    "target": {"kind": "assessment", "id": f"{APP}:assessment-7f3a"},
    "kind": "correction",
    "predecessor_digest": assessment_digest,
    "justification": "the observation named the wrong exchange",
    "successor": {"record": {"kind": "assessment", "id": f"{APP}:assessment-4ctx"}, "content_digest": sha(b"successor")},
    "occurred_at": NOW - 30,
    "expires_at": NOW + 86400,
}))

write("positive", "evidence-transition-request-text", transition_request({
    "transition_id": f"{APP}:dispute-text",
    "actor_handle": THIRD,
    "idempotency_key": "Dp7LmN9oP1qR3sT5uV7wX9",
    "key_epoch": 1,
    "target": {"kind": "assessment", "id": f"{APP}:assessment-7f3a"},
    "kind": "dispute",
    "predecessor_digest": assessment_digest,
    "justification": TEXT,
    "successor": None,
    "occurred_at": NOW - 20,
    "expires_at": NOW + 86400,
}))

write("positive", "evidence-record-response", {"result": {
    "record": {"kind": "assessment", "id": f"{APP}:assessment-7f3a"},
    "content_digest": assessment_digest,
    "outcome": "accepted",
    "ingested_at_unix_seconds": NOW,
}})
write("positive", "evidence-record-response-duplicate", {"result": {
    "record": {"kind": "assessment", "id": f"{APP}:assessment-7f3a"},
    "content_digest": assessment_digest,
    "outcome": "duplicate-delivery",
    "ingested_at_unix_seconds": NOW,
}})
write("positive", "evidence-transition-response", {"result": {
    "transition_id": f"{APP}:withdraw-7f3a",
    "record": {"kind": "assessment", "id": f"{APP}:assessment-7f3a"},
    "content_digest": withdraw["transition"]["content_digest"],
    "outcome": "accepted",
    "lifecycle_status": "withdrawn",
    "ingested_at_unix_seconds": NOW + 540,
}})

negative = copy.deepcopy(assessment)
negative["source_application_id"] = APP
write("negative", "evidence-record-request-unknown-field", negative)
negative = copy.deepcopy(assessment)
negative["provenance"]["source_application_id"] = APP
write("negative", "evidence-record-request-provenance-source-application", negative)
negative = copy.deepcopy(assessment)
negative["protected_references"][0]["custodian_application_id"] = APP
write("negative", "evidence-record-request-reference-custodian", negative)
negative = copy.deepcopy(assessment)
negative["record"]["kind"] = "reputation-score"
write("negative", "evidence-record-request-unknown-kind", negative)
write("negative", "evidence-record-request-five-contexts", record_request(
    "assessment",
    "ratahq-assessment/1",
    {
        "assessment_id": f"{APP}:assessment-5ctx",
        "envelope": envelope(
            ACTOR,
            "Fv5GhI7jK9lM1nO3pQ5rS7",
            contexts=[ctx(f"context-{n}") for n in "abcde"],
        ),
        "subject_handle": SUBJECT,
        "meaning": "observation",
        "direction": "favorable",
        "upstream_fact": f"{APP}:exchange-44",
    },
))
negative = copy.deepcopy(assessment)
negative["provenance"]["channel"] = "direct-observation"
write("negative", "evidence-record-request-direct-observation", negative)
negative = copy.deepcopy(assessment)
negative["signature_hex"] = negative["signature_hex"][:64]
write("negative", "evidence-record-request-short-signature", negative)
negative = copy.deepcopy(withdraw)
negative["transition"]["content"]["kind"] = "reinstate"
write("negative", "evidence-transition-request-reinstate-kind", negative)
negative = copy.deepcopy(withdraw)
negative["transition"]["content"]["target"]["application_id"] = APP
write("negative", "evidence-transition-request-target-extra-field", negative)
negative = copy.deepcopy(withdraw)
negative["idempotency_key"] = "Wd9XyZ1aB3cD5eF7gH9iJ1"
write("negative", "evidence-transition-request-body-idempotency-key", negative)
print("ok")
