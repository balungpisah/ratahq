"""Real-service browser journey. Mutates only start-fixture.py's disposable database."""
from browser import *
import uuid
APP='remedy-'+uuid.uuid4().hex[:10]
SUBJECT='subject-'+APP
J='ratahq-remediation-join';O='ratahq-remediation-operator';C='ratahq-remediation-consumer'
def response(path,session):
    wait('window.auditResponses.some(r=>r.path==='+json.dumps(path)+')',session)
    return js('window.auditResponses.filter(r=>r.path==='+json.dumps(path)+').at(-1)',session)
def status_check(expected):
    js('window.auditResponses=[]',J)
    button=js('document.getElementById("join-status-refresh").hidden ? "join-status-check" : "join-status-refresh"',J)
    click(button,J)
    value=response('/join/status',J)
    assert value['status']==200,value
    data=json.loads(value['body']);data=data.get('result',data)
    assert data['status']==expected,data
    record('applicant-'+expected,{'status':data['status'],'request_id':data['request_id'],'application_id':data['application_id']})
    return data

goto('/join',J);observe(J)
fill({'join-application':APP,'join-key-id':'key-v1','join-contact':'review@example.invalid','join-subjects':SUBJECT},J)
click('join-generate',J)
wait('!document.getElementById("join-download").disabled',J)
js('(()=>{const original=URL.createObjectURL;URL.createObjectURL=blob=>{window.fixtureDownload=blob;return original.call(URL,blob)};return true})()',J)
click('join-download',J)
credential_text=js('window.fixtureDownload.text()',J)
credential=json.loads(credential_text)
assert set(credential)=={'client_id','key_id','seed'}
file=pathlib.Path(ENV['fixture']).parent/(APP+'.json');file.write_text(credential_text);file.chmod(0o600)
click('join-submit',J)
filed=response('/join/requests',J)
assert filed['status']==200,filed
wait('document.getElementById("join-request-result").innerText.includes("pending")',J)
click('join-download',J)
assert js('document.getElementById("join-submit").disabled',J),'re-download reopened filed request'
record('B13-filed-download',read(['join-submit','join-request-result'],J))
gc('upload','--selector','#join-status-file',str(file),session=J)
wait('!document.getElementById("join-status-check").disabled',J)
status_check('pending')

goto('/operator',O,True);observe(O)
fill({'gate-token':'browser-remediation-disposable-token-20260928'},O);click('gate-submit',O)
wait('!document.getElementById("live").hidden',O)
# Initial queue must load without pressing Refresh (B16).
wait('document.getElementById("approvals-list").innerText.includes('+json.dumps(APP)+')',O)
record('B16-initial-queue',{'application':APP,'queue':js('document.getElementById("approvals-list").innerText',O)})
js('(()=>{const card=[...document.querySelectorAll("#approvals-list article")].find(e=>e.querySelector("h4").textContent==='+json.dumps(APP)+');[...card.querySelectorAll("button")].find(b=>b.textContent==="Approve").click();return true})()',O)
wait('document.getElementById("confirm-dialog").open',O);click('confirm-accept',O)
wait('window.auditResponses.some(r=>r.path.includes("/approve")&&r.status===200)',O)
status_check('approved')

# Live inventory includes the approved application independently of this shell's operation list.
click('clients-refresh',O)
wait('document.getElementById("clients-body").innerText.includes('+json.dumps(APP)+')',O)
record('B15-approved-inventory',{'application':APP,'clients':js('document.getElementById("clients-body").innerText',O)})

goto('/consumer',C);observe(C)
gc('upload','--selector','#consumer-file',str(file),session=C);click('consumer-unlock',C)
wait('!document.getElementById("consumer-claim-submit").disabled',C)
record('approved-console-unlock',read(['consumer-client-id','consumer-unlock-result'],C))
# Keep only the path to disposable credential data for later probes; no seed in audit artifacts.
(OUT/'journey-state.json').write_text(json.dumps({'application':APP,'subject':SUBJECT,'credential_file':str(file),'sessions':{'join':J,'operator':O,'consumer':C}},indent=2))
print('REGISTRATION_APPROVAL_JOURNEY_OK')
