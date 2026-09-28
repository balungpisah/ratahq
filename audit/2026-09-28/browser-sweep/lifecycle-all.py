from browser import *
s='ratahq-transitions';goto('/workbench',s);observe(s);rows=[]
for kind in ['Dispute','Finality','Withdrawal','Correction','Supersession','Revocation','Expiry']:
 fill({'capture-example':'collaboration'},s);click('capture-submit',s);time.sleep(.3)
 claim=read(['dispute-claim-id'],s)['dispute-claim-id']['value']
 replacement=None
 if kind in ['Correction','Supersession']:
  fill({'capture-example':'collaboration'},s);click('capture-submit',s);time.sleep(.3);replacement=read(['dispute-claim-id'],s)['dispute-claim-id']['value'];fill({'dispute-claim-id':claim},s)
 fill({'lifecycle-kind':kind},s)
 event=js('JSON.parse(document.getElementById("lifecycle-body").value)',s);event['event']['target_claim_id']=claim
 if replacement:event['event']['replacement_claim_id']=replacement
 fill({'lifecycle-body':json.dumps(event)},s);click('lifecycle-submit',s);time.sleep(.3)
 response=read(['response-status','response-output'],s)
 click('dispute-submit',s);time.sleep(.25)
 rows.append({'transition':kind,'response':response,'readback':read(['response-status','response-output'],s)})
record('all-lifecycle-transitions',rows)
# Explicit idempotency replay (same claim, key) and conflict (same key, different claim).
fill({'capture-example':'community','capture-key':'browser-explicit-replay-key-00001'},s);click('capture-submit',s);a=read(['response-output','response-status'],s);click('capture-submit',s);b=read(['response-output','response-status'],s)
fill({'capture-example':'community'},s);click('capture-submit',s);d=read(['response-output','response-status'],s);record('workbench-idempotency',{'first':a,'replay':b,'changed':d})
fill({'capture-key':'','capture-epoch':'2'},s);click('capture-submit',s);record('workbench-stale-epoch',read(['response-output','response-status'],s))
# Safe same-origin network failure simulation after saving last result.
fill({'capture-epoch':'1'},s);js('(()=>{window.auditOriginalFetch=window.fetch;window.fetch=async()=>{throw new TypeError("Network failure injected for audit")};return true})()',s);click('capture-submit',s);record('workbench-network-error',read(['response-output','response-status','exchange-state'],s));js('window.fetch=window.auditOriginalFetch',s)
# Consumer network error wrongly framed as refusal; real fresh fixture unlock first.
c='ratahq-network';goto('/consumer',c);gc('extract','--level','content',session=c);gc('upload','@11',str(pathlib.Path(ENV['fixture'])/ENV['bootstrap']['files']['demo_credential']),session=c);click('consumer-unlock',c);time.sleep(.5)
fill({'consumer-claim-id':json.loads((OUT/'claims.json').read_text())[0]},c);js('(()=>{window.fetch=async()=>{throw new TypeError("Network failure injected for audit")};return true})()',c);click('consumer-dispute-submit',c);record('consumer-network-error',read(['consumer-dispute-result'],c))
