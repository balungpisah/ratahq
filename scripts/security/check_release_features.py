#!/usr/bin/env python3
"""Refuse a release feature graph that enables test-only capability forging.

`ratahq-identity`'s `test-support` feature compiles `IdentityRegister::test_subject_capability`,
which mints a subject capability with no verified login. It may only be enabled from
`[dev-dependencies]` (docs/plans/end-person-authentication.md, P1). This guard resolves the
normal and build feature graphs of every release binary crate and refuses if the feature is
reachable from any of them.
"""
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RELEASE_CRATES = ("ratahq-api", "ratahq-shell")
FORBIDDEN = ('ratahq-identity feature "test-support"',)


def offending(tree_output: str) -> list[str]:
    """Return the forbidden feature nodes present in one `cargo tree -e features` output."""
    lines = {line.strip() for line in tree_output.splitlines()}
    return [node for node in FORBIDDEN if node in lines]


def release_tree(crate: str, manifest: Path) -> str:
    return subprocess.run(
        ["cargo", "tree", "--locked", "--offline", "--manifest-path", str(manifest),
         "-p", crate, "-e", "normal,build,features", "--prefix", "none", "--target", "all"],
        check=True, capture_output=True, text=True,
    ).stdout


def main(manifest: Path = ROOT / "engine/Cargo.toml") -> int:
    failures = []
    for crate in RELEASE_CRATES:
        try:
            tree = release_tree(crate, manifest)
        except subprocess.CalledProcessError as error:
            print(f"RELEASE_FEATURES_REFUSED: cargo tree failed for {crate}: {error.stderr.strip()}",
                  file=sys.stderr)
            return 1
        if not tree.strip():
            print(f"RELEASE_FEATURES_REFUSED: empty feature graph for {crate}", file=sys.stderr)
            return 1
        failures += [f"{crate}: {node}" for node in offending(tree)]
    if failures:
        print("RELEASE_FEATURES_REFUSED: test-only features in a release graph: "
              + "; ".join(failures), file=sys.stderr)
        return 1
    print("RELEASE_FEATURES_OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
