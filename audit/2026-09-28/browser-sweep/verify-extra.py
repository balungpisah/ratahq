from browser import *
# Correct asynchronous execution; retain rotated synthetic key privately for verification.
s='ratahq-operator';c='ratahq-newclient'
key=js('(()=>{window.auditRotationSeed=window.nobleEd25519.utils.randomPrivateKey();return window.nobleEd25519.getPublicKey(window.auditRotationSeed).then(b=>btoa(String.fromCharCode(...b)).replaceAll("+","-").replaceAll("/","_").replace(/=+$/, ""))})()',c)
js('document.querySelector(\'input[value="rotate-key"]\').click()',s);click('lifecycle-key-regen',s)
fill({'lifecycle-epoch-client':'1','lifecycle-epoch-key':'1','lifecycle-epoch-grant':'1','lifecycle-key-id':'key-browser-rotated','lifecycle-verifying':key},s);click('lifecycle-submit',s);click('confirm-accept',s);time.sleep(.7)
record('rotate-confirmed',read(['lifecycle-result','lifecycle-lookup-id'],s));click('lifecycle-lookup-submit',s);record('rotate-lookup-confirmed',read(['lifecycle-lookup-result'],s))
click('consumer-dispute-submit',c);time.sleep(.5);record('revoked-credential-ui',read(['consumer-dispute-result','consumer-unlock-result','consumer-dispute-submit'],c))
js('document.querySelector(\'input[value="disable-authority"]\').click()',s)
# Epochs from actual successful result; client/key both advance on rotation.
r=js('window.auditResponses.filter(r=>r.path.includes("lifecycle")&&r.status===200).slice(-1)',s)
record('rotation-response',r)
inner=json.loads(r[0]['body'])['result']
fill({'lifecycle-epoch-client':str(inner['client_epoch']),'lifecycle-epoch-key':str(inner['key_epoch']),'lifecycle-epoch-grant':str(inner['grant_epoch'])},s);click('lifecycle-submit',s);click('confirm-accept',s);time.sleep(.6);record('disable-confirmed',read(['lifecycle-result'],s))
# Approval operation lookup using the operation actually created through this shell.
ops=js('window.auditResponses.filter(r=>r.path.includes("/approve")&&r.status===200)',s);operation=json.loads(ops[0]['body'])['result']['operation_id']
fill({'lookup-id':operation},s);click('lookup-submit',s);record('approval-operation-lookup',read(['lookup-result'],s))
# Re-load and confirm queue does not fetch itself, even when session resumes.
goto('/operator',s,True);time.sleep(.8);record('operator-resume-queue',read(['approvals-list','approvals-meta','sample-state'],s))
click('lock-button',s);record('operator-locked',js('({gateHidden:document.getElementById("gate").hidden,consoleHidden:document.getElementById("console").hidden,token:document.getElementById("gate-token").value})',s));goto('/operator',s,True);record('operator-logout-reload',snap('operator-logout-reload',s))
fill({'gate-token':'bad-test-token'},s);click('gate-submit',s);record('operator-invalid-token-visible',snap('operator-invalid-token-visible',s))
fill({'gate-token':'browser-sweep-disposable-token-20260928'},s);click('gate-submit',s)
