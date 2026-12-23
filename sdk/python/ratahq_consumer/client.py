"""RataHQ Production Consumer API v1 HTTP client using stdlib ``urllib.request``.

Caches bearer tokens with early refresh (``expires_at - 30s``), retries once on
401 preserving ``Idempotency-Key`` on writes, never follows redirects, ignores
ambient proxies, and bounds response body reads.
"""

from __future__ import annotations

import ipaddress
import json
import re
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass
from typing import Any, Callable, Sequence

from .assertion import CLIENT_ASSERTION_TYPE, mint_client_assertion
from .canonical import sign_evidence_record, sign_evidence_transition
from .credentials import (
    Credential,
    CredentialError,
    generate_idempotency_key,
    validate_consumer_identifier,
    validate_idempotency_key,
)

TOKEN_REFRESH_SKEW_SECONDS = 30
MAX_RESPONSE_BYTES = 4 * 1024 * 1024
DEFAULT_TIMEOUT_SECONDS = 30.0
_MAX_PASSPORT_SOURCES = 8

_MEMBERSHIP_HANDLE_RE = re.compile(r"[0-9a-f]{32}")
_CONTROL_CHAR_RE = re.compile(r"[\x00-\x1f\x7f-\x9f]")
_WHITESPACE_OR_CONTROL_RE = re.compile(r"[\s\x00-\x1f\x7f]")


class RatahqError(Exception):
    """Base error for RataHQ client operations."""


class ValidationError(RatahqError, ValueError):
    """Raised when a client argument violates the wire contract before transport."""


class RatahqProblemError(RatahqError):
    """Structured ``application/problem+json`` error returned by RataHQ."""

    def __init__(
        self,
        *,
        status: int,
        code: str | None = None,
        detail: str | None = None,
        request_id: str | None = None,
        retry_after: int | None = None,
        problem: Any = None,
    ) -> None:
        self.status = status
        self.code = code
        self.detail = detail
        self.request_id = request_id
        self.retry_after = retry_after
        self.problem = problem
        code_part = f" code={code}" if code else ""
        detail_part = f" detail={detail}" if detail else ""
        super().__init__(f"RataHQ returned HTTP {status}{code_part}{detail_part}")


def _sanitize_text(value: Any) -> str | None:
    if not isinstance(value, str):
        return None
    return _CONTROL_CHAR_RE.sub("", value)[:512]


def _is_loopback_host(hostname: str | None) -> bool:
    if not hostname:
        return False
    if hostname == "localhost":
        return True
    try:
        return ipaddress.ip_address(hostname).is_loopback
    except ValueError:
        return False


def validate_origin(origin: str) -> str:
    """Validate a RataHQ origin: ``https://host[:port]``, or ``http://`` loopback."""
    if not isinstance(origin, str) or not origin or _WHITESPACE_OR_CONTROL_RE.search(origin):
        raise ValidationError("invalid RataHQ origin")
    parsed = urllib.parse.urlsplit(origin)
    if (
        parsed.username is not None
        or parsed.password is not None
        or parsed.query != ""
        or parsed.fragment != ""
        or parsed.path not in ("", "/")
        or not parsed.hostname
    ):
        raise ValidationError("invalid RataHQ origin")
    try:
        port = parsed.port
    except ValueError as exc:
        raise ValidationError("invalid RataHQ origin") from exc
    if port == 0:
        raise ValidationError("invalid RataHQ origin")
    if parsed.scheme != "https" and not (
        parsed.scheme == "http" and _is_loopback_host(parsed.hostname)
    ):
        raise ValidationError("invalid RataHQ origin: expected https or http loopback")

    host_str = parsed.hostname
    if ":" in host_str:
        host_str = f"[{host_str}]"
    default_port = 443 if parsed.scheme == "https" else 80
    netloc = f"{host_str}:{port}" if port is not None and port != default_port else host_str
    canonical = f"{parsed.scheme}://{netloc}"
    stripped = origin[:-1] if origin.endswith("/") else origin
    if stripped != canonical:
        raise ValidationError("invalid RataHQ origin")
    return canonical


def validate_token_audience_for(origin: str, audience: str) -> str:
    """Validate an explicit token audience URL against the configured origin."""
    if not isinstance(audience, str) or _WHITESPACE_OR_CONTROL_RE.search(audience):
        raise ValidationError("invalid token audience")
    parsed = urllib.parse.urlsplit(audience)
    origin_parsed = urllib.parse.urlsplit(origin)
    try:
        port = parsed.port
    except ValueError as exc:
        raise ValidationError("invalid token audience") from exc
    if (
        parsed.scheme != "https"
        or parsed.username is not None
        or parsed.password is not None
        or parsed.query != ""
        or parsed.fragment != ""
        or parsed.path != "/api/v1/token"
        or not parsed.hostname
        or port == 0
    ):
        raise ValidationError("invalid token audience")
    host_str = f"[{parsed.hostname}]" if ":" in parsed.hostname else parsed.hostname
    netloc = f"{host_str}:{port}" if port is not None and port != 443 else host_str
    if f"https://{netloc}/api/v1/token" != audience:
        raise ValidationError("invalid token audience")
    if origin_parsed.scheme == "https":
        if parsed.hostname != origin_parsed.hostname or (port or 443) != (origin_parsed.port or 443):
            raise ValidationError("token audience origin does not match client origin")
    return audience


def _validate_membership_handle(handle: str) -> None:
    if not isinstance(handle, str) or not _MEMBERSHIP_HANDLE_RE.fullmatch(handle):
        raise ValidationError(
            "invalid membership handle: expected 32 lowercase hexadecimal characters"
        )


def _validate_contribution_reference(value: str, max_bytes: int, label: str) -> None:
    if (
        not isinstance(value, str)
        or not value
        or len(value.encode("utf-8")) > max_bytes
        or _CONTROL_CHAR_RE.search(value)
        or value in (".", "..")
    ):
        raise ValidationError(f"invalid {label}")


def _validate_participation_epoch(epoch: int) -> None:
    if not isinstance(epoch, int) or isinstance(epoch, bool) or epoch <= 0:
        raise ValidationError("invalid expected participation epoch")


def _validate_projection_binding(value: str, label: str) -> None:
    if (
        not isinstance(value, str)
        or not value
        or len(value.encode("utf-8")) > 512
        or _CONTROL_CHAR_RE.search(value)
    ):
        raise ValidationError(f"invalid passport projection binding: {label}")


def _resolve_write_key(supplied: str | None) -> str:
    if supplied is None:
        return generate_idempotency_key()
    try:
        validate_idempotency_key(supplied)
    except CredentialError as exc:
        raise ValidationError(str(exc)) from exc
    return supplied


class _NoRedirectHandler(urllib.request.HTTPRedirectHandler):
    """Never follow HTTP redirects (prevents leaking assertions or bearer tokens)."""

    def redirect_request(self, req: Any, fp: Any, code: int, msg: str, headers: Any, newurl: str) -> Any:
        raise urllib.error.HTTPError(req.full_url, code, f"Refused redirect to {newurl}", headers, fp)


def _read_bounded(stream: Any, content_length_header: str | None, limit: int = MAX_RESPONSE_BYTES) -> bytes:
    if content_length_header is not None:
        try:
            declared = int(content_length_header.strip())
        except ValueError:
            declared = -1
        if declared > limit:
            raise RatahqError("RataHQ response exceeded the client limit")
    chunks: list[bytes] = []
    total = 0
    while True:
        chunk = stream.read(65536)
        if not chunk:
            break
        total += len(chunk)
        if total > limit:
            raise RatahqError("RataHQ response exceeded the client limit")
        chunks.append(chunk)
    return b"".join(chunks)


@dataclass
class _CachedToken:
    access_token: str
    expires_at: int
    generation: int


class RatahqClient:
    """First-party synchronous consumer client for RataHQ ``/api/v1``."""

    def __init__(
        self,
        *,
        origin: str,
        credential: Credential,
        token_audience: str | None = None,
        timeout_seconds: float = DEFAULT_TIMEOUT_SECONDS,
        clock: Callable[[], int] | None = None,
    ) -> None:
        self.origin = validate_origin(origin)
        if not isinstance(credential, Credential):
            raise ValidationError("RatahqClient requires a Credential")
        self._credential = credential
        self.token_audience = (
            validate_token_audience_for(self.origin, token_audience)
            if token_audience is not None
            else f"{self.origin}/api/v1/token"
        )
        self._timeout = float(timeout_seconds)
        self._clock = clock or (lambda: int(time.time()))
        self._opener = urllib.request.build_opener(
            urllib.request.ProxyHandler({}),
            _NoRedirectHandler(),
        )
        self._token_lock = threading.Lock()
        self._refresh_lock = threading.Lock()
        self._cached_token: _CachedToken | None = None
        self._last_generation = 0

    def _get_valid_cached_token(self, now: int) -> tuple[str, int] | None:
        with self._token_lock:
            cached = self._cached_token
            if cached is not None and now + TOKEN_REFRESH_SKEW_SECONDS < cached.expires_at:
                return (cached.access_token, cached.generation)
            return None

    def _invalidate_generation(self, generation: int) -> None:
        with self._token_lock:
            if self._cached_token is not None and self._cached_token.generation == generation:
                self._cached_token = None

    def _get_token(self) -> tuple[str, int]:
        now = self._clock()
        cached = self._get_valid_cached_token(now)
        if cached is not None:
            return cached
        with self._refresh_lock:
            now = self._clock()
            cached = self._get_valid_cached_token(now)
            if cached is not None:
                return cached
            return self._exchange_and_store(now)

    def _exchange_and_store(self, now: int) -> tuple[str, int]:
        assertion = mint_client_assertion(self._credential, self.token_audience, now=now)
        payload = {
            "client_id": self._credential.client_id,
            "client_assertion_type": CLIENT_ASSERTION_TYPE,
            "client_assertion": assertion,
        }
        token = self._raw_request(
            "POST",
            f"{self.origin}/api/v1/token",
            headers={"Content-Type": "application/json", "Accept": "application/json"},
            body=payload,
        )
        if (
            not isinstance(token, dict)
            or token.get("token_type") != "Bearer"
            or not isinstance(token.get("access_token"), str)
            or not (1 <= len(token["access_token"]) <= 256)
            or not isinstance(token.get("scope"), list)
            or not (1 <= len(token["scope"]) <= 32)
            or not isinstance(token.get("expires_at"), int)
            or isinstance(token.get("expires_at"), bool)
            or token["expires_at"] <= now
        ):
            raise RatahqError("RataHQ token response was invalid")

        with self._token_lock:
            self._last_generation += 1
            generation = self._last_generation
            self._cached_token = _CachedToken(
                access_token=token["access_token"],
                expires_at=token["expires_at"],
                generation=generation,
            )
        return (token["access_token"], generation)

    def _raw_request(
        self,
        method: str,
        url: str,
        *,
        headers: dict[str, str],
        body: Any | None = None,
    ) -> dict[str, Any]:
        data = (
            json.dumps(body, separators=(",", ":")).encode("utf-8")
            if body is not None
            else None
        )
        req = urllib.request.Request(url, data=data, headers=headers, method=method)
        try:
            with self._opener.open(req, timeout=self._timeout) as resp:
                raw = _read_bounded(resp, resp.headers.get("Content-Length"))
                try:
                    return json.loads(raw.decode("utf-8"))
                except Exception as exc:
                    raise RatahqError("RataHQ response was not valid JSON") from exc
        except urllib.error.HTTPError as err:
            retry_after_raw = err.headers.get("Retry-After") if err.headers else None
            retry_after: int | None = None
            if retry_after_raw is not None and retry_after_raw.strip().isdigit():
                retry_after = int(retry_after_raw.strip())
            try:
                raw = _read_bounded(
                    err,
                    err.headers.get("Content-Length") if err.headers else None,
                )
                problem = json.loads(raw.decode("utf-8"))
            except RatahqError:
                raise
            except Exception:
                problem = None
            raise RatahqProblemError(
                status=err.code,
                code=_sanitize_text(problem.get("code")) if isinstance(problem, dict) else None,
                detail=_sanitize_text(problem.get("detail")) if isinstance(problem, dict) else None,
                request_id=(
                    _sanitize_text(problem.get("request_id"))
                    if isinstance(problem, dict)
                    else None
                ),
                retry_after=retry_after,
                problem=problem,
            ) from err
        except RatahqError:
            raise
        except Exception as exc:
            raise RatahqError(f"HTTP transport failed: {exc}") from exc

    def _send_get(self, url: str, access_token: str) -> dict[str, Any]:
        return self._raw_request(
            "GET",
            url,
            headers={
                "Authorization": f"Bearer {access_token}",
                "Accept": "application/json",
            },
        )

    def _send_post(
        self,
        url: str,
        body: Any,
        *,
        access_token: str,
        idempotency_key: str | None = None,
        expected_epoch: int | None = None,
        owner_presentation_grant_id: str | None = None,
    ) -> dict[str, Any]:
        headers = {
            "Authorization": f"Bearer {access_token}",
            "Content-Type": "application/json",
            "Accept": "application/json",
        }
        if idempotency_key is not None:
            headers["Idempotency-Key"] = idempotency_key
        if expected_epoch is not None:
            headers["Expected-Participation-Epoch"] = str(expected_epoch)
        if owner_presentation_grant_id is not None:
            headers["Owner-Presentation-Grant-Id"] = owner_presentation_grant_id
        return self._raw_request("POST", url, headers=headers, body=body)

    def _get_with_retry(self, url: str) -> dict[str, Any]:
        access_token, generation = self._get_token()
        try:
            return self._send_get(url, access_token)
        except RatahqProblemError as err:
            if err.status == 401:
                self._invalidate_generation(generation)
                access_token, _ = self._get_token()
                return self._send_get(url, access_token)
            raise

    def _post_with_retry(
        self,
        url: str,
        body: Any,
        *,
        idempotency_key: str | None = None,
        expected_epoch: int | None = None,
        owner_presentation_grant_id: str | None = None,
    ) -> dict[str, Any]:
        access_token, generation = self._get_token()
        try:
            return self._send_post(
                url,
                body,
                access_token=access_token,
                idempotency_key=idempotency_key,
                expected_epoch=expected_epoch,
                owner_presentation_grant_id=owner_presentation_grant_id,
            )
        except RatahqProblemError as err:
            if err.status == 401:
                self._invalidate_generation(generation)
                access_token, _ = self._get_token()
                return self._send_post(
                    url,
                    body,
                    access_token=access_token,
                    idempotency_key=idempotency_key,
                    expected_epoch=expected_epoch,
                    owner_presentation_grant_id=owner_presentation_grant_id,
                )
            raise

    # -------------------------------------------------------------------------
    # Memberships
    # -------------------------------------------------------------------------

    def enrol_member(
        self,
        account_ref: str,
        *,
        idempotency_key: str | None = None,
    ) -> dict[str, Any]:
        """``POST /api/v1/memberships`` — enrol an application-local account reference."""
        try:
            validate_consumer_identifier(account_ref)
        except CredentialError as exc:
            raise ValidationError("invalid membership account reference") from exc
        key = _resolve_write_key(idempotency_key)
        return self._post_with_retry(
            f"{self.origin}/api/v1/memberships",
            {"account_ref": account_ref},
            idempotency_key=key,
        )

    def get_membership(self, handle: str) -> dict[str, Any]:
        """``GET /api/v1/memberships/{handle}`` — read membership state and lifecycle."""
        _validate_membership_handle(handle)
        return self._get_with_retry(
            f"{self.origin}/api/v1/memberships/{urllib.parse.quote(handle, safe='')}"
        )

    def issue_membership_invitation(
        self,
        handle: str,
        body: dict[str, Any],
        *,
        idempotency_key: str | None = None,
    ) -> dict[str, Any]:
        """``POST /api/v1/memberships/{handle}/invitations`` — issue a first-binding invitation."""
        _validate_membership_handle(handle)
        key = _resolve_write_key(idempotency_key)
        return self._post_with_retry(
            f"{self.origin}/api/v1/memberships/{urllib.parse.quote(handle, safe='')}/invitations",
            body,
            idempotency_key=key,
        )

    # -------------------------------------------------------------------------
    # Contribution claims & lifecycle
    # -------------------------------------------------------------------------

    def submit_typed_claim(
        self,
        body: dict[str, Any],
        *,
        expected_participation_epoch: int,
        owner_presentation_grant_id: str,
        idempotency_key: str | None = None,
    ) -> dict[str, Any]:
        """``POST /api/v1/contribution/typed-claims``"""
        _validate_participation_epoch(expected_participation_epoch)
        try:
            validate_idempotency_key(owner_presentation_grant_id)
        except CredentialError as exc:
            raise ValidationError("invalid owner presentation grant id") from exc
        key = _resolve_write_key(idempotency_key)
        return self._post_with_retry(
            f"{self.origin}/api/v1/contribution/typed-claims",
            body,
            idempotency_key=key,
            expected_epoch=expected_participation_epoch,
            owner_presentation_grant_id=owner_presentation_grant_id,
        )

    def submit_lifecycle_event(
        self,
        body: dict[str, Any],
        *,
        expected_participation_epoch: int,
        idempotency_key: str | None = None,
    ) -> dict[str, Any]:
        """``POST /api/v1/contribution/lifecycle-events``"""
        _validate_participation_epoch(expected_participation_epoch)
        key = _resolve_write_key(idempotency_key)
        return self._post_with_retry(
            f"{self.origin}/api/v1/contribution/lifecycle-events",
            body,
            idempotency_key=key,
            expected_epoch=expected_participation_epoch,
        )

    def get_dispute_state(self, claim_id: str) -> dict[str, Any]:
        """``GET /api/v1/contribution/claims/{claim_id}/dispute-state``"""
        _validate_contribution_reference(claim_id, 128, "claim identifier")
        encoded = urllib.parse.quote(claim_id, safe="")
        return self._get_with_retry(
            f"{self.origin}/api/v1/contribution/claims/{encoded}/dispute-state"
        )

    # -------------------------------------------------------------------------
    # Evidence intake & platform handle
    # -------------------------------------------------------------------------

    def submit_evidence_record(self, unsigned: dict[str, Any]) -> dict[str, Any]:
        """Sign and submit an evidence record to ``POST /api/v1/evidence/records``."""
        signed = sign_evidence_record(self._credential, unsigned)
        return self._post_with_retry(
            f"{self.origin}/api/v1/evidence/records",
            signed.body,
            idempotency_key=signed.idempotency_key,
        )

    def submit_evidence_transition(self, unsigned: dict[str, Any]) -> dict[str, Any]:
        """Sign and submit an evidence transition to ``POST /api/v1/evidence/transitions``."""
        signed = sign_evidence_transition(self._credential, unsigned)
        return self._post_with_retry(
            f"{self.origin}/api/v1/evidence/transitions",
            signed.body,
            idempotency_key=signed.idempotency_key,
        )

    def get_access(self) -> dict[str, Any]:
        """``GET /api/v1/access``: when this application's access ends, and whether it is in its
        last 60 days (``renewal_due``). Only the operator can renew it."""
        return self._get_with_retry(f"{self.origin}/api/v1/access")

    def get_platform_handle(self) -> dict[str, Any]:
        """``GET /api/v1/evidence/platform-handle``"""
        return self._get_with_retry(f"{self.origin}/api/v1/evidence/platform-handle")

    # -------------------------------------------------------------------------
    # Passport projection, trust opinion & owner presentation grants
    # -------------------------------------------------------------------------

    def get_passport_projection(
        self,
        *,
        subject: str,
        owner_presentation_grant_id: str,
        purpose: str,
        recipient: str,
        period_starts_at_unix_seconds: int,
        period_ends_at_unix_seconds: int,
        after_claim_id: str | None = None,
        limit: int | None = None,
        sources: Sequence[str] = (),
    ) -> dict[str, Any]:
        """``GET /api/v1/passport/subjects/{subject}/projection``"""
        _validate_contribution_reference(subject, 512, "subject identifier")
        _validate_projection_binding(owner_presentation_grant_id, "owner_presentation_grant_id")
        _validate_projection_binding(purpose, "purpose")
        _validate_projection_binding(recipient, "recipient")
        if (
            not isinstance(period_starts_at_unix_seconds, int)
            or isinstance(period_starts_at_unix_seconds, bool)
            or not isinstance(period_ends_at_unix_seconds, int)
            or isinstance(period_ends_at_unix_seconds, bool)
            or period_starts_at_unix_seconds < 0
            or period_ends_at_unix_seconds < 0
            or period_starts_at_unix_seconds > period_ends_at_unix_seconds
        ):
            raise ValidationError("invalid passport projection period")

        params: list[tuple[str, str]] = [
            ("owner_presentation_grant_id", owner_presentation_grant_id),
            ("purpose", purpose),
            ("recipient", recipient),
            ("period_starts_at_unix_seconds", str(period_starts_at_unix_seconds)),
            ("period_ends_at_unix_seconds", str(period_ends_at_unix_seconds)),
        ]
        if after_claim_id is not None:
            _validate_contribution_reference(after_claim_id, 768, "after_claim_id")
            params.append(("after_claim_id", after_claim_id))
        if sources:
            if len(sources) > _MAX_PASSPORT_SOURCES:
                raise ValidationError(
                    "invalid passport source applications: expected up to 8 canonical application ids"
                )
            for src in sources:
                try:
                    validate_consumer_identifier(src)
                except CredentialError as exc:
                    raise ValidationError(
                        "invalid passport source applications: expected canonical application ids"
                    ) from exc
            params.append(("sources", ",".join(sources)))
        if limit is not None:
            if not isinstance(limit, int) or isinstance(limit, bool) or not (1 <= limit <= 200):
                raise ValidationError("invalid passport page limit: expected 1..=200")
            params.append(("limit", str(limit)))

        encoded_subject = urllib.parse.quote(subject, safe="")
        query_string = urllib.parse.urlencode(params)
        return self._get_with_retry(
            f"{self.origin}/api/v1/passport/subjects/{encoded_subject}/projection?{query_string}"
        )

    def get_trust_opinion(self, body: dict[str, Any]) -> dict[str, Any]:
        """``POST /api/v1/passport/trust-opinion`` — read-only POST (never sends ``Idempotency-Key``)."""
        return self._post_with_retry(
            f"{self.origin}/api/v1/passport/trust-opinion",
            body,
        )

    def register_grant(
        self,
        body: dict[str, Any],
        *,
        owner_presentation_grant_id: str,
        idempotency_key: str | None = None,
    ) -> dict[str, Any]:
        """``POST /api/v1/passport/grants``"""
        try:
            validate_idempotency_key(owner_presentation_grant_id)
        except CredentialError as exc:
            raise ValidationError("invalid owner presentation grant id") from exc
        key = _resolve_write_key(idempotency_key)
        return self._post_with_retry(
            f"{self.origin}/api/v1/passport/grants",
            body,
            idempotency_key=key,
            owner_presentation_grant_id=owner_presentation_grant_id,
        )

    def inspect_grant(self, owner_presentation_grant_id: str, subject: str) -> dict[str, Any]:
        """``GET /api/v1/passport/grants/{id}?subject={subject}``"""
        try:
            validate_idempotency_key(owner_presentation_grant_id)
        except CredentialError as exc:
            raise ValidationError("invalid owner presentation grant id") from exc
        _validate_contribution_reference(subject, 512, "subject identifier")
        encoded_id = urllib.parse.quote(owner_presentation_grant_id, safe="")
        query = urllib.parse.urlencode({"subject": subject})
        return self._get_with_retry(
            f"{self.origin}/api/v1/passport/grants/{encoded_id}?{query}"
        )

    def _grant_lifecycle(
        self,
        action: str,
        body: dict[str, Any],
        *,
        owner_presentation_grant_id: str,
        idempotency_key: str | None = None,
    ) -> dict[str, Any]:
        try:
            validate_idempotency_key(owner_presentation_grant_id)
        except CredentialError as exc:
            raise ValidationError("invalid owner presentation grant id") from exc
        key = _resolve_write_key(idempotency_key)
        encoded_id = urllib.parse.quote(owner_presentation_grant_id, safe="")
        return self._post_with_retry(
            f"{self.origin}/api/v1/passport/grants/{encoded_id}/{action}",
            body,
            idempotency_key=key,
            owner_presentation_grant_id=owner_presentation_grant_id,
        )

    def withdraw_grant(
        self,
        body: dict[str, Any],
        *,
        owner_presentation_grant_id: str,
        idempotency_key: str | None = None,
    ) -> dict[str, Any]:
        """``POST /api/v1/passport/grants/{id}/withdraw``"""
        return self._grant_lifecycle(
            "withdraw",
            body,
            owner_presentation_grant_id=owner_presentation_grant_id,
            idempotency_key=idempotency_key,
        )

    def supersede_grant(
        self,
        body: dict[str, Any],
        *,
        owner_presentation_grant_id: str,
        idempotency_key: str | None = None,
    ) -> dict[str, Any]:
        """``POST /api/v1/passport/grants/{id}/supersede``"""
        return self._grant_lifecycle(
            "supersede",
            body,
            owner_presentation_grant_id=owner_presentation_grant_id,
            idempotency_key=idempotency_key,
        )

    def narrow_grant(
        self,
        body: dict[str, Any],
        *,
        owner_presentation_grant_id: str,
        idempotency_key: str | None = None,
    ) -> dict[str, Any]:
        """``POST /api/v1/passport/grants/{id}/narrow``"""
        return self._grant_lifecycle(
            "narrow",
            body,
            owner_presentation_grant_id=owner_presentation_grant_id,
            idempotency_key=idempotency_key,
        )

    # -------------------------------------------------------------------------
    # Business history (read-only POSTs — NEVER send Idempotency-Key)
    # -------------------------------------------------------------------------

    def get_history(self, filter_body: dict[str, Any] | None = None) -> dict[str, Any]:
        """``POST /api/v1/history`` — read-only POST (never sends ``Idempotency-Key``)."""
        payload = {} if filter_body is None else filter_body
        if not isinstance(payload, dict):
            raise ValidationError("invalid business history query")
        return self._post_with_retry(f"{self.origin}/api/v1/history", payload)

    def get_history_detail(self, event_id: str) -> dict[str, Any]:
        """``POST /api/v1/history/detail`` — read-only POST (never sends ``Idempotency-Key``)."""
        _validate_contribution_reference(event_id, 256, "history event id")
        return self._post_with_retry(
            f"{self.origin}/api/v1/history/detail",
            {"event_id": event_id},
        )
