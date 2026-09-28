"""Document wiring invariants, independent from browser behavior tests."""
from collections import Counter
from html.parser import HTMLParser
from pathlib import Path
import json
ROOT=Path(__file__).resolve().parents[3]
class Document(HTMLParser):
    def __init__(self):super().__init__();self.ids=[];self.labels=[];self.refs=[];self.fragments=[];self.scripts=[]
    def handle_starttag(self,tag,attrs):
        a=dict(attrs)
        if 'id' in a:self.ids.append(a['id'])
        if tag=='label' and 'for' in a:self.labels.append(a['for'])
        for key in ('aria-describedby','aria-labelledby','aria-controls'):
            self.refs.extend(a.get(key,'').split())
        if tag=='a' and a.get('href','').startswith('#'):self.fragments.append(a['href'][1:])
        if tag=='script' and a.get('src'):self.scripts.append(a['src'])
results=[]
for name in ('landing','index','join','consumer','operator'):
    p=ROOT/'engine/ratahq-shell/static'/f'{name}.html';d=Document();d.feed(p.read_text())
    ids=set(d.ids);problems=[]
    problems.extend('duplicate id '+key for key,n in Counter(d.ids).items() if n>1)
    problems.extend('missing label target '+key for key in d.labels if key not in ids)
    problems.extend('missing aria target '+key for key in d.refs if key not in ids)
    problems.extend('missing fragment target '+key for key in d.fragments if key not in ids)
    problems.extend('missing script '+src for src in d.scripts if src.startswith('/static/') and not (p.parent/({'/static/noble-ed25519.js':'vendor/noble-ed25519-1.2.6.js'}.get(src,src.removeprefix('/static/')))).is_file())
    results.append({'document':name,'problems':problems})
print(json.dumps(results,indent=2))
assert not any(row['problems'] for row in results),'document wiring failed'
print('STATIC_DOCUMENT_SEMANTICS_OK')
