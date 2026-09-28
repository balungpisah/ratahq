from browser import *
from datetime import datetime
c='ratahq-new-flow';j='ratahq-join-extra'
claim=js('JSON.parse(document.getElementById("consumer-claim").value)',c)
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
