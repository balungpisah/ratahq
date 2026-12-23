#!/usr/bin/env python3
"""Refuse a release graph that reaches test-only or development-only code.

Seven features and two packages are forbidden from every release binary graph:
- `ratahq-identity` feature `test-support` (compiles `IdentityRegister::test_subject_capability`,
  which mints a subject capability with no verified login; `[dev-dependencies]` only,
  docs/plans/end-person-authentication.md P1)
- `ratahq-identity` feature `loopback-routes` (dev-only loopback provider routes / token endpoints)
- `ratahq-identity` feature `first-passkey-by-sign-in` (test-only: a provider sign-in adds the first
  passkey of an account)
- `ratahq-api` feature `dev-identity` (dev-only identity routes and operator invitations)
- `ratahq-service` feature `authority-shadow-oracle` (R8 phase 3 shadow oracle test hook)
- `ratahq-api` feature `contract-conformance` (test-only response check that panics on a mismatch)
- `ratahq-service` feature `operator-join` (test fixtures that put one person in two applications)
- `ratahq-service` feature `unpublished-sharing` (tests of reads across applications)
- `ratahq-test-idp` (dev/test OpenID provider crate)
- `ratahq-contract-conformance` (test-only public-contract evaluator)

This guard resolves the normal and build feature graph of the release crates as the one build the
Dockerfile runs, because cargo unifies features across every package it builds together. It also
checks that the Dockerfile builds exactly those packages and binaries.
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RELEASE_CRATES = ("ratahq-api", "ratahq-shell", "ratahq-consumer-client")
FORBIDDEN = (
    'ratahq-identity feature "test-support"',
    # Development-only loopback provider routes / token endpoints and operator invitations.
    'ratahq-identity feature "loopback-routes"',
    'ratahq-api feature "dev-identity"',
    # Test-only: a provider sign-in alone adds the first passkey of an account.
    'ratahq-identity feature "first-passkey-by-sign-in"',
    # The test-only response check: it panics when an answer leaves the published contract.
    'ratahq-api feature "contract-conformance"',
    # The R8 phase 3 authority-row shadow oracle: a test hook that panics on divergence.
    'ratahq-service feature "authority-shadow-oracle"',
    # Test fixtures that join an existing person to a further application.
    'ratahq-service feature "operator-join"',
    # Tests of reads that include another application's records.
    'ratahq-service feature "unpublished-sharing"',
)
# Neither the dev/test OpenID provider nor the contract check may be reachable from a shipped binary.
FORBIDDEN_PACKAGES = ("ratahq-test-idp", "ratahq-contract-conformance")
RELEASE_BINARIES = ("ratahq-api", "ratahq-shell", "ratahq-consumer")


def offending(tree_output: str) -> list[str]:
    """Return the forbidden feature and package nodes in one `cargo tree -e features` output."""
    lines = {line.strip() for line in tree_output.splitlines()}
    found = [node for node in FORBIDDEN if node in lines]
    for package in FORBIDDEN_PACKAGES:
        if any(line == package or line.startswith(package + " ") for line in lines):
            found.append(package)
    return found


def dockerfile_offending(dockerfile: str) -> list[str]:
    """The container build must name exactly the shipped binaries, and never a dev tool."""
    builds = [line for line in dockerfile.splitlines() if "cargo build" in line]
    if len(builds) != 1:
        return ["the Dockerfile must have exactly one cargo build"]
    named = set(re.findall(r"--bin\s+(\S+)", builds[0]))
    packages = set(re.findall(r"\s-p\s+(\S+)", builds[0]))
    problems = []
    if packages != set(RELEASE_CRATES):
        problems.append(f"the Dockerfile builds packages {sorted(packages)}, not {sorted(RELEASE_CRATES)}")
    if named != set(RELEASE_BINARIES):
        problems.append(f"the Dockerfile builds {sorted(named)}, not {sorted(RELEASE_BINARIES)}")
    if "--workspace" in builds[0] or "--all" in builds[0].split():
        problems.append("the Dockerfile builds the whole workspace")
    if "--features" in builds[0] or "--all-features" in builds[0]:
        problems.append("the Dockerfile enables cargo features")
    for package in FORBIDDEN_PACKAGES:
        if package in dockerfile:
            problems.append(f"the Dockerfile names {package}")
    return problems


def release_tree(crates: list[str], manifest: Path) -> str:
    # Not `--offline`: `--target all` names crates this platform may never have fetched.
    packages = [part for crate in crates for part in ("-p", crate)]
    return subprocess.run(
        ["cargo", "tree", "--locked", "--manifest-path", str(manifest),
         *packages, "-e", "normal,build,features", "--prefix", "none", "--target", "all"],
        check=True, capture_output=True, text=True,
    ).stdout


def main(
    manifest: Path = ROOT / "engine/Cargo.toml", dockerfile: Path | None = ROOT / "Dockerfile"
) -> int:
    failures = []
    if dockerfile is not None:
        failures += dockerfile_offending(dockerfile.read_text(encoding="utf-8"))
    crates = [crate for crate in RELEASE_CRATES if (manifest.parent / crate).is_dir()]
    if not crates:
        print("RELEASE_FEATURES_REFUSED: no release crate found", file=sys.stderr)
        return 1
    try:
        tree = release_tree(crates, manifest)
    except subprocess.CalledProcessError as error:
        print(f"RELEASE_FEATURES_REFUSED: cargo tree failed: {error.stderr.strip()}", file=sys.stderr)
        return 1
    if not tree.strip():
        print("RELEASE_FEATURES_REFUSED: empty feature graph", file=sys.stderr)
        return 1
    failures += offending(tree)
    if failures:
        print("RELEASE_FEATURES_REFUSED: test-only code in a release graph: "
              + "; ".join(failures), file=sys.stderr)
        return 1
    print("RELEASE_FEATURES_OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
