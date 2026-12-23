"""Unit and mock-HTTP round-trip tests for the Python RataHQ consumer SDK."""

from __future__ import annotations

import copy
import json
import os
import stat
import tempfile
import threading
import unittest
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

from ratahq_consumer import (
    CLIENT_ASSERTION_TYPE,
    CanonicalError,
    Credential,
    CredentialAlreadyExistsError,
    CredentialError,
    CredentialPermissionsError,
    InvalidEvidenceError,
    RatahqClient,
    RatahqProblemError,
    ValidationError,
    canonical_evidence_record_content,
    canonical_evidence_transition_content,
    decode_hex,
    decode_hex_fixed,
    encode_hex,
    from_base64url,
    generate_idempotency_key,
    is_sha256_digest,
    length_prefixed,
    mint_client_assertion,
    parse_sha256_digest,
    platform_handle,
    sha256_digest,
    sha256_hex,
    sign_evidence_record,
    sign_evidence_transition,
    signing_message,
    to_base64url,
    validate_consumer_identifier,
    validate_idempotency_key,
    validate_origin,
    verify_client_assertion,
    verify_ed25519,
)

FIXTURES_DIR = (
    Path(__file__).resolve().parents[3]
    / "api"
    / "production-consumer-v1"
    / "fixtures"
    / "positive"
)


def _fixture_credential() -> Credential:
    return Credential("application-example", "key-example", bytes([12] * 32))


class _MockServer:
    def __init__(self, handler_fn: Any) -> None:
        outer_handler = handler_fn

        class _Handler(BaseHTTPRequestHandler):
            def _dispatch(self) -> None:
                length = int(self.headers.get("Content-Length", "0"))
                raw = self.rfile.read(length) if length > 0 else b""
                body = json.loads(raw.decode("utf-8")) if raw else None
                status, resp_headers, resp_body = outer_handler(
                    self.command,
                    self.path,
                    {k.lower(): v for k, v in self.headers.items()},
                    body,
                )
                encoded = json.dumps(resp_body).encode("utf-8")
                self.send_response(status)
                for k, v in resp_headers.items():
                    self.send_header(k, v)
                self.send_header("Content-Length", str(len(encoded)))
                self.end_headers()
                self.wfile.write(encoded)

            def do_GET(self) -> None:  # noqa: N802
                self._dispatch()

            def do_POST(self) -> None:  # noqa: N802
                self._dispatch()

            def log_message(self, format: str, *args: Any) -> None:  # noqa: A002
                return

        self._httpd = ThreadingHTTPServer(("127.0.0.1", 0), _Handler)
        self.origin = f"http://127.0.0.1:{self._httpd.server_address[1]}"
        self._thread = threading.Thread(target=self._httpd.serve_forever, daemon=True)
        self._thread.start()

    def close(self) -> None:
        self._httpd.shutdown()
        self._httpd.server_close()
        self._thread.join(timeout=5)


class TestCredentialCustody(unittest.TestCase):
    def test_enforces_0600_and_atomic_save(self) -> None:
        with tempfile.TemporaryDirectory(prefix="ratahq-py-cred-") as tmp:
            cred = Credential.generate("client-mode", "key-mode")
            path = Path(tmp) / "consumer.json"
            cred.save_new(path)

            self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o600)
            with self.assertRaises(CredentialAlreadyExistsError):
                cred.save_new(path)

            for bad_mode in (0o640, 0o644, 0o604, 0o620, 0o660, 0o666):
                os.chmod(path, bad_mode)
                with self.assertRaises(CredentialPermissionsError) as ctx:
                    Credential.load(path)
                self.assertEqual(ctx.exception.mode, bad_mode)
                self.assertIn("0600", str(ctx.exception))

            for good_mode in (0o600, 0o400):
                os.chmod(path, good_mode)
                loaded = Credential.load(path)
                self.assertEqual(loaded.client_id, "client-mode")
                self.assertEqual(loaded.key_id, "key-mode")
                self.assertEqual(loaded.public().verifying_key, cred.public().verifying_key)

            os.chmod(path, 0o600)
            raw = json.loads(path.read_text(encoding="utf-8"))
            self.assertNotIn(raw["seed"], repr(cred))
            self.assertIn("[REDACTED]", repr(cred))

            raw["extra"] = True
            path.write_text(json.dumps(raw), encoding="utf-8")
            with self.assertRaises(CredentialError):
                Credential.load(path)


class TestClientAssertion(unittest.TestCase):
    def test_mint_and_verify_eddsa_jwt(self) -> None:
        cred = Credential.generate("client-one", "key-one")
        jwt_token = mint_client_assertion(
            cred, "https://rata.test/api/v1/token", now=1700000000
        )
        pub = cred.public()
        verified = verify_client_assertion(jwt_token, pub.verifying_key_bytes)

        self.assertTrue(verified.valid)
        self.assertEqual(verified.header, {"alg": "EdDSA", "kid": "key-one", "typ": "JWT"})
        self.assertEqual(len(verified.claims), 6)
        self.assertEqual(verified.claims["iss"], "client-one")
        self.assertEqual(verified.claims["sub"], "client-one")
        self.assertEqual(verified.claims["aud"], "https://rata.test/api/v1/token")
        self.assertEqual(verified.claims["iat"], 1700000000)
        self.assertEqual(verified.claims["exp"], 1700000120)
        self.assertRegex(verified.claims["jti"], r"^[0-9a-f]{32}$")

        # Tampered claims must fail verification
        h, _, s = jwt_token.split(".")
        tampered_claims = dict(verified.claims, sub="other")
        tampered = f"{h}.{to_base64url(json.dumps(tampered_claims).encode())}.{s}"
        self.assertFalse(verify_client_assertion(tampered, pub.verifying_key_bytes).valid)


class TestCanonicalAndFixtures(unittest.TestCase):
    def test_canonical_vectors_match_rust(self) -> None:
        msg = signing_message("dom", ["ab", ""])
        expected = (
            b"\x00\x00\x00\x00\x00\x00\x00\x03dom"
            b"\x00\x00\x00\x00\x00\x00\x00\x02ab"
            b"\x00\x00\x00\x00\x00\x00\x00\x00"
        )
        self.assertEqual(msg, expected)
        self.assertNotEqual(length_prefixed(["ab", "c"]), length_prefixed(["a", "bc"]))

        self.assertEqual(
            sha256_digest("abc"),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        )
        self.assertEqual(
            sha256_hex(""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        )
        self.assertTrue(is_sha256_digest(sha256_digest("abc")))
        self.assertFalse(
            is_sha256_digest(
                "SHA256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            )
        )
        self.assertEqual(len(parse_sha256_digest(sha256_digest("abc"))), 32)

        self.assertEqual(encode_hex(bytes([0x00, 0x0F, 0xA0, 0xFF])), "000fa0ff")
        self.assertEqual(decode_hex("000fa0ff"), bytes([0x00, 0x0F, 0xA0, 0xFF]))
        with self.assertRaises(CanonicalError):
            decode_hex("0A")
        with self.assertRaises(CanonicalError):
            decode_hex_fixed("00f", 2)

    def test_platform_handle_matches_fixture(self) -> None:
        fixture = json.loads(
            (FIXTURES_DIR / "platform-handle-response.json").read_text(encoding="utf-8")
        )
        self.assertEqual(
            platform_handle(
                fixture["result"]["tenant_id"], fixture["result"]["application_id"]
            ),
            fixture["result"]["platform_handle"],
        )

    def test_reproduces_every_positive_evidence_fixture_byte_for_byte(self) -> None:
        cred = _fixture_credential()
        pub = cred.public()
        files = sorted(
            p
            for p in FIXTURES_DIR.iterdir()
            if p.name.startswith("evidence-")
            and "-request" in p.name
            and p.name.endswith(".json")
        )
        self.assertGreaterEqual(len(files), 10)

        for path in files:
            fixture = json.loads(path.read_text(encoding="utf-8"))
            if "record" in fixture:
                content_copy = copy.deepcopy(fixture["record"]["wire"]["content"])
                content_copy["envelope"]["contexts"].reverse()
                unsigned = {
                    "kind": fixture["record"]["kind"],
                    "content": content_copy,
                    "provenance": fixture["provenance"],
                    "authority": fixture["authority"],
                    "protected_references": fixture["protected_references"],
                    "retention": fixture["retention"],
                }
                signed = sign_evidence_record(cred, unsigned)
                self.assertEqual(
                    signed.body["record"]["wire"]["content_digest"],
                    fixture["record"]["wire"]["content_digest"],
                    path.name,
                )
                self.assertEqual(
                    signed.body["signature_hex"], fixture["signature_hex"], path.name
                )
                self.assertEqual(
                    signed.body["record"]["wire"]["signature_sha256"],
                    fixture["record"]["wire"]["signature_sha256"],
                    path.name,
                )
                self.assertEqual(
                    signed.idempotency_key,
                    fixture["record"]["wire"]["content"]["envelope"]["idempotency_key"],
                    path.name,
                )
                raw_bytes = canonical_evidence_record_content(
                    fixture["record"]["kind"], content_copy
                )
                self.assertTrue(
                    verify_ed25519(
                        raw_bytes,
                        decode_hex(signed.body["signature_hex"]),
                        pub.verifying_key_bytes,
                    ),
                    path.name,
                )
            elif "transition" in fixture:
                unsigned = {
                    "content": fixture["transition"]["content"],
                    "provenance": fixture["provenance"],
                }
                signed = sign_evidence_transition(cred, unsigned)
                self.assertEqual(
                    signed.body["transition"]["content_digest"],
                    fixture["transition"]["content_digest"],
                    path.name,
                )
                self.assertEqual(
                    signed.body["signature_hex"], fixture["signature_hex"], path.name
                )
                self.assertEqual(
                    signed.body["transition"]["signature_sha256"],
                    fixture["transition"]["signature_sha256"],
                    path.name,
                )
                raw_bytes = canonical_evidence_transition_content(
                    fixture["transition"]["content"]
                )
                self.assertTrue(
                    verify_ed25519(
                        raw_bytes,
                        decode_hex(signed.body["signature_hex"]),
                        pub.verifying_key_bytes,
                    ),
                    path.name,
                )

    def test_refuses_duplicate_contexts(self) -> None:
        fixture = json.loads(
            (FIXTURES_DIR / "evidence-record-request-event.json").read_text(encoding="utf-8")
        )
        dup = copy.deepcopy(fixture["record"]["wire"]["content"])
        dup["envelope"]["contexts"].append(copy.deepcopy(dup["envelope"]["contexts"][0]))
        with self.assertRaises(InvalidEvidenceError):
            canonical_evidence_record_content("event", dup)


class TestRatahqClient(unittest.TestCase):
    def test_origin_validation_fail_closed(self) -> None:
        self.assertEqual(validate_origin("https://ratahq.example/"), "https://ratahq.example")
        self.assertEqual(validate_origin("http://127.0.0.1:8080"), "http://127.0.0.1:8080")
        for bad in (
            "http://ratahq.example",
            "https://u:p@ratahq.example",
            "https://ratahq.example/path",
        ):
            with self.assertRaises(ValidationError):
                validate_origin(bad)

    def test_all_api_v1_methods_and_contract_rules(self) -> None:
        cred = _fixture_credential()
        pub = cred.public()
        state: dict[str, Any] = {
            "now": 1700000000,
            "token_calls": 0,
            "force_one_401": False,
            "seen_jtis": set(),
            "requests": [],
        }

        def handler(method: str, path: str, headers: dict[str, str], body: Any) -> Any:
            if path == "/api/v1/token" and method == "POST":
                state["token_calls"] += 1
                self.assertEqual(body["client_id"], cred.client_id)
                self.assertEqual(body["client_assertion_type"], CLIENT_ASSERTION_TYPE)
                verified = verify_client_assertion(
                    body["client_assertion"], pub.verifying_key_bytes
                )
                self.assertTrue(verified.valid)
                jti = verified.claims["jti"]
                self.assertNotIn(jti, state["seen_jtis"])
                state["seen_jtis"].add(jti)
                return (
                    200,
                    {"Content-Type": "application/json"},
                    {
                        "access_token": f"rt1_{state['token_calls']:064d}",
                        "token_type": "Bearer",
                        "expires_at": state["now"] + 300,
                        "scope": ["trust-submit"],
                    },
                )

            if state["force_one_401"]:
                state["force_one_401"] = False
                state["requests"].append(
                    {"method": method, "path": path, "headers": headers, "body": body, "status": 401}
                )
                return (
                    401,
                    {"Content-Type": "application/problem+json"},
                    {"code": "invalid-token", "detail": "expired", "request_id": "req-401"},
                )

            self.assertRegex(headers.get("authorization", ""), r"^Bearer rt1_[0-9a-f]{64}$")
            state["requests"].append(
                {"method": method, "path": path, "headers": headers, "body": body, "status": 200}
            )
            return (200, {"Content-Type": "application/json"}, {"ok": True, "path": path})

        server = _MockServer(handler)
        try:
            client = RatahqClient(
                origin=server.origin,
                credential=cred,
                clock=lambda: state["now"],
            )
            handle = "0123456789abcdef0123456789abcdef"
            grant_id = "grant_0123456789abcdef0123456789"

            # 1. enrol_member
            client.enrol_member("member-042")
            last = state["requests"][-1]
            self.assertEqual(last["method"], "POST")
            self.assertEqual(last["path"], "/api/v1/memberships")
            self.assertEqual(last["body"], {"account_ref": "member-042"})
            self.assertRegex(last["headers"]["idempotency-key"], r"^[A-Za-z0-9_-]{22,128}$")

            # 2. get_membership
            client.get_membership(handle)
            last = state["requests"][-1]
            self.assertEqual(last["method"], "GET")
            self.assertEqual(last["path"], f"/api/v1/memberships/{handle}")
            self.assertNotIn("idempotency-key", last["headers"])

            # 3. issue_membership_invitation
            client.issue_membership_invitation(handle, {"created_at_unix_seconds": state["now"]})
            last = state["requests"][-1]
            self.assertEqual(last["path"], f"/api/v1/memberships/{handle}/invitations")
            self.assertIn("idempotency-key", last["headers"])

            # 4. submit_typed_claim
            client.submit_typed_claim(
                {"claim_id": "c1"},
                expected_participation_epoch=3,
                owner_presentation_grant_id=grant_id,
            )
            last = state["requests"][-1]
            self.assertEqual(last["path"], "/api/v1/contribution/typed-claims")
            self.assertIn("idempotency-key", last["headers"])
            self.assertEqual(last["headers"]["expected-participation-epoch"], "3")
            self.assertEqual(last["headers"]["owner-presentation-grant-id"], grant_id)

            # 5. submit_lifecycle_event
            client.submit_lifecycle_event(
                {"claim_id": "c1", "kind": "Withdrawal"},
                expected_participation_epoch=3,
            )
            last = state["requests"][-1]
            self.assertEqual(last["path"], "/api/v1/contribution/lifecycle-events")
            self.assertIn("idempotency-key", last["headers"])
            self.assertEqual(last["headers"]["expected-participation-epoch"], "3")
            self.assertNotIn("owner-presentation-grant-id", last["headers"])

            # 6. get_dispute_state (URI-shaped claim_id encoded as single segment)
            client.get_dispute_state("example://member/alex/event/3")
            last = state["requests"][-1]
            self.assertEqual(last["method"], "GET")
            self.assertEqual(
                last["path"],
                "/api/v1/contribution/claims/example%3A%2F%2Fmember%2Falex%2Fevent%2F3/dispute-state",
            )

            # 7. submit_evidence_record
            ev = json.loads(
                (FIXTURES_DIR / "evidence-record-request-event.json").read_text(encoding="utf-8")
            )
            client.submit_evidence_record(
                {
                    "kind": ev["record"]["kind"],
                    "content": ev["record"]["wire"]["content"],
                    "provenance": ev["provenance"],
                    "authority": ev["authority"],
                    "protected_references": ev["protected_references"],
                    "retention": ev["retention"],
                }
            )
            last = state["requests"][-1]
            self.assertEqual(last["path"], "/api/v1/evidence/records")
            self.assertEqual(
                last["headers"]["idempotency-key"],
                ev["record"]["wire"]["content"]["envelope"]["idempotency_key"],
            )
            self.assertEqual(last["body"]["signature_hex"], ev["signature_hex"])

            # 8. submit_evidence_transition
            tr = json.loads(
                (FIXTURES_DIR / "evidence-transition-request.json").read_text(encoding="utf-8")
            )
            client.submit_evidence_transition(
                {"content": tr["transition"]["content"], "provenance": tr["provenance"]}
            )
            last = state["requests"][-1]
            self.assertEqual(last["path"], "/api/v1/evidence/transitions")
            self.assertEqual(
                last["headers"]["idempotency-key"], tr["transition"]["content"]["idempotency_key"]
            )
            self.assertEqual(last["body"]["signature_hex"], tr["signature_hex"])

            # 9. get_platform_handle
            client.get_platform_handle()
            last = state["requests"][-1]
            self.assertEqual(last["method"], "GET")
            self.assertEqual(last["path"], "/api/v1/evidence/platform-handle")

            client.get_access()
            last = state["requests"][-1]
            self.assertEqual(last["method"], "GET")
            self.assertEqual(last["path"], "/api/v1/access")
            self.assertNotIn("idempotency-key", last["headers"])

            # 10. get_passport_projection
            client.get_passport_projection(
                subject=handle,
                owner_presentation_grant_id=grant_id,
                purpose="living_record",
                recipient="app-consumer",
                period_starts_at_unix_seconds=100,
                period_ends_at_unix_seconds=200,
                limit=50,
                sources=["app-a", "app-b"],
            )
            last = state["requests"][-1]
            self.assertEqual(last["method"], "GET")
            parsed = urllib.parse.urlsplit(last["path"])
            self.assertEqual(parsed.path, f"/api/v1/passport/subjects/{handle}/projection")
            qs = urllib.parse.parse_qs(parsed.query)
            self.assertEqual(qs["owner_presentation_grant_id"], [grant_id])
            self.assertEqual(qs["sources"], ["app-a,app-b"])
            self.assertEqual(qs["limit"], ["50"])

            # 11. get_trust_opinion (read-only POST -> MUST NOT carry Idempotency-Key)
            client.get_trust_opinion({"subject": handle, "context_id": "ctx-1", "view": "community"})
            last = state["requests"][-1]
            self.assertEqual(last["method"], "POST")
            self.assertEqual(last["path"], "/api/v1/passport/trust-opinion")
            self.assertNotIn("idempotency-key", last["headers"])

            # 12-16. Grants lifecycle
            client.register_grant({"subject": handle}, owner_presentation_grant_id=grant_id)
            last = state["requests"][-1]
            self.assertEqual(last["path"], "/api/v1/passport/grants")
            self.assertIn("idempotency-key", last["headers"])
            self.assertEqual(last["headers"]["owner-presentation-grant-id"], grant_id)

            client.inspect_grant(grant_id, handle)
            last = state["requests"][-1]
            self.assertEqual(last["method"], "GET")
            self.assertEqual(last["path"], f"/api/v1/passport/grants/{grant_id}?subject={handle}")

            client.withdraw_grant(
                {"subject": handle, "expected_consent_revision": 1},
                owner_presentation_grant_id=grant_id,
            )
            last = state["requests"][-1]
            self.assertEqual(last["path"], f"/api/v1/passport/grants/{grant_id}/withdraw")
            self.assertIn("idempotency-key", last["headers"])

            client.supersede_grant(
                {"subject": handle, "expected_consent_revision": 2},
                owner_presentation_grant_id=grant_id,
            )
            last = state["requests"][-1]
            self.assertEqual(last["path"], f"/api/v1/passport/grants/{grant_id}/supersede")
            self.assertIn("idempotency-key", last["headers"])

            client.narrow_grant(
                {"subject": handle, "expected_consent_revision": 3},
                owner_presentation_grant_id=grant_id,
            )
            last = state["requests"][-1]
            self.assertEqual(last["path"], f"/api/v1/passport/grants/{grant_id}/narrow")
            self.assertIn("idempotency-key", last["headers"])

            # 17-18. get_history & get_history_detail (read-only POSTs -> NO Idempotency-Key)
            client.get_history({"limit": 10})
            last = state["requests"][-1]
            self.assertEqual(last["method"], "POST")
            self.assertEqual(last["path"], "/api/v1/history")
            self.assertNotIn("idempotency-key", last["headers"])

            client.get_history_detail("evt-001")
            last = state["requests"][-1]
            self.assertEqual(last["method"], "POST")
            self.assertEqual(last["path"], "/api/v1/history/detail")
            self.assertEqual(last["body"], {"event_id": "evt-001"})
            self.assertNotIn("idempotency-key", last["headers"])

            # Cached token reused across all 18 calls
            self.assertEqual(state["token_calls"], 1)

            # Single 401 retry preserves exact Idempotency-Key
            state["force_one_401"] = True
            custom_key = generate_idempotency_key()
            client.enrol_member("member-retry", idempotency_key=custom_key)
            self.assertEqual(state["token_calls"], 2)
            self.assertEqual(state["requests"][-2]["status"], 401)
            self.assertEqual(state["requests"][-1]["status"], 200)
            self.assertEqual(state["requests"][-2]["headers"]["idempotency-key"], custom_key)
            self.assertEqual(state["requests"][-1]["headers"]["idempotency-key"], custom_key)

            # Early refresh within 30s of expires_at
            state["now"] += 275
            client.get_platform_handle()
            self.assertEqual(state["token_calls"], 3)
        finally:
            server.close()

    def test_problem_json_error_parsing(self) -> None:
        cred = _fixture_credential()

        def handler(method: str, path: str, headers: dict[str, str], body: Any) -> Any:
            if path == "/api/v1/token":
                return (
                    200,
                    {"Content-Type": "application/json"},
                    {
                        "access_token": "rt1_" + "a" * 64,
                        "token_type": "Bearer",
                        "expires_at": 9999999999,
                        "scope": ["trust-submit"],
                    },
                )
            return (
                503,
                {"Content-Type": "application/problem+json", "Retry-After": "12"},
                {
                    "code": "registration-capacity-exhausted",
                    "detail": "try later",
                    "request_id": "req-503",
                },
            )

        server = _MockServer(handler)
        try:
            client = RatahqClient(origin=server.origin, credential=cred)
            with self.assertRaises(RatahqProblemError) as ctx:
                client.enrol_member("member-cap")
            self.assertEqual(ctx.exception.status, 503)
            self.assertEqual(ctx.exception.code, "registration-capacity-exhausted")
            self.assertEqual(ctx.exception.retry_after, 12)
            self.assertEqual(ctx.exception.request_id, "req-503")
        finally:
            server.close()

    def test_a_trailing_newline_is_refused_everywhere(self) -> None:
        key = "k" * 22
        for call in (
            lambda: validate_consumer_identifier("application-example\n"),
            lambda: validate_idempotency_key(key + "\n"),
            lambda: from_base64url("AAAA\n"),
        ):
            with self.assertRaises(CredentialError):
                call()
        with self.assertRaises(CanonicalError):
            decode_hex("a\n")
        sent: list[str] = []

        def handler(method: str, path: str, headers: dict[str, str], body: Any) -> Any:
            sent.append(path)
            return (500, {}, {})

        server = _MockServer(handler)
        try:
            client = RatahqClient(origin=server.origin, credential=_fixture_credential())
            with self.assertRaises(ValidationError):
                client.get_membership("a" * 32 + "\n")
            self.assertEqual(sent, [])
        finally:
            server.close()


if __name__ == "__main__":
    unittest.main()
