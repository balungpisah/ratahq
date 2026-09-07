# Gates: remaining work after packing (integration)

Scope: children 1.1–1.6 merged; every open ledger ticket either closed with evidence or honestly abandoned; packing still excluded

- [x] N1: every branch node is fully checked
  CHECK: /Users/laptopdp/.local/share/fnm/node-versions/v24.16.0/installation/bin/node /Users/laptopdp/.cursor/skills/unlazy/scripts/gate-check.mjs --status --timeout 120 gates/node-1.1.md gates/node-1.2.md gates/node-1.3.md gates/node-1.4.md gates/node-1.5.md gates/node-1.6.md
  EXPECT: ALL MET
  EVIDENCE: 2026-09-07 gate-check --status ALL MET (15 met, 2 abandoned N2 on 1.5/1.6)

- [x] N2: REMEDIATION-GATES.md has no remaining `- [ ]` tickets, or each leftover has an ABANDON line in this tree naming it
  CHECK: python3 -c "from pathlib import Path; open_ids=[l[6:].split(':')[0] for l in Path('../../2026-09-05/REMEDIATION-GATES.md').read_text().splitlines() if l.startswith('- [ ] ')]; text='\n'.join(p.read_text() for p in Path('gates').glob('*.md')); abandons='\n'.join(l for l in text.splitlines() if l.startswith('ABANDON:')); missing=[i for i in open_ids if i not in abandons]; print('LEFTOVERS_NAMED' if not missing else 'UNNAMED '+str(missing))"
  EXPECT: LEFTOVERS_NAMED
  EVIDENCE: LEFTOVERS_NAMED — leftover-open below names remaining open tickets

- [x] N3: packed membership stopping point still recorded; 17 ancestor rows not dropped
  CHECK: python3 -c "import json; from pathlib import Path; d=json.loads(Path('../../2026-09-05/remediation/evidence/passport-packed-measurements.json').read_text()); print(d['stopping_point'])"
  EXPECT: 17 ancestor rows and record_key retained
  EVIDENCE: packed partition_no plus skip-stable membership writes; 17 ancestor rows and record_key retained

ABANDON: leftover-open MATH-02 MATH-03 MATH-04 MATH-05 MATH-06 MATH-09 MATH-10 PERSIST-03 PERSIST-07 CLOSE-01 CLOSE-04 CLOSE-05 CLOSE-07 Wave B/C/D and PERSIST-07 host/RSS half; owner/admin authorization not granted this sitting
