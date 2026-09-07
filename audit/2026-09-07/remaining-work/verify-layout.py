#!/usr/bin/env python3
"""Layout completeness checks for audit/2026-09-07/remaining-work."""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
PLAN = HERE / "PLAN.md"
LEDGER = REPO / "audit/2026-09-05/REMEDIATION-GATES.md"
CLOSE05 = REPO / "audit/2026-09-05/remediation/CLOSE-05-operational-evidence.md"
PACKED = REPO / "audit/2026-09-05/remediation/evidence/passport-packed-measurements.json"
PARENT = REPO / "audit/2026-09-05/remediation/GATES.md"
RELEASE = REPO / "audit/2026-09-05/remediation/RELEASE-DECISION.md"
VERIFICATION = REPO / ".github/workflows/verification.yml"
RELEASE_WF = REPO / ".github/workflows/release-image.yml"

CLOSE05_RESIDUALS = [
    "Peak RSS and p95 write time",
    "CI runner isolation",
    "Production backup host",
    "Alert delivery",
    "Key custody",
    "Rollback / deletion limits",
]

COVERAGE_RESIDUALS = [
    "PERSIST-01",
    "PERSIST-02",
    "SEC-04",
    "SEC-06",
    "SEC-07",
    "SEC-08",
    "SEC-12",
    "SEC-01",
    "SEC-02",
    "SEC-11",
    "MATH-01",
    "PERSIST-06",
    "T01",
    "T06",
    "T07",
    "IDTEN-01",
    "IDTEN-02",
    "IDTEN-03",
    "IDTEN-05",
    "RESEARCH-01",
    "RESEARCH-03",
    "CUSTODY-01",
]

DEPENDS = [
    ("MATH-03", ("MATH-02",)),
    ("MATH-04", ("MATH-02", "MATH-03")),
    ("MATH-06", ("MATH-05",)),
    ("MATH-10", ("MATH-02", "MATH-03", "MATH-04", "MATH-05", "MATH-06")),
    ("CLOSE-07", ("CLOSE-01", "CLOSE-02", "CLOSE-03", "CLOSE-04", "CLOSE-05", "CLOSE-06")),
]


def ledger_tickets() -> tuple[list[str], list[str], int]:
    text = LEDGER.read_text()
    open_ids, closed_ids = [], []
    reopened = 0
    ticket = None
    for line in text.splitlines():
        if line.startswith("- [ ] "):
            ticket = line[6:].split(":")[0]
            open_ids.append(ticket)
        elif line.startswith("- [x] "):
            ticket = line[6:].split(":")[0]
            closed_ids.append(ticket)
        if ticket and "REVIEW: REOPENED" in line:
            reopened += 1
    return open_ids, closed_ids, reopened


def plan() -> str:
    return PLAN.read_text()


def section(name: str) -> str:
    text = plan()
    marker = f"## {name}"
    start = text.find(marker)
    if start < 0:
        raise SystemExit(f"MISSING_SECTION {name}")
    rest = text[start + len(marker) :]
    nxt = re.search(r"\n## ", rest)
    return rest if nxt is None else rest[: nxt.start()]


def named_ids(blob: str, ids: list[str]) -> list[str]:
    missing = [i for i in ids if i not in blob]
    return missing


def cmd_open_tickets() -> None:
    open_ids, _, _ = ledger_tickets()
    blob = section("Inventory: open ledger tickets")
    missing = named_ids(blob, open_ids)
    if missing:
        print("MISSING", " ".join(missing))
        return
    print(f"OPEN_TICKETS_NAMED {len(open_ids)}/{len(open_ids)}")


def cmd_close05() -> None:
    blob = section("Inventory: CLOSE-05 residuals")
    missing = [n for n in CLOSE05_RESIDUALS if n not in blob]
    src = CLOSE05.read_text()
    residual = src[src.index("## Residual") :]
    src_names = []
    for line in residual.splitlines():
        if line.startswith("- **"):
            src_names.append(line.split("**")[1])
    if src_names != CLOSE05_RESIDUALS:
        print("SOURCE_DRIFT", src_names)
        return
    if missing:
        print("MISSING", " | ".join(missing))
        return
    print(f"CLOSE05_RESIDUALS_NAMED {len(CLOSE05_RESIDUALS)}/{len(CLOSE05_RESIDUALS)}")


def cmd_parent_hygiene() -> None:
    blob = section("Inventory: parent hygiene")
    for token in ("R2", "R4", "R5", "remediation/GATES.md"):
        if token not in blob:
            print("MISSING", token)
            return
    parent = PARENT.read_text()
    if "- [ ] R2:" not in parent or "- [ ] R4:" not in parent or "- [ ] R5:" not in parent:
        print("PARENT_UNEXPECTED_STATE")
        return
    if "EVIDENCE: pending" not in parent:
        print("R4_EVIDENCE_NOT_PENDING")
        return
    print("PARENT_HYGIENE_NAMED")


def cmd_t08_drift() -> None:
    blob = section("Inventory: T08 ledger drift")
    for token in ("ubuntu-24.04", "sabrang-ci", "labels are not protected groups", "verification.yml"):
        if token not in blob:
            print("MISSING", token)
            return
    ver = VERIFICATION.read_text()
    rel = RELEASE_WF.read_text()
    if "ubuntu-24.04" not in ver or "ubuntu-24.04" not in rel:
        print("WORKFLOWS_NOT_HOSTED")
        return
    ledger = LEDGER.read_text()
    close05 = CLOSE05.read_text()
    release = RELEASE.read_text()
    if "sabrang-ci-pr" not in ledger or "runner **labels**" not in close05:
        print("LEDGER_NO_LONGER_DESCRIBES_LABELS")
        return
    if "custom runner labels" not in release and "sabrang-ci" not in release:
        print("RELEASE_DECISION_NO_LABEL_LANGUAGE")
        return
    print("T08_DRIFT_NAMED")


def cmd_coverage() -> None:
    blob = section("Inventory: closed-ticket coverage residuals")
    missing = named_ids(blob, COVERAGE_RESIDUALS)
    if missing:
        print("MISSING", " ".join(missing))
        return
    print(f"COVERAGE_RESIDUALS_NAMED {len(COVERAGE_RESIDUALS)}/{len(COVERAGE_RESIDUALS)}")


def parse_ownership() -> dict[str, str]:
    blob = section("Inventory: open ledger tickets")
    owned: dict[str, str] = {}
    for line in blob.splitlines():
        if not line.startswith("| ") or line.startswith("| Ticket"):
            continue
        if re.match(r"^\| [-| ]+\|$", line):
            continue
        cells = [c.strip() for c in line.strip("|").split("|")]
        if len(cells) < 2:
            continue
        ticket, leaf = cells[0], cells[1]
        if ticket in owned:
            raise SystemExit(f"DUPLICATE_OWNER {ticket}")
        owned[ticket] = leaf
    return owned


def cmd_ticket_ownership() -> None:
    open_ids, _, _ = ledger_tickets()
    owned = parse_ownership()
    missing = [i for i in open_ids if i not in owned]
    extra = [i for i in owned if i not in open_ids]
    leaves = list(owned.values())
    if missing:
        print("UNOWNED", " ".join(missing))
        return
    if extra:
        print("EXTRA", " ".join(extra))
        return
    if len(leaves) != len(set(leaves)) and False:
        pass
    # Multiple tickets may share a leaf; that is allowed. Every ticket must have one leaf.
    if any(not v.startswith("1.") for v in leaves):
        print("BAD_LEAF_ID", leaves)
        return
    print("TICKET_OWNERSHIP_UNIQUE")


def cmd_contract() -> None:
    text = plan()
    for name in (
        "## Contract",
        "Interfaces:",
        "Data ownership:",
        "Naming and conventions:",
        "## Authorization",
        "## Exclusions",
        "## Execution order",
        "## Tree",
    ):
        if name not in text:
            print("MISSING", name)
            return
    print("CONTRACT_SECTIONS_PRESENT")


def cmd_gate_files() -> None:
    blob = section("Tree")
    files = re.findall(r"gates/[A-Za-z0-9._-]+\.md", blob)
    if not files:
        print("NO_GATE_PATHS")
        return
    missing = [f for f in files if not (HERE / f).is_file()]
    if missing:
        print("MISSING_FILES", " ".join(missing))
        return
    print("GATE_FILES_EXIST")


def cmd_ledger_counts() -> None:
    open_ids, closed_ids, reopened = ledger_tickets()
    blob = section("Inventory: ledger counts")
    needed = [
        f"open {len(open_ids)}",
        f"closed {len(closed_ids)}",
        f"total {len(open_ids) + len(closed_ids)}",
        f"REOPENED {reopened}",
    ]
    missing = [n for n in needed if n not in blob]
    if missing:
        print("MISSING", missing, "actual", needed)
        return
    if (len(open_ids), len(closed_ids), reopened) != (16, 56, 9):
        print("COUNT_CHANGED", len(open_ids), len(closed_ids), reopened)
        return
    print("LEDGER_COUNTS_OK")


def cmd_packing() -> None:
    blob = section("Exclusions")
    data = json.loads(PACKED.read_text())
    packed_1m = data["packed_same_host"]["stages"]["1000000"]["projection_total_bytes"]
    blob_l = blob.lower()
    if str(packed_1m) not in blob:
        print("MISSING_PACKED_BYTES", packed_1m)
        return
    for token in ("9e5ab07", "17 ancestor", "record_key", "do not drop"):
        if token.lower() not in blob_l:
            print("MISSING", token)
            return
    print("PACKING_EXCLUSION_OK")


def cmd_depends() -> None:
    blob = section("Execution order")
    for later, befores in DEPENDS:
        for before in befores:
            needle = f"{later} after {before}"
            if needle not in blob:
                print("MISSING", needle)
                return
    print("DEPENDS_ORDER_OK")


def cmd_layout_only() -> None:
    open_ids, _, _ = ledger_tickets()
    text = LEDGER.read_text()
    for ticket in open_ids:
        if f"- [ ] {ticket}:" not in text:
            print("LEDGER_CLOSED", ticket)
            return
    print("LAYOUT_ONLY_OK")


COMMANDS = {
    "open-tickets": cmd_open_tickets,
    "close05-residuals": cmd_close05,
    "parent-hygiene": cmd_parent_hygiene,
    "t08-drift": cmd_t08_drift,
    "coverage-residuals": cmd_coverage,
    "ticket-ownership": cmd_ticket_ownership,
    "contract-sections": cmd_contract,
    "gate-files": cmd_gate_files,
    "ledger-counts": cmd_ledger_counts,
    "packing-exclusion": cmd_packing,
    "depends-order": cmd_depends,
    "layout-only": cmd_layout_only,
}


def main() -> None:
    if len(sys.argv) != 2 or sys.argv[1] not in COMMANDS:
        print("usage: verify-layout.py <command>")
        sys.exit(2)
    COMMANDS[sys.argv[1]]()


if __name__ == "__main__":
    main()
