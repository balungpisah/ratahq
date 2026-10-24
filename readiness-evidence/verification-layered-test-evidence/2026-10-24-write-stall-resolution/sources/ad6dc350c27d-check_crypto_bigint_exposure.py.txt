#!/usr/bin/env python3
"""Keep the public-verification-only advisory exception inside its reviewed graph."""
import json
from pathlib import Path
import sys
import tomllib

ADVISORY = "RUSTSEC-2026-0387"
ROOT = Path(__file__).resolve().parents[2]
RECORD = ROOT / "audit/2026-10-24-crypto-bigint-public-verification-graph.json"


def reverse_graph(lock):
    packages = lock["package"]
    roots = [p for p in packages if p["name"] == "crypto-bigint"]
    if len(roots) != 1:
        raise ValueError("expected exactly one reviewed crypto-bigint package")
    def identity(package):
        return tuple(package.get(k) for k in ("name", "version", "source", "checksum"))
    edges = set()
    for package in packages:
        for dependency in package.get("dependencies", []):
            parts = dependency.split()
            matches = [p for p in packages if p["name"] == parts[0]
                       and (len(parts) < 2 or p["version"] == parts[1])
                       and (len(parts) < 3 or p.get("source") == parts[2].strip("()"))]
            if len(matches) != 1:
                raise ValueError(f"ambiguous or missing dependency: {dependency}")
            edges.add((identity(matches[0]), identity(package)))
    reached = {identity(roots[0])}
    while True:
        following = reached | {consumer for dependency, consumer in edges if dependency in reached}
        if following == reached:
            break
        reached = following
    # JSON arrays are deterministic; include edges so new direct uses also refuse.
    return {"packages": [list(p) for p in sorted(reached)],
            "edges": [[list(a), list(b)] for a, b in sorted(edges) if a in reached]}


def check(policy, engine, oracle, reviewed):
    if ADVISORY not in policy.get("advisories", {}).get("ignore", []):
        return  # Without the exception, cargo-audit decides admissibility.
    if reverse_graph(engine) != reviewed:
        raise ValueError("crypto-bigint consumers, sources or versions changed; review or remove the exception")
    if any(p["name"] == "crypto-bigint" for p in oracle["package"]):
        raise ValueError("the oracle is outside the reviewed crypto-bigint exposure")


def main():
    read = lambda path: tomllib.loads(path.read_text())
    try:
        check(read(ROOT / ".cargo/audit.toml"), read(ROOT / "engine/Cargo.lock"),
              read(ROOT / "experiments/standing-propagation-oracle/Cargo.lock"),
              json.loads(RECORD.read_text()))
    except (ValueError, KeyError) as error:
        print(f"CRYPTO_BIGINT_EXPOSURE_REFUSED: {error}", file=sys.stderr)
        return 1
    print("CRYPTO_BIGINT_EXPOSURE_OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
