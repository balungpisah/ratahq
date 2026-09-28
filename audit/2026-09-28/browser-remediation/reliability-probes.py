"""Browser regression helpers. Caller supplies an authenticated synthetic consumer."""
from browser import *

def duplicate_submit(session):
    js('''(()=>{window.mutationProbe={sent:0,delivered:0};const original=window.fetch;window.fetch=async(...args)=>{if(!String(args[0]).includes('/consumer/typed-claims'))return original(...args);window.mutationProbe.sent++;const response=await original(...args);await new Promise(resolve=>setTimeout(resolve,800));window.mutationProbe.delivered++;return response};return true})()''',session)
    js("(()=>{const b=document.getElementById('consumer-claim-submit');b.click();b.click();return true})()",session)
    wait('window.mutationProbe.delivered===1',session)
    wait("!document.getElementById('consumer-claim-submit').disabled",session)
    evidence=js("({probe:window.mutationProbe,result:document.getElementById('consumer-claim-result').innerText})",session)
    assert evidence['probe']['sent']==1,evidence
    record('B02-duplicate-submit',evidence)

def lock_during_verify(session):
    js('''(()=>{window.verifyProbe={started:0,responseReceived:0,delivered:0};const original=window.fetch;window.fetch=async(...args)=>{if(!String(args[0]).includes('/consumer/verify'))return original(...args);window.verifyProbe.started++;const response=await original(...args);window.verifyProbe.responseReceived++;await new Promise(resolve=>setTimeout(resolve,1500));window.verifyProbe.delivered++;return response};return true})()''',session)
    click('consumer-unlock',session)
    wait('window.verifyProbe.responseReceived===1',session)
    click('consumer-lock',session)
    # The real response arrived before Lock; deliver it afterwards to exercise stale callbacks.
    wait('window.verifyProbe.delivered===1',session)
    evidence=read(['consumer-client-id','consumer-key-id','consumer-unlock-result','consumer-claim-submit','consumer-event-submit'],session)
    assert evidence['consumer-claim-submit']['disabled'] and evidence['consumer-event-submit']['disabled'],evidence
    assert not evidence['consumer-client-id']['value'],evidence
    record('B03-lock-generation',evidence)

def inspect_storage(session,seed):
    # Only booleans and metadata keys leave this probe; credential bytes never enter evidence.
    expression=r'''(()=>{const seed=SEED;const stores=[localStorage,sessionStorage];return {seedFound:stores.some(s=>Object.values(s).some(v=>String(v).includes(seed))),keys:stores.map(s=>Object.keys(s)),payloadFound:stores.some(s=>Object.values(s).some(v=>/"(claim|evidence|client_assertion|seed)"\s*:/.test(v)))}})()'''.replace('SEED',json.dumps(seed))
    evidence=js(expression,session)
    assert not evidence['seedFound'] and not evidence['payloadFound'],evidence
    record('credential-storage-boundary',evidence)
