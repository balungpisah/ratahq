"""Verify audit bookkeeping and original-source preservation, not application safety."""
import collections
import hashlib
import json
import re
from pathlib import Path

here = Path(__file__).resolve().parent
root = here.parents[1]
ledger = (here / "REMEDIATION-GATES.md").read_text()
gates = re.findall(r"^- \[([ xX])\] ([A-Z][A-Z0-9-]*): (.+)$", ledger, re.MULTILINE)
packets = [(state, ticket, title) for state, ticket, title in gates if not ticket.startswith("CLOSE-")]
assert len(gates) == 72 and len(packets) == 65, (len(gates), len(packets))
assert len({ticket for _, ticket, _ in gates}) == len(gates), "duplicate gate IDs"
assert all(state == " " for state, _, _ in gates), "audit must not claim a remediation is complete"
expected = {
    **{f"MATH-{n:02}": "math.md" for n in range(1, 12)},
    **{f"SEC-{n:02}": "security.md" for n in range(1, 14)},
    **{f"SEC-RISK-{n:02}": "security.md" for n in range(1, 4)},
    **{f"PERSIST-{n:02}": "persistence.md" for n in range(1, 11)},
    **{f"T{n:02}": "tooling.md" for n in range(1, 12)},
    **{f"IDTEN-{n:02}": "identity-tenancy.md" for n in range(1, 6)},
    **{f"RESEARCH-{n:02}": "research.md" for n in range(1, 9)},
    **{f"CUSTODY-{n:02}": "research-custody.md" for n in range(1, 4)},
    "RT-01": "runtime-test-challenge.md",
}
assert {ticket for _, ticket, _ in packets} == set(expected), "missing or extra finding packet"
for ticket, report in expected.items():
    text = (here / report).read_text()
    source_id = ticket.removeprefix("SEC-") if ticket.startswith("SEC-RISK-") else ticket
    assert source_id in text, (ticket, report)

def slug(text):
    return re.sub(r"[^\w\- ]", "", text.lower()).replace(" ", "-")

for document in [here / "AUDIT.md", here / "REMEDIATION-GATES.md"]:
    for target in re.findall(r"\]\(([^)]+)\)", document.read_text()):
        if target.startswith(("https://", "http://")):
            continue
        filename, _, anchor = target.partition("#")
        path = document.parent / filename
        if path.name in {"verification-summary.json", "ISO-MAPPING.md"}:
            continue  # These two derived artifacts are written below.
        assert path.is_file(), f"broken local link: {target}"
        if anchor:
            headings = re.findall(r"^#{1,6} (.+)$", path.read_text(), re.MULTILINE)
            assert anchor in {slug(heading) for heading in headings}, f"broken heading: {target}"

inventory = json.loads((here / "inventory.json").read_text())
changed = [row["path"] for row in inventory
           if hashlib.sha256((root / row["path"]).read_bytes()).hexdigest() != row["sha256"]]
assert not changed, f"source changed since audit snapshot: {changed}"

def test_counts(name):
    output = (here / "evidence" / f"{name}.log").read_text()
    rows = re.findall(r"test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored;", output)
    return {"summaries": len(rows), "passed": sum(int(row[1]) for row in rows),
            "failed": sum(int(row[2]) for row in rows), "ignored": sum(int(row[3]) for row in rows)}

counts = {name: test_counts(name) for name in ["workspace", "research-fast", "persistence-witnesses"]}
assert counts["workspace"]["passed"] == 902 and counts["workspace"]["failed"] == 0
assert counts["workspace"]["ignored"] == 0
assert counts["research-fast"]["passed"] == 50
assert counts["persistence-witnesses"]["passed"] == 3
evidence = {}
for path in sorted((here / "evidence").glob("*.json")):
    value = json.loads(path.read_text())
    if "exit_code" in value:
        evidence[path.stem] = value["exit_code"]
assert evidence["admission"] != 0 and evidence["clean-environment"] != 0
assert evidence["regression-empty-refusal"] != 0
assert evidence["workspace"] == evidence["research-fast"] == evidence["persistence-witnesses"] == 0
priority = collections.Counter(re.match(r"P[123]", title).group() for _, _, title in packets)

factor_defaults = {"MATH": "R", "SEC": "S,R", "PERSIST": "R", "T": "R,M",
                   "IDTEN": "R", "RESEARCH": "R", "CUSTODY": "R", "RT": "R,M"}
overrides = {
    "MATH-01": "S,R", "MATH-03": "S,R", "MATH-06": "R,M", "MATH-07": "S,R",
    "MATH-09": "R,M", "MATH-10": "R,M", "MATH-11": "S,R",
    "SEC-05": "R,P", "SEC-06": "R", "SEC-07": "R,M", "SEC-08": "R,P",
    "SEC-11": "S,M", "SEC-12": "R,M", "SEC-13": "R,M",
    "SEC-RISK-01": "S", "SEC-RISK-02": "S", "SEC-RISK-03": "S,M",
    "PERSIST-02": "S,R", "PERSIST-04": "S,R", "PERSIST-05": "S,R",
    "PERSIST-06": "R,M", "PERSIST-07": "P,R", "PERSIST-08": "S,R",
    "PERSIST-09": "S,R", "PERSIST-10": "M,S,R",
    "T01": "S,R", "T03": "R", "T04": "S,R", "T05": "S,R", "T08": "S", "T10": "R",
    "IDTEN-02": "S,R", "IDTEN-04": "R,M", "IDTEN-05": "S,R",
    "RESEARCH-01": "R,M", "RESEARCH-02": "S,R", "RESEARCH-05": "P,R",
    "RESEARCH-06": "R,M", "RESEARCH-07": "P,M", "RESEARCH-08": "S,R",
    "CUSTODY-03": "S,R",
}
mapping = ["# Qualitative ISO/IEC 5055 factor mapping", "",
           "S = security; R = reliability; P = performance efficiency; M = maintainability.",
           "This is an engineering classification of every audit packet, not a conforming rule-set scan or numbered weakness assessment.",
           "Research-model assurance extends beyond what structural source measures alone establish.", "",
           "| Packet | Factors | Finding / risk / assurance requirement |",
           "| --- | --- | --- |"]
for _, ticket, title in packets:
    family = re.match(r"[A-Z]+", ticket).group()
    factors = overrides.get(ticket, factor_defaults[family])
    mapping.append(f"| [{ticket}]({expected[ticket]}) | {factors} | {title} |")
(here / "ISO-MAPPING.md").write_text("\n".join(mapping) + "\n")
summary = {"scope": "audit bookkeeping, not application safety", "source_files_preserved": len(inventory),
           "rust_files": sum(row["path"].endswith(".rs") for row in inventory),
           "rust_lines": sum(row["lines"] for row in inventory if row["path"].endswith(".rs")),
           "finding_packets": len(packets), "priorities_including_scoped_risks": dict(sorted(priority.items())),
           "closure_gates": len(gates)-len(packets), "remediation_met": 0, "remediation_open": len(gates),
           "test_counts": counts, "fresh_check_exit_codes": evidence,
           "source_changes_since_inventory": changed}
(here / "verification-summary.json").write_text(json.dumps(summary, indent=2) + "\n")
print(json.dumps(summary, indent=2))
print("AUDIT_BOOKKEEPING_OK")
