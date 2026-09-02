#!/usr/bin/env python3
"""Report whether Markdown gate ledgers are checked and evidenced.

This repository-owned status-only checker replaces the workstation-specific copy
of unlazy's gate-check utility. It never executes CHECK commands or edits ledgers.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

GATE = re.compile(r"^- \[([ xX])\] (\S+?):\s*(.*)$")
EVIDENCE = re.compile(r"^\s+EVIDENCE:\s*(.*)$")
ABANDON = re.compile(r"^ABANDON:\s*(\S+):?\s*(.*)$")


def parse(path: Path) -> tuple[list[dict[str, object]], set[str]]:
    gates: list[dict[str, object]] = []
    abandoned: set[str] = set()
    current: dict[str, object] | None = None
    for line in path.read_text(encoding="utf-8").splitlines():
        match = GATE.match(line)
        if match:
            current = {
                "checked": match.group(1).lower() == "x",
                "id": match.group(2),
                "title": match.group(3),
                "evidence": None,
            }
            gates.append(current)
            continue
        match = EVIDENCE.match(line)
        if current is not None and match:
            current["evidence"] = match.group(1).strip()
            continue
        match = ABANDON.match(line)
        if match:
            abandoned.add(match.group(1).rstrip(":"))
        if line.startswith("#") or (line.startswith("- ") and not GATE.match(line)):
            current = None
    return gates, abandoned


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--status", action="store_true", help="accepted for call-site clarity")
    parser.add_argument("files", nargs="+", type=Path)
    args = parser.parse_args()

    met = 0
    unmet = 0
    abandoned_count = 0
    for path in args.files:
        if not path.is_file():
            print(f"gate-status: cannot read {path}", file=sys.stderr)
            return 2
        gates, abandoned = parse(path)
        if not gates:
            print(f"{path}: no gates found")
            continue
        for gate in gates:
            gate_id = str(gate["id"])
            if gate_id in abandoned:
                abandoned_count += 1
                continue
            evidence = gate["evidence"]
            if gate["checked"] and evidence and str(evidence).lower() != "pending":
                met += 1
            else:
                unmet += 1
                reason = "unchecked" if not gate["checked"] else "checked but EVIDENCE pending"
                print(f"  UNMET {gate_id} ({reason}): {gate['title']}")
        print(f"{path}: {len(gates)} gates")

    if unmet:
        suffix = f", abandoned: {abandoned_count}" if abandoned_count else ""
        print(f"UNMET: {unmet} (met: {met}{suffix})")
        return 1
    suffix = f", {abandoned_count} abandoned" if abandoned_count else ""
    print(f"ALL MET ({met} met{suffix})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
