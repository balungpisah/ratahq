#!/usr/bin/env python3
"""Offline edge contract: the Caddyfile forwards exactly the routes that the API and shell serve.

    --static   compare the routes in the API and shell routers, the OpenAPI document and the
               Caddyfile. It needs no compiler and no Docker, and runs on every change.
    (default)  also build a disposable proxy from the committed Caddyfile handlers and send
               every route through it to mock upstreams, including percent-encoded subject and
               claim identifiers. This needs Docker.
"""

from __future__ import annotations

import argparse
import http.client
import json
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from decimal import Decimal
from pathlib import Path
from urllib.parse import urlsplit

from _served_routes import HTTP_METHODS, check_no_other_router, shell_routes
from _served_routes import api_routes as served_api_routes

ROOT = Path(__file__).resolve().parents[2]
CADDYFILE = ROOT / "deploy" / "development" / "Caddyfile"
OPENAPI = ROOT / "api" / "production-consumer-v1" / "openapi.json"

PUBLIC_DENY_MESSAGE = "Not available here."
# The shell's identity adjudication console (engine/ratahq-shell/src/identity.rs) is reachable
# only through the tunnel: no site forwards it, not even the operator site. A new operator route
# outside this prefix must get a rule on the operator site.
OPERATOR_TUNNEL_ONLY_PREFIX = "/operator/identity"
# The public tenant site serves the shell without the workbench, the demo and the probes.
PUBLIC_EXCLUDED = re.compile(r"^/(?:workbench$|demo/|healthz$|readyz$)")

# The route lists come from the routers themselves, so a new route is compared with the
# Caddyfile without anybody adding it here.
SHELL_ROUTES, SERVED_OPERATOR_ROUTES = shell_routes()
PUBLIC_ROUTES = [route for route in SHELL_ROUTES if not PUBLIC_EXCLUDED.match(route[1])]
OPERATOR_ROUTES = [
    route for route in SERVED_OPERATOR_ROUTES if not route[1].startswith(OPERATOR_TUNNEL_ONLY_PREFIX)
]
# Concrete operator paths, denied on every other site.
OPERATOR_DENY_PATHS = sorted(
    {
        re.sub(r"\{[^}]+\}", "contract-id", path)
        for _, path in SERVED_OPERATOR_ROUTES
        if path.startswith("/operator")
    }
)
OPERATOR_TUNNEL_ONLY_PATHS = [
    path for path in OPERATOR_DENY_PATHS if path.startswith(OPERATOR_TUNNEL_ONLY_PREFIX)
]

ENCODED_SUBJECT = "example:%2F%2Fmember%2Falex"
DECODED_SUBJECT = "example://member/alex"
ENCODED_CLAIM = "example:%2F%2Fmember%2Falex%2Fevent%2F3"
DECODED_CLAIM = "example://member/alex/event/3"
PROJECTION_QS = (
    "owner_presentation_grant_id=owner-grant-edge-00001"
    "&purpose=living_record&recipient=kegiatan-one"
    "&period_starts_at_unix_seconds=1&period_ends_at_unix_seconds=2"
)



class Refused(Exception):
    pass


def fail(message: str) -> None:
    raise Refused(message)


def read(path: Path) -> str:
    if not path.is_file():
        fail(f"missing {path.relative_to(ROOT)}")
    return path.read_text(encoding="utf-8")


def strip_caddy_comments(text: str) -> str:
    lines = []
    for line in text.splitlines():
        if "#" in line:
            line = line[: line.index("#")]
        lines.append(line)
    return "\n".join(lines)


def check_body_deadline(options: str) -> None:
    """The edge waits for a body longer than the API, so a slow sender gets the API's answer."""
    edge = re.search(r"(?m)^\s*read_body\s+(\d+)s\s*$", options)
    source = read(ROOT / "engine" / "ratahq-api" / "src" / "consumer.rs")
    api = re.search(r"const BODY_READ_TIMEOUT: Duration = Duration::from_secs\((\d+)\);", source)
    if api is None:
        fail("cannot determine the API body deadline")
    if edge is None or int(edge[1]) <= int(api[1]):
        fail("the edge needs a body deadline longer than the API's")


def parse_site_blocks(text: str) -> list[tuple[str, str]]:
    """Top-level Caddyfile site blocks as (address, inner).

    CEL/placeholder braces inside backticks are not Caddy blocks.
    """
    cleaned = strip_caddy_comments(text)
    blocks: list[tuple[str, str]] = []
    i = 0
    n = len(cleaned)
    while i < n:
        while i < n and cleaned[i].isspace():
            i += 1
        if i >= n:
            break
        addr_start = i
        depth = 0
        started = False
        in_backtick = False
        address = ""
        inner_start = 0
        while i < n:
            ch = cleaned[i]
            if ch == "`":
                in_backtick = not in_backtick
                i += 1
                continue
            if in_backtick:
                i += 1
                continue
            # `{$VAR}` is Caddy env interpolation, not a site/handler block.
            if ch == "{" and i + 1 < n and cleaned[i + 1] == "$":
                close = cleaned.find("}", i + 2)
                if close < 0:
                    fail("unclosed Caddyfile placeholder")
                i = close + 1
                continue
            if ch == "{":
                if not started:
                    address = cleaned[addr_start:i].strip()
                    inner_start = i + 1
                    started = True
                depth += 1
            elif ch == "}":
                depth -= 1
                if started and depth == 0:
                    blocks.append((address, cleaned[inner_start:i]))
                    i += 1
                    break
            i += 1
        else:
            fail("Caddyfile site block is unclosed")
        if not started:
            fail("Caddyfile has content outside a site block")
    # Expand `(name) { ... }` snippets into the sites that `import name`.
    snippets = {
        addr[1:-1]: inner for addr, inner in blocks if addr.startswith("(") and addr.endswith(")")
    }
    expanded: list[tuple[str, str]] = []
    for addr, inner in blocks:
        if addr.startswith("("):
            continue
        if not addr:
            check_body_deadline(inner)
            continue
        # Caddy imports previously defined snippets, including inside operator_site.
        for name, body in reversed(snippets.items()):
            inner = re.sub(rf"(?m)^\s*import\s+{re.escape(name)}\s*$", lambda _m, b=body: b, inner)
        if re.search(r"(?m)^\s*import\s", inner):
            fail(f"Caddy site {addr!r} imports an unknown snippet")
        expanded.append((addr, inner))
    # The public operator alias must be the operator site on a public certificate:
    # the same directives, never `tls internal` (browsers and the OAuth redirect
    # refuse the local CA). Checked here, then left out so the five-site checks
    # below cover the operator routes once.
    aliases = [(a, i) for a, i in expanded if a == "{$OPERATOR_PUBLIC_HOST}"]
    if len(aliases) != 1:
        fail("expected one {$OPERATOR_PUBLIC_HOST} site block")
    alias_inner = aliases[0][1]
    if re.search(r"(?m)^\s*tls\s+internal\s*$", alias_inner):
        fail("the public operator alias must not use tls internal")
    operators = [i for a, i in expanded if a.startswith("operator.")]
    if len(operators) != 1:
        fail("expected one operator.{$DEVELOPMENT_DOMAIN} site block")
    without_tls = re.sub(r"(?m)^\s*tls\s+internal\s*$", "", operators[0])
    if without_tls.split() != alias_inner.split():
        fail("the public operator alias drifted from the operator site")
    blocks = [(a, i) for a, i in expanded if a != "{$OPERATOR_PUBLIC_HOST}"]
    if len(blocks) != 6:
        fail(f"expected six Caddy site blocks, found {len(blocks)}")
    return blocks


def site_named(blocks: list[tuple[str, str]], *, site: str) -> str:
    if site == "shell":
        matches = [inner for addr, inner in blocks if "shell." in addr]
    elif site == "operator":
        matches = [inner for addr, inner in blocks if "operator." in addr]
    elif site == "public":
        matches = [
            inner
            for addr, inner in blocks
            if "{$PUBLIC_HOST}" in addr and not addr.startswith("www.")
        ]
    elif site == "www":
        matches = [inner for addr, inner in blocks if addr.startswith("www.")]
    elif site == "subject":
        matches = [inner for addr, inner in blocks if addr == "{$SUBJECT_HOST}"]
    else:
        matches = [
            inner
            for addr, inner in blocks
            if "shell." not in addr
            and "operator." not in addr
            and "PUBLIC_HOST" not in addr
            and "SUBJECT_HOST" not in addr
        ]
    if len(matches) != 1:
        fail("could not distinguish API, shell, operator, public, and www Caddy sites")
    return matches[0]


# End-person login routes and the /me document live on their own site (`{$SUBJECT_HOST}`),
# served by the API only, so the session cookie never shares an origin with the shell.
SUBJECT_API_PREFIX = "/api/v1/subject/"
SUBJECT_DOCUMENT_ROUTES = (
    ("GET", "/me"),
    ("GET", "/static/me.js"),
    ("GET", "/static/me.css"),
)


def subject_api_routes() -> list[tuple[str, str]]:
    routes = [route for route in api_routes() if route[1].startswith(SUBJECT_API_PREFIX)]
    if not routes:
        fail("OpenAPI has no end-person subject routes")
    return routes


def api_site_routes() -> list[tuple[str, str]]:
    return [route for route in api_routes() if not route[1].startswith(SUBJECT_API_PREFIX)]


PROBES = (("GET", "/healthz"), ("GET", "/readyz"))
KNOWN_UPSTREAMS = ("ratahq:8791", "shell:8890", "ratahq:8890")


def api_routes(*, management: bool = False) -> list[tuple[str, str]]:
    specification = json.loads(read(OPENAPI))
    base_paths = {urlsplit(server["url"]).path.rstrip("/") for server in specification["servers"]}
    if base_paths != {"/api/v1"}:
        fail(f"unsupported OpenAPI server paths: {base_paths}")
    routes = []
    for path, item in specification["paths"].items():
        full_path = path if path.startswith("/api/v1/") else "/api/v1" + path
        if full_path.startswith("/api/v1/management/") is not management:
            continue
        for method in item:
            if method.upper() in HTTP_METHODS:
                routes.append((method.upper(), full_path))
    if not routes:
        fail("OpenAPI has no routes for the requested edge boundary")
    return routes


def example_path(template: str, *, decoded: bool = False) -> str:
    identifiers = {
        "subject": DECODED_SUBJECT if decoded else ENCODED_SUBJECT,
        "claim_id": DECODED_CLAIM if decoded else ENCODED_CLAIM,
    }
    return re.sub(r"\{([^}]+)\}", lambda match: identifiers.get(match[1], "contract-id"), template)


def request_cases(routes: list[tuple[str, str]] | tuple) -> list[tuple[str, str, bytes | None]]:
    return [
        (method, example_path(path) + (f"?{PROJECTION_QS}" if path.endswith("/projection") else ""),
         b"{}" if method in {"POST", "PUT", "PATCH"} else None)
        for method, path in routes
    ]


def keepalive_ns(value: str) -> int:
    """Caddy duration components, each truncated to whole nanoseconds."""
    units = {
        "ns": 1, "us": 1000, "µs": 1000, "μs": 1000, "ms": 10**6,
        "s": 10**9, "m": 60 * 10**9, "h": 3600 * 10**9, "d": 86400 * 10**9,
    }
    total = 0
    rest = value.removeprefix("+")
    while rest:
        part = re.match(r"([0-9]+(?:\.[0-9]*)?|\.[0-9]+)(ns|us|µs|μs|ms|s|m|h|d)", rest)
        if not part:
            fail(f"invalid upstream keepalive {value!r}")
        total += int(Decimal(part[1]) * units[part[2]])
        rest = rest[part.end():]
    return total


def proxy_rules(inner: str, upstream: str) -> list[tuple[set[str], re.Pattern[str]]]:
    """Read this Caddyfile's explicit method/path matchers, not prose or script needles."""
    # All sites use the shorter API deadline, including the shell proxies.
    server = read(ROOT / "engine/ratahq-api/src/main.rs")
    deadline = re.search(r"(?m)^const HEADER_READ_TIMEOUT: Duration = Duration::from_secs\((\d+)\);$", server)
    if not deadline:
        fail("cannot determine API header timeout")

    def checked_proxy(match: re.Match[str]) -> str:
        # Other HTTP options (including keepalive_interval) do not set the idle
        # deadline. Leave their syntax to Caddy in the disposable traversal.
        options = [line.split() for line in match[2].splitlines()]
        idle = [words[1:] for words in options if words and words[0] == "keepalive"]
        if len(idle) != 1 or len(idle[0]) != 1:
            fail("each HTTP transport requires exactly one explicit keepalive value")
        value = idle[0][0]
        if value != "off" and not 0 < keepalive_ns(value) < int(deadline[1]) * 10**9:
            fail(f"upstream keepalive must be off or positive and below {deadline[1]}s")
        return f"reverse_proxy {match[1]}"

    expected = len(re.findall(r"\breverse_proxy\b", inner))
    inner, count = re.subn(
        r"(?m)^[ \t]*reverse_proxy[ \t]+(\S+)[ \t]+\{\s*"
        r"transport\s+http\s+\{([^{}]*)\}\s*\}[ \t]*$",
        checked_proxy,
        inner,
    )
    if count != expected:
        fail("each reverse_proxy requires an explicit HTTP transport with keepalive")
    matchers = dict(re.findall(r"(?m)^\s*@(\w+)\s*\{([^{}]*)\}", inner))
    rules = []
    handles = re.findall(r"handle(?:\s+([^\s{]+))?\s*\{([^{}]*)\}", inner)
    forwarded = 0
    for matcher, body in handles:
        if not re.search(r"(?m)^\s*reverse_proxy\s+" + re.escape(upstream) + r"\s*$", body):
            continue
        forwarded += 1
        if matcher.startswith("@"):
            definition = matchers.get(matcher[1:])
            if definition is None:
                fail(f"unrecognized forwarding matcher {matcher}")
            methods = re.search(r"(?m)^\s*method\s+(.+)$", definition)
            allowed_methods = set(methods[1].split()) if methods else set(HTTP_METHODS)
            paths = re.search(r"(?m)^\s*path\s+(.+)$", definition)
            regexp = re.search(r"(?m)^\s*path_regexp\s+\w+\s+(\S+)\s*$", definition)
            if paths:
                for path in paths[1].split():
                    rules.append((allowed_methods, re.compile("^" + re.escape(path).replace(r"\*", ".*") + "$")))
            elif regexp:
                rules.append((allowed_methods, re.compile(regexp[1])))
            else:
                fail(f"forwarding matcher {matcher} has no supported path constraint")
        elif matcher.startswith("/"):
            rules.append((set(HTTP_METHODS), re.compile("^" + re.escape(matcher).replace(r"\*", ".*") + "$")))
        else:
            fail("unconditional upstream forwarding is not allowed")
    targets = re.findall(r"(?m)^\s*reverse_proxy\s+(\S+)\s*$", inner)
    if len(targets) != len(re.findall(r"\breverse_proxy\b", inner)) or any(
        target not in KNOWN_UPSTREAMS for target in targets
    ):
        fail("unrecognized reverse_proxy configuration")
    if forwarded != targets.count(upstream):
        fail("unrecognized reverse_proxy configuration")
    if not rules:
        fail(f"no proxy rules for {upstream}")
    return rules


def check_openapi_matches_router() -> None:
    documented = {*api_routes(), *api_routes(management=True)}
    unversioned = {*SUBJECT_DOCUMENT_ROUTES, *PROBES, ("GET", "/metrics")}
    served = set(served_api_routes())
    for method, path in sorted(served - documented - unversioned):
        fail(f"the API serves {method} {path}, which OpenAPI does not document")
    for method, path in sorted((documented | unversioned) - served):
        fail(f"no API router serves {method} {path}")


def static_caddy_contract() -> None:
    check_no_other_router()
    check_openapi_matches_router()
    blocks = parse_site_blocks(read(CADDYFILE))
    operator_paths = {path for _, path in OPERATOR_ROUTES}
    public_paths = {path for _, path in PUBLIC_ROUTES}

    www = site_named(blocks, site="www")
    if "reverse_proxy" in www:
        fail("the www site must only redirect, never proxy")
    if not re.search(r"(?m)^\s*redir\s+https://\{\$PUBLIC_HOST\}\{uri\}\s+permanent\s*$", www):
        fail("the www site must permanently redirect to the apex")

    public_inner = site_named(blocks, site="public")
    if re.search(r"(?m)^\s*tls internal\s*$", public_inner):
        fail("the public site must use public TLS, never the internal CA")
    if PUBLIC_DENY_MESSAGE not in public_inner:
        fail("the public site must carry the friendly denial page")

    subject_paths = {example_path(path) for _, path in subject_api_routes()}
    for site, upstream, routes in (
        ("api", "ratahq:8791", api_site_routes()),
        ("shell", "shell:8890", SHELL_ROUTES),
        ("operator", "ratahq:8890", OPERATOR_ROUTES),
        ("public", "shell:8890", PUBLIC_ROUTES),
        ("subject", "ratahq:8791", [*SUBJECT_DOCUMENT_ROUTES, *subject_api_routes()]),
    ):
        rules = proxy_rules(site_named(blocks, site=site), upstream)

        def matches(method: str, path: str) -> bool:
            return any(method in methods and pattern.search(path) for methods, pattern in rules)

        for method, template in routes:
            for decoded in (False, True):
                path = example_path(template, decoded=decoded)
                if not matches(method, path):
                    fail(f"{upstream} does not forward {method} {path}")
            for other in set(HTTP_METHODS) - {m for m, p in routes if p == template}:
                if matches(other, example_path(template)):
                    fail(f"{upstream} forwards unsupported {other} {template}")

        denied = [
            "/metrics", "/demo/trust",
            "/demo/trust/operations", "/demo/trust/operations/0",
            "/api/v1/trust/operations", "/api/v1/trust/operations/0",
            "/not-a-route", "/demo/not-a-route", "/api/v1/not-a-route",
            "/demo/passport/subjects//projection",
            "/demo/contribution/claims//dispute-state",
            "/api/v1/passport/subjects//projection",
            "/api/v1/contribution/claims//dispute-state",
        ]
        denied.extend(example_path(path) for _, path in api_routes(management=True))
        if site == "shell":
            denied.extend(example_path(path) for _, path in api_routes())
            denied.extend(OPERATOR_DENY_PATHS)
            denied.append("/me")
        elif site == "api":
            denied.extend(example_path(path) for _, path in SHELL_ROUTES if path.startswith("/demo/"))
            denied.extend(OPERATOR_DENY_PATHS)
            # Subject login never runs on the API host: its cookie is the subject site's.
            denied.extend(subject_paths)
            denied.extend(path for _, path in SUBJECT_DOCUMENT_ROUTES)
        elif site == "subject":
            denied.extend(("/", "/workbench", "/healthz", "/readyz", "/join", "/consumer"))
            denied.extend(
                path
                for path in (example_path(path) for _, path in api_routes())
                if path not in subject_paths
            )
            denied.extend(example_path(path) for _, path in SHELL_ROUTES)
            denied.extend(OPERATOR_DENY_PATHS)
        elif site == "public":
            denied.extend(("/workbench", "/healthz", "/readyz"))
            denied.extend(example_path(path) for _, path in api_routes())
            denied.extend(path for _, path in SUBJECT_DOCUMENT_ROUTES if path == "/me")
            denied.extend(
                example_path(path)
                for _, path in SHELL_ROUTES
                if path not in public_paths and not path.startswith("/static/")
            )
            denied.extend(
                path for path in OPERATOR_DENY_PATHS if not path.startswith("/static/")
            )
        else:
            denied.extend(example_path(path) for _, path in api_routes())
            denied.extend(
                example_path(path)
                for _, path in SHELL_ROUTES
                if path not in operator_paths
            )
            denied.extend(OPERATOR_TUNNEL_ONLY_PATHS)
        for path in denied:
            for method in HTTP_METHODS:
                if matches(method, path):
                    fail(f"{upstream} forwards forbidden {method} {path}")

        # Every configured rule must belong to the declared surface (API probes included).
        allowed = [*routes, *PROBES] if site != "subject" else list(routes)
        for methods, pattern in rules:
            if not any(method in methods and pattern.search(example_path(path, decoded=True)) for method, path in allowed):
                fail(f"{upstream} has an undeclared forwarding rule: {pattern.pattern}")


class MockHandler(BaseHTTPRequestHandler):
    hits: list
    name: str

    def log_message(self, _format: str, *_args: object) -> None:
        return

    def _record(self) -> None:
        length = int(self.headers.get("Content-Length") or "0")
        if length:
            self.rfile.read(length)
        self.hits.append((self.command, self.path, self.name))

    def _reply(self) -> None:
        path = urlsplit(self.path).path
        if path in {"/healthz", "/readyz", "/"} or path.startswith("/static/"):
            body = b'{"status":"live"}' if path != "/" else b"<html>demo</html>"
            content_type = "text/html; charset=utf-8" if path == "/" else "application/json"
            self.send_response(200)
            self.send_header("Content-Type", content_type)
            self.send_header("X-Mock-Upstream", self.name)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        body = b'{"code":"invalid-token","detail":"mock-upstream"}'
        self.send_response(401)
        self.send_header("Content-Type", "application/problem+json")
        self.send_header("X-Mock-Upstream", self.name)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self) -> None:
        self._record()
        self._reply()

    def do_POST(self) -> None:
        self._record()
        self._reply()

    def do_OPTIONS(self) -> None:
        self._record()
        self._reply()

    def do_DELETE(self) -> None:
        self._record()
        self._reply()

    def do_PUT(self) -> None:
        self._record()
        self._reply()

    def do_PATCH(self) -> None:
        self._record()
        self._reply()


def start_mock(name: str) -> tuple[ThreadingHTTPServer, list, int]:
    hits: list = []

    class Bound(MockHandler):
        pass

    Bound.hits = hits
    Bound.name = name
    server = ThreadingHTTPServer(("0.0.0.0", 0), Bound)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    port = int(server.server_address[1])
    return server, hits, port


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def docker_usable() -> bool:
    if shutil.which("docker") is None:
        return False
    probe = subprocess.run(
        ["docker", "info"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=False,
    )
    return probe.returncode == 0


def wait_http(
    host: str,
    port: int,
    path: str,
    timeout: float = 45.0,
    proc: subprocess.Popen[bytes] | None = None,
) -> None:
    deadline = time.time() + timeout
    last = ""
    while time.time() < deadline:
        if proc is not None and proc.poll() is not None:
            err = b""
            if proc.stderr:
                err = proc.stderr.read()
            fail(
                f"disposable Caddy exited {proc.returncode}: "
                f"{err.decode('utf-8', 'replace') or last}"
            )
        try:
            conn = http.client.HTTPConnection(host, port, timeout=2)
            conn.request("GET", path)
            response = conn.getresponse()
            response.read()
            conn.close()
            if response.status in {200, 401, 404, 413}:
                return
            last = str(response.status)
        except OSError as error:
            last = str(error)
        time.sleep(0.2)
    fail(f"disposable Caddy did not become reachable on {host}:{port}{path}: {last}")


def raw_request(
    host: str, port: int, method: str, path: str, body: bytes | None = None
) -> tuple[int, dict[str, str], bytes]:
    conn = http.client.HTTPConnection(host, port, timeout=8)
    headers = {}
    if body is not None:
        headers["Content-Type"] = "application/json"
    conn.request(method, path, body=body, headers=headers)
    response = conn.getresponse()
    payload = response.read()
    header_map = {key.lower(): value for key, value in response.getheaders()}
    conn.close()
    return response.status, header_map, payload


def http_caddy_contract() -> None:
    if not docker_usable():
        fail("Docker is required for the disposable Caddy traversal")

    api_mock, api_hits, api_up_port = start_mock("ratahq")
    shell_mock, shell_hits, shell_up_port = start_mock("shell")
    operator_mock, operator_hits, operator_up_port = start_mock("operator")
    public_mock, public_hits, public_up_port = start_mock("public")
    subject_edge = free_port()
    api_edge = free_port()
    shell_edge = free_port()
    operator_edge = free_port()
    public_edge = free_port()
    tmp = Path(tempfile.mkdtemp(prefix="ratahq-edge-contract-"))
    test_caddy = tmp / "Caddyfile"
    proc: subprocess.Popen[bytes] | None = None
    try:
        blocks = parse_site_blocks(read(CADDYFILE))
        rendered: list[str] = []
        for address, inner in blocks:
            if address.startswith("www."):
                continue
            inner = re.sub(r"^\s*tls internal\s*$", "", inner, flags=re.M)
            inner = inner.replace(
                "reverse_proxy ratahq:8791",
                f"reverse_proxy host.docker.internal:{api_up_port}",
            )
            if "{$PUBLIC_HOST}" in address:
                inner = inner.replace(
                    "reverse_proxy shell:8890",
                    f"reverse_proxy host.docker.internal:{public_up_port}",
                )
                listen = public_edge
            else:
                inner = inner.replace(
                    "reverse_proxy shell:8890",
                    f"reverse_proxy host.docker.internal:{shell_up_port}",
                )
            inner = inner.replace(
                "reverse_proxy ratahq:8890",
                f"reverse_proxy host.docker.internal:{operator_up_port}",
            )
            if "operator." in address:
                listen = operator_edge
            elif "shell." in address:
                listen = shell_edge
            elif address == "{$SUBJECT_HOST}":
                listen = subject_edge
            elif "{$PUBLIC_HOST}" not in address:
                listen = api_edge
            rendered.append(f"http://:{listen} {{\n{inner}\n}}\n")
        test_caddy.write_text("\n".join(rendered), encoding="utf-8")

        proc = subprocess.Popen(
            [
                "docker",
                "run",
                "--rm",
                "--add-host=host.docker.internal:host-gateway",
                "-p",
                f"127.0.0.1:{api_edge}:{api_edge}",
                "-p",
                f"127.0.0.1:{shell_edge}:{shell_edge}",
                "-p",
                f"127.0.0.1:{operator_edge}:{operator_edge}",
                "-p",
                f"127.0.0.1:{public_edge}:{public_edge}",
                "-p",
                f"127.0.0.1:{subject_edge}:{subject_edge}",
                "-v",
                f"{test_caddy}:/etc/caddy/Caddyfile:ro",
                "caddy:2.10-alpine",
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
        )
        wait_http("127.0.0.1", api_edge, "/healthz", proc=proc)
        wait_http("127.0.0.1", shell_edge, "/healthz", proc=proc)
        wait_http("127.0.0.1", operator_edge, "/healthz", proc=proc)
        wait_http("127.0.0.1", public_edge, "/", proc=proc)

        # Send the client wire form (colon kept, slashes as %2F). Go/Caddy decode
        # %2F for matching; do not send a raw `scheme://` request-target.
        api_allow = request_cases(api_site_routes())
        for method, path, body in api_allow:
            api_hits.clear()
            status, headers, payload = raw_request(
                "127.0.0.1", api_edge, method, path, body
            )
            if status == 404:
                fail(f"API edge 404 for allowlisted {method} {path}: {payload!r}")
            if not api_hits:
                fail(
                    f"API mock was not reached for {method} {path} (status {status}, "
                    f"upstream={headers.get('x-mock-upstream')})"
                )

        api_deny = [
            ("POST", "/api/v1/trust/operations", b"{}"),
            ("GET", "/api/v1/trust/operations/" + ("0" * 64), None),
            ("POST", "/api/v1/management/applications", b"{}"),
            ("GET", "/api/v1/management/operations/" + ("0" * 64), None),
            ("GET", "/api/v1/management/clients/client-development/lifecycle", None),
            ("GET", "/metrics", None),
            ("GET", "/api/v1/token", None),
            ("GET", "/api/v1/contribution/typed-claims", None),
            ("GET", "/api/v1/registration-requests", None),
            ("POST", "/api/v1/passport/subjects/x/projection", b"{}"),
            (
                "GET",
                "/api/v1/passport/subjects/../management/applications/projection",
                None,
            ),
            *request_cases(api_routes(management=True)),
            *request_cases(subject_api_routes()),
        ]
        for method, path, body in api_deny:
            api_hits.clear()
            status, _headers, payload = raw_request(
                "127.0.0.1", api_edge, method, path, body
            )
            # Catch-all 404, or 400 if the edge rejects a traversal request-target.
            if status not in {400, 404}:
                fail(
                    f"API edge should deny {method} {path} with 404/400, got {status}: {payload!r}"
                )
            if api_hits:
                fail(f"API mock was reached for denied {method} {path}: {api_hits!r}")

        shell_allow = request_cases(SHELL_ROUTES)
        for method, path, body in shell_allow:
            shell_hits.clear()
            status, headers, payload = raw_request(
                "127.0.0.1", shell_edge, method, path, body
            )
            if status == 404:
                fail(f"shell edge 404 for allowlisted {method} {path}: {payload!r}")
            if not shell_hits:
                fail(
                    f"shell mock was not reached for {method} {path} (status {status}, "
                    f"upstream={headers.get('x-mock-upstream')})"
                )

        shell_deny = [
            ("POST", "/demo/trust/operations", b"{}"),
            ("GET", "/demo/trust/operations/" + ("0" * 64), None),
            ("GET", "/operator/status", None),
            ("POST", "/operator/applications", b"{}"),
            ("POST", "/operator/trust-advisor/simulate", b"{}"),
            ("GET", "/metrics", None),
            ("GET", "/api/v1/token", None),
            ("POST", "/api/v1/token", b"{}"),
            ("GET", "/operator", None),
            ("GET", "/demo/trust", None),
            ("OPTIONS", "/", None),
            ("POST", "/static/runtime.js", b"{}"),
            ("POST", "/llms.txt", b"{}"),
            ("GET", "/demo/contribution/lifecycle-events", None),
            ("POST", "/demo/passport/subjects/x/projection", b"{}"),
        ]
        for method, path, body in shell_deny:
            shell_hits.clear()
            status, _headers, payload = raw_request(
                "127.0.0.1", shell_edge, method, path, body
            )
            if status != 404:
                fail(
                    f"shell edge should deny {method} {path} with 404, got {status}: {payload!r}"
                )
            if shell_hits:
                fail(f"shell mock was reached for denied {method} {path}: {shell_hits!r}")

        operator_allow = request_cases(OPERATOR_ROUTES)
        for method, path, body in operator_allow:
            operator_hits.clear()
            status, headers, payload = raw_request(
                "127.0.0.1", operator_edge, method, path, body
            )
            if status == 404:
                fail(f"operator edge 404 for allowlisted {method} {path}: {payload!r}")
            if not operator_hits:
                fail(
                    f"operator mock was not reached for {method} {path} (status {status}, "
                    f"upstream={headers.get('x-mock-upstream')})"
                )

        operator_deny = [
            ("POST", "/demo/trust/operations", b"{}"),
            ("GET", "/demo/trust/operations/" + ("0" * 64), None),
            ("GET", "/", None),
            ("GET", "/llms.txt", None),
            ("GET", "/static/landing.js", None),
            ("POST", "/static/operator.js", b"{}"),
            ("POST", "/operator", b"{}"),
            ("GET", "/operator/", None),
            ("PUT", "/operator/session", b"{}"),
            ("OPTIONS", "/operator/session", None),
            ("GET", "/operator/applications", None),
            ("POST", "/operator/status", b"{}"),
            ("DELETE", "/operator/operations/" + ("0" * 64), None),
            ("GET", "/operator/clients/x/lifecycle", None),
            ("GET", "/operator/applications/x/lifecycle", None),
            ("POST", "/operator/applications/x/claims/y/dispute-state", b"{}"),
            ("GET", "/operator/disputes/x", None),
            ("POST", "/operator/registration-requests", b"{}"),
            ("GET", "/operator/registration-requests/x/approve", None),
            ("GET", "/operator/registration-requests/x/refuse", None),
            ("GET", "/operator/trust-advisor/simulate", None),
            ("GET", "/operator/trust-advisor/health", None),
            ("GET", "/operator/trust-advisor/shadow-diff", None),
            ("POST", "/operator/oidc/login", b"{}"),
            ("DELETE", "/operator/oidc/login", None),
            ("POST", "/operator/oidc/callback?code=x&state=y", b"{}"),
            ("GET", "/metrics", None),
            ("GET", "/api/v1/token", None),
            ("POST", "/api/v1/token", b"{}"),
            ("POST", "/api/v1/management/applications", b"{}"),
            ("POST", "/demo/contribution/typed-claims", b"{}"),
            ("GET", "/demo/passport/subjects/x/projection", None),
            *(
                (method, path, b"{}" if method == "POST" else None)
                for path in OPERATOR_TUNNEL_ONLY_PATHS
                for method in ("GET", "POST")
            ),
        ]
        for method, path, body in operator_deny:
            operator_hits.clear()
            status, _headers, payload = raw_request(
                "127.0.0.1", operator_edge, method, path, body
            )
            if status != 404:
                fail(
                    f"operator edge should deny {method} {path} with 404, got {status}: {payload!r}"
                )
            if operator_hits:
                fail(f"operator mock was reached for denied {method} {path}: {operator_hits!r}")

        public_allow = request_cases(PUBLIC_ROUTES)
        for method, path, body in public_allow:
            public_hits.clear()
            status, headers, payload = raw_request(
                "127.0.0.1", public_edge, method, path, body
            )
            if status == 404:
                fail(f"public edge 404 for allowlisted {method} {path}: {payload!r}")
            if not public_hits:
                fail(
                    f"public mock was not reached for {method} {path} (status {status}, "
                    f"upstream={headers.get('x-mock-upstream')})"
                )

        # The subject site reaches the API upstream only, for exactly its routes.
        for method, path, body in request_cases([*SUBJECT_DOCUMENT_ROUTES, *subject_api_routes()]):
            api_hits.clear()
            public_hits.clear()
            shell_hits.clear()
            status, headers, payload = raw_request(
                "127.0.0.1", subject_edge, method, path, body
            )
            if status == 404 or not api_hits or public_hits or shell_hits:
                fail(
                    f"subject edge does not forward {method} {path} to the API only "
                    f"(status {status}, upstream={headers.get('x-mock-upstream')}): {payload!r}"
                )
        for method, path, body in [
            ("GET", "/", None),
            ("GET", "/join", None),
            ("GET", "/static/runtime.js", None),
            ("POST", "/api/v1/token", b"{}"),
            ("GET", "/api/v1/subject/logout", None),
            ("POST", "/api/v1/subject/session", b"{}"),
            ("POST", "/api/v1/memberships", b"{}"),
            ("GET", "/api/v1/memberships/00112233445566778899aabbccddeeff", None),
            ("POST", "/api/v1/memberships/x/invitations", b"{}"),
            ("POST", "/api/v1/management/identity/applications/x/provider-routes", b"{}"),
            ("GET", "/operator", None),
            ("GET", "/healthz", None),
        ]:
            api_hits.clear()
            public_hits.clear()
            shell_hits.clear()
            status, _headers, payload = raw_request(
                "127.0.0.1", subject_edge, method, path, body
            )
            if status != 404 or api_hits or public_hits or shell_hits:
                fail(f"subject edge should deny {method} {path} with 404, got {status}: {payload!r}")

        public_deny = [
            ("GET", "/me", None),
            ("POST", "/api/v1/subject/login", b"{}"),
            ("GET", "/api/v1/subject/session", None),
            ("GET", "/api/v1/subject/logout", None),
            ("POST", "/api/v1/subject/session", b"{}"),
            ("GET", "/api/v1/subject/not-a-route", None),
            ("POST", "/api/v1/management/identity/applications/x/provider-routes", b"{}"),
            ("GET", "/workbench", None),
            ("POST", "/workbench", b"{}"),
            ("GET", "/healthz", None),
            ("GET", "/readyz", None),
            ("OPTIONS", "/", None),
            ("POST", "/static/runtime.js", b"{}"),
            ("POST", "/llms.txt", b"{}"),
            ("GET", "/demo/trust", None),
            ("GET", "/demo/contribution/lifecycle-events", None),
            ("POST", "/demo/contribution/typed-claims", b"{}"),
            ("GET", "/demo/passport/subjects/x/projection", None),
            ("GET", "/operator", None),
            ("GET", "/operator/status", None),
            ("POST", "/operator/trust-advisor/simulate", b"{}"),
            ("GET", "/api/v1/token", None),
            ("POST", "/api/v1/token", b"{}"),
            ("GET", "/metrics", None),
            ("GET", "/not-a-route", None),
        ]
        for method, path, body in public_deny:
            public_hits.clear()
            status, headers, payload = raw_request(
                "127.0.0.1", public_edge, method, path, body
            )
            if status != 404:
                fail(
                    f"public edge should deny {method} {path} with 404, got {status}: {payload!r}"
                )
            if public_hits:
                fail(f"public mock was reached for denied {method} {path}: {public_hits!r}")
            if PUBLIC_DENY_MESSAGE.encode() not in payload:
                fail(f"public edge denial for {method} {path} lacks the friendly message")
            if headers.get("content-type") != "text/html; charset=utf-8":
                fail(f"public edge denial for {method} {path} is not the HTML page")

        oversized = b"a" * 1_048_577
        api_hits.clear()
        status, _headers, _payload = raw_request(
            "127.0.0.1", api_edge, "POST", "/api/v1/token", oversized
        )
        if status != 413:
            fail(f"API edge oversized body returned {status}, expected 413")
        if api_hits:
            fail("API mock received an oversized body the edge should have refused")
    finally:
        if proc is not None:
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)
        api_mock.shutdown()
        shell_mock.shutdown()
        operator_mock.shutdown()
        public_mock.shutdown()
        shutil.rmtree(tmp, ignore_errors=True)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--static", action="store_true", help="compare the files only; no Docker")
    static_only = parser.parse_args().static
    try:
        static_caddy_contract()
        if not static_only:
            http_caddy_contract()
    except Refused as error:
        print(f"DEVELOPMENT_EDGE_ROUTE_CONTRACT_REFUSED: {error}", file=sys.stderr)
        return 1
    print(f"DEVELOPMENT_EDGE_ROUTE_CONTRACT{'_STATIC' if static_only else ''}_OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
