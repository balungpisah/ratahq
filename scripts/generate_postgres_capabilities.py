#!/usr/bin/env python3
"""Generate and verify the runtime capability section of the PostgreSQL template.

``permissions.json`` is the only capability input.  The deployment template keeps its
connection/database preamble outside the generated section so operators can still use it as a
standalone psql file.  Run ``python3 scripts/generate_postgres_capabilities.py --check`` in a
gate, ``--write`` after changing the manifest, or ``--sql`` to emit only the shared
table and function capabilities for another environment's database/schema policy.
"""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path

from _gate_common import repo_root

ROOT = repo_root()
MANIFEST = ROOT / "engine" / "ratahq-store-postgres" / "permissions.json"
TEMPLATE = ROOT / "deploy" / "sql" / "least-privilege.sql.example"
BEGIN_MARKER = "-- BEGIN GENERATED CURRENT RUNTIME CAPABILITIES"
END_MARKER = "-- END GENERATED CURRENT RUNTIME CAPABILITIES"
IDENTIFIER = re.compile(r"^[a-z_][a-z0-9_]*$")
PRIVILEGE = re.compile(r"^[A-Z]+$")

# These are the table-level privileges the runtime readiness query audits.  The migration ledger
# is generated with an explicit REVOKE for every other audited privilege, so a pre-existing grant
# cannot silently survive a deployment-template application.
AUDITED_TABLE_PRIVILEGES = (
    "SELECT",
    "INSERT",
    "UPDATE",
    "DELETE",
    "TRUNCATE",
    "REFERENCES",
    "TRIGGER",
    "MAINTAIN",
)


def load_manifest(path: Path = MANIFEST) -> dict[str, object]:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        raise ValueError(f"capability manifest could not be read: {error}") from error
    if not isinstance(value, dict) or value.get("version") != 1:
        raise ValueError("capability manifest has unsupported version")
    tables = value.get("tables")
    functions = value.get("functions")
    ledger = value.get("migration_ledger")
    if not isinstance(tables, list) or not isinstance(functions, list) or not isinstance(ledger, dict):
        raise ValueError("capability manifest has an invalid shape")

    table_names: set[str] = set()
    for table in tables:
        if not isinstance(table, dict):
            raise ValueError("capability manifest contains an invalid table entry")
        name = table.get("name")
        privileges = table.get("privileges")
        if (
            not isinstance(name, str)
            or not IDENTIFIER.fullmatch(name)
            or name in table_names
            or not isinstance(privileges, list)
            or not privileges
            or not all(isinstance(privilege, str) and PRIVILEGE.fullmatch(privilege) for privilege in privileges)
            or len(privileges) != len(set(privileges))
            or any(privilege not in AUDITED_TABLE_PRIVILEGES for privilege in privileges)
        ):
            raise ValueError(f"capability manifest contains invalid table capability: {name!r}")
        table_names.add(name)
    function_names: set[str] = set()
    for function in functions:
        if not isinstance(function, dict):
            raise ValueError("capability manifest contains an invalid function entry")
        name = function.get("name")
        signature = function.get("signature")
        privilege = function.get("privilege")
        if (
            not isinstance(name, str)
            or not IDENTIFIER.fullmatch(name)
            or not isinstance(signature, str)
            or not signature
            or not re.fullmatch(r"[A-Z]+(?:, [A-Z]+)*", signature)
            or not isinstance(privilege, str)
            or privilege != "EXECUTE"
        ):
            raise ValueError(f"capability manifest contains invalid function capability: {name!r}")
        identity = f"{name}({signature})"
        if identity in function_names:
            raise ValueError(f"capability manifest contains duplicate function: {identity}")
        function_names.add(identity)
    ledger_name = ledger.get("name")
    ledger_privileges = ledger.get("privileges")
    if (
        not isinstance(ledger_name, str)
        or not IDENTIFIER.fullmatch(ledger_name)
        or not isinstance(ledger_privileges, list)
        or not ledger_privileges
        or not all(isinstance(privilege, str) and PRIVILEGE.fullmatch(privilege) for privilege in ledger_privileges)
        or len(ledger_privileges) != len(set(ledger_privileges))
        or any(privilege not in AUDITED_TABLE_PRIVILEGES for privilege in ledger_privileges)
    ):
        raise ValueError("capability manifest contains an invalid migration-ledger capability")
    return value


def manifest_table_privileges(manifest: dict[str, object]) -> dict[str, set[str]]:
    return {
        table["name"]: set(table["privileges"])
        for table in manifest["tables"]
    }


def manifest_function_signatures(manifest: dict[str, object]) -> set[str]:
    return {
        f'{function["name"]}({function["signature"]})'
        for function in manifest["functions"]
    }


def render_capability_region(manifest: dict[str, object]) -> str:
    """Return the canonical psql block derived solely from ``manifest``."""
    lines = [
        BEGIN_MARKER,
        f'-- Source of truth: engine/ratahq-store-postgres/permissions.json (version {manifest["version"]}).',
        "-- Generated by scripts/generate_postgres_capabilities.py; do not edit this region.",
    ]
    for table in manifest["tables"]:
        lines.append(
            f'GRANT {", ".join(table["privileges"])} ON TABLE '
            f':"ratahq_schema".{table["name"]} TO :"ratahq_runtime_role";'
        )
    functions = manifest["functions"]
    if functions:
        lines.append("GRANT EXECUTE ON FUNCTION")
        for index, function in enumerate(functions):
            suffix = "," if index + 1 < len(functions) else ""
            lines.append(
                f'  :"ratahq_schema".{function["name"]}({function["signature"]}){suffix}'
            )
        lines.append('TO :"ratahq_runtime_role";')
    ledger = manifest["migration_ledger"]
    lines.append(
        f'GRANT {", ".join(ledger["privileges"])} ON TABLE '
        f':"ratahq_schema".{ledger["name"]} TO :"ratahq_runtime_role";'
    )
    revoked = [privilege for privilege in AUDITED_TABLE_PRIVILEGES if privilege not in ledger["privileges"]]
    if revoked:
        lines.append(
            f'REVOKE {", ".join(revoked)} ON TABLE '
            f':"ratahq_schema".{ledger["name"]} FROM :"ratahq_runtime_role";'
        )
    lines.append(END_MARKER)
    return "\n".join(lines) + "\n"


def render_template(existing: str, manifest: dict[str, object]) -> str:
    if existing.count(BEGIN_MARKER) != 1 or existing.count(END_MARKER) != 1:
        raise ValueError("least-privilege template must contain exactly one generated capability region")
    begin = existing.find(BEGIN_MARKER)
    end = existing.find(END_MARKER)
    if begin < 0 or end < 0 or end < begin:
        raise ValueError("least-privilege template has no valid generated capability region")
    end += len(END_MARKER)
    return existing[:begin] + render_capability_region(manifest) + existing[end:].lstrip("\n")


def check_template(template: Path = TEMPLATE, manifest_path: Path = MANIFEST) -> None:
    manifest = load_manifest(manifest_path)
    existing = template.read_text(encoding="utf-8")
    expected = render_template(existing, manifest)
    if existing != expected:
        raise ValueError(
            f"least-privilege template drifted from {manifest_path.relative_to(ROOT)}; "
            "run python3 scripts/generate_postgres_capabilities.py --write"
        )


def main() -> int:
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true", help="fail if the template is stale")
    mode.add_argument("--write", action="store_true", help="regenerate the template region")
    mode.add_argument("--sql", action="store_true", help="emit only table and function capabilities")
    args = parser.parse_args()
    manifest = load_manifest()
    if args.sql:
        print(render_capability_region(manifest), end="")
        return 0
    if args.check:
        check_template()
        print("POSTGRES_CAPABILITIES_OK")
        return 0
    existing = TEMPLATE.read_text(encoding="utf-8")
    TEMPLATE.write_text(render_template(existing, manifest), encoding="utf-8")
    print(f"wrote {TEMPLATE.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
