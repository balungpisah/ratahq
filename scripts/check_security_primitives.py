#!/usr/bin/env python3
"""SEC-RISK-03: security primitives and wire grammar have one maintained owner.

Static ownership check, deliberately narrow: production sources in the engine must compare
secrets with `subtle::ConstantTimeEq` (never a hand-rolled byte loop) and must encode/decode
URL-safe base64 with `base64::engine::general_purpose::URL_SAFE_NO_PAD` (never a private
alphabet table). Tests are excluded; this is an ownership contract, not a timing claim.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

from _gate_common import repo_root

ROOT = repo_root()
ENGINE = ROOT / "engine"
FORBIDDEN = (
    (re.compile(r"\.iter\(\)\s*\.zip\([^)]*\)\s*\.fold\(0u?8?,\s*\|[^|]*\|\s*[^)]*\^"), "XOR-fold secret comparison; use subtle::ConstantTimeEq"),
    (re.compile(r"const\s+[A-Z_]*ALPHABET[A-Z_]*\s*:\s*&\[u8;\s*64\]"), "private base64 alphabet; use base64 URL_SAFE_NO_PAD"),
    (re.compile(r"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"), "private base64url alphabet; use base64 URL_SAFE_NO_PAD"),
)


def production_sources() -> list[Path]:
    files = []
    for path in ENGINE.rglob("*.rs"):
        if "/target/" in str(path) or "/tests/" in str(path) or path.name in ("test_support.rs", "test_fixtures.rs"):
            continue
        files.append(path)
    return sorted(files)


def strip_tests(text: str) -> str:
    marker = text.find("#[cfg(test)]")
    return text if marker < 0 else text[:marker]


WRAPPER = re.compile(r"fn\s+constant_time_eq\s*\(")


def wrapper_bodies(text: str):
    """Yield (line, body) for every `fn constant_time_eq` with its brace-balanced body."""
    for match in WRAPPER.finditer(text):
        start = text.find("{", match.end())
        if start < 0:
            continue
        depth, index = 0, start
        while index < len(text):
            if text[index] == "{":
                depth += 1
            elif text[index] == "}":
                depth -= 1
                if depth == 0:
                    break
            index += 1
        yield text.count("\n", 0, match.start()) + 1, text[start : index + 1]


def main() -> int:
    offenders = []
    for path in production_sources():
        text = strip_tests(path.read_text(encoding="utf-8"))
        # A `constant_time_eq` wrapper may exist only as a thin delegate to `ct_eq`.
        for line, body in wrapper_bodies(text):
            if "ct_eq(" not in body or "^" in body:
                offenders.append(
                    f"{path.relative_to(ROOT)}:{line}: hand-rolled constant_time_eq; use subtle::ConstantTimeEq"
                )
        for pattern, reason in FORBIDDEN:
            for match in pattern.finditer(text):
                line = text.count("\n", 0, match.start()) + 1
                offenders.append(f"{path.relative_to(ROOT)}:{line}: {reason}")
    if offenders:
        print("SECURITY_PRIMITIVES_REFUSED", file=sys.stderr)
        for offender in offenders:
            print(offender, file=sys.stderr)
        return 1
    print(f"SECURITY_PRIMITIVES_OK files={len(production_sources())}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
