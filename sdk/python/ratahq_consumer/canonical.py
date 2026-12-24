"""RataHQ canonical byte rules, platform handle derivation, and canonical evidence JSON signing.

Matches ``engine/ratahq-canonical/src/lib.rs`` and
``engine/ratahq-consumer-client/src/evidence.rs`` byte-for-byte.
"""

from __future__ import annotations

import hashlib
import re
import struct
from dataclasses import dataclass
from typing import Any, Iterable, Protocol, Sequence

SHA256_PREFIX = "sha256:"
SHA256_DIGEST_STRING_LEN = len(SHA256_PREFIX) + 64
PLATFORM_HANDLE_DOMAIN = "ratahq-platform-handle/1"

_MAX_U64 = (1 << 64) - 1
_LOWER_HEX_RE = re.compile(r"[0-9a-f]*")
_IDEMPOTENCY_KEY_RE = re.compile(r"[A-Za-z0-9_-]{22,128}")


class CanonicalError(ValueError):
    """Raised when canonical encoding or strict hex/digest decoding fails."""


class InvalidEvidenceError(ValueError):
    """Raised when an evidence submission violates the contract shape."""


class _Signer(Protocol):
    def sign(self, data: bytes | bytearray | memoryview | str) -> bytes: ...


def _to_bytes(field: str | bytes | bytearray | memoryview) -> bytes:
    if isinstance(field, str):
        return field.encode("utf-8")
    if isinstance(field, (bytes, bytearray, memoryview)):
        return bytes(field)
    raise CanonicalError("canonical field must be str or bytes-like")


def length_prefixed(fields: Iterable[str | bytes | bytearray | memoryview]) -> bytes:
    """Rule 1: each field as u64 big-endian byte length followed by its raw bytes."""
    parts: list[bytes] = []
    for field in fields:
        raw = _to_bytes(field)
        parts.append(struct.pack(">Q", len(raw)))
        parts.append(raw)
    return b"".join(parts)


def signing_message(
    domain: str,
    fields: Iterable[str | bytes | bytearray | memoryview] = (),
) -> bytes:
    """Rule 1 with domain separation: domain is the first length-prefixed field."""
    if not isinstance(domain, str):
        raise CanonicalError("domain must be a string")
    return length_prefixed([domain, *fields])


def encode_hex(data: bytes | bytearray | memoryview) -> str:
    """Rule 2: strict lowercase hex encoding."""
    return bytes(data).hex()


def decode_hex(text: str) -> bytes:
    """Rule 2: strict lowercase hex decoding (refuses uppercase, odd length, non-hex)."""
    if not isinstance(text, str):
        raise CanonicalError("hex text must be a string")
    if len(text) % 2 != 0:
        raise CanonicalError(f"hex text of length {len(text)} has the wrong length")
    if not _LOWER_HEX_RE.fullmatch(text):
        raise CanonicalError("hex text contains a non-lowercase-hex character")
    return bytes.fromhex(text)


def decode_hex_fixed(text: str, byte_length: int) -> bytes:
    """Rule 2: decode exactly ``byte_length`` bytes from ``2 * byte_length`` lowercase hex digits."""
    if not isinstance(text, str) or len(text) != byte_length * 2:
        raise CanonicalError("hex text has the wrong length")
    return decode_hex(text)


def sha256(data: str | bytes | bytearray | memoryview) -> bytes:
    """Raw 32-byte SHA-256 digest."""
    return hashlib.sha256(_to_bytes(data)).digest()


def sha256_hex(data: str | bytes | bytearray | memoryview) -> str:
    """64-digit lowercase hex SHA-256 without prefix."""
    return sha256(data).hex()


def sha256_digest(data: str | bytes | bytearray | memoryview) -> str:
    """Rule 3: ``sha256:<64 lowercase hex>``."""
    return f"{SHA256_PREFIX}{sha256_hex(data)}"


def parse_sha256_digest(text: str) -> bytes:
    """Rule 3: parse ``sha256:<64 lowercase hex>`` into 32 raw bytes."""
    if not isinstance(text, str) or not text.startswith(SHA256_PREFIX):
        raise CanonicalError(f"digest does not start with {SHA256_PREFIX}")
    return decode_hex_fixed(text[len(SHA256_PREFIX) :], 32)


def is_sha256_digest(text: str) -> bool:
    """Rule 3: check exact ``sha256:<64 lowercase hex>`` shape."""
    try:
        parse_sha256_digest(text)
        return True
    except CanonicalError:
        return False


def platform_handle(tenant_id: str, application_id: str) -> str:
    """Derive an application's 32-hex platform handle."""
    msg = signing_message(PLATFORM_HANDLE_DOMAIN, [tenant_id, application_id])
    return sha256(msg)[:16].hex()


# ---------------------------------------------------------------------------
# Canonical Evidence JSON serialization (matches engine/ratahq-consumer-client/src/evidence.rs)
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class _Shape:
    kind: str  # "scalar" | "object" | "list" | "set"
    members: tuple[_Member, ...] = ()


@dataclass(frozen=True)
class _Member:
    name: str
    shape: _Shape
    optional: bool = False


@dataclass(frozen=True)
class _Wire:
    kind: str
    schema_version: str
    content: tuple[_Member, ...]


def _scalar(name: str, *, optional: bool = False) -> _Member:
    return _Member(name=name, shape=_Shape("scalar"), optional=optional)


def _obj(name: str, members: tuple[_Member, ...], *, optional: bool = False) -> _Member:
    return _Member(name=name, shape=_Shape("object", members), optional=optional)


def _list(name: str, members: tuple[_Member, ...]) -> _Member:
    return _Member(name=name, shape=_Shape("list", members), optional=False)


def _set(name: str, members: tuple[_Member, ...]) -> _Member:
    return _Member(name=name, shape=_Shape("set", members), optional=False)


_CONTEXT_REF = (
    _scalar("context_id"),
    _scalar("vocabulary_pack_id"),
    _scalar("vocabulary_pack_version"),
)

_ENVELOPE = (
    _scalar("tenant_id"),
    _scalar("application_id"),
    _scalar("actor_handle"),
    _scalar("idempotency_key"),
    _scalar("key_epoch"),
    _set("contexts", _CONTEXT_REF),
    _scalar("visibility"),
    _scalar("portability"),
    _scalar("occurred_at"),
    _scalar("expires_at"),
)

_RECORD_REF = (_scalar("kind"), _scalar("id"))

_SUCCESSOR = (
    _obj("record", _RECORD_REF),
    _scalar("content_digest"),
)

_CORROBORATION = (_scalar("source_handle"), _scalar("evidence_sha256"))

_ENVELOPE_MEMBER = _obj("envelope", _ENVELOPE)

_RECORD_WIRES: dict[str, _Wire] = {
    "event": _Wire(
        kind="event",
        schema_version="ratahq-typed-interaction-event/1",
        content=(
            _scalar("event_id"),
            _ENVELOPE_MEMBER,
            _scalar("subject_handle"),
            _scalar("room_id"),
            _scalar("event_type"),
            _scalar("upstream_fact"),
        ),
    ),
    "assessment": _Wire(
        kind="assessment",
        schema_version="ratahq-assessment/1",
        content=(
            _scalar("assessment_id"),
            _ENVELOPE_MEMBER,
            _scalar("subject_handle"),
            _scalar("meaning"),
            _scalar("direction"),
            _scalar("upstream_fact"),
        ),
    ),
    "outcome": _Wire(
        kind="outcome",
        schema_version="ratahq-outcome/1",
        content=(
            _scalar("outcome_id"),
            _ENVELOPE_MEMBER,
            _scalar("subject_handle"),
            _scalar("outcome_type"),
            _scalar("upstream_fact"),
            _scalar("assessed_record", optional=True),
        ),
    ),
    "resolution": _Wire(
        kind="resolution",
        schema_version="ratahq-resolution/1",
        content=(
            _scalar("resolution_id"),
            _ENVELOPE_MEMBER,
            _scalar("assessment_id"),
            _scalar("outcome_id"),
            _scalar("bearing"),
            _scalar("finding_justification"),
        ),
    ),
    "boundary-action": _Wire(
        kind="boundary-action",
        schema_version="ratahq-boundary-action/1",
        content=(
            _scalar("boundary_action_id"),
            _ENVELOPE_MEMBER,
            _scalar("target_handle"),
            _scalar("action"),
        ),
    ),
    "safety-report": _Wire(
        kind="safety-report",
        schema_version="ratahq-safety-report/1",
        content=(
            _scalar("safety_report_id"),
            _ENVELOPE_MEMBER,
            _scalar("subject_handle"),
            _scalar("justification"),
            _list("corroborations", _CORROBORATION),
        ),
    ),
    "portable-claim": _Wire(
        kind="portable-claim",
        schema_version="ratahq-portable-claim/1",
        content=(
            _scalar("portable_claim_id"),
            _ENVELOPE_MEMBER,
            _scalar("subject_handle"),
            _scalar("purpose"),
            _scalar("meaning"),
            _scalar("registered_meaning_id", optional=True),
        ),
    ),
}

_TRANSITION_WIRE = _Wire(
    kind="transition",
    schema_version="ratahq-evidence-lifecycle-transition/1",
    content=(
        _scalar("transition_id"),
        _scalar("actor_handle"),
        _scalar("idempotency_key"),
        _scalar("key_epoch"),
        _obj("target", _RECORD_REF),
        _scalar("kind"),
        _scalar("predecessor_digest"),
        _scalar("justification", optional=True),
        _obj("successor", _SUCCESSOR, optional=True),
        _scalar("occurred_at"),
        _scalar("expires_at"),
    ),
)

_RECORD_DECLARATIONS = (
    "provenance",
    "authority",
    "protected_references",
    "retention",
)
_TRANSITION_DECLARATIONS = ("provenance",)


def _escape_canonical_string(text: str) -> str:
    out: list[str] = ['"']
    for ch in text:
        code = ord(ch)
        if ch == '"':
            out.append('\\"')
        elif ch == "\\":
            out.append("\\\\")
        elif code == 0x08:
            out.append("\\b")
        elif code == 0x0C:
            out.append("\\f")
        elif code == 0x0A:
            out.append("\\n")
        elif code == 0x0D:
            out.append("\\r")
        elif code == 0x09:
            out.append("\\t")
        elif code < 0x20:
            out.append(f"\\u{code:04x}")
        else:
            out.append(ch)
    out.append('"')
    return "".join(out)


def _sort_key(node: Any) -> Any:
    if node is None:
        return (0, 0)
    if isinstance(node, int) and not isinstance(node, bool):
        return (1, node)
    if isinstance(node, str):
        return (2, node.encode("utf-8"))
    if isinstance(node, list):
        return (3, tuple(_sort_key(item) for item in node))
    if isinstance(node, dict):
        return (4, tuple(_sort_key(v) for v in node.values()))
    raise InvalidEvidenceError("unsupported canonical node")


def _canonical_object(value: Any, members: Sequence[_Member], path: str) -> dict[str, Any]:
    if not isinstance(value, dict):
        raise InvalidEvidenceError(f"`{path}` must be an object")
    allowed = {m.name for m in members}
    for key in value:
        if key not in allowed:
            loc = f"{path}.{key}" if path else key
            raise InvalidEvidenceError(f"unknown member `{loc}`")
    out: dict[str, Any] = {}
    for member in members:
        loc = f"{path}.{member.name}" if path else member.name
        if member.name not in value or value[member.name] is None:
            if member.optional:
                out[member.name] = None
            elif member.name not in value:
                raise InvalidEvidenceError(f"missing member `{loc}`")
            else:
                raise InvalidEvidenceError(f"`{loc}` must not be null")
        else:
            out[member.name] = _canonical_value(value[member.name], member.shape, loc)
    return out


def _canonical_value(value: Any, shape: _Shape, path: str) -> Any:
    if shape.kind == "scalar":
        if isinstance(value, str):
            return value
        if isinstance(value, int) and not isinstance(value, bool):
            if 0 <= value <= _MAX_U64:
                return value
            raise InvalidEvidenceError(f"`{path}` must be an unsigned 64-bit integer")
        raise InvalidEvidenceError(f"`{path}` must be a string or an unsigned integer")
    if shape.kind == "object":
        return _canonical_object(value, shape.members, path)
    if shape.kind in ("list", "set"):
        if not isinstance(value, list):
            raise InvalidEvidenceError(f"`{path}` must be an array")
        items = [
            _canonical_object(item, shape.members, f"{path}[{idx}]")
            for idx, item in enumerate(value)
        ]
        if shape.kind == "set":
            items.sort(key=_sort_key)
            for idx in range(1, len(items)):
                if _sort_key(items[idx - 1]) == _sort_key(items[idx]):
                    raise InvalidEvidenceError(f"`{path}` holds a duplicate entry")
        return items
    raise InvalidEvidenceError(f"unsupported shape at `{path}`")


def _serialize_node(node: Any) -> str:
    if node is None:
        return "null"
    if isinstance(node, str):
        return _escape_canonical_string(node)
    if isinstance(node, int) and not isinstance(node, bool):
        return str(node)
    if isinstance(node, list):
        return "[" + ",".join(_serialize_node(item) for item in node) + "]"
    if isinstance(node, dict):
        return (
            "{"
            + ",".join(
                f"{_escape_canonical_string(k)}:{_serialize_node(v)}" for k, v in node.items()
            )
            + "}"
        )
    raise InvalidEvidenceError("unsupported canonical node")


def _get_record_wire(kind: str) -> _Wire:
    wire = _RECORD_WIRES.get(kind)
    if wire is None:
        raise InvalidEvidenceError("`kind` is not one of the seven evidence record kinds")
    return wire


def canonical_evidence_record_content(kind: str, content: dict[str, Any]) -> bytes:
    """Produce canonical UTF-8 JSON bytes for one evidence record's ``content``."""
    wire = _get_record_wire(kind)
    node = _canonical_object(content, wire.content, "content")
    return _serialize_node(node).encode("utf-8")


def canonical_evidence_transition_content(content: dict[str, Any]) -> bytes:
    """Produce canonical UTF-8 JSON bytes for one evidence lifecycle transition's ``content``."""
    node = _canonical_object(content, _TRANSITION_WIRE.content, "content")
    return _serialize_node(node).encode("utf-8")


def sign_evidence_content(credential: _Signer, content_bytes: bytes) -> str:
    """Sign canonical evidence content bytes with a Credential's Ed25519 key (128 lowercase hex)."""
    return encode_hex(credential.sign(content_bytes))


@dataclass(frozen=True)
class SignedEvidence:
    """One signed evidence request ready to submit, with its delivery ``idempotency_key``."""

    route: str  # "record" | "transition"
    idempotency_key: str
    body: dict[str, Any]


def _closed_object(value: Any, allowed: Sequence[str], path: str) -> dict[str, Any]:
    if not isinstance(value, dict):
        msg = f"`{path}` must be an object" if path else "the evidence request must be a JSON object"
        raise InvalidEvidenceError(msg)
    allowed_set = set(allowed)
    for key in value:
        if key not in allowed_set:
            loc = f"{path}.{key}" if path else key
            raise InvalidEvidenceError(f"unknown member `{loc}`")
    for name in allowed:
        if name not in value:
            loc = f"{path}.{name}" if path else name
            raise InvalidEvidenceError(f"missing member `{loc}`")
    return value


def _extract_delivery_key(route: str, canonical: dict[str, Any]) -> str:
    if route == "record":
        path = "content.envelope.idempotency_key"
        key = canonical["envelope"]["idempotency_key"]
    else:
        path = "content.idempotency_key"
        key = canonical["idempotency_key"]
    if not isinstance(key, str):
        raise InvalidEvidenceError(f"`{path}` must be a string")
    if not _IDEMPOTENCY_KEY_RE.fullmatch(key):
        raise InvalidEvidenceError(
            f"`{path}` must be 22 to 128 URL-safe characters (it is the Idempotency-Key)"
        )
    return key


def sign_evidence_record(credential: _Signer, unsigned: dict[str, Any]) -> SignedEvidence:
    """Sign an unsigned evidence record request."""
    obj = _closed_object(unsigned, ("kind", "content", *_RECORD_DECLARATIONS), "")
    kind = obj["kind"]
    if not isinstance(kind, str):
        raise InvalidEvidenceError("`kind` must be a string")
    wire = _get_record_wire(kind)
    canonical = _canonical_object(obj["content"], wire.content, "content")
    raw_bytes = _serialize_node(canonical).encode("utf-8")
    content_digest = sha256_digest(raw_bytes)
    idempotency_key = _extract_delivery_key("record", canonical)
    sig_bytes = credential.sign(raw_bytes)
    sig_hex = encode_hex(sig_bytes)
    sig_sha256 = sha256_digest(sig_bytes)

    body: dict[str, Any] = {
        "record": {
            "kind": kind,
            "wire": {
                "schema_version": wire.schema_version,
                "content": canonical,
                "signature_sha256": sig_sha256,
                "content_digest": content_digest,
            },
        },
        "signature_hex": sig_hex,
    }
    for name in _RECORD_DECLARATIONS:
        body[name] = obj[name]
    return SignedEvidence(route="record", idempotency_key=idempotency_key, body=body)


def sign_evidence_transition(credential: _Signer, unsigned: dict[str, Any]) -> SignedEvidence:
    """Sign an unsigned evidence lifecycle transition request."""
    obj = _closed_object(unsigned, ("content", *_TRANSITION_DECLARATIONS), "")
    canonical = _canonical_object(obj["content"], _TRANSITION_WIRE.content, "content")
    raw_bytes = _serialize_node(canonical).encode("utf-8")
    content_digest = sha256_digest(raw_bytes)
    idempotency_key = _extract_delivery_key("transition", canonical)
    sig_bytes = credential.sign(raw_bytes)
    sig_hex = encode_hex(sig_bytes)
    sig_sha256 = sha256_digest(sig_bytes)

    body: dict[str, Any] = {
        "transition": {
            "schema_version": _TRANSITION_WIRE.schema_version,
            "content": canonical,
            "signature_sha256": sig_sha256,
            "content_digest": content_digest,
        },
        "signature_hex": sig_hex,
    }
    for name in _TRANSITION_DECLARATIONS:
        body[name] = obj[name]
    return SignedEvidence(route="transition", idempotency_key=idempotency_key, body=body)
