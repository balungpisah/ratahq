from browser import *
record('consumer-claim-settled',read(['consumer-claim-result']))
# Stale success after invalid input.
fill({'consumer-claim':'{}'});click('consumer-claim-submit');time.sleep(.6);record('consumer-shape-error',read(['consumer-claim-result']))
fill({'consumer-subject':'subject-demo-alex','consumer-projection-grant':'owner-grant-local-demo','consumer-purpose':'living_record','consumer-recipient':'context-local-demo','consumer-period-start':'','consumer-period-end':''});click('consumer-projection-submit');time.sleep(.5);record('consumer-blank-dates',{'ui':read(['consumer-projection-result']),'request':js('window.auditResponses.filter(r=>r.path.includes("projection")).slice(-1)')})
# Hold a real unlock response to simulate ordinary latency, then lock while it is pending.
js('(()=>{const real=window.fetch;window.fetch=async(...a)=>{const r=await real(...a);if(a[0]==="/consumer/verify")await new Promise(resolve=>setTimeout(resolve,1800));return r};return true})()')
click('consumer-unlock');click('consumer-lock');record('consumer-lock-immediate',read(['consumer-unlock-result','consumer-client-id','consumer-claim-submit']));time.sleep(2)
record('consumer-lock-race',read(['consumer-unlock-result','consumer-client-id','consumer-claim-submit','consumer-lock']))
# Re-unlock and show double-submit handling with a real claim under simulated response latency.
gc('extract','--level','content');gc('upload','@11',str(pathlib.Path(ENV['fixture'])/ENV['bootstrap']['files']['demo_credential']));click('consumer-unlock');time.sleep(2)
t=json.loads((OUT/'sample-claim.json').read_text());t['receipt']='receipt-browser-double-submit';fill({'consumer-claim':json.dumps(t)})
js('(()=>{const real=window.fetch;window.fetch=async(...a)=>{const r=await real(...a);if(a[0]==="/consumer/typed-claims")await new Promise(resolve=>setTimeout(resolve,800));return r};window.auditResponses=[];return true})()')
js('(()=>{document.getElementById("consumer-claim-submit").click();document.getElementById("consumer-claim-submit").click();return {disabled:document.getElementById("consumer-claim-submit").disabled,text:document.getElementById("consumer-claim-result").innerText}})()')
time.sleep(2);record('consumer-double-submit',{'ui':read(['consumer-claim-result']),'network':js('window.auditResponses.filter(r=>r.path.includes("typed-claims"))')})
# Workbench local validation and settled clearing.
w='ratahq-samples';fill({'passport-limit':'1'},w);click('passport-submit',w);fill({'passport-grant':'wrong-grant'},w);click('passport-submit',w);time.sleep(.4);record('passport-failed-settled',read(['passport-results','passport-page-status','passport-next','response-status'],w))
fill({'passport-grant':'owner-grant-local-demo'},w);click('passport-submit',w);fill({'passport-limit':'0'},w);click('passport-submit',w);record('passport-invalid-limit',read(['passport-results','passport-page-status','passport-next','response-status'],w))
record('passport-native-invalid',js('({invalid:[...document.querySelectorAll(":invalid")].map(e=>({id:e.id,message:e.validationMessage})),focused:document.activeElement.id})',w))
# Observe a success away from the shared response panel.
fill({'capture-example':'community'},w);gc('click','--by-role','button','--by-name','Submit signal',session=w);time.sleep(.5)
record('workbench-feedback-position',js('({scrollY,viewport:innerHeight,buttonY:document.getElementById("capture-submit").getBoundingClientRect().top,resultY:document.getElementById("exchange-state").getBoundingClientRect().top,result:document.getElementById("exchange-state").innerText})',w))
