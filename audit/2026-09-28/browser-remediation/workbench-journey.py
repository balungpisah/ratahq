from browser import *
import uuid
W='ratahq-remediation-workbench';goto('/workbench',W);observe(W)
wait('document.getElementById("capture-body").value.length>100',W)
fill({'capture-key':''},W);js('window.auditResponses=[]',W);click('capture-submit',W)
wait('window.auditResponses.some(r=>r.path==="/demo/contribution/typed-claims")',W)
r=js('window.auditResponses.find(r=>r.path==="/demo/contribution/typed-claims")',W);assert r['status']==200,r
result=json.loads(r['body']);result=result.get('result',result);claim=result['claim_id']
local=read(['capture-local-result','capture-key'],W);assert claim in local['capture-local-result']['text'] and local['capture-key']['value'],local
record('B17-live-local-workbench-feedback',local)
# Correction's replacement is explicitly null, valid end-to-end.
fill({'lifecycle-kind':'Correction'},W)
body=json.loads(js('document.getElementById("lifecycle-body").value',W));body['event']['target_claim_id']=claim;body['event']['event_id']='event-correction-'+uuid.uuid4().hex[:12];body['event']['replacement_claim_id']=None
fill({'lifecycle-body':json.dumps(body),'lifecycle-key':''},W);js('window.auditResponses=[]',W);click('lifecycle-submit',W)
wait('window.auditResponses.some(r=>r.path==="/demo/contribution/lifecycle-events")',W)
r=js('window.auditResponses.find(r=>r.path==="/demo/contribution/lifecycle-events")',W);assert r['status']==200,r
record('B05-live-correction-null',{'status':r['status'],'result':json.loads(r['body']),'local':read(['lifecycle-local-result'],W)})
# Date validation blocks transport and focuses the required UTC field.
fill({'passport-start-date':''},W);js('window.auditResponses=[]',W);click('passport-submit',W)
assert js('window.auditResponses.length===0',W)
record('B18-live-empty-date',{'requests':0,'focus':js('document.activeElement.id',W),'result':read(['passport-local-result'],W)})
print('WORKBENCH_LIVE_JOURNEY_OK')
