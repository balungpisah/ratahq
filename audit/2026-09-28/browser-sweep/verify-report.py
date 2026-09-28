from pathlib import Path
import json,re,collections
p=Path(__file__).resolve().parent
fs=json.loads((p/'findings.json').read_text());assert len(fs)==20;assert len({f['id'] for f in fs})==20
assert collections.Counter(f['priority'] for f in fs)=={'P1':3,'P2':15,'P3':2}
for f in fs:
 for name in f['evidence']:assert (p/'evidence'/name).is_file(),name
for target in re.findall(r'\]\(([^)]+)\)',(p/'REPORT.md').read_text()):
 if target.startswith('#'):continue
 assert (p/target).exists(),target
assert len(json.loads((p/'evidence/workbench-examples.json').read_text()))==6
for row in json.loads((p/'evidence/workbench-examples.json').read_text()):assert row['state']['response-status']['text']=='200 OK'
assert len(json.loads((p/'evidence/all-lifecycle-transitions.json').read_text()))==7
assert json.loads((p/'evidence/correction-default-result.json').read_text())['response-status']['text']=='200 OK'
assert json.loads((p/'evidence/pagination-verified.json').read_text())=={'pages':8,'signals':15,'unique':15}
assert len(json.loads((p/'evidence/responsive-layout.json').read_text()))==20
for surface in ['landing','workbench','join','consumer','operator']:
 result=json.loads((p/f'evidence/axe-{surface}.json').read_text());assert result['passes']>0;assert result['violations']
assert (p/'GATES.md').read_text().count('- [x]')==6
assert 'EVIDENCE: pending' not in (p/'GATES.md').read_text()
print('AUDIT VERIFIED: 20 findings, all evidence links present; 6/6 coverage gates recorded.')
