#!/usr/bin/env python3
"""Repo-wide markdown link integrity.

Every relative link target in every tracked or non-ignored new markdown file must
resolve to a file on disk. Deleted files are not part of the worktree. Absolute
filesystem paths are broken for every other reader, so they are refused too —
except inside knowledge/references/, where hash-pinned immutable review
artifacts preserve their original bytes by design (their verifiers, not this
script, own their content).

This gate exists because 2026-09-29 a preserved review artifact carried
author-local absolute links; pinned evidence must keep them, but nothing new
may add any.

Dated records may still link to the raw archives removed on 2026-12-24. Such a
target is accepted only from inside readiness-evidence/ and only when its exact
path is in the removal manifest.
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
from pathlib import Path

LINK = re.compile(r"\[[^\]]*\]\(([^)\s]+)\)")
SKIP_SCHEMES = ("http://", "https://", "mailto:", "urn:", "#")
ALLOW_ABSOLUTE_UNDER = "knowledge/references/"
ARCHIVE_LINKS_UNDER = "readiness-evidence/"
ARCHIVE_MANIFEST = "docs/records/2026-12-24-evidence-archive-removal-manifest.tsv"


def worktree_markdown(repo: Path) -> list[Path]:
    out = subprocess.run(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", "*.md"],
        cwd=repo, capture_output=True, text=True, check=True,
    )
    paths = {repo / name for name in out.stdout.split("\0") if name}
    return sorted(path for path in paths if path.is_file())


def removed_archives(repo: Path) -> set[str]:
    rows = (repo / ARCHIVE_MANIFEST).read_text(encoding="utf-8").splitlines()[1:]
    return {row.split("\t")[2] for row in rows}


def main() -> int:
    repo = Path(__file__).resolve().parent.parent
    archives = removed_archives(repo)
    errors: list[str] = []
    for path in worktree_markdown(repo):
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
                missing = os.path.relpath(resolved, repo)
                if str(rel).startswith(ARCHIVE_LINKS_UNDER) and missing in archives:
                    continue
                errors.append(f"{rel}: broken link {target!r}")
    for error in errors:
        print(f"LINK_BROKEN: {error}", file=sys.stderr)
    if errors:
        return 1
    print("MARKDOWN LINKS: all relative targets resolve")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
