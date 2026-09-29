#!/usr/bin/env python3
"""Repo-wide markdown link integrity.

Every relative link target in every tracked markdown file must resolve to a
file that exists on disk. Absolute filesystem paths (e.g. a writer's local
home directory) are broken for every other reader, so they are refused too —
except inside knowledge/references/, where hash-pinned immutable review
artifacts preserve their original bytes by design (their verifiers, not this
script, own their content).

This gate exists because 2026-09-29 a preserved review artifact carried
author-local absolute links; pinned evidence must keep them, but nothing new
may add any.
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

LINK = re.compile(r"\[[^\]]*\]\(([^)\s]+)\)")
SKIP_SCHEMES = ("http://", "https://", "mailto:", "urn:", "#")
ALLOW_ABSOLUTE_UNDER = "knowledge/references/"


def tracked_markdown(repo: Path) -> list[Path]:
    out = subprocess.run(
        ["git", "ls-files", "*.md"],
        cwd=repo, capture_output=True, text=True, check=True,
    )
    return [repo / line for line in out.stdout.split()]


def main() -> int:
    repo = Path(__file__).resolve().parent.parent
    errors: list[str] = []
    for path in tracked_markdown(repo):
        rel = path.relative_to(repo)
        for target in LINK.findall(path.read_text(encoding="utf-8")):
            if target.startswith(SKIP_SCHEMES):
                continue
            if target.startswith("/"):
                if not str(rel).startswith(ALLOW_ABSOLUTE_UNDER):
                    errors.append(f"{rel}: absolute local link {target!r}")
                continue
            resolved = path.parent / target.split("#", 1)[0].split("?")[0]
            if not resolved.exists():
                errors.append(f"{rel}: broken link {target!r}")
    for error in errors:
        print(f"LINK_BROKEN: {error}", file=sys.stderr)
    if errors:
        return 1
    print("MARKDOWN LINKS: all relative targets resolve")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
