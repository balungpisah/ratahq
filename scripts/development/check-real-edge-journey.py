#!/usr/bin/env python3
"""Authenticated T02 journey against a live Caddy → API → shell chain.

This is not the mock-upstream contract in check-edge-route-contract.py.
It talks to real ratahq-api and ratahq-shell processes through the committed
development Caddyfile: token exchange, typed-claim and lifecycle submit,
grant-bound projection, dispute query, the same operations through the shell
edge, encoded opaque identifiers on both edges, and handler typed refusals
(not proxy 404) for unauthorized calls.

Management onboarding uses the API container loopback (management is not on
the public edge). Public operations use pinned-TLS HTTPS to Caddy.
"""

from __future__ import annotations

import argparse
import base64
import json
import secrets
import socket
import ssl
import subprocess
import sys
import time
from http.client import HTTPSConnection
from typing import Any
from urllib.parse import quote

ASSERTION_TYPE = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer"
OPAQUE_SUBJECT = "example://member/alex"
OPAQUE_CLAIM = "example://member/alex/event/3"
OPAQUE_CLAIM_SHELL = "example://member/alex/event/4"
UNBOUND_GRANT = "owner-grant-unbound-00001"


def fail(message: str) -> None:
    raise SystemExit(f"REAL_EDGE_JOURNEY_REFUSED: {message}")


def note(message: str) -> None:
    print(f"real-edge-journey: {message}", file=sys.stderr, flush=True)


def b64url(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def encode_id(value: str) -> str:
    """Wire form used by ratahq-consumer-client: colon kept, slashes as %2F."""
    return quote(value, safe=":")


def load_json(path: str) -> dict[str, Any]:
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def sign_ed25519(seed: bytes, message: bytes) -> bytes:
    try:
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
    except ImportError:
        fail("the cryptography package is required to sign the client assertion")
    return Ed25519PrivateKey.from_private_bytes(seed).sign(message)


def seed_bytes(credential: dict[str, Any]) -> bytes:
    raw = credential.get("seed")
    if not isinstance(raw, str) or not raw:
        fail("credential is missing seed")
    padded = raw + "=" * ((4 - len(raw) % 4) % 4)
    seed = base64.urlsafe_b64decode(padded)
    if len(seed) != 32:
        fail("credential seed is not 32 bytes")
    return seed


def client_assertion(credential: dict[str, Any], audience: str) -> str:
    now = int(time.time())
    header = b64url(
        json.dumps(
            {"alg": "EdDSA", "kid": credential["key_id"], "typ": "JWT"},
            separators=(",", ":"),
        ).encode()
    )
    claims = b64url(
        json.dumps(
            {
                "iss": credential["client_id"],
                "sub": credential["client_id"],
                "aud": audience,
                "iat": now,
                "exp": now + 120,
                "jti": secrets.token_hex(16),
            },
            separators=(",", ":"),
        ).encode()
    )
    signing_input = f"{header}.{claims}".encode()
    return f"{header}.{claims}.{b64url(sign_ed25519(seed_bytes(credential), signing_input))}"


class PinnedEdge:
    """HTTPS to Caddy under the stack's private names, pinned to Caddy's local CA."""

    def __init__(self, hosts: tuple[str, ...], port: int, ca_path: str):
        self.hosts = set(hosts)
        self.port = port
        self.context = ssl.create_default_context(cafile=ca_path)
        real_getaddrinfo = socket.getaddrinfo

        def resolve(host, *args, **kwargs):
            if host in self.hosts:
                host = "127.0.0.1"
            return real_getaddrinfo(host, *args, **kwargs)

        socket.getaddrinfo = resolve

    def connection(self, host: str) -> HTTPSConnection:
        return HTTPSConnection(host, self.port, context=self.context, timeout=40)


def http_json(
    conn: HTTPSConnection,
    method: str,
    path: str,
    body: dict[str, Any] | None = None,
    headers: dict[str, str] | None = None,
) -> tuple[int, dict[str, str], Any]:
    payload = None if body is None else json.dumps(body).encode()
    sent = {"Accept": "application/json"}
    if payload is not None:
        sent["Content-Type"] = "application/json"
    sent.update(headers or {})
    conn.request(method, path, body=payload, headers=sent)
    response = conn.getresponse()
    data = response.read()
    header_map = {key.lower(): value for key, value in response.getheaders()}
    parsed: Any = None
    if data:
        try:
            parsed = json.loads(data)
        except json.JSONDecodeError:
            parsed = data.decode("utf-8", "replace")
    return response.status, header_map, parsed


def problem_code(body: Any) -> str | None:
    if isinstance(body, dict) and isinstance(body.get("code"), str):
        return body["code"]
    return None


def is_problem_json(headers: dict[str, str]) -> bool:
    return "application/problem+json" in headers.get("content-type", "").lower()


def expect_status(label: str, actual: int, expected: int, body: Any) -> None:
    if actual != expected:
        fail(f"{label} returned {actual}, expected {expected}: {body!r}")


def expect_problem(label: str, headers: dict[str, str], body: Any, code: str) -> None:
    if not is_problem_json(headers):
        fail(f"{label} is not application/problem+json: {headers.get('content-type')!r} {body!r}")
    if problem_code(body) != code:
        fail(f"{label} has code {problem_code(body)!r}, expected {code}: {body!r}")


def expect_not_proxy_404(label: str, status: int, headers: dict[str, str], body: Any) -> None:
    if status == 404 and not is_problem_json(headers):
        fail(f"{label} was an edge-owned 404, not a handler typed refusal: {body!r}")


def iso_now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def typed_claim(bootstrap: dict[str, Any], receipt: str, subject: str) -> dict[str, Any]:
    iso = iso_now()
    return {
        "signal_type": "community:appreciation/v1",
        "category": "reaction",
        "intended_use": "living_record",
        "authority": "human",
        "subject": subject,
        "actor": bootstrap["demo_subject"],
        "recorded_at": iso,
        "receipt": receipt,
        "context_ref": bootstrap["demo_context_ref"],
        "contest_path": f"demo://subjects/{subject}/cases/{receipt}",
        "sensitivity": "member-visible",
        "period": {"from": iso, "to": iso},
        "claim": "t02 real-edge encoded identifier journey",
        "value": {"sentiment": "positive", "response": "appreciation"},
        "incentive_context": {"mechanisms": ["relatedness"], "description": "t02"},
        "evidence": ["demo://community/decision-notes/42"],
        "entitlement": "member",
        "vantage": "direct",
        "known_gaps": "synthetic t02 journey",
        "claimed_at": iso,
    }


def claim_headers(bootstrap: dict[str, Any], key: str, token: str) -> dict[str, str]:
    return {
        "Authorization": f"Bearer {token}",
        "Idempotency-Key": key,
        "Expected-Participation-Epoch": str(bootstrap["expected_participation_epoch"]),
        "Owner-Presentation-Grant-Id": bootstrap["owner_presentation_grant_id"],
    }


def projection_path(subject: str, bootstrap: dict[str, Any], grant: str | None = None) -> str:
    grant_id = grant or bootstrap["owner_presentation_grant_id"]
    query = (
        f"owner_presentation_grant_id={quote(grant_id, safe='')}"
        f"&purpose={quote(bootstrap['demo_purpose'], safe='')}"
        f"&recipient={quote(bootstrap['demo_recipient'], safe='')}"
        f"&period_starts_at_unix_seconds={bootstrap['demo_period_starts_at_unix_seconds']}"
        f"&period_ends_at_unix_seconds={bootstrap['demo_period_ends_at_unix_seconds']}"
        f"&limit=50"
    )
    return f"/api/v1/passport/subjects/{encode_id(subject)}/projection?{query}"


def dispute_path(claim_id: str) -> str:
    return f"/api/v1/contribution/claims/{encode_id(claim_id)}/dispute-state"


def shell_projection_path(subject: str, bootstrap: dict[str, Any]) -> str:
    query = (
        f"owner_presentation_grant_id={quote(bootstrap['owner_presentation_grant_id'], safe='')}"
        f"&purpose={quote(bootstrap['demo_purpose'], safe='')}"
        f"&recipient={quote(bootstrap['demo_recipient'], safe='')}"
        f"&period_starts_at_unix_seconds={bootstrap['demo_period_starts_at_unix_seconds']}"
        f"&period_ends_at_unix_seconds={bootstrap['demo_period_ends_at_unix_seconds']}"
        f"&limit=50"
    )
    return f"/demo/passport/subjects/{encode_id(subject)}/projection?{query}"


def loopback_curl(
    container: str,
    method: str,
    path: str,
    body: dict[str, Any] | None = None,
    headers: dict[str, str] | None = None,
) -> tuple[int, Any]:
    args = [
        "docker",
        "exec",
        "-i",
        container,
        "curl",
        "--silent",
        "--show-error",
        "--noproxy",
        "*",
        "--max-time",
        "20",
        "--write-out",
        "\n%{http_code}",
        "--request",
        method,
    ]
    for name, value in (headers or {}).items():
        args.extend(["--header", f"{name}: {value}"])
    if body is not None:
        args.extend(["--header", "Content-Type: application/json", "--data-binary", "@-"])
    args.append(f"http://127.0.0.1:8791{path}")
    payload = None if body is None else json.dumps(body).encode()
    proc = subprocess.run(args, input=payload, capture_output=True)
    if proc.returncode != 0:
        fail(
            "loopback curl failed: "
            + (proc.stderr.decode("utf-8", "replace") or proc.stdout.decode("utf-8", "replace"))
        )
    raw = proc.stdout.decode("utf-8", "replace")
    if "\n" not in raw:
        fail(f"loopback curl produced no status line: {raw!r}")
    body_text, status_text = raw.rsplit("\n", 1)
    try:
        status = int(status_text.strip())
    except ValueError:
        fail(f"loopback curl status was not an integer: {status_text!r}")
    parsed: Any = None
    if body_text:
        try:
            parsed = json.loads(body_text)
        except json.JSONDecodeError:
            parsed = body_text
    return status, parsed


def onboard_demo(
    container: str, manager: dict[str, Any], audience: str, application_id: str
) -> None:
    assertion = client_assertion(manager, audience)
    status, body = loopback_curl(
        container,
        "POST",
        "/api/v1/token",
        {
            "client_id": manager["client_id"],
            "client_assertion_type": ASSERTION_TYPE,
            "client_assertion": assertion,
        },
    )
    if status != 200 or not isinstance(body, dict) or not body.get("access_token"):
        fail(f"manager token exchange on loopback returned {status}: {body!r}")
    token = body["access_token"]
    status, body = loopback_curl(
        container,
        "POST",
        "/api/v1/management/applications",
        {
            "created_at_unix_seconds": int(time.time()),
            "application_id": application_id,
        },
        {
            "Authorization": f"Bearer {token}",
            "Idempotency-Key": "t02-onboard-demo-client-01",
        },
    )
    if status != 200 or not isinstance(body, dict):
        fail(f"onboarding returned {status}: {body!r}")
    result = body.get("result") if isinstance(body.get("result"), dict) else body
    expected_client = manager.get("expected_consumer_client_id")
    if result.get("application_id") != application_id:
        fail(f"onboarding did not activate {application_id}: {body!r}")
    if expected_client and result.get("client_id") != expected_client:
        fail(f"onboarding client_id is {result.get('client_id')!r}, expected {expected_client!r}")
    if not isinstance(result.get("operation_id"), str) or len(result["operation_id"]) != 64:
        fail(f"onboarding operation_id is not a 64-hex digest: {body!r}")
    note(f"onboarded {application_id} as {result['client_id']}")


def parse_origin(origin: str) -> tuple[str, int]:
    if not origin.startswith("https://"):
        fail(f"origin must be HTTPS: {origin}")
    hostport = origin[len("https://") :].rstrip("/")
    if "/" in hostport:
        fail(f"origin must not include a path: {origin}")
    if ":" in hostport:
        host, port_text = hostport.rsplit(":", 1)
        if not port_text.isdigit():
            fail(f"origin port is invalid: {origin}")
        return host, int(port_text)
    return hostport, 443


def self_check_encoding() -> None:
    if encode_id(OPAQUE_SUBJECT) != "example:%2F%2Fmember%2Falex":
        fail("subject encoding drifted from the consumer-client wire form")
    if encode_id(OPAQUE_CLAIM) != "example:%2F%2Fmember%2Falex%2Fevent%2F3":
        fail("claim encoding drifted from the consumer-client wire form")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--api-origin", required=True)
    parser.add_argument("--shell-origin", required=True)
    parser.add_argument("--ca", required=True)
    parser.add_argument("--demo-credential", required=True)
    parser.add_argument("--manager-credential", required=True)
    parser.add_argument("--bootstrap", required=True)
    parser.add_argument("--api-container", required=True)
    parser.add_argument("--token-audience", required=True)
    args = parser.parse_args()

    self_check_encoding()
    encoded_subject = encode_id(OPAQUE_SUBJECT)
    encoded_claim = encode_id(OPAQUE_CLAIM)
    encoded_shell_claim = encode_id(OPAQUE_CLAIM_SHELL)
    if "://" in encoded_subject or "://" in encoded_claim:
        fail("encoded identifiers still contain raw slashes")

    bootstrap = load_json(args.bootstrap)
    demo = load_json(args.demo_credential)
    manager = load_json(args.manager_credential)
    for required in (
        "owner_presentation_grant_id",
        "demo_purpose",
        "demo_recipient",
        "demo_context_ref",
        "demo_subject",
        "expected_participation_epoch",
        "demo_period_starts_at_unix_seconds",
        "demo_period_ends_at_unix_seconds",
        "demo_application_id",
        "demo_client_id",
    ):
        if required not in bootstrap:
            fail(f"bootstrap summary is missing {required}")

    manager["expected_consumer_client_id"] = bootstrap["demo_client_id"]
    onboard_demo(args.api_container, manager, args.token_audience, bootstrap["demo_application_id"])

    api_host, api_port = parse_origin(args.api_origin)
    shell_host, shell_port = parse_origin(args.shell_origin)
    if api_port != shell_port:
        fail("API and shell edges must share the Caddy HTTPS port in this stack")
    edge = PinnedEdge((api_host, shell_host), api_port, args.ca)
    api = edge.connection(api_host)
    shell = edge.connection(shell_host)

    # Unauthorized calls must reach handlers (typed refusal), not Caddy's catch-all 404.
    status, headers, body = http_json(api, "POST", "/api/v1/contribution/typed-claims", {})
    expect_not_proxy_404("unauthenticated typed-claim", status, headers, body)
    expect_status("unauthenticated typed-claim", status, 401, body)
    expect_problem("unauthenticated typed-claim", headers, body, "invalid-token")
    note("T02_TYPED_REFUSAL_OK unauthenticated typed-claim invalid-token")

    status, headers, body = http_json(api, "GET", projection_path(OPAQUE_SUBJECT, bootstrap))
    expect_not_proxy_404("unauthenticated encoded projection", status, headers, body)
    expect_status("unauthenticated encoded projection", status, 401, body)
    expect_problem("unauthenticated encoded projection", headers, body, "invalid-token")

    status, headers, body = http_json(api, "GET", dispute_path(OPAQUE_CLAIM))
    expect_not_proxy_404("unauthenticated encoded dispute", status, headers, body)
    expect_status("unauthenticated encoded dispute", status, 401, body)
    expect_problem("unauthenticated encoded dispute", headers, body, "invalid-token")
    print("T02_TYPED_REFUSAL_OK", flush=True)

    status, headers, body = http_json(
        api,
        "POST",
        "/api/v1/token",
        {
            "client_id": demo["client_id"],
            "client_assertion_type": ASSERTION_TYPE,
            "client_assertion": client_assertion(demo, args.token_audience),
        },
    )
    expect_status("token exchange", status, 200, body)
    if not isinstance(body, dict) or not isinstance(body.get("access_token"), str):
        fail(f"token exchange did not return an access_token: {body!r}")
    token = body["access_token"]
    print("T02_TOKEN_EXCHANGE_OK", flush=True)

    claim_key = "t02-api-typed-claim-" + secrets.token_hex(6)
    status, headers, body = http_json(
        api,
        "POST",
        "/api/v1/contribution/typed-claims",
        typed_claim(bootstrap, OPAQUE_CLAIM, OPAQUE_SUBJECT),
        claim_headers(bootstrap, claim_key, token),
    )
    expect_status("claim submit", status, 200, body)
    result = body.get("result") if isinstance(body, dict) else None
    if not isinstance(result, dict) or result.get("claim_id") != OPAQUE_CLAIM:
        fail(f"claim submit did not admit encoded receipt as claim_id: {body!r}")
    if result.get("state") != "active":
        fail(f"claim submit state is {result.get('state')!r}, expected active")
    print("T02_CLAIM_SUBMIT_OK", flush=True)

    lifecycle_key = "t02-api-lifecycle-" + secrets.token_hex(6)
    status, headers, body = http_json(
        api,
        "POST",
        "/api/v1/contribution/lifecycle-events",
        {
            "event": {
                "event_id": "event-t02-api-dispute-0001",
                "target_claim_id": OPAQUE_CLAIM,
                "kind": "Dispute",
                "actor": bootstrap["demo_subject"],
                "reason": "t02 real-edge dispute",
                "occurred_at_unix_seconds": int(time.time()),
                "replacement_claim_id": None,
            }
        },
        {
            "Authorization": f"Bearer {token}",
            "Idempotency-Key": lifecycle_key,
            "Expected-Participation-Epoch": str(bootstrap["expected_participation_epoch"]),
        },
    )
    expect_status("lifecycle submit", status, 200, body)
    result = body.get("result") if isinstance(body, dict) else None
    if not isinstance(result, dict) or result.get("state") != "disputed":
        fail(f"lifecycle submit did not dispute the claim: {body!r}")
    print("T02_LIFECYCLE_SUBMIT_OK", flush=True)

    path = projection_path(OPAQUE_SUBJECT, bootstrap)
    if encoded_subject not in path.split("?", 1)[0]:
        fail("projection request-target is not the encoded subject wire form")
    status, headers, body = http_json(
        api, "GET", path, headers={"Authorization": f"Bearer {token}"}
    )
    expect_status("grant-bound projection", status, 200, body)
    if not isinstance(body, dict):
        fail(f"projection response is not JSON: {body!r}")
    if body.get("subject") != OPAQUE_SUBJECT:
        fail(f"projection subject was rewritten: {body.get('subject')!r}")
    if body.get("owner_presentation_grant_id") != bootstrap["owner_presentation_grant_id"]:
        fail("projection is not bound to the presented grant")
    signals = body.get("signals")
    if not isinstance(signals, list) or not any(
        isinstance(item, dict)
        and isinstance(item.get("claim"), dict)
        and item["claim"].get("claim_id") == OPAQUE_CLAIM
        and item.get("state") == "disputed"
        for item in signals
    ):
        fail(f"grant-bound projection did not return the admitted encoded claim: {body!r}")
    print("T02_GRANT_BOUND_PROJECTION_OK", flush=True)

    unbound_path = projection_path(OPAQUE_SUBJECT, bootstrap, UNBOUND_GRANT)
    status, headers, body = http_json(
        api, "GET", unbound_path, headers={"Authorization": f"Bearer {token}"}
    )
    expect_not_proxy_404("unbound grant projection", status, headers, body)
    expect_status("unbound grant projection", status, 422, body)
    expect_problem("unbound grant projection", headers, body, "owner-presentation-refused")

    path = dispute_path(OPAQUE_CLAIM)
    if encoded_claim not in path:
        fail("dispute request-target is not the encoded claim wire form")
    status, headers, body = http_json(
        api, "GET", path, headers={"Authorization": f"Bearer {token}"}
    )
    expect_status("dispute query", status, 200, body)
    if not isinstance(body, dict) or body.get("claim_id") != OPAQUE_CLAIM:
        fail(f"dispute query rewrote the claim id: {body!r}")
    if body.get("state") != "disputed":
        fail(f"dispute query state is {body.get('state')!r}, expected disputed")
    print("T02_DISPUTE_QUERY_OK", flush=True)

    shell_key = "t02-shell-typed-claim-" + secrets.token_hex(4)
    status, headers, body = http_json(
        shell,
        "POST",
        "/demo/contribution/typed-claims",
        {
            "claim": typed_claim(bootstrap, OPAQUE_CLAIM_SHELL, OPAQUE_SUBJECT),
            "expected_participation_epoch": bootstrap["expected_participation_epoch"],
            "owner_presentation_grant_id": bootstrap["owner_presentation_grant_id"],
            "idempotency_key": shell_key,
        },
    )
    expect_status("shell submit", status, 200, body)
    result = body.get("result") if isinstance(body, dict) else None
    if not isinstance(result, dict) or result.get("claim_id") != OPAQUE_CLAIM_SHELL:
        fail(f"shell submit did not admit the encoded claim: {body!r}")
    print("T02_SHELL_SUBMIT_OK", flush=True)

    path = f"/demo/contribution/claims/{encoded_shell_claim}/dispute-state"
    status, headers, body = http_json(shell, "GET", path)
    expect_not_proxy_404("shell dispute query", status, headers, body)
    expect_status("shell dispute query", status, 200, body)
    if not isinstance(body, dict) or body.get("claim_id") != OPAQUE_CLAIM_SHELL:
        fail(f"shell dispute query rewrote the claim id: {body!r}")
    print("T02_SHELL_DISPUTE_QUERY_OK", flush=True)

    path = shell_projection_path(OPAQUE_SUBJECT, bootstrap)
    if encoded_subject not in path.split("?", 1)[0]:
        fail("shell projection request-target is not the encoded subject wire form")
    status, headers, body = http_json(shell, "GET", path)
    expect_status("shell encoded projection", status, 200, body)
    if not isinstance(body, dict) or body.get("subject") != OPAQUE_SUBJECT:
        fail(f"shell projection subject was rewritten: {body!r}")
    print("T02_ENCODED_IDENTIFIERS_OK", flush=True)
    print("REAL_EDGE_JOURNEY_OK", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
