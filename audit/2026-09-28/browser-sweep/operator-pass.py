from browser import *
s='ratahq-operator'
# Existing session; approvals already recorded. Initial queue was blank before explicit refresh.
click('onboard-submit',s);record('onboard-empty',read(['onboard-result'],s))
fill({'onboard-app':'application-local-demo'},s);click('onboard-submit',s);record('onboard-confirm',read(['confirm-dialog'],s));gc('press','Escape',session=s);record('onboard-cancel',read(['onboard-result','operations-body'],s))
click('onboard-submit',s);click('confirm-accept',s);time.sleep(.6);record('onboard-existing',read(['onboard-result','lookup-id'],s));click('lookup-submit',s);record('operation-lookup',read(['lookup-result'],s))
fill({'lookup-id':'z'},s);click('lookup-submit',s);record('operation-invalid',read(['lookup-result'],s))
fill({'lookup-id':'0'*64},s);click('lookup-submit',s);record('operation-missing',read(['lookup-result'],s))
fill({'dispute-claim':json.loads((OUT/'claims.json').read_text())[-1]},s);click('dispute-submit',s);record('operator-dispute',read(['dispute-result'],s))
fill({'dispute-claim':'missing-browser-claim'},s);click('dispute-submit',s);record('operator-dispute-missing',read(['dispute-result'],s))
for f in ['problems','state','operator','all']:
 js('document.querySelector(\'[data-filter="'+f+'"]\').click()',s);record('activity-filter-'+f,read(['activity-feed','activity-empty'],s))
click('poll-toggle',s);record('poll-pause',read(['poll-toggle','sample-state'],s));click('poll-toggle',s)
# Newly approved consumer: verify every exposed action with a freshly approved credential.
c='ratahq-newclient';goto('/consumer',c);observe(c);gc('extract','--level','content',session=c);gc('upload','@11',str(pathlib.Path(ENV['fixture']).parent/'browser-credential.json'),session=c);click('consumer-unlock',c);time.sleep(.5)
t=json.loads((OUT/'sample-claim.json').read_text());t['receipt']='receipt-browser-newclient';t['subject']='subject-browser-sweep'
record('newclient-template-fields',list(t))
fill({'consumer-claim':json.dumps(t),'consumer-claim-grant':'owner-grant-local-demo'},c);click('consumer-claim-submit',c);time.sleep(.5)
fill({'consumer-claim-id':json.loads((OUT/'claims.json').read_text())[0]},c);click('consumer-dispute-submit',c);time.sleep(.5)
fill({'consumer-subject':'subject-browser-sweep','consumer-projection-grant':'owner-grant-local-demo','consumer-purpose':'living_record','consumer-recipient':'context-local-demo','consumer-period-start':'1','consumer-period-end':'2'},c);click('consumer-projection-submit',c);time.sleep(.5)
fill({'consumer-event':json.dumps({'event':{'event_id':'newclient-event','target_claim_id':'newclient-claim','kind':'Dispute','actor':'subject-browser-sweep','reason':'audit','occurred_at_unix_seconds':int(time.time()),'replacement_claim_id':None}})},c);click('consumer-event-submit',c);time.sleep(.5)
record('newclient-actions',read(['consumer-unlock-result','consumer-claim-result','consumer-event-result','consumer-projection-result','consumer-dispute-result'],c));record('newclient-responses',js('window.auditResponses.filter(r=>!r.path.includes("verify"))',c))
# Test rotation on the synthetic new client, then disable it. Generate an independent key in browser memory.
key=js('window.nobleEd25519.getPublicKey(window.nobleEd25519.utils.randomPrivateKey()).then(b=>btoa(String.fromCharCode(...b)).replaceAll("+","-").replaceAll("/","_").replace(/=+$/, ""))',c)
fill({'lifecycle-client':'client-browser-sweep-app','lifecycle-epoch-client':'1','lifecycle-epoch-key':'1','lifecycle-epoch-grant':'1','lifecycle-key-id':'key-browser-rotated','lifecycle-verifying':key},s)
click('lifecycle-submit',s);record('rotate-confirm',read(['confirm-dialog'],s));click('confirm-accept',s);time.sleep(.5);record('rotate-result',read(['lifecycle-result','lifecycle-lookup-id'],s));click('lifecycle-lookup-submit',s);record('rotate-lookup',read(['lifecycle-lookup-result'],s))
# Previously loaded original key should now be rejected.
click('consumer-dispute-submit',c);time.sleep(.5);record('newclient-rotated-away',read(['consumer-dispute-result','consumer-unlock-result','consumer-dispute-submit'],c))
js('document.querySelector(\'input[value="disable-authority"]\').click()',s)
fill({'lifecycle-epoch-client':'1','lifecycle-epoch-key':'2','lifecycle-epoch-grant':'1'},s);click('lifecycle-submit',s);click('confirm-accept',s);time.sleep(.5);record('disable-result',read(['lifecycle-result'],s))
record('operator-final-roster',read(['roster-apps','operations-body'],s));record('operator-errors',js('window.auditErrors',s))
