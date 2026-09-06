"""T09 empty-environment Python dependency and stale-authz-prose probes."""
from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "scripts"))
import check_python_dependencies as deps

requirements = deps.parse_requirements((root / "scripts/requirements.txt").read_text(encoding="utf-8"))
names = {name for name, _spec in requirements}
if names != {"jsonschema", "referencing", "packaging"}:
    raise SystemExit(f"T09_PROBE_FAILED: unexpected declared packages {sorted(names)}")
if not deps.specifier_matches("4.26.0", ">=4.26,<5"):
    raise SystemExit("T09_PROBE_FAILED: jsonschema 4.26.0 should satisfy >=4.26,<5")
if deps.specifier_matches("4.25.0", ">=4.26,<5"):
    raise SystemExit("T09_PROBE_FAILED: jsonschema 4.25.0 must not satisfy >=4.26,<5")
# Prerelease and boundary semantics (independent review of T09): a prerelease below the
# required release must not satisfy the lower bound; the exact bounds behave as PEP 440 says.
for installed, spec, expected in (
    ("4.26.0rc1", ">=4.26,<5", False),
    ("4.26rc1", ">=4.26", False),
    ("4.26.0", ">=4.26,<5", True),
    ("4.26", ">=4.26,<5", True),
    ("5.0.0", ">=4.26,<5", False),
    ("5.0.0rc1", ">=4.26,<5", False),
    ("0.28.4", ">=0.28.4,<1", True),
    ("0.28.3", ">=0.28.4,<1", False),
    ("1.0.0", ">=0.28.4,<1", False),
    ("4.26.0rc1", "==4.26", False),
    ("4.26.1", "==4.26", False),
    ("4.26.7", "==4.26", False),
    ("4.26.7", "==4.26.*", True),
):
    if deps.specifier_matches(installed, spec) != expected:
        raise SystemExit(f"T09_PROBE_FAILED: {installed!r} against {spec!r} should be {expected}")
print("ok  prerelease and boundary versions are ordered as PEP 440 requires")
workflow = (root / ".github/workflows/verification.yml").read_text(encoding="utf-8")
if "-r scripts/requirements.txt" not in workflow or "jsonschema==" in workflow:
    raise SystemExit("T09_PROBE_FAILED: CI must install Python gate dependencies from scripts/requirements.txt only")
print("ok  CI consumes the single versioned requirements declaration")

with tempfile.TemporaryDirectory() as tmp:
    fake = Path(tmp) / "hidden.py"
    fake.write_text("import requests\n", encoding="utf-8")
    imported = deps.imported_top_levels(fake)
    if imported != [(1, "requests")]:
        raise SystemExit(f"T09_PROBE_FAILED: failed to see hidden import: {imported}")
    if "requests" in deps.declared_import_names(requirements):
        raise SystemExit("T09_PROBE_FAILED: requests must not be declared")
print("ok  undeclared third-party imports are distinguishable from the declaration")

authz = (root / "scripts/readiness/authorization_policy.sh").read_text(encoding="utf-8")
if "nothing calls ratahq-authz yet" in authz or "no protected operation in this repository is mediated by this crate yet" in authz:
    raise SystemExit("T09_PROBE_FAILED: stale authz-not-wired prose remains in authorization_policy.sh")
for required in (
    "owning-service mediation",
    "a_permit_for_one_action_cannot_be_spent_on_another",
    "RataHqService mediates privileged commands through ratahq-authz",
):
    if required not in authz:
        raise SystemExit(f"T09_PROBE_FAILED: authorization_policy.sh missing current path: {required}")
print("ok  readiness authz prose names the owning-service mediation path")

venv = Path(tempfile.mkdtemp(prefix="ratahq-t09-venv-"))
try:
    created = subprocess.run(
        [sys.executable, "-m", "venv", str(venv)],
        check=False,
        capture_output=True,
        text=True,
    )
    if created.returncode != 0:
        raise SystemExit(f"T09_PROBE_FAILED: venv create failed: {created.stderr}")
    venv_python = venv / "bin" / "python"
    venv_bin = venv / "bin"
    env = os.environ.copy()
    env["PATH"] = f"{venv_bin}:{env.get('PATH', '')}"
    env["VIRTUAL_ENV"] = str(venv)
    env.pop("PYTHONHOME", None)

    bootstrap = subprocess.run(
        ["sh", str(root / "scripts/bootstrap-dev.sh")],
        cwd=root,
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    combined = bootstrap.stdout + bootstrap.stderr
    if bootstrap.returncode == 0 or "BOOTSTRAP_OK" in combined:
        raise SystemExit(f"T09_PROBE_FAILED: empty-env bootstrap succeeded:\n{combined}")
    if "scripts/requirements.txt" not in combined:
        raise SystemExit(
            "T09_PROBE_FAILED: empty-env bootstrap did not name scripts/requirements.txt:\n"
            f"{combined}"
        )
    print("ok  empty-env bootstrap refused and named scripts/requirements.txt")

    setup = subprocess.run(
        ["sh", str(root / "scripts/readiness/clean_environment_setup.sh")],
        cwd=root,
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    setup_out = setup.stdout + setup.stderr
    if setup.returncode != 0 or "CLEAN_ENVIRONMENT_OK" not in setup_out:
        raise SystemExit(f"T09_PROBE_FAILED: clean_environment_setup.sh failed after install:\n{setup_out}")
    if "scripts/requirements.txt" not in setup_out:
        raise SystemExit(f"T09_PROBE_FAILED: setup did not record installing the declaration:\n{setup_out}")
    print("ok  clean_environment_setup.sh installed the declaration and passed")

    advertised = subprocess.run(
        [str(venv_python), str(root / "scripts/check_public_contract.py"),
         str(root / "api/production-consumer-v1"),
         str(root / "engine/ratahq-api/src/consumer.rs")],
        cwd=root,
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    if advertised.returncode != 0:
        raise SystemExit(
            "T09_PROBE_FAILED: advertised public-contract module failed in the provisioned env:\n"
            f"{advertised.stdout}{advertised.stderr}"
        )
    print("ok  advertised public-contract module ran in the provisioned environment")
finally:
    shutil.rmtree(venv, ignore_errors=True)

print("T09_CLEAN_ENVIRONMENT_OK")
