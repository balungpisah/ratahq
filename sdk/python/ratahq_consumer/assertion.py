"""EdDSA ``private_key_jwt`` client assertion minting and verification.

Matches ``api/production-consumer-v1/GETTING-STARTED.md`` Step 1 and
``engine/ratahq-consumer-client/src/credential.rs``.
"""

from __future__ import annotations

import json
import time
from dataclasses import dataclass
from typing import Any

from .credentials import (
    Credential,
    CredentialError,
    from_base64url,
    generate_idempotency_key,
    to_base64url,
    validate_idempotency_key,
    verify_ed25519,
)

CLIENT_ASSERTION_TYPE = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer"
DEFAULT_ASSERTION_LIFETIME_SECONDS = 120
MAX_ASSERTION_LIFETIME_SECONDS = 300


@dataclass(frozen=True)
class VerifiedAssertion:
    """Decoded and cryptographically verified EdDSA client assertion."""

    header: dict[str, Any]
    claims: dict[str, Any]
    valid: bool


def mint_client_assertion(
    credential: Credential,
    audience: str,
    *,
    now: int | None = None,
    lifetime_seconds: int = DEFAULT_ASSERTION_LIFETIME_SECONDS,
    jti: str | None = None,
) -> str:
    """Mint a single-use EdDSA ``private_key_jwt`` assertion for ``POST /api/v1/token``."""
    if not isinstance(audience, str) or not audience:
        raise CredentialError("token audience must be a non-empty string")
    issued_at = int(time.time()) if now is None else now
    if not isinstance(issued_at, int) or isinstance(issued_at, bool) or issued_at < 0:
        raise CredentialError("now must be a non-negative integer unix timestamp")
    if (
        not isinstance(lifetime_seconds, int)
        or isinstance(lifetime_seconds, bool)
        or not (1 <= lifetime_seconds <= MAX_ASSERTION_LIFETIME_SECONDS)
    ):
        raise CredentialError(
            f"assertion lifetime must be between 1 and {MAX_ASSERTION_LIFETIME_SECONDS} seconds"
        )
    token_jti = generate_idempotency_key() if jti is None else jti
    validate_idempotency_key(token_jti)

    header = {
        "alg": "EdDSA",
        "kid": credential.key_id,
        "typ": "JWT",
    }
    claims = {
        "iss": credential.client_id,
        "sub": credential.client_id,
        "aud": audience,
        "iat": issued_at,
        "exp": issued_at + lifetime_seconds,
        "jti": token_jti,
    }
    encoded_header = to_base64url(
        json.dumps(header, separators=(",", ":")).encode("utf-8")
    )
    encoded_claims = to_base64url(
        json.dumps(claims, separators=(",", ":")).encode("utf-8")
    )
    signing_input = f"{encoded_header}.{encoded_claims}"
    signature = credential.sign(signing_input.encode("ascii"))
    return f"{signing_input}.{to_base64url(signature)}"


def verify_client_assertion(jwt_token: str, public_key_bytes: bytes) -> VerifiedAssertion:
    """Verify and decode an EdDSA client assertion using a 32-byte raw public key."""
    if not isinstance(jwt_token, str):
        raise CredentialError("assertion must be a string")
    parts = jwt_token.split(".")
    if len(parts) != 3 or any(not part for part in parts):
        raise CredentialError("assertion must have three non-empty dot-separated segments")
    h, c, s = parts
    header = json.loads(from_base64url(h).decode("utf-8"))
    claims = json.loads(from_base64url(c).decode("utf-8"))
    signature = from_base64url(s)
    valid = (
        len(signature) == 64
        and isinstance(header, dict)
        and header.get("alg") == "EdDSA"
        and header.get("typ") == "JWT"
        and verify_ed25519(f"{h}.{c}".encode("ascii"), signature, public_key_bytes)
    )
    return VerifiedAssertion(header=header, claims=claims, valid=valid)
