from browser import *
s='ratahq-lock-repro';goto('/consumer',s);observe(s);gc('extract','--level','content',session=s);gc('upload','@11',str(pathlib.Path(ENV['fixture'])/ENV['bootstrap']['files']['demo_credential']),session=s);click('consumer-unlock',s);time.sleep(.6)
js('(()=>{const real=window.fetch;window.fetch=async(...a)=>{const r=await real(...a);if(a[0]==="/consumer/verify")await new Promise(resolve=>setTimeout(resolve,2000));return r};return true})()',s)
click('consumer-unlock',s);click('consumer-lock',s);time.sleep(2.3);fill({'consumer-claim-id':json.loads((OUT/'claims.json').read_text())[0]},s)
before=js('window.auditResponses.length',s);click('consumer-dispute-submit',s);after=js('window.auditResponses.length',s)
record('lock-race-confirmed',{'ui':read(['consumer-unlock-result','consumer-dispute-submit','consumer-dispute-result'],s),'requestsBeforeClick':before,'requestsAfterClick':after})
gc('viewport','1366','900',session=s);js('document.getElementById("consumer-unlock-result").scrollIntoView({block:"center"})',s);time.sleep(.3);gc('screenshot','--output',str(OUT/'evidence/lock-race.png'),session=s)
# Screenshot projection truncation as a normal visible result.
c='ratahq-new-flow';gc('viewport','1366','900',session=c);js('document.getElementById("projection").scrollIntoView()',c);time.sleep(.5);gc('screenshot','--output',str(OUT/'evidence/projection-truncated.png'),session=c)
