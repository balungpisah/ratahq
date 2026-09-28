"""Fail closed on incomplete regression evidence; behavioral probes remain the authority."""
import json
from pathlib import Path
p=Path(__file__).resolve().parent
source=json.loads((p.parent/'browser-sweep/findings.json').read_text())
report=json.loads((p/'regression-results.json').read_text())
expected={row['id'] for row in source}
seen=set()
for row in report:
    assert row['id'] in expected and row['id'] not in seen,row
    seen.add(row['id'])
    assert row['passed'] is True,row
    assert row['observation'].strip() and row['evidence'],row
    for name in row['evidence']:
        artifact=(p/name).resolve()
        assert artifact.is_relative_to(p.resolve()) and artifact.is_file() and artifact.stat().st_size>0,name
assert seen==expected,{'missing':sorted(expected-seen)}
print(f'REGRESSION_EVIDENCE_OK {len(seen)}/{len(expected)}')
