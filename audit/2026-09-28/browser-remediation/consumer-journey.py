"""Live guided-template, duplicate, history and unknown-outcome checks."""
from browser import *
import importlib.util
state=json.loads((OUT/'journey-state.json').read_text());C=state['sessions']['consumer']
proof_spec=importlib.util.spec_from_file_location('probes',OUT/'reliability-probes.py');probes=importlib.util.module_from_spec(proof_spec);proof_spec.loader.exec_module(probes)
results=[]
def response(path):
 wait('window.auditResponses.some(r=>r.path==='+json.dumps(path)+')',C)
 return js('window.auditResponses.filter(r=>r.path==='+json.dumps(path)+').at(-1)',C)
def template(kind):
 fill({'consumer-claim':''},C)
 fill({'consumer-claim-template':kind},C)
 fill({'consumer-guided-subject':state['subject'],'consumer-guided-actor':state['subject']},C)
 click('consumer-guided-apply',C)
 fill({'consumer-claim-grant':'owner-grant-remediation-00000001'},C)
 js('window.auditResponses=[]',C)
for kind in ['community','collaboration','marketplace','learning','credential','inference']:
 template(kind)
 if kind=='community':probes.duplicate_submit(C)
 else:click('consumer-claim-submit',C)
 r=response('/consumer/typed-claims');assert r['status']==200,{'kind':kind,**r}
 wait('!document.getElementById("consumer-claim-submit").disabled',C)
 data=json.loads(r['body']);results.append({'template':kind,'response':data})
 text=js('document.getElementById("consumer-claim-result").innerText',C)
 assert 'claim' in text.lower() and 'epoch' in text.lower(),text
record('B14-six-guided-templates',results)
record('B08-live-result',read(['consumer-claim-result'],C))
# Drop one response after the actual server has committed. The UI must not claim refusal.
template('community')
js('''(()=>{const original=window.fetch;window.dropOnce=true;window.fetch=async(...args)=>{const r=await original(...args);if(window.dropOnce&&String(args[0])==='/consumer/typed-claims'){window.dropOnce=false;await r.clone().text();throw new TypeError('synthetic response loss after commit')}return r};return true})()''',C)
click('consumer-claim-submit',C)
wait('document.getElementById("consumer-claim-result").innerText.includes("unknown")',C)
record('B10-unknown-outcome',read(['consumer-claim-result','consumer-claim-submit'],C))
credential=json.loads(pathlib.Path(state['credential_file']).read_text());probes.inspect_storage(C,credential['seed'])
click('consumer-history-load',C)
r=response('/consumer/history');assert r['status']==200,r
wait('document.getElementById("consumer-claim-result").innerText.includes("Committed action found")',C)
record('unknown-reconciled-exact-key',read(['consumer-claim-result','consumer-history-result'],C))
# Detail is a real authenticated request.
js('document.querySelector("#consumer-history-list button").click()',C)
r=response('/consumer/history/detail');assert r['status']==200,r
record('history-authorized-detail',json.loads(r['body']))
print('CONSUMER_LIVE_JOURNEY_OK')
