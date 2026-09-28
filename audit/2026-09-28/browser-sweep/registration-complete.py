from browser import *
from datetime import datetime
import re
s='ratahq-operator';j='ratahq-join-extra';c='ratahq-new-flow'
def register(app):
 goto('/join',j);observe(j);fill({'join-application':app,'join-key-id':'key-v1','join-contact':'audit@example.invalid','join-subjects':'subject-'+app},j);click('join-generate',j)
 js('(()=>{window.auditDownload=null;const f=URL.createObjectURL;URL.createObjectURL=b=>{window.auditDownload=b;return f.call(URL,b)};return true})()',j);click('join-download',j)
 raw=subprocess.run(['ghostchrome','-s',j,'eval','window.auditDownload.text()','--raw'],capture_output=True,text=True,check=True).stdout
 file=pathlib.Path(ENV['fixture']).parent/(app+'.json');file.write_text(raw);file.chmod(0o600)
 click('join-submit',j);time.sleep(.5);record(app+'-filed',read(['join-request-result'],j));return file
file=register('browser-refuse')
goto('/consumer',c);observe(c);gc('extract','--level','content',session=c);gc('upload','@11',str(file),session=c);click('consumer-unlock',c);time.sleep(.5);record('pending-credential',read(['consumer-unlock-result'],c))
fill({'approvals-filter':'pending'},s);click('approvals-refresh',s);gc('click','--by-role','button','--by-name','Refuse',session=s);record('refuse-needs-reason',read(['approvals-result'],s))
reason=js('document.querySelector("#approvals-list input").id',s);fill({reason:'Disposable browser audit refusal'},s);gc('click','--by-role','button','--by-name','Refuse',session=s);click('confirm-accept',s);record('refusal-recorded',read(['approvals-result'],s))
fill({'approvals-filter':'refused'},s);click('approvals-refresh',s);record('refused-filter',read(['approvals-list'],s))
file=register('browser-fullflow')
fill({'approvals-filter':'pending'},s);click('approvals-refresh',s);gc('click','--by-role','button','--by-name','Approve',session=s);click('confirm-accept',s);time.sleep(.6);record('fullflow-approved',read(['approvals-result'],s))
goto('/consumer',c);observe(c);gc('extract','--level','content',session=c);gc('upload','@11',str(file),session=c);click('consumer-unlock',c);time.sleep(.5)
w='ratahq-samples';fill({'capture-example':'learning'},w);claim=js('JSON.parse(document.getElementById("capture-body").value)',w)
claim.update(subject='subject-browser-fullflow',actor='subject-browser-fullflow',receipt='receipt-browser-fullflow',context_ref='context-browser-fullflow')
fill({'consumer-claim':json.dumps(claim),'consumer-claim-grant':'owner-grant-browser-fullflow'},c);click('consumer-claim-submit',c);time.sleep(.7);record('fullflow-claim',read(['consumer-claim-result'],c))
fill({'consumer-subject':'subject-browser-fullflow','consumer-projection-grant':'owner-grant-browser-fullflow','consumer-purpose':'living_record','consumer-recipient':'context-browser-fullflow','consumer-period-start':str(int(datetime.fromisoformat(claim['period']['from'].replace('Z','+00:00')).timestamp())),'consumer-period-end':str(int(datetime.fromisoformat(claim['period']['to'].replace('Z','+00:00')).timestamp()))},c);click('consumer-projection-submit',c);time.sleep(.5);record('fullflow-projection',read(['consumer-projection-result'],c))
fill({'consumer-claim-id':claim['receipt']},c);click('consumer-dispute-submit',c);time.sleep(.5);record('fullflow-dispute-active',read(['consumer-dispute-result'],c))
event={'event':{'event_id':'event-browser-fullflow','target_claim_id':claim['receipt'],'kind':'Dispute','actor':claim['subject'],'reason':'browser audit','occurred_at_unix_seconds':int(time.time()),'replacement_claim_id':None}}
fill({'consumer-event':json.dumps(event)},c);click('consumer-event-submit',c);time.sleep(.5);click('consumer-dispute-submit',c);record('fullflow-lifecycle',read(['consumer-event-result','consumer-dispute-result'],c));record('fullflow-network',js('window.auditResponses.filter(r=>!r.path.includes("verify"))',c))
# File picker validation and lock/reset.
click('consumer-lock',c);record('fullflow-locked',read(['consumer-client-id','consumer-key-id','consumer-claim-submit','consumer-unlock-result'],c))
invalid=pathlib.Path(ENV['fixture']).parent/'invalid.json';invalid.write_text('{invalid')
gc('extract','--level','content',session=c);gc('upload','@11',str(invalid),session=c);click('consumer-unlock',c);record('consumer-invalid-file',read(['consumer-unlock-result'],c))
# One extra filing after burst should be explainable to the user.
click('join-download',j);record('join-download-reenables-filed',read(['join-submit','join-request-result'],j));click('join-submit',j);time.sleep(.5);record('join-rate-or-duplicate',read(['join-request-result'],j))
