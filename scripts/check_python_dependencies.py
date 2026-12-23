#!/usr/bin/env python3
"""Checker for the versioned Python gate-runtime declaration using PEP 440.

`--installed` proves every package in scripts/requirements.txt is importable at a
satisfying version. `--imports` proves every non-stdlib import in repository gate
scripts is declared there. Neither mode treats a missing dependency as success.
"""

from __future__ import annotations

import argparse
import ast
import importlib
import importlib.metadata
import importlib.util
import re
import sys
from pathlib import Path

from _gate_common import repo_root

try:
    from packaging.specifiers import SpecifierSet
except ModuleNotFoundError:
    raise SystemExit(
        "PYTHON_DEPENDENCIES_REFUSED: packaging is required; "
        "install: python3 -m pip install -r scripts/requirements.txt"
    ) from None

REPO = repo_root()
REQUIREMENTS = REPO / "scripts" / "requirements.txt"
SCRIPTS = REPO / "scripts"

IMPORT_RE = re.compile(r"^\s*(?:import|from)\s+([A-Za-z_][A-Za-z0-9_.]*)")
REQ_RE = re.compile(
    r"^(?P<name>[A-Za-z0-9][A-Za-z0-9._-]*)(?P<spec>\s*(?:===|==|!=|<=|>=|~=|<|>).+)?$"
)


def parse_requirements(text: str) -> list[tuple[str, str]]:
    declared: list[tuple[str, str]] = []
    for raw in text.splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        match = REQ_RE.match(line.replace(" ", ""))
        if not match:
            raise ValueError(f"unparseable requirement: {raw}")
        declared.append((match.group("name"), (match.group("spec") or "").strip()))
    if not declared:
        raise ValueError(f"{REQUIREMENTS} declares no packages")
    return declared


def specifier_matches(installed: str, spec: str) -> bool:
    return SpecifierSet(spec).contains(installed)


def declared_import_names(requirements: list[tuple[str, str]]) -> set[str]:
    names = set()
    for package, _spec in requirements:
        names.add(package.split(".")[0])
        names.add(package.replace("-", "_").split(".")[0])
    return names


def local_module_names() -> set[str]:
    packages = (REPO / "sdk" / "python").glob("*/__init__.py")
    return {path.stem for path in SCRIPTS.rglob("*.py")} | {path.parent.name for path in packages}


def iter_python_sources() -> list[Path]:
    sources = sorted(SCRIPTS.rglob("*.py"))
    sources.extend(sorted(SCRIPTS.rglob("*.sh")))
    if not sources:
        raise FileNotFoundError("no scripts found to scan")
    return sources


def imported_top_levels(path: Path) -> list[tuple[int, str]]:
    found: list[tuple[int, str]] = []
    text = path.read_text(encoding="utf-8")
    if path.suffix == ".py":
        try:
            tree = ast.parse(text, filename=str(path))
        except SyntaxError:
            tree = None
        if tree is not None:
            for node in ast.walk(tree):
                if isinstance(node, ast.Import):
                    for alias in node.names:
                        found.append((node.lineno, alias.name.split(".")[0]))
                elif isinstance(node, ast.ImportFrom) and node.level == 0 and node.module:
                    found.append((node.lineno, node.module.split(".")[0]))
            return found
    for lineno, line in enumerate(text.splitlines(), 1):
        match = IMPORT_RE.match(line)
        if match:
            found.append((lineno, match.group(1).split(".")[0]))
    return found


def hidden_imports(requirements: list[tuple[str, str]]) -> list[str]:
    allowed = set(sys.stdlib_module_names) | local_module_names() | {"__future__"}
    allowed.update(declared_import_names(requirements))
    offenders: list[str] = []
    for path in iter_python_sources():
        for lineno, top in imported_top_levels(path):
            if top not in allowed:
                offenders.append(f"{path.relative_to(REPO)}:{lineno}: {top}")
    return offenders


def check_installed(requirements: list[tuple[str, str]]) -> list[str]:
    missing: list[str] = []
    for package, spec in requirements:
        module_name = package.replace("-", "_")
        if importlib.util.find_spec(module_name) is None:
            missing.append(
                f"{package}{spec} is not importable; install: python3 -m pip install -r scripts/requirements.txt"
            )
            continue
        try:
            installed = importlib.metadata.version(package)
        except importlib.metadata.PackageNotFoundError:
            installed = importlib.import_module(module_name).__dict__.get("__version__", "")
        if not installed or not specifier_matches(installed, spec):
            missing.append(
                f"{package}{spec} not satisfied (installed {installed or 'unknown'}); "
                "install: python3 -m pip install -r scripts/requirements.txt"
            )
    return missing


def main() -> int:
    parser = argparse.ArgumentParser()
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--installed", action="store_true")
    group.add_argument("--imports", action="store_true")
    args = parser.parse_args()
    if not REQUIREMENTS.is_file():
        print(f"PYTHON_DEPENDENCIES_REFUSED: missing {REQUIREMENTS}", file=sys.stderr)
        return 1
    try:
        requirements = parse_requirements(REQUIREMENTS.read_text(encoding="utf-8"))
    except ValueError as exc:
        print(f"PYTHON_DEPENDENCIES_REFUSED: {exc}", file=sys.stderr)
        return 1
    if args.installed:
        missing = check_installed(requirements)
        if missing:
            for item in missing:
                print(f"MISSING: {item}", file=sys.stderr)
            print(
                f"PYTHON_DEPENDENCIES_REFUSED: {len(missing)} declared package(s) missing or mismatched",
                file=sys.stderr,
            )
            return 1
        print(
            "ok  python packages: "
            + ", ".join(f"{name}{spec}" for name, spec in requirements)
        )
        return 0
    offenders = hidden_imports(requirements)
    if offenders:
        for offender in offenders:
            print(f"hidden dependency: {offender}", file=sys.stderr)
        print(
            "PYTHON_DEPENDENCIES_REFUSED: a repository script imports an undeclared module",
            file=sys.stderr,
        )
        return 1
    print(
        f"ok  python: scripts import stdlib, local modules, or {REQUIREMENTS.relative_to(REPO)}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
