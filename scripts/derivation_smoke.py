#!/usr/bin/env python3
"""Repeatable platform-neutral consumer and admitted-evidence reference journey.

Uses disposable PostgreSQL and real ratahq-api/ratahq-consumer processes: trusted
provisioning, independent application credentials, typed claims, owner consent,
consent withdrawal/revision replay, identity fences, signed evidence admission,
positive reliability and exact-prior-snapshot room moderation. --foreign-sources adds
up to eight applications with their own accounts and checks that none is readable
through the first application.

Evidence admission, lifecycle/erasure, roster publication and grouping signing use
the custody-backed offline operator commands with the server stopped. The journey
never reads a governor signing seed. Fixture evidence authors have their own keys
explicitly established in the governed catalog; workload authentication is not
human consent. It does not request a trust opinion.

Requires built API/consumer binaries, psql, an empty disposable PostgreSQL database,
and Python cryptography. Runtime and migration roles may be separate.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from urllib.parse import unquote, urlsplit
from urllib.request import Request, urlopen
from urllib.error import HTTPError

REPO = Path(__file__).resolve().parent.parent
ENGINE = REPO / "engine"

TENANT = "tenant-local-demo"
APPLICATION = "application-local-demo"
SUBJECT = "subject-smoke-1"
ROOM_ID = "room-smoke-1"
ASSERTION_TYPE = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer"


def fail(message: str) -> None:
    print(f"DERIVATION_SMOKE_REFUSED: {message}", file=sys.stderr)
    sys.exit(1)


def note(message: str) -> None:
    print(message, file=sys.stderr)


def digest(content: object) -> str:
    """`sha256:<hex>` over the canonical struct-ordered JSON — serde_json::to_vec parity."""
    encoded = json.dumps(content, separators=(",", ":")).encode()
    return "sha256:" + hashlib.sha256(encoded).hexdigest()


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sign(seed_bytes: bytes, message: bytes) -> bytes:
    try:
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
    except ImportError:
        fail("the cryptography package is required for signing")
        raise
    key = Ed25519PrivateKey.from_private_bytes(seed_bytes)
    return key.sign(message)


def sign_json_hex(seed_hex: str, content: object) -> tuple[str, str]:
    """Returns (signature_hex, signature_sha256) over canonical content bytes."""
    encoded = json.dumps(content, separators=(",", ":")).encode()
    signature = sign(bytes.fromhex(seed_hex), encoded)
    return signature.hex(), "sha256:" + hashlib.sha256(signature).hexdigest()


def b64url(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def credential_seed(credential: dict) -> bytes:
    """Credential `seed` is base64url (no padding) per ratahq-consumer-client Credential."""
    encoded = credential["seed"]
    return base64.urlsafe_b64decode(encoded + "=" * (-len(encoded) % 4))


def client_assertion(credential: dict, audience: str) -> str:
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
    signature = sign(credential_seed(credential), signing_input)
    return f"{header}.{claims}.{b64url(signature)}"


def post(
    url: str,
    body: object,
    token: str | None,
    headers: dict[str, str] | None = None,
) -> tuple[int, dict]:
    request = Request(
        url,
        data=json.dumps(body).encode(),
        method="POST",
        headers={"content-type": "application/json"},
    )
    if token is not None:
        request.add_header("authorization", f"Bearer {token}")
    for name, value in (headers or {}).items():
        request.add_header(name, value)
    try:
        response = urlopen(request, timeout=30)
        return response.status, json.loads(response.read().decode() or "null")
    except HTTPError as error:
        return error.code, json.loads(error.read().decode() or "null")


def expect(label: str, status: int, body: dict, expected_status: int, code: str | None = None):
    if status != expected_status:
        fail(f"{label}: expected {expected_status}, got {status}: {json.dumps(body)[:400]}")
    if code is not None and body.get("code") != code:
        fail(f"{label}: expected problem code {code}, got {json.dumps(body)[:400]}")


def reliability_key(source_handle: str) -> dict:
    return {
        "source_continuity": source_handle,
        "assessment_meaning": "observation",
        "direction": "favorable",
        "context_id": "context-smoke-1",
        "vocabulary_pack_id": "vocabulary-smoke-1",
        "vocabulary_pack_version": 1,
        "mapping_set_id": "mapping-smoke-1",
        "mapping_set_version": 1,
        "outcome_type": "outcome-type-smoke-1",
        "protocol_id": "protocol-smoke-1",
        "calculation_epoch": 1,
    }


def declaration(source_handle: str, declared_at: int) -> dict:
    content = {
        "protocol_id": "protocol-smoke-1",
        "declared_at_unix_seconds": declared_at,
        "source_continuity": source_handle,
        "assessment_meaning": "observation",
        "direction": "favorable",
        "context": {
            "context_id": "context-smoke-1",
            "vocabulary_pack_id": "vocabulary-smoke-1",
            "vocabulary_pack_version": 1,
        },
        "mapping_set_id": "mapping-smoke-1",
        "mapping_set_version": 1,
        "outcome_type": "outcome-type-smoke-1",
        "assessment_id": "assessment-smoke-1",
        "assessment_digest": "sha256:" + "a1" * 32,
        "outcome_id": "outcome-smoke-1",
        "outcome_digest": "",
        "resolution_id": "resolution-smoke-1",
        "resolution_digest": "",
        "canonical_dependency": "upstream-smoke-1",
        "predeclared_binary_interpretation": True,
        "maturity_horizon_seconds": 60,
        "mature_unresolved_trials_count_toward_coverage": True,
        "adequate_authority": True,
        "treatment_recorded": True,
        "confounding_bounded": True,
        "censoring_bounded": True,
        "positivity_adequate": True,
        "selective_resolution_bounded": True,
        "contest_stable": True,
        "context_protocol_authority_stable": True,
        "passport_output_independent": True,
        "current_event_independent": True,
        "sensitivity_stable": True,
    }
    return {
        "schema_version": "ratahq-trial-eligibility-declaration/3",
        "content": content,
        "content_digest": registration_digest(content),
    }

def registration_digest(content: dict) -> str:
    """The declaration's prospective-registration digest: the bound record digests
    (outcome/resolution id+digest) are excluded by design, and the signed projection
    serializes the schema constant first — serde_json::to_vec field order."""
    prospective = {"schema": "ratahq-trial-eligibility-declaration/3"}
    for field in (
        "protocol_id",
        "declared_at_unix_seconds",
        "source_continuity",
        "assessment_meaning",
        "direction",
        "context",
        "mapping_set_id",
        "mapping_set_version",
        "outcome_type",
        "assessment_id",
        "assessment_digest",
        "canonical_dependency",
        "predeclared_binary_interpretation",
        "maturity_horizon_seconds",
        "mature_unresolved_trials_count_toward_coverage",
        "adequate_authority",
        "treatment_recorded",
        "confounding_bounded",
        "censoring_bounded",
        "positivity_adequate",
        "selective_resolution_bounded",
        "contest_stable",
        "context_protocol_authority_stable",
        "passport_output_independent",
        "current_event_independent",
        "sensitivity_stable",
    ):
        prospective[field] = content[field]
    return digest(prospective)

def catalog(now: int) -> dict:
    """The governed serving material for runtime.json — no request can reach it."""
    early, late = now - 3_600, now + 3_600
    parameters_content = {
        "parameter_set_id": "consumer-smoke-derivation",
        "version": 1,
        "prior_family": "contextual-beta",
        "prior_strength": "2",
        "baseline_mode": "local-neutral",
        "context_baseline": "1/2",
        "lower_tail_probability": "1/20",
        "central_interval_tail_probability": "1/40",
        "wilson_z_squared": "2401/625",
        "minimum_eligible_trials": 1,
        "minimum_effective_clusters": 1,
        # Rational serializes canonically (denominator 1 drops the "/1"), so the digest
        # only binds content already written in canonical form.
        "minimum_favorable_support": "0",
        "minimum_adverse_support": "0",
        "maximum_interval_width": "1",
        "minimum_mature_resolution_rate": "0",
        "caps": {
            "individual": "1",
            "dependency": "1",
            "reciprocal_group": "1",
            "principal": "1",
            "control_group": "1",
        },
        "reliability_bonus_ceiling": "1",
        "stewardship_bonus_ceiling": "0",
        "maximum_mapping_hops": 1,
        "quantile_decimal_places": 6,
        "quantile_max_iterations": 128,
    }
    policy_content = {
        "policy_id": "policy-smoke-1",
        "version": 1,
        "application_id": APPLICATION,
        "room_id": ROOM_ID,
        "supported_event_types": ["typed-vote"],
        "ordering_threshold": "0",
        "collapse_threshold": "1",
        "review_queue_threshold": "1/2",
        "presentation": "standard",
        "workflow": "collapse-and-review",
        "newcomer_baseline": "1",
        "maximum_total_multiplier": "2",
        "effective_at_unix_seconds": early,
        "expires_at_unix_seconds": late,
    }
    return {
        "parameter_sets": [
            {
                "application_id": APPLICATION,
                "parameters": {
                    "schema_version": "ratahq-passport-derivation-parameters/3",
                    "content": parameters_content,
                    "content_digest": digest(parameters_content),
                },
            }
        ],
        "rooms": [
            {
                "declaration": {
                    "schema_version": "ratahq-room-context-declaration/1",
                    "declaration_id": "declaration-smoke-1",
                    "application_id": APPLICATION,
                    "room_id": ROOM_ID,
                    "notice_version": "notice-smoke-1",
                    "discoverability": "listed",
                    "primary_context": {
                        "schema_version": "ratahq-context-descriptor/1",
                        "context_id": "context-smoke-1",
                        "vocabulary_pack_id": "vocabulary-smoke-1",
                        "vocabulary_pack_version": 1,
                        "concept_id": "concept-smoke-1",
                        "purposes": ["moderation"],
                        "mapping_path": [],
                    },
                    "secondary_contexts": [],
                    "supported_event_types": ["typed-vote"],
                    "visibility_default": "application-local",
                    "portability_default": "application-local",
                    "effective_at": early,
                    "expires_at": late,
                },
                "policy": {
                    "schema_version": "ratahq-room-moderation-policy/1",
                    "content": policy_content,
                    "content_digest": digest(policy_content),
                },
            }
        ],
        "vocabulary_packs": [
            {
                "schema_version": "ratahq-vocabulary-pack/1",
                "pack_id": "vocabulary-smoke-1",
                "version": 1,
                "kind": "consumer-local",
                "upstream_version": None,
                "source_sha256": "sha256:" + "c2" * 32,
                "steward_id": "steward-smoke-1",
                "concepts": {
                    "concept-smoke-1": {
                        "concept_id": "concept-smoke-1",
                        "preferred_label": "Smoke context",
                        "source_uri": None,
                    }
                },
                "relations": [],
                "effective_at": early,
                "expires_at": late,
            }
        ],
        "mapping_sets": [
            {
                "schema_version": "ratahq-mapping-set/1",
                "mapping_set_id": "mapping-smoke-1",
                "version": 1,
                "source_pack_id": "vocabulary-smoke-1",
                "source_pack_version": 1,
                "target_pack_id": "vocabulary-smoke-1",
                "target_pack_version": 1,
                "mappings": {
                    "mapping-entry-smoke-1": {
                        "mapping_id": "mapping-entry-smoke-1",
                        "source_concept_id": "concept-smoke-1",
                        "target_concept_id": "concept-smoke-1",
                        "relation": "exact-equivalent",
                        "allowed_uses": [
                            "context-declaration",
                            "discovery",
                        ],
                        "allowed_purposes": ["moderation"],
                        "evidence_sha256": "sha256:" + "e5" * 32,
                        "proposer_id": "steward-smoke-1",
                        "approver_id": "steward-smoke-2",
                        "effective_at": early,
                        "expires_at": late,
                    }
                },
                "effective_at": early,
                "expires_at": late,
            }
        ],
    }


def account_of(application: str) -> str:
    """Each application has its own person; seeding never puts one person in two."""
    return SUBJECT if application == APPLICATION else f"subject-smoke-{application}"


def seed_file(source_apps: list[str]) -> dict:
    actors = [SUBJECT, "subject-smoke-outcome", "subject-smoke-resolver", "subject-smoke-target"]
    coordinates = [(APPLICATION, subject) for subject in actors]
    coordinates.extend((application, account_of(application)) for application in source_apps)
    return {
        "memberships": [
            {
                "application": application,
                "tenant": TENANT,
                "subject": subject,
                "participation_epoch": "epoch-smoke-1",
                "account_user": f"user-{application}-{subject}",
            }
            for application, subject in coordinates
        ],
        "continuity_roster": {
            "tenant_id": TENANT,
            "roster_version": 1,
            "entries": [
                {
                    "application": application,
                    "subject": subject,
                    "control_group_id": f"control-{subject}",
                    "disposition": "established",
                }
                for application, subject in coordinates
            ],
        },
    }


def grouping(handle: str, tenant: str, frozen_at: int, seed_hex: str) -> dict:
    content = {
        "tenant_id": tenant,
        "application_id": APPLICATION,
        "room_id": ROOM_ID,
        "projection_epoch": 2,
        "frozen_at_unix_seconds": frozen_at,
        "entries": [
            {
                "membership_handle": handle,
                "principal_group_id": "principal-smoke-1",
                "reciprocal_group_id": "reciprocal-smoke-1",
            }
        ],
    }
    signature_hex, signature_sha256 = sign_json_hex(seed_hex, content)
    return {
        "schema_version": "ratahq-room-influence-grouping/1",
        "content_digest": digest(content),
        "content": content,
        "signature_sha256": signature_sha256,
        "signature_hex": signature_hex,
    }


def projection_input(handle: str, frozen_at: int, snapshots: list) -> dict:
    return {
        "projection_epoch": 2,
        "weights_frozen_at_unix_seconds": frozen_at,
        "voting_opens_at_unix_seconds": frozen_at + 60,
        "participants": [handle],
        "snapshots": snapshots,
    }


def run_api(binary: Path, env: dict, args: list[str], **kwargs) -> subprocess.CompletedProcess:
    return subprocess.run(
        [str(binary), *args],
        env=env,
        capture_output=True,
        text=True,
        timeout=120,
        **kwargs,
    )


def operator_command(binary: Path, env: dict, scratch: Path, command: list[str], body: dict) -> dict:
    path = scratch / f"operator-{'-'.join(command)}.json"
    path.write_text(json.dumps(body, indent=2))
    result = run_api(binary, env, [*command, "--file", str(path)])
    if result.returncode:
        fail(f"{' '.join(command)} refused:\n{result.stdout + result.stderr}")
    return json.loads(result.stdout)


def consumer_command(binary: Path, arguments: list[str], expected_code: str | None = None) -> dict:
    result = subprocess.run([str(binary), *arguments], capture_output=True, text=True, timeout=60)
    if expected_code is not None:
        if result.returncode == 0 or expected_code not in result.stderr:
            fail(f"{arguments[0]}: expected {expected_code}, got {result.stdout + result.stderr}")
        return {}
    if result.returncode:
        fail(f"{arguments[0]} refused:\n{result.stdout + result.stderr}")
    return json.loads(result.stdout)


def start_service(binary: Path, env: dict, base: str, scratch: Path) -> subprocess.Popen:
    log = (scratch / "serve.log").open("a")
    service = subprocess.Popen([str(binary), "serve"], env=env, stdout=log, stderr=log)
    log.close()
    for _ in range(120):
        try:
            with urlopen(f"{base}/readyz", timeout=2):
                return service
        except OSError:
            if service.poll() is not None:
                fail(f"serve exited before readiness:\n{(scratch / 'serve.log').read_text()[-4000:]}")
            time.sleep(0.25)
    service.terminate()
    service.wait(timeout=15)
    fail("serve did not become ready")
    raise AssertionError("unreachable")


def stop_service(service: subprocess.Popen) -> None:
    if service.poll() is None:
        service.terminate()
        service.wait(timeout=15)


def after_second(previous: int) -> int:
    # A real durable precommit must precede the outcome, not merely claim an earlier date.
    while int(time.time()) <= previous:
        time.sleep(0.05)
    return int(time.time())


def evidence_trial(binary: Path, env: dict, scratch: Path, handles: dict, seeds: dict) -> tuple[dict, dict]:
    now = int(time.time())
    source = handles[APPLICATION, SUBJECT]["handle"]
    target = handles[APPLICATION, "subject-smoke-target"]["handle"]
    context = declaration(source, now - 1)["content"]["context"]

    def envelope(actor: str, delivery: str, occurred: int) -> dict:
        return {
            "tenant_id": TENANT,
            "application_id": APPLICATION,
            "actor_handle": handles[APPLICATION, actor]["handle"],
            "idempotency_key": delivery,
            "key_epoch": 1,
            "contexts": [context],
            "visibility": "purpose-bound-recipient",
            "portability": "portable-passport-evidence",
            "occurred_at": occurred,
            "expires_at": now + 3600,
        }

    def submission(kind: str, actor: str, content: dict, references: list) -> dict:
        signature_hex, signature_sha256 = sign_json_hex(seeds[actor], content)
        return {
            "signature_hex": signature_hex,
            "provenance": {
                "channel": "direct-observation",
                "source_application_id": APPLICATION,
                "observation_opportunity_id": "opportunity-smoke-1",
            },
            "authority": {"purposes": ["moderation"], "conflicts": [], "independence_dependencies": []},
            "protected_references": references,
            "retention": "erasure-obligated",
            "record": {
                "kind": kind,
                "wire": {
                    "schema_version": f"ratahq-{kind}/1",
                    "content": content,
                    "signature_sha256": signature_sha256,
                    "content_digest": digest(content),
                },
            },
        }

    assessment = {
        "assessment_id": "assessment-smoke-1",
        "envelope": envelope(SUBJECT, "assessment-smoke-delivery", now),
        "subject_handle": target,
        "meaning": "observation",
        "direction": "favorable",
        "upstream_fact": "upstream-smoke-1",
    }
    declared = declaration(source, now - 1)
    declared["content"]["assessment_digest"] = digest(assessment)
    declared["content"]["maturity_horizon_seconds"] = 1
    declared["content_digest"] = registration_digest(declared["content"])
    assessment_bundle = {
        "tenant_id": TENANT,
        "records": [submission("assessment", SUBJECT, assessment, [{
            "content_sha256": declared["content_digest"], "custodian_application_id": APPLICATION,
        }])],
    }
    accepted = operator_command(binary, env, scratch, ["evidence", "admit"], assessment_bundle)
    if accepted["records"][0]["outcome"] != "accepted":
        fail(f"assessment was not admitted: {accepted}")
    duplicate = operator_command(binary, env, scratch, ["evidence", "admit"], assessment_bundle)
    if duplicate["records"][0]["outcome"] != "duplicate-delivery":
        fail(f"assessment replay was not idempotent: {duplicate}")
    occurred = after_second(int(time.time()))
    outcome = {
        "outcome_id": "outcome-smoke-1",
        "envelope": envelope("subject-smoke-outcome", "outcome-smoke-delivery", occurred),
        "subject_handle": target,
        "outcome_type": "outcome-type-smoke-1",
        "upstream_fact": "upstream-smoke-1",
        "assessed_record": "assessment-smoke-1",
    }
    operator_command(binary, env, scratch, ["evidence", "admit"], {
        "tenant_id": TENANT,
        "records": [submission("outcome", "subject-smoke-outcome", outcome, [])],
    })
    resolved_at = after_second(int(time.time()))
    resolution = {
        "resolution_id": "resolution-smoke-1",
        "envelope": envelope("subject-smoke-resolver", "resolution-smoke-delivery", resolved_at),
        "assessment_id": "assessment-smoke-1",
        "outcome_id": "outcome-smoke-1",
        "bearing": "corroborates",
        "finding_justification": "independent terminal resolution",
    }
    operator_command(binary, env, scratch, ["evidence", "admit"], {
        "tenant_id": TENANT,
        "records": [submission("resolution", "subject-smoke-resolver", resolution, [])],
    })
    declared["content"]["outcome_digest"] = digest(outcome)
    declared["content"]["resolution_digest"] = digest(resolution)
    after_second(int(time.time()))
    return declared, outcome


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--database-url", default=os.environ.get("RATAHQ_DATABASE_URL"))
    parser.add_argument("--migration-url", default=os.environ.get("RATAHQ_MIGRATION_DATABASE_URL"))
    parser.add_argument("--binary", help="built ratahq-api binary")
    parser.add_argument("--consumer-binary", help="built ratahq-consumer binary")
    parser.add_argument("--foreign-sources", type=int, choices=range(1, 9), default=1)
    parser.add_argument("--listen", help="loopback listen address (default: free port)")
    parser.add_argument("--keep-runtime", action="store_true")
    args = parser.parse_args()
    database_url = args.database_url
    if not database_url:
        fail("an empty disposable PostgreSQL database URL is required (--database-url)")
    migration_url = args.migration_url or database_url
    runtime_role = unquote(urlsplit(database_url).username or "")
    migration_role = unquote(urlsplit(migration_url).username or "")
    if not runtime_role or not migration_role:
        fail("database URLs must name their roles")
    if not args.binary:
        build = subprocess.run(
            ["cargo", "build", "--locked", "-p", "ratahq-api", "-p", "ratahq-consumer-client"],
            cwd=ENGINE, capture_output=True, text=True,
        )
        if build.returncode:
            fail(f"cargo build failed:\n{build.stdout + build.stderr}")
    binary = Path(args.binary or ENGINE / "target/debug/ratahq-api").resolve()
    consumer_binary = Path(args.consumer_binary or binary.parent / "ratahq-consumer").resolve()
    if not binary.is_file() or not consumer_binary.is_file():
        fail("both API and consumer binaries must be built")
    psql = shutil.which("psql")
    if psql is None:
        fail("psql is required for migration-role grants")
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        listen = args.listen or f"127.0.0.1:{probe.getsockname()[1]}"
    base = f"http://{listen}"
    origin = f"https://{listen}"
    audience = f"{origin}/api/v1/token"
    scratch = Path(tempfile.mkdtemp(prefix="ratahq-derivation-smoke-"))
    runtime_dir = scratch / "runtime"
    service = None
    note(f"scratch runtime: {scratch}")
    try:
        initialized = run_api(binary, os.environ.copy(), [
            "init", "--directory", str(runtime_dir), "--public-origin", origin, "--listen", listen,
        ])
        if initialized.returncode:
            fail(f"init refused:\n{initialized.stdout + initialized.stderr}")
        runtime_path = runtime_dir / "runtime.json"
        custody_path = runtime_dir / "custody.json"
        runtime = json.loads(runtime_path.read_text())
        custody = json.loads(custody_path.read_text())
        evidence_bundle = custody.pop("evidence")
        # `init` also writes an evidence master; with it a tenant derives its keys, so the
        # "unconfigured" first phase needs both removed.
        evidence_master = custody.pop("evidence_master", None)
        source_apps = [f"application-source-{index}" for index in range(1, args.foreign_sources + 1)]
        credentials = {APPLICATION: runtime_dir / "demo-credential.json"}
        manager_path = runtime_dir / "manager-credential.json"
        bootstrap_path = runtime_dir / "management-bootstrap.json"
        bootstrap = json.loads(bootstrap_path.read_text())
        for index, application in enumerate(source_apps, 1):
            path = runtime_dir / f"source-{index}-credential.json"
            public = consumer_command(consumer_binary, [
                "key", "generate", "--client-id", f"client-source.{index}",
                "--key-id", f"key-source-{index}", "--output", str(path),
            ])
            credentials[application] = path
            package = json.loads(json.dumps(bootstrap["approved_packages"][0]))
            package["application_template"]["application"] = application
            package["application_template"]["credential_references"] = [f"credential-source-{index}"]
            package["registration"].update(
                client_id=public["client_id"], key_id=public["key_id"],
                verifying_key=public["verifying_key"], application_id=application,
                workload_id=f"workload-source-{index}", credential_reference=f"credential-source-{index}",
            )
            package["grant"].update(
                client_id=public["client_id"], application_id=application,
                workload_id=f"workload-source-{index}",
            )
            bootstrap["approved_packages"].append(package)
        bootstrap_bytes = json.dumps(bootstrap, indent=2).encode()
        bootstrap_path.write_bytes(bootstrap_bytes)
        runtime["management_bootstrap"]["sha256"] = sha256_hex(bootstrap_bytes)

        def save_config() -> None:
            data = json.dumps(custody, indent=2).encode()
            custody_path.write_bytes(data)
            runtime["custody_bundle"]["sha256"] = sha256_hex(data)
            runtime_path.write_text(json.dumps(runtime, indent=2))

        # Seed needs custody; only the first serving phase omits it and the catalog.
        custody["evidence"] = evidence_bundle
        if evidence_master is not None:
            custody["evidence_master"] = evidence_master
        save_config()
        env = {**os.environ, "RATAHQ_CONFIG_PATH": str(runtime_path), "RATAHQ_DATABASE_URL": database_url}
        migrated = run_api(binary, {**os.environ, "RATAHQ_DATABASE_URL": migration_url}, ["migrate-only"])
        if migrated.returncode:
            fail(f"migrate-only refused:\n{migrated.stdout + migrated.stderr}")
        grants = subprocess.run([
            psql, migration_url, "-X", "-v", "ON_ERROR_STOP=1",
            "--set=ratahq_schema=public", f"--set=ratahq_runtime_role={runtime_role}",
            f"--set=ratahq_migration_role={migration_role}",
            "-f", str(REPO / "deploy/sql/least-privilege.sql.example"),
        ], capture_output=True, text=True, timeout=60)
        if grants.returncode:
            fail(f"least-privilege grants refused:\n{grants.stdout + grants.stderr}")
        seed = seed_file(source_apps)
        receipt = operator_command(binary, env, scratch, ["seed"], seed)
        handles = {(row["application"], row["subject"]): row for row in receipt["memberships"]}
        handle = handles[APPLICATION, SUBJECT]["handle"]
        custody.pop("evidence")
        custody.pop("evidence_master", None)
        save_config()

        def cli(command: str, application: str = APPLICATION, body: dict | None = None,
                extra: list[str] | None = None, refused: str | None = None) -> dict:
            credential = manager_path if application == "manager" else credentials[application]
            arguments = [command, "--base-url", base, "--token-audience", audience,
                         "--credential", str(credential), *(extra or [])]
            if body is not None:
                path = scratch / "consumer-input.json"
                path.write_text(json.dumps(body, indent=2))
                arguments += ["--input", str(path)]
            return consumer_command(consumer_binary, arguments, refused)

        def exchange() -> str:
            credential = json.loads(credentials[APPLICATION].read_text())
            status, body = post(f"{base}/api/v1/token", {
                "client_id": credential["client_id"], "client_assertion_type": ASSERTION_TYPE,
                "client_assertion": client_assertion(credential, audience),
            }, None)
            expect("token exchange", status, body, 200)
            return body["access_token"]

        service = start_service(binary, env, base, scratch)
        for application in credentials:
            cli("onboard", "manager", extra=["--application-id", application])
        now = int(time.time())
        status, body = post(f"{base}/api/v1/passport/reliability-derivation", {
            "key": reliability_key(handle), "declarations": [declaration(handle, now - 300)],
            "mapping_hops": 0,
        }, exchange())
        expect("unconfigured reliability", status, body, 422, "contextual-evidence-unconfigured")
        status, body = post(f"{base}/api/v1/passport/reliability-derivation", {
            "key": reliability_key("f" * 32), "declarations": [],
            "mapping_hops": 0,
        }, exchange())
        expect("unprovisioned membership", status, body, 422, "membership-not-admitted")

        grant_id = claim_grant = "reference-owner-grant-0001"
        recipient = "example://room/reference-é"
        begin, end = now - 1000, now + 1000
        stamp = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(now - 1))
        expected_claims = set()
        terms = {}
        for application in credentials:
            member = handles[application, account_of(application)]["handle"]
            claim = {
                "signal_type": "reference:participation/v1", "category": "participation",
                "intended_use": "living_record", "authority": "app", "subject": member,
                "actor": "a" * 300, "recorded_at": stamp,
                "receipt": f"example://receipt/{application}", "context_ref": recipient,
                "entitlement": "participant in the recorded activity", "vantage": "witnessed",
                "known_gaps": "off-platform activity not observed", "contest_path": "example://case/1",
                "sensitivity": "member-visible", "evidence": ["example://evidence/1"],
                "observed_at": stamp, "period": {
                    "from": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(begin)),
                    "to": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(end)),
                },
            }
            result = cli("submit-typed-claim", application, claim, [
                "--expected-participation-epoch", "1", "--owner-presentation-grant-id", grant_id,
            ])["result"]
            if application == APPLICATION:
                expected_claims.add(result["claim_id"])
            terms[application] = {
                "subject": member, "purpose": "living_record", "recipient": recipient,
                "period_starts_at_unix_seconds": begin, "period_ends_at_unix_seconds": end,
            }
            cli("register-grant", application, {**terms[application], "expected_consent_revision": 0},
                ["--owner-presentation-grant-id", grant_id])
        primary_claim = f"example://receipt/{APPLICATION}"
        cli("get-dispute-state", extra=["--claim-id", primary_claim])
        cli("get-management-dispute-state", "manager",
            extra=["--application-id", APPLICATION, "--claim-id", primary_claim])
        history = cli("get-history")
        cli("get-history-detail", extra=["--event-id", history["events"][0]["event_id"]])

        def projection(refused: str | None = None, selected: list[str] | None = None,
                       selected_grant: str | None = None) -> None:
            grant = selected_grant or grant_id
            wanted = expected_claims if grant == claim_grant else set()
            seen, cursor = [], None
            while True:
                extra = [
                    "--subject", handle, "--owner-presentation-grant-id", grant,
                    "--purpose", "living_record", "--recipient", recipient,
                    "--period-start", str(begin), "--period-end", str(end),
                    "--limit", "2",
                ]
                if selected:
                    extra += ["--sources", ",".join(selected)]
                if cursor:
                    extra += ["--after-claim-id", cursor]
                page = cli("get-passport-projection", extra=extra, refused=refused)
                if refused:
                    return
                counts = page["counts_by_type"].get("reference:participation/v1")
                if counts != ({"active": 1, "disputed": 0} if wanted else None):
                    fail(f"projection counts drift: {counts}")
                seen.extend(row["claim"]["claim_id"] for row in page["signals"])
                cursor = page["next_cursor"]
                if cursor is None:
                    break
            if len(seen) != len(wanted) or set(seen) != wanted:
                fail(f"projection omitted or repeated claims: {seen}")

        def inspect(application: str, selected_grant: str | None = None) -> dict:
            return cli("inspect-grant", application, extra=[
                "--subject", handles[application, account_of(application)]["handle"],
                "--owner-presentation-grant-id", selected_grant or grant_id,
            ])

        projection()
        for application in source_apps:
            projection("owner-presentation-refused", [application])
        # A claim carries its own consent, so only a grant that no claim names shows what
        # narrowing, withdrawing and the identity fence do to a read. It opens an empty page.
        source = APPLICATION
        grant_id = "reference-standalone-grant-01"
        cli("register-grant", source, {
            **terms[source], "expected_consent_revision": inspect(source, claim_grant)["consent_revision"],
        }, ["--owner-presentation-grant-id", grant_id])
        projection()
        revision = inspect(source)["consent_revision"]
        cli("narrow-grant", source, {
            "subject": terms[source]["subject"], "expected_consent_revision": revision,
            "period_starts_at_unix_seconds": begin + 1, "period_ends_at_unix_seconds": end - 1,
        }, ["--owner-presentation-grant-id", grant_id])
        projection("owner-presentation-refused")
        cli("supersede-grant", source, {
            **terms[source], "expected_consent_revision": inspect(source)["consent_revision"],
        }, ["--owner-presentation-grant-id", grant_id])
        projection()
        cli("withdraw-grant", source, {
            "subject": terms[source]["subject"], "expected_consent_revision": inspect(source)["consent_revision"],
        }, ["--owner-presentation-grant-id", grant_id])
        if inspect(source)["grant"] is not None:
            fail("withdrawn grant remains visible")
        projection("owner-presentation-refused")
        cli("register-grant", source, {**terms[source], "expected_consent_revision": 0},
            ["--owner-presentation-grant-id", grant_id], "owner-presentation-revision")
        cli("register-grant", source, {
            **terms[source], "expected_consent_revision": inspect(source)["consent_revision"],
        }, ["--owner-presentation-grant-id", grant_id])
        other_grant = "reference-source-only-grant-01"
        other = source_apps[0]
        cli("register-grant", other, {
            **terms[other], "expected_consent_revision": inspect(other)["consent_revision"],
        }, ["--owner-presentation-grant-id", other_grant])
        projection("owner-presentation-refused", [other], other_grant)
        projection()
        projection(selected_grant=claim_grant)
        note(f"CONSENT_JOURNEY_OK scopes={len(credentials)}")
        stop_service(service)
        for transition in ["suspend", "reactivate"]:
            operator_command(binary, env, scratch, ["membership", "transition"], {
                "membership": handles[source, account_of(source)]["membership"], "transition": transition,
                "reason_class": "reference-journey",
            })

        custody["evidence"] = evidence_bundle
        if evidence_master is not None:
            custody["evidence_master"] = evidence_master
        runtime["contextual_evidence"] = catalog(int(time.time()))
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
        seeds = {subject: secrets.token_hex(32) for subject in
                 [SUBJECT, "subject-smoke-outcome", "subject-smoke-resolver"]}
        runtime["contextual_evidence"]["trusted_signers"] = [{
            "tenant_id": TENANT, "actor_handle": handles[APPLICATION, subject]["handle"],
            "verifying_key_hex": Ed25519PrivateKey.from_private_bytes(bytes.fromhex(seed_hex))
                .public_key().public_bytes_raw().hex(),
        } for subject, seed_hex in seeds.items()]
        save_config()
        roster = {**seed["continuity_roster"], "roster_version": 2}
        operator_command(binary, env, scratch, ["roster", "publish"], roster)
        declared, outcome = evidence_trial(binary, env, scratch, handles, seeds)
        service = start_service(binary, env, base, scratch)
        projection("owner-presentation-refused")
        cli("supersede-grant", source, {
            **terms[source], "expected_consent_revision": inspect(source)["consent_revision"],
        }, ["--owner-presentation-grant-id", grant_id])
        projection()
        projection(selected_grant=claim_grant)
        note("IDENTITY_FENCE_JOURNEY_OK")
        derive_body = {"key": reliability_key(handle), "declarations": [declared], "mapping_hops": 0}
        snapshot = cli("derive-reliability", body=derive_body)
        content = snapshot["content"]
        if (content["reliability"]["state"] != "published"
                or content["counts"]["raw_favorable"] != 1
                or content["counts"]["mature_resolution_rate"] != "1"
                or content["reliability"]["estimate"]["posterior_mean"] != "2/3"):
            fail(f"admitted evidence did not publish the expected posterior: {content}")
        # Preserve server struct order for the unkeyed-digest forgery control below.
        token = exchange()
        status, snapshot = post(f"{base}/api/v1/passport/reliability-derivation", derive_body, token)
        expect("admitted reliability HTTP", status, snapshot, 200)
        forged = json.loads(json.dumps(derive_body))
        forged["declarations"][0]["content_digest"] = "sha256:" + "0" * 64
        status, body = post(f"{base}/api/v1/passport/reliability-derivation", forged, token)
        expect("forged declaration", status, body, 422, "derivation-refused")
        status, body = post(f"{base}/api/v1/passport/reliability-derivation", {
            **derive_body, "declarations": [],
        }, token)
        expect("omitted durable declaration", status, body, 422, "derivation-refused")
        stop_service(service)
        frozen = int(time.time())
        good_grouping = operator_command(binary, env, scratch, ["grouping", "sign"], {
            "tenant_id": TENANT, "application_id": APPLICATION, "room_id": ROOM_ID,
            "projection_epoch": 2, "frozen_at_unix_seconds": frozen,
            "entries": [{"membership_handle": handle, "principal_group_id": "principal-smoke-1",
                         "reciprocal_group_id": "reciprocal-smoke-1"}],
        })
        service = start_service(binary, env, base, scratch)
        room_body = {"room_id": ROOM_ID, "grouping": good_grouping,
                     "input": projection_input(handle, frozen, [snapshot])}
        # Each CLI process exchanges a new token after the snapshot was sealed. These
        # ordinary service commits must not invalidate unchanged tenant evidence.
        projection_result = cli("project-room-moderation", body=room_body)
        influence = projection_result["content"]["participant_influence"][0]
        if (influence["basis"] != "prior-reliability"
                or influence["reliability_snapshot_digest"] != snapshot["content_digest"]
                or influence["reliability_bonus"] != "111803/500000"):
            fail(f"exact prior snapshot did not govern moderation: {influence}")
        token = exchange()
        status, again = post(f"{base}/api/v1/passport/room-moderation-projection", room_body, token)
        expect("moderation after token commit", status, again, 200)
        if again != projection_result:
            fail("unrelated token commit changed the exact room projection")
        forged_snapshot = json.loads(json.dumps(snapshot))
        forged_snapshot["content"]["parameter_set"]["content"]["reliability_bonus_ceiling"] = "1000"
        forged_snapshot["content_digest"] = digest(forged_snapshot["content"])
        status, body = post(f"{base}/api/v1/passport/room-moderation-projection", {
            **room_body, "input": projection_input(handle, frozen, [forged_snapshot]),
        }, token)
        expect("forged governed ceiling", status, body, 422, "projection-refused")
        status, body = post(f"{base}/api/v1/passport/room-moderation-projection", {
            **room_body, "grouping": grouping(handle, TENANT, frozen, secrets.token_hex(32)),
        }, token)
        expect("forged governor key", status, body, 422, "projection-refused")
        foreign = json.loads(json.dumps(good_grouping))
        foreign["content"]["tenant_id"] = "tenant-foreign-smoke"
        status, body = post(f"{base}/api/v1/passport/room-moderation-projection", {
            **room_body, "grouping": foreign,
        }, token)
        expect("foreign tenant grouping", status, body, 422, "request-refused")
        note("ADMITTED_DERIVATION_JOURNEY_OK")
        query = {"tenant_id": TENANT, "record": {"kind": "outcome", "id": "outcome-smoke-1"}}
        query_file = scratch / "locked-retention.json"
        query_file.write_text(json.dumps(query))
        locked = run_api(binary, env, ["evidence", "retention", "--file", str(query_file)])
        if locked.returncode == 0 or "another ratahq-api process" not in locked.stderr:
            fail("retention did not respect the serving process lock")
        stop_service(service)

        transition_content = {
            "transition_id": "erasure-smoke-1",
            "actor_handle": handles[APPLICATION, "subject-smoke-resolver"]["handle"],
            "idempotency_key": "erasure-smoke-delivery",
            "key_epoch": 1,
            "target": {"kind": "outcome", "id": "outcome-smoke-1"},
            "kind": "erasure",
            "predecessor_digest": digest(outcome),
            "justification": "independent erasure authority removes retained fixture evidence",
            "successor": None,
            "occurred_at": int(time.time()),
            "expires_at": int(time.time()) + 3600,
        }
        signature_hex, signature_sha256 = sign_json_hex(seeds["subject-smoke-resolver"], transition_content)
        operator_command(binary, env, scratch, ["evidence", "transition"], {
            "tenant_id": TENANT,
            "transitions": [{
                "signature_hex": signature_hex,
                "provenance": {"channel": "direct-observation", "source_application_id": APPLICATION,
                               "observation_opportunity_id": "erasure-smoke-opportunity"},
                "wire": {"schema_version": "ratahq-evidence-lifecycle-transition/1",
                         "content": transition_content, "content_digest": digest(transition_content),
                         "signature_sha256": signature_sha256},
            }],
        })
        disposition = operator_command(binary, env, scratch, ["evidence", "retention"], query)
        if disposition["disposition"]["state"] != "erased":
            fail(f"erasure did not persist its disposition: {disposition}")
        service = start_service(binary, env, base, scratch)
        status, body = post(f"{base}/api/v1/passport/room-moderation-projection", room_body, exchange())
        expect("stale snapshot after real evidence erasure", status, body, 422, "projection-refused")
        note("EVIDENCE_ERASURE_JOURNEY_OK")
    finally:
        if service is not None:
            stop_service(service)
        if args.keep_runtime:
            note(f"kept runtime at {runtime_dir}")
        else:
            shutil.rmtree(scratch)
    print("DERIVATION_SMOKE_OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
