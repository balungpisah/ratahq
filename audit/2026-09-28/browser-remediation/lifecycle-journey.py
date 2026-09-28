from browser import *
S=json.loads((OUT/'journey-state.json').read_text());C=S['sessions']['consumer'];claims=json.loads((OUT/'evidence/B14-six-guided-templates.json').read_text());ids=[r['response']['result']['claim_id'] for r in claims]
results=[]
for kind,target,replacement in [('Dispute',ids[0],''),('Finality',ids[0],''),('Withdrawal',ids[1],''),('Correction',ids[2],''),('Supersession',ids[3],ids[5]),('Revocation',ids[4],''),('Expiry',ids[5],'')]:
 fill({'consumer-event':'','consumer-event-kind':kind,'consumer-event-claim-id':target,'consumer-event-actor':S['subject'],'consumer-event-reason':'Disposable browser regression '+kind,'consumer-event-replacement':replacement},C)
 js('window.auditResponses=[]',C);click('consumer-event-submit',C)
 wait('window.auditResponses.some(r=>r.path==="/consumer/lifecycle-events")',C)
 r=js('window.auditResponses.find(r=>r.path==="/consumer/lifecycle-events")',C)
 assert r['status']==200,{'kind':kind,**r}
 wait('!document.getElementById("consumer-event-submit").disabled',C)
 results.append({'kind':kind,'response':json.loads(r['body']),'ui':js('document.getElementById("consumer-event-result").innerText',C)})
record('seven-lifecycle-live',results)
print('LIFECYCLE_JOURNEY_OK')
