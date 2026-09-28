from browser import *
s='ratahq-operator';click('approvals-refresh',s);record('approvals-pending',read(['approvals-list','approvals-result'],s))
record('approval-buttons',js('[...document.querySelectorAll("#approvals-list button")].map(e=>({text:e.textContent,disabled:e.disabled}))',s))
gc('click','--by-role','button','--by-name','Approve',session=s);record('approval-confirm',read(['confirm-dialog'],s));click('confirm-accept',s);record('approved',read(['approvals-result','approvals-list','roster-apps'],s))
fill({'approvals-filter':'approved'},s);click('approvals-refresh',s);record('approved-list',read(['approvals-list'],s))
goto('/consumer');observe();record('consumer-initial',snap('consumer-initial'));click('consumer-unlock');record('consumer-no-file',read(['consumer-unlock-result']))
# Use the actual downloaded credential file via GhostChrome's file upload.
snapshot=gc('extract','--level','content');import re
ref=re.search(r'\[input (@\d+)[^\]]*\] Credential file',snapshot)
record('file-ref',ref.group(1) if ref else snapshot)
if not ref:
 ref=re.search(r'\[[^\]]* (@\d+)[^\]]*\] Credential file',snapshot)
if not ref:raise RuntimeError('file ref not found')
gc('upload',ref.group(1),str(pathlib.Path(ENV['fixture']).parent/'browser-credential.json'));click('consumer-unlock');record('consumer-approved-unlock',read(['consumer-unlock-result','consumer-client-id','consumer-claim-submit']))
record('consumer-default-fields',js('[...document.querySelectorAll("input,textarea")].filter(e=>e.type!=="file").map(e=>({id:e.id,value:e.value,placeholder:e.placeholder}))'))
# Also exercise the fully provisioned demo fixture to distinguish setup gaps from action rendering defects.
gc('extract','--level','content');gc('upload',ref.group(1),str(pathlib.Path(ENV['fixture'])/ENV['bootstrap']['files']['demo_credential']));click('consumer-unlock');record('consumer-demo-unlock',read(['consumer-unlock-result']))
# Get a shipped claim sample from a separate workbench browser.
w='ratahq-samples';goto('/workbench',w);template=js('JSON.parse(document.getElementById("capture-body").value)',w);(OUT/'sample-claim.json').write_text(json.dumps(template,indent=2))
fill({'consumer-claim':json.dumps(template),'consumer-claim-grant':'owner-grant-local-demo','consumer-claim-epoch':'1'});click('consumer-claim-submit');record('consumer-claim-success',read(['consumer-claim-result','consumer-claim-id','consumer-event']));record('consumer-claim-network',js('window.auditResponses.filter(r=>!r.path.includes("verify"))'))
claim_id=template['receipt'];record('consumer-claim-id-used',claim_id)
fill({'consumer-claim-id':claim_id});click('consumer-dispute-submit');record('consumer-dispute-success',read(['consumer-dispute-result']));record('consumer-dispute-network',js('window.auditResponses.filter(r=>r.path.includes("dispute"))'))
start=js('document.getElementById("passport-start").value',w);end=js('document.getElementById("passport-end").value',w)
fill({'consumer-subject':'subject-demo-alex','consumer-projection-grant':'owner-grant-local-demo','consumer-purpose':'living_record','consumer-recipient':'context-local-demo','consumer-period-start':start,'consumer-period-end':end});click('consumer-projection-submit');record('consumer-projection-success',read(['consumer-projection-result']));record('consumer-projection-network',js('window.auditResponses.filter(r=>r.path.includes("projection"))'))
event={'event':{'event_id':'event-browser-consumer-dispute','target_claim_id':claim_id,'kind':'Dispute','actor':'subject-demo-alex','reason':'browser audit','occurred_at_unix_seconds':int(time.time()),'replacement_claim_id':None}}
fill({'consumer-event':json.dumps(event),'consumer-event-epoch':'1'});click('consumer-event-submit');record('consumer-event-success',read(['consumer-event-result']));record('consumer-event-network',js('window.auditResponses.filter(r=>r.path.includes("lifecycle"))'))
record('consumer-client-errors',js('window.auditErrors'))
