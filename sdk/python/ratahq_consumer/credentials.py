"""Workload Ed25519 credentials with strict 0600 filesystem permission enforcement.

Matches ``engine/ratahq-consumer-client/src/credential.rs``.
"""

from __future__ import annotations

import base64
import json
import os
import re
import secrets
import stat
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import (
    Ed25519PrivateKey,
    Ed25519PublicKey,
)
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat

MAX_LOCAL_FILE_BYTES = 64 * 1024
MIN_IDEMPOTENCY_KEY_BYTES = 22
MAX_IDEMPOTENCY_KEY_BYTES = 128

_IDEMPOTENCY_KEY_RE = re.compile(r"[A-Za-z0-9_-]{22,128}")
_CONSUMER_IDENTIFIER_RE = re.compile(r"[A-Za-z0-9](?:[A-Za-z0-9._-]{0,126}[A-Za-z0-9])?")
_BASE64URL_NO_PAD_RE = re.compile(r"[A-Za-z0-9_-]+")


class CredentialError(ValueError):
    """Raised when a workload credential or identifier is invalid."""


class CredentialPermissionsError(CredentialError):
    """Raised when a credential file grants group or other permissions."""

    def __init__(self, mode: int) -> None:
        self.mode = mode
        super().__init__(
            f"credential file mode {mode:03o} grants group or other access; restrict it to 0600"
        )


class CredentialAlreadyExistsError(CredentialError):
    """Raised when attempting to overwrite an existing credential file."""


def validate_consumer_identifier(value: str) -> None:
    """Validate a RataHQ consumer/workload identifier (1..=128 ASCII)."""
    if (
        not isinstance(value, str)
        or not (1 <= len(value) <= 128)
        or not _CONSUMER_IDENTIFIER_RE.fullmatch(value)
    ):
        raise CredentialError("invalid consumer identifier")


def validate_idempotency_key(value: str) -> None:
    """Validate an Idempotency-Key (22..=128 URL-safe ASCII characters)."""
    if not isinstance(value, str) or not _IDEMPOTENCY_KEY_RE.fullmatch(value):
        raise CredentialError(
            "invalid idempotency key: expected 22 to 128 URL-safe ASCII characters"
        )


def generate_idempotency_key() -> str:
    """Generate a fresh 128-bit CSPRNG idempotency key (32 lowercase hex characters)."""
    return secrets.token_bytes(16).hex()


def to_base64url(data: bytes | bytearray | memoryview) -> str:
    """Encode raw bytes as unpadded base64url."""
    return base64.urlsafe_b64encode(bytes(data)).rstrip(b"=").decode("ascii")


def from_base64url(encoded: str) -> bytes:
    """Strictly decode unpadded canonical base64url into raw bytes."""
    if not isinstance(encoded, str) or not encoded or not _BASE64URL_NO_PAD_RE.fullmatch(encoded):
        raise CredentialError("invalid base64url encoding")
    pad_len = (-len(encoded)) % 4
    try:
        raw = base64.urlsafe_b64decode(encoded + ("=" * pad_len))
    except Exception as exc:
        raise CredentialError("invalid base64url encoding") from exc
    if to_base64url(raw) != encoded:
        raise CredentialError("non-canonical base64url encoding")
    return raw


def verify_ed25519(data: bytes, signature: bytes, public_key_bytes: bytes) -> bool:
    """Verify an Ed25519 signature over ``data`` using a 32-byte raw public key."""
    if len(public_key_bytes) != 32 or len(signature) != 64:
        return False
    try:
        pub = Ed25519PublicKey.from_public_bytes(public_key_bytes)
        pub.verify(signature, data)
        return True
    except (InvalidSignature, ValueError):
        return False


@dataclass(frozen=True)
class PublicCredential:
    """Public credential metadata safe for logs and registration requests."""

    client_id: str
    key_id: str
    verifying_key: str
    verifying_key_bytes: bytes


class Credential:
    """RataHQ workload Ed25519 credential.

    The private seed is redacted from ``repr()`` and ``str()``.
    """

    def __init__(self, client_id: str, key_id: str, seed: str | bytes | bytearray) -> None:
        validate_consumer_identifier(client_id)
        validate_consumer_identifier(key_id)
        if isinstance(seed, str):
            seed_bytes = from_base64url(seed)
        elif isinstance(seed, (bytes, bytearray)):
            seed_bytes = bytes(seed)
        else:
            raise CredentialError("invalid consumer credential seed")
        if len(seed_bytes) != 32:
            raise CredentialError("Ed25519 seed must be exactly 32 bytes")

        self.client_id = client_id
        self.key_id = key_id
        self._seed_bytes = seed_bytes
        self._private_key = Ed25519PrivateKey.from_private_bytes(seed_bytes)
        self._public_key = self._private_key.public_key()
        self._public_key_bytes = self._public_key.public_bytes(
            Encoding.Raw, PublicFormat.Raw
        )

    @classmethod
    def generate(cls, client_id: str, key_id: str) -> Credential:
        """Generate a new Ed25519 workload credential with a 32-byte CSPRNG seed."""
        validate_consumer_identifier(client_id)
        validate_consumer_identifier(key_id)
        return cls(client_id, key_id, secrets.token_bytes(32))

    @classmethod
    def from_dict(cls, data: Any) -> Credential:
        """Parse a strict credential dict (``client_id``, ``key_id``, ``seed`` only)."""
        if not isinstance(data, dict) or set(data.keys()) != {"client_id", "key_id", "seed"}:
            raise CredentialError(
                "invalid consumer credential: expected exact keys client_id, key_id, seed"
            )
        if not all(isinstance(data[k], str) for k in ("client_id", "key_id", "seed")):
            raise CredentialError("invalid consumer credential")
        return cls(data["client_id"], data["key_id"], data["seed"])

    @classmethod
    def load(cls, path: str | os.PathLike[str]) -> Credential:
        """Load a credential JSON file from disk, enforcing mode 0600 on Unix.

        Permissions are checked on the opened file descriptor to avoid TOCTOU.
        """
        fd = os.open(os.fspath(path), os.O_RDONLY)
        try:
            st = os.fstat(fd)
            if os.name == "posix":
                mode = stat.S_IMODE(st.st_mode)
                if mode & 0o077 != 0:
                    raise CredentialPermissionsError(mode)
            chunks: list[bytes] = []
            total = 0
            while True:
                chunk = os.read(fd, 4096)
                if not chunk:
                    break
                total += len(chunk)
                if total > MAX_LOCAL_FILE_BYTES:
                    raise CredentialError(
                        f"local file exceeded the client limit of {MAX_LOCAL_FILE_BYTES} bytes"
                    )
                chunks.append(chunk)
        finally:
            os.close(fd)

        try:
            parsed = json.loads(b"".join(chunks).decode("utf-8"))
        except Exception as exc:
            raise CredentialError("invalid consumer credential JSON") from exc
        return cls.from_dict(parsed)

    def save_new(self, path: str | os.PathLike[str]) -> None:
        """Write the credential JSON atomically to a new file with mode 0600.

        Refuses to overwrite an existing file.
        """
        target = Path(path)
        if target.exists():
            raise CredentialAlreadyExistsError(f"credential file already exists: {target}")
        payload = (
            json.dumps(
                {
                    "client_id": self.client_id,
                    "key_id": self.key_id,
                    "seed": to_base64url(self._seed_bytes),
                },
                indent=2,
            )
            + "\n"
        ).encode("utf-8")

        parent = target.parent if str(target.parent) else Path(".")
        tmp_path = parent / f".{target.name}.{generate_idempotency_key()}.tmp"
        flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL
        fd = os.open(os.fspath(tmp_path), flags, 0o600)
        try:
            view = memoryview(payload)
            written = 0
            while written < len(payload):
                written += os.write(fd, view[written:])
            os.fsync(fd)
        except Exception:
            os.close(fd)
            try:
                os.unlink(tmp_path)
            except OSError:
                pass
            raise
        os.close(fd)

        try:
            os.link(tmp_path, target)
        except FileExistsError as exc:
            try:
                os.unlink(tmp_path)
            except OSError:
                pass
            raise CredentialAlreadyExistsError(
                f"credential file already exists: {target}"
            ) from exc
        except Exception:
            try:
                os.unlink(tmp_path)
            except OSError:
                pass
            raise
        os.unlink(tmp_path)

    def public(self) -> PublicCredential:
        """Return public credential metadata safe for logs and registration."""
        return PublicCredential(
            client_id=self.client_id,
            key_id=self.key_id,
            verifying_key=to_base64url(self._public_key_bytes),
            verifying_key_bytes=self._public_key_bytes,
        )

    def sign(self, data: bytes | bytearray | memoryview | str) -> bytes:
        """Sign arbitrary bytes with this credential's Ed25519 private key."""
        raw = data.encode("utf-8") if isinstance(data, str) else bytes(data)
        return self._private_key.sign(raw)

    def verify(self, data: bytes | bytearray | memoryview | str, signature: bytes) -> bool:
        """Verify an Ed25519 signature made by this credential."""
        raw = data.encode("utf-8") if isinstance(data, str) else bytes(data)
        return verify_ed25519(raw, signature, self._public_key_bytes)

    def __repr__(self) -> str:
        return (
            f"Credential(client_id={self.client_id!r}, "
            f"key_id={self.key_id!r}, seed='[REDACTED]')"
        )
