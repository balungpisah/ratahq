#!/usr/bin/env python3
"""Run every code block an integrator can copy, and refuse one that would not work.

The documents are the SDK READMEs, `skills/*/SKILL.md`, `llms-full.txt` and `GETTING-STARTED.md`.
Each fenced block is taken as written and really executed: JavaScript, Python and Elixir against
the SDK in this repository, shell with the real `curl`, `ratahq-consumer` and `ratahq-cli`. A
local stand-in server answers with the contract's own examples, and with an abstaining trust
opinion, so an example that reads a field from the wrong place fails. Every request it receives
must be valid for the published contract and be recorded in `documented-requests.jsonl`, which the
`ratahq-api` test `every_documented_request_is_well_formed` sends to the real router.

Nothing is skipped: a block this file does not know how to run is refused.

Usage: check.py [--write]    (--write records the requests again after an example changed)
Needs node, openssl, curl, scripts/requirements.txt, `ratahq-consumer` and `ratahq-cli` on PATH,
and docker for Elixir (or `mix`, used when installed, after `mix deps.get` in `sdk/elixir`).
"""

from __future__ import annotations

import argparse
import http.server
import json
import os
import pathlib
import re
import shutil
import ssl
import subprocess
import sys
import tempfile
import threading
import urllib.parse
from dataclasses import dataclass

from jsonschema import Draft202012Validator
from referencing import Registry, Resource

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]
CONTRACT = REPO / "api/production-consumer-v1"
DOCUMENTS = [
    *sorted(REPO.glob("sdk/*/README.md")),
    *sorted(REPO.glob("skills/*/SKILL.md")),
    REPO / "engine/ratahq-shell/static/llms-full.txt",
    CONTRACT / "GETTING-STARTED.md",
]
HANDLE = "0123456789abcdef0123456789abcdef"
GRANT = "owner-grant-example-0001"
CLAIM = "example%3A%2F%2Fmember%2Falex%2Fevent%2F3"
KEY = "4f9c2d7ab1e8063f5a9cde7014b8f26d"
TOKEN = "rt1_" + "ab" * 32
SEED = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
ASSERTION = "eyJhbGciOiJFZERTQSJ9.eyJpc3MiOiJjbGllbnQtZXhhbXBsZSJ9.c2lnbmF0dXJl"

RECORDED = REPO / "engine/ratahq-api/src/consumer/documented-requests.jsonl"
SETTLED = {"idempotency_key": KEY, "client_assertion": ASSERTION, "signature_hex": "0" * 128}
RECORDED_HEADERS = {
    "authorization",
    "content-type",
    "expected-participation-epoch",
    "idempotency-key",
    "owner-presentation-grant-id",
}

# What a reader puts in place of each `<...>` outside the SDK languages. One that is not listed
# is refused, so a placeholder always has a stated meaning.
PLACEHOLDERS = {
    "<client_id>": "client-example",
    "<key_id>": "key-example-1",
    "<assertion>": ASSERTION,
    "<jwt>": ASSERTION,
    "<43-char unpadded base64url 32-byte Ed25519 seed>": SEED,
    "<43-char unpadded base64url 32-byte Ed25519 private seed>": SEED,
    "rt1_<64 hex>": TOKEN,
    "rt1_<64 lowercase hex>": TOKEN,
    "<unix>": "1796562300",
    "<32-char CSPRNG hex>": KEY,
    "<fresh key>": KEY,
    "<grant id>": GRANT,
    "<membership handle>": HANDLE,
    "<membership-handle>": HANDLE,
    "<epoch>": "1",
    "<start>": "1700000000",
    "<end>": "1800000000",
    "<recipient id>": "app-consumer",
    "<url-encoded recipient id>": "app-consumer",
    "<url-encoded-claim>": CLAIM,
}


class Refused(Exception):
    pass


@dataclass
class Block:
    document: str
    line: int
    language: str
    code: str
    before: str

    def __str__(self) -> str:
        return f"{self.document}:{self.line}"


def blocks(path: pathlib.Path) -> list[Block]:
    """Every fenced block of the document, without its own indentation."""
    found: list[Block] = []
    lines = path.read_text(encoding="utf-8").splitlines()
    opened: tuple[int, str, str] | None = None
    for number, text in enumerate(lines):
        fence = re.match(r"^(\s*)```(.*)$", text)
        if not fence:
            continue
        if opened is None:
            opened = (number, fence[1], fence[2].strip())
            continue
        start, indent, language = opened
        code = [line.removeprefix(indent) for line in lines[start + 1 : number]]
        found.append(
            Block(
                str(path.relative_to(REPO)),
                start + 1,
                language,
                "\n".join(code) + "\n",
                "\n".join(lines[:start]),
            )
        )
        opened = None
    if opened is not None:
        raise Refused(f"{path}:{opened[0] + 1}: the code block never ends")
    if not found:
        raise Refused(f"{path}: no code block was found")
    return found


def fill(text: str) -> str:
    for placeholder in sorted(PLACEHOLDERS, key=len, reverse=True):
        text = text.replace(placeholder, PLACEHOLDERS[placeholder])
    unknown = re.search(r"<[A-Za-z0-9][^<>\n]*>", text)
    if unknown:
        raise Refused(f"{unknown[0]} has no value in PLACEHOLDERS")
    return text


class Contract:
    def __init__(self) -> None:
        self.openapi = json.loads((CONTRACT / "openapi.json").read_text(encoding="utf-8"))
        schemas = {
            path.name: json.loads(path.read_text(encoding="utf-8"))
            for path in (CONTRACT / "schemas").glob("*.json")
        }
        resources = [(f"schemas/{name}", Resource.from_contents(s)) for name, s in schemas.items()]
        resources += [(s["$id"], Resource.from_contents(s)) for s in schemas.values()]
        document = {"$schema": Draft202012Validator.META_SCHEMA["$id"], **self.openapi}
        resources.append(("urn:openapi", Resource.from_contents(document)))
        self.registry = Registry().with_resources(resources)

    def resolve(self, node: dict) -> dict:
        while node.get("$ref", "").startswith("#/"):
            target: dict = self.openapi
            for part in node["$ref"][2:].split("/"):
                target = target[part.replace("~1", "/").replace("~0", "~")]
            node = target
        return node

    def problem(self, schema: dict, value: object) -> str | None:
        if schema.get("$ref", "").startswith("#/"):
            schema = {"$ref": "urn:openapi" + schema["$ref"]}
        error = next(Draft202012Validator(schema, registry=self.registry).iter_errors(value), None)
        return error and f"{error.json_path}: {error.message}"

    def operation(self, method: str, target: str) -> tuple[str, dict, dict[str, str]]:
        path = target.partition("?")[0]
        if not path.startswith("/api/v1/"):
            raise Refused(f"{method} {path} is not under /api/v1")
        segments = path.removeprefix("/api/v1").split("/")
        matches = []
        for template, item in self.openapi["paths"].items():
            names = template.split("/")
            if method.lower() not in item or len(names) != len(segments):
                continue
            values, literal = {}, 0
            for name, segment in zip(names, segments, strict=True):
                if name.startswith("{"):
                    values[name[1:-1]] = urllib.parse.unquote(segment)
                elif name == segment:
                    literal += 1
                else:
                    break
            else:
                matches.append((literal, template, item[method.lower()], values))
        if not matches:
            raise Refused(f"{method} {path} is not an operation of the contract")
        _, template, operation, values = max(matches, key=lambda match: match[0])
        return template, operation, values

    def check_request(self, request: dict) -> None:
        method, target = request["method"], request["target"]
        template, operation, values = self.operation(method, target)
        where = f"{method} {template}"
        headers = {name.lower(): value for name, value in request["headers"]}
        query = urllib.parse.parse_qsl(target.partition("?")[2], strict_parsing="?" in target)
        given = {"path": values, "query": dict(query), "header": headers}
        if len(given["query"]) != len(query):
            raise Refused(f"{where} repeats a query parameter")
        parameters = [self.resolve(parameter) for parameter in operation.get("parameters", [])]
        for parameter in parameters:
            place, name = parameter["in"], parameter["name"]
            value = given[place].get(name.lower() if place == "header" else name)
            if value is None:
                if parameter.get("required"):
                    raise Refused(f"{where} lacks the required {place} parameter {name}")
                continue
            schema = parameter["schema"]
            kind = self.resolve(schema).get("type")
            typed = int(value) if kind == "integer" and value.isdecimal() else value
            typed = value.split(",") if kind == "array" else typed
            if problem := self.problem(schema, typed):
                raise Refused(f"{where} {place} parameter {name}: {problem}")
        unknown = given["query"].keys() - {p["name"] for p in parameters if p["in"] == "query"}
        if unknown:
            raise Refused(f"{where} has no query parameter {', '.join(sorted(unknown))}")
        takes_key = any(p["name"].lower() == "idempotency-key" for p in parameters)
        if "idempotency-key" in headers and not takes_key:
            raise Refused(f"{where} takes no Idempotency-Key")
        security = operation.get("security", self.openapi.get("security", []))
        if security and not re.fullmatch(
            r"Bearer rt1_[0-9a-f]{64}", headers.get("authorization", "")
        ):
            raise Refused(f"{where} lacks a bearer token")
        body = operation.get("requestBody")
        if body is None:
            if request["body"]:
                raise Refused(f"{where} takes no body")
            return
        if headers.get("content-type") != "application/json":
            raise Refused(f"{where} must be sent as application/json")
        try:
            value = json.loads(request["body"])
        except json.JSONDecodeError as error:
            raise Refused(f"{where} body is not JSON: {error}") from None
        if problem := self.problem(body["content"]["application/json"]["schema"], value):
            raise Refused(f"{where} body: {problem}")

    def answer(self, template: str, operation: dict) -> dict:
        """A documented success. A trust opinion abstains and access is due for renewal, the cases an
        example must handle."""
        if template == "/passport/trust-opinion":
            return fixture("trust-opinion-response-no-platform-attestation")
        if template == "/access":
            return fixture("access-response-due")
        content = self.resolve(operation["responses"]["200"])["content"]["application/json"]
        if example := first_example(content):
            return example
        reference = self.resolve(content["schema"]).get("$ref") or content["schema"].get("$ref", "")
        stem = reference.removeprefix("schemas/").removesuffix(".schema.json")
        if stem and (CONTRACT / f"fixtures/positive/{stem}.json").is_file():
            return fixture(stem)
        return {}


def recorded(example: str, request: dict) -> dict:
    """The request with what differs on every run (keys, signatures) replaced by fixed values."""
    headers = {name: value for name, value in request["headers"] if name in RECORDED_HEADERS}
    if "idempotency-key" in headers:
        headers["idempotency-key"] = KEY
    body = json.loads(request["body"]) if request["body"] else None

    def settle(value: object) -> None:
        if not isinstance(value, dict):
            return
        for name, item in value.items():
            if name in ("signature_sha256", "content_digest"):
                value[name] = "sha256:" + "0" * 64
            elif name in SETTLED:
                value[name] = SETTLED[name]
            settle(item)

    settle(body)
    return {
        "example": example,
        "method": request["method"],
        "target": request["target"],
        "headers": dict(sorted(headers.items())),
        "body": body,
    }


def fixture(name: str) -> dict:
    path = CONTRACT / f"fixtures/positive/{name}.json"
    return json.loads(path.read_text(encoding="utf-8"))


def first_example(content: dict) -> dict | None:
    if "example" in content:
        return content["example"]
    return next((item["value"] for item in content.get("examples", {}).values()), None)


class StandIn:
    """Answers contract requests over TLS and keeps what it received."""

    def __init__(self, contract: Contract, work: pathlib.Path) -> None:
        self.received: list[dict] = []
        self.ca = work / "edge-root.crt"
        certificate, key = self.certificate(work)
        received = self.received

        class Handler(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def serve(self) -> None:
                body = self.rfile.read(int(self.headers.get("content-length", 0)))
                request = {
                    "method": self.command,
                    "target": self.path,
                    "headers": [[name.lower(), value] for name, value in self.headers.items()],
                    "body": body.decode("utf-8"),
                }
                received.append(request)
                try:
                    template, operation, _ = contract.operation(self.command, self.path)
                    status, answer = 200, contract.answer(template, operation)
                    if template == "/token":
                        answer = {**answer, "access_token": TOKEN, "expires_at": 4_000_000_000}
                    if template.startswith("/memberships"):
                        answer["result"]["membership_handle"] = HANDLE
                except Refused as error:
                    status, answer = 404, {"code": "not-found", "detail": str(error)}
                content = json.dumps(answer).encode()
                self.send_response(status)
                self.send_header("content-type", "application/json")
                self.send_header("content-length", str(len(content)))
                self.send_header("connection", "close")
                self.end_headers()
                self.wfile.write(content)

            do_GET = do_POST = serve

            def log_message(self, *_: object) -> None:
                pass

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(certificate, key)
        self.server.socket = context.wrap_socket(
            self.server.socket, server_side=True, do_handshake_on_connect=False
        )
        self.origin = f"https://localhost:{self.server.server_port}"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def certificate(self, work: pathlib.Path) -> tuple[pathlib.Path, pathlib.Path]:
        """A private root, as a deployment has, and the server certificate it signed."""
        leaf, key, request = work / "edge.crt", work / "edge.key", work / "edge.csr"
        root_key, extensions = work / "root.key", work / "edge.ext"
        extensions.write_text("subjectAltName=DNS:localhost\nbasicConstraints=CA:FALSE\n")
        new_key = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes"]
        for command in (
            ["req", "-x509", *new_key, "-days", "2", "-subj", "/CN=example root",
             "-keyout", root_key, "-out", self.ca],
            ["req", *new_key, "-subj", "/CN=localhost", "-keyout", key, "-out", request],
            ["x509", "-req", "-in", request, "-CA", self.ca, "-CAkey", root_key,
             "-CAcreateserial", "-days", "2", "-extfile", extensions, "-out", leaf],
        ):  # fmt: skip
            subprocess.run(["openssl", *command], check=True, capture_output=True)
        return leaf, key

    def take(self) -> list[dict]:
        taken = self.received[:]
        self.received.clear()
        return taken


class Runner:
    def __init__(self, contract: Contract, work: pathlib.Path) -> None:
        self.contract = contract
        self.stand_in = StandIn(contract, work)
        self.credential = {"client_id": "client-example", "key_id": "key-example-1", "seed": SEED}
        self.work = work
        self.count = 0

    def directory(self, code: str) -> pathlib.Path:
        """A fresh working directory holding the files the examples say a reader has."""
        self.count += 1
        path = self.work / f"example-{self.count}"
        path.mkdir()
        self.json(path / "service-credential.json", self.credential)
        # An example that creates the credential must not find one already there.
        if not re.search(r"Credentials\.save\(|key generate", code):
            self.json(path / "consumer.json", self.credential)
        paths = self.contract.openapi["paths"]
        for name, template in (
            ("claim.json", "/contribution/typed-claims"),
            ("event.json", "/contribution/lifecycle-events"),
            ("opinion.json", "/passport/trust-opinion"),
        ):
            content = paths[template]["post"]["requestBody"]["content"]["application/json"]
            self.json(path / name, first_example(content) or fixture("trust-opinion-request"))
        record = fixture("evidence-record-request-event")
        unsigned = {"kind": record["record"]["kind"], "content": record["record"]["wire"]["content"]}
        for name in ("provenance", "authority", "protected_references", "retention"):
            unsigned[name] = record[name]
        self.json(path / "record.json", unsigned)
        shutil.copy(self.stand_in.ca, path / "edge-root.crt")
        (path / "sdk").symlink_to(REPO / "sdk")
        return path

    @staticmethod
    def json(path: pathlib.Path, value: object) -> None:
        path.touch(mode=0o600)
        path.write_text(json.dumps(value), encoding="utf-8")

    def point(self, code: str, directory: pathlib.Path | str) -> str:
        """The example with its deployment's names replaced by the stand-in's."""
        for name, value in (
            ("https://ratahq.internal", self.stand_in.origin),
            ("/run/secrets/ratahq-consumer.json", f"{directory}/service-credential.json"),
            ("/etc/ratahq/edge-root.crt", f"{directory}/edge-root.crt"),
        ):
            code = code.replace(name, value)
        return code

    def execute(self, command: list, directory: pathlib.Path, **environment: str) -> None:
        ca = str(self.stand_in.ca)
        done = subprocess.run(
            [str(part) for part in command],
            cwd=directory,
            env={
                **os.environ,
                "ORIGIN": self.stand_in.origin,
                "TOKEN": TOKEN,
                "MEMBERSHIP_IDEMPOTENCY_KEY": KEY,
                "MEMBERSHIP_HANDLE": HANDLE,
                "GRANT_ID": GRANT,
                "CURL_CA_BUNDLE": ca,
                "NODE_EXTRA_CA_CERTS": ca,
                "SSL_CERT_FILE": ca,
                "RATAHQ_EDGE_ROOT": ca,
                **environment,
            },
            capture_output=True,
            text=True,
            timeout=600,
            check=False,
        )
        if done.returncode != 0:
            tail = (done.stdout + done.stderr).strip().splitlines()[-12:]
            raise Refused("it fails when run:\n    " + "\n    ".join(tail))

    def javascript(self, block: Block) -> None:
        directory = self.directory(block.code)
        package = directory / "node_modules/@ratahq/consumer-sdk"
        package.parent.mkdir(parents=True)
        package.symlink_to(REPO / "sdk/typescript")
        runner = shutil.copy(HERE / "run-example.mjs", directory)
        example = directory / "example.mjs"
        example.write_text(self.point(block.code, directory), encoding="utf-8")
        self.execute(["node", runner, example], directory)

    def python(self, block: Block) -> None:
        directory = self.directory(block.code)
        example = directory / "example.py"
        example.write_text(self.point(block.code, directory), encoding="utf-8")
        self.execute(
            [sys.executable, HERE / "run_example.py", example],
            directory,
            PYTHONPATH=str(REPO / "sdk/python"),
        )

    def elixir(self, document: list[Block]) -> None:
        """One document's blocks together: later ones use names bound by earlier ones."""
        directory = self.directory("")
        shutil.copy(HERE / "run-examples.exs", directory)
        host = shutil.which("mix") is not None
        inside = directory if host else "/work"
        names = []
        for number, block in enumerate(document):
            names.append(f"example-{number}.exs")
            (directory / names[-1]).write_text(self.point(block.code, inside), encoding="utf-8")
        if host:
            run = f'cd "{directory}" && elixir -pa "$OLDPWD/_build/dev/lib/*/ebin"'
            script = f"mix compile >/dev/null && {run} run-examples.exs {' '.join(names)}"
            self.execute(["bash", "-ec", script], REPO / "sdk/elixir")
            return
        workflow = (REPO / ".github/workflows/verification.yml").read_text(encoding="utf-8")
        image = re.search(r"elixir:[0-9.]+@sha256:[0-9a-f]{64}", workflow)
        if image is None:
            raise Refused("verification.yml names no pinned Elixir image")
        script = (
            "cp -R /source/lib /source/mix.exs /source/mix.lock /tmp/app/ && cp -pRL /given/. /work/"
            " && cd /tmp/app && mix local.hex 2.5.1 --force && mix deps.get --check-locked"
            " && mix compile && cd /work"
            f" && elixir -pa '/tmp/app/_build/dev/lib/*/ebin' run-examples.exs {' '.join(names)}"
        )
        (directory / "sdk").unlink()
        self.execute(
            ["docker", "run", "--rm", "--network", "host",
             "-v", f"{REPO}/sdk/elixir:/source:ro", "-v", f"{directory}:/given:ro",
             "--tmpfs", "/work:mode=1777", "-e", f"MEMBERSHIP_HANDLE={HANDLE}",
             "-e", f"GRANT_ID={GRANT}", image[0],
             "sh", "-ec", "mkdir /tmp/app && " + script],
            directory,
        )  # fmt: skip

    def shell(self, block: Block) -> None:
        directory = self.directory(block.code)
        tools = directory / "tools"
        tools.mkdir()
        # Installing the skill needs the network; what the line promises is that it exists here.
        npx = tools / "npx"
        npx.write_text(
            "#!/bin/sh\n"
            '[ "$1 $2 $3 $4" = "skills add balungpisah/ratahq --skill" ] || exit 1\n'
            f'[ -f "{REPO}/skills/$5/SKILL.md" ]\n'
        )
        npx.chmod(0o755)
        if "ratahq-cli" in block.code:
            self.advisor_files(directory)
        code = re.sub(r"(?m)^\s*#.*\n", "", block.code)
        self.execute(
            ["bash", "-euo", "pipefail", "-c", self.point(fill(code), directory)],
            directory,
            PATH=f"{tools}:{os.environ['PATH']}",
        )

    def advisor_files(self, directory: pathlib.Path) -> None:
        shutil.copy(
            REPO / "engine/ratahq-cli/tests/fixtures/trust-worked-vector.json",
            directory / "area-request.json",
        )
        health = json.loads(
            subprocess.run(
                ["ratahq-cli", "trust-health", "--input", "area-request.json"],
                cwd=directory, check=True, capture_output=True, text=True,
            ).stdout
        )  # fmt: skip
        self.json(directory / "params.json", health["parameters"])
        self.json(
            directory / "proposal.json",
            {
                "schema_version": "ratahq-trust-proposal/1",
                "proposal_id": "proposal-example",
                "advisor_identity": "example",
                "created_at_unix_seconds": 1796562000,
                "base_parameter_digest": health["parameter_digest"],
                "proposed_parameters": health["parameters"],
                "observed_anomalies": [],
                "rationale": "example",
                "expected_fairness_impact": "none",
                "expected_security_impact": "none",
                "risk_notes": [],
            },
        )

    def http(self, block: Block) -> None:
        head, _, body = fill(block.code).partition("\n\n")
        start, *fields = head.splitlines()
        method, target, version = start.split(" ")
        if version.strip() != "HTTP/1.1":
            raise Refused(f"{start} is not an HTTP request line")
        headers = [[name.lower(), value.strip()] for name, _, value in
                   (field.partition(":") for field in fields)]  # fmt: skip
        self.stand_in.received.append(
            {"method": method, "target": target, "headers": headers, "body": body.strip()}
        )

    def document(self, block: Block) -> None:
        """A JSON block: a credential file, the answer to the request before it, or a body."""
        try:
            value = json.loads(fill(block.code))
        except json.JSONDecodeError as error:
            raise Refused(f"it is not JSON: {error}") from None
        if set(value) == {"client_id", "key_id", "seed"}:
            directory = self.directory("")
            self.json(directory / "written.json", value)
            code = "from ratahq_consumer import Credential\nCredential.load('written.json')\n"
            self.execute(
                [sys.executable, "-c", code], directory, PYTHONPATH=str(REPO / "sdk/python")
            )
            return
        request = re.findall(r"\b(GET|POST) \"?(?:\$ORIGIN)?(/api/v1/[^\s\"`?]+)", block.before)
        if not request:
            raise Refused("no request before it says what this JSON is")
        method, target = request[-1]
        _, operation, _ = self.contract.operation(method, target)
        introduction = block.before.rstrip().splitlines()[-1]
        if re.match(r"\s*(Response|Success)\b", introduction):
            content = self.contract.resolve(operation["responses"]["200"])["content"]
            if problem := self.contract.problem(content["application/json"]["schema"], value):
                raise Refused(f"{method} {target} does not answer this: {problem}")
            return
        known = {
            "Idempotency-Key": KEY,
            "Owner-Presentation-Grant-Id": GRANT,
            "Expected-Participation-Epoch": "1",
        }
        headers = [["authorization", f"Bearer {TOKEN}"], ["content-type", "application/json"]]
        for parameter in map(self.contract.resolve, operation.get("parameters", [])):
            if parameter["in"] == "header" and parameter.get("required"):
                headers.append([parameter["name"].lower(), known[parameter["name"]]])
        self.stand_in.received.append(
            {"method": method, "target": target, "headers": headers, "body": json.dumps(value)}
        )

    def assertion(self, block: Block) -> None:
        """The described assertion has the members, and the fixed values, of a real one."""
        sys.path.insert(0, str(REPO / "sdk/python"))
        from ratahq_consumer import Credential, mint_client_assertion

        directory = self.directory("")
        credential = Credential.load(directory / "service-credential.json")
        minted = mint_client_assertion(credential, "https://localhost/api/v1/token")
        text = re.sub(r'"<[^"\n]*>"', '"described"', block.code)
        text = re.sub(r"<[^<>\n]*>", "1", text)
        for name, part in zip(("header", "payload"), minted.split("."), strict=False):
            found = re.search(rf"^{name}\s*[:=]\s*", text, re.MULTILINE)
            if found is None:
                raise Refused(f"it shows no assertion {name}")
            described, _ = json.JSONDecoder().raw_decode(text[found.end() :])
            real = json.loads(base64url(part))
            if set(described) != set(real):
                raise Refused(f"{name} has {sorted(described)}, a real one {sorted(real)}")
            for member, value in described.items():
                if value not in ("described", 1) and value != real[member]:
                    raise Refused(f"{name}.{member} is {value!r}, a real one {real[member]!r}")


def base64url(text: str) -> bytes:
    import base64

    return base64.urlsafe_b64decode(text + "=" * (-len(text) % 4))


LANGUAGES = {
    "js": Runner.javascript,
    "ts": Runner.javascript,
    "python": Runner.python,
    "elixir": Runner.elixir,
    "sh": Runner.shell,
    "http": Runner.http,
    "json": Runner.document,
    "text": Runner.assertion,
    "": Runner.assertion,
}


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    arguments = parser.parse_args()
    refusals: list[str] = []
    captured: list[dict] = []
    ran = 0
    with tempfile.TemporaryDirectory(prefix="ratahq-documented-examples.") as name:
        contract = Contract()
        runner = Runner(contract, pathlib.Path(name).resolve())

        def attempt(document: str, label: str, run) -> None:
            try:
                run()
                failure = None
            except Refused as error:
                failure = str(error)
            for request in runner.stand_in.take():
                try:
                    contract.check_request(request)
                    captured.append(recorded(document, request))
                except Refused as error:
                    refusals.append(f"{label}: {error}")
            if failure:
                refusals.append(f"{label}: {failure}")

        for path in DOCUMENTS:
            elixir = []
            for block in blocks(path):
                run = LANGUAGES.get(block.language)
                if run is None:
                    refusals.append(f"{block}: nothing runs a {block.language!r} block")
                elif run is Runner.elixir:
                    elixir.append(block)
                else:
                    attempt(block.document, str(block), lambda run=run, block=block: run(runner, block))
                ran += 1
            if elixir:
                label = f"{elixir[0].document} (Elixir)"
                attempt(elixir[0].document, label, lambda elixir=elixir: runner.elixir(elixir))
    if refusals:
        print("\n".join(refusals), file=sys.stderr)
        raise SystemExit(f"DOCUMENTED_EXAMPLES_REFUSED ({len(refusals)} faults in {ran} blocks)")
    lines = "".join(json.dumps(request) + "\n" for request in captured)
    if arguments.write:
        RECORDED.write_text(lines, encoding="utf-8")
    elif lines != RECORDED.read_text(encoding="utf-8"):
        raise SystemExit(
            f"DOCUMENTED_EXAMPLES_REFUSED: the examples no longer send what {RECORDED.name} records;"
            " run scripts/production-consumer/documented-examples/check.py --write"
        )
    print(f"DOCUMENTED_EXAMPLES_RUN ({ran} blocks, {len(captured)} requests)")


if __name__ == "__main__":
    main()
