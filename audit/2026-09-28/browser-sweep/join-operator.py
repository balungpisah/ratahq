from browser import *
goto('/join');observe();record('join-initial',snap('join-initial'));shot('join-desktop')
click('join-generate');record('join-empty-validation',read(['join-generate-result']))
fill({'join-application':'browser-sweep-app','join-key-id':'key-browser-sweep'});click('join-generate');record('join-generated',read(['join-generate-result','join-download','join-submit']))
# Retain only this audit's generated downloadable file outside the repository.
js('(()=>{window.auditDownload=null;const create=URL.createObjectURL;URL.createObjectURL=b=>{window.auditDownload=b;return create.call(URL,b)};return true})()')
click('join-download')
# Read the generated Blob via browser JS, write privately; do not record its secret.
raw=subprocess.run(['ghostchrome','-s',SESSION,'eval','window.auditDownload.text()','--raw'],capture_output=True,text=True,check=True).stdout
credential=pathlib.Path(ENV['fixture']).parent/'browser-credential.json';credential.write_text(raw);credential.chmod(0o600)
click('join-submit');record('join-contact-validation',read(['join-request-result']))
fill({'join-contact':'browser-audit@example.invalid','join-subjects':'subject-browser-sweep'});click('join-submit');record('join-filed',read(['join-request-result','join-submit']));record('join-network',js('window.auditResponses'))
record('join-post-submit-edit',fill({'join-contact':'updated-browser-audit@example.invalid'}));record('join-resubmit-enabled',read(['join-submit','join-request-result']))
# Independent operator session.
s='ratahq-operator';goto('/operator',s,True);observe(s);gc('viewport','1366','900',session=s)
record('operator-login',snap('operator-login',s));fill({'gate-token':'wrong-browser-token'},s);click('gate-submit',s);record('operator-wrong-token',read(['gate-error'],s))
fill({'gate-token':'browser-sweep-disposable-token-20260928'},s);click('gate-submit',s);time.sleep(1)
record('operator-dashboard',snap('operator-dashboard',s));shot('operator-desktop',s)
record('operator-controls',js('[...document.querySelectorAll("button,input,select")].map(e=>({id:e.id,text:e.innerText,type:e.type,value:e.type==="password"?"redacted":e.value,disabled:e.disabled}))',s))
