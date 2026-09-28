from browser import *
s='ratahq-final';goto('/workbench',s);observe(s);fill({'passport-limit':'2'},s);click('passport-submit',s);pages=[]
for i in range(40):
 d=js('({status:document.getElementById("response-status").innerText,page:document.getElementById("passport-page-status").innerText,nextDisabled:document.getElementById("passport-next").disabled,ids:[...document.querySelectorAll("#passport-results .signal")].map(e=>e.innerText.match(/Claim (\S+)/)?.[1])})',s);pages.append(d)
 if d['nextDisabled']:break
 click('passport-next',s)
record('passport-complete-pagination',pages)
fill({'passport-subject':'subject-not-present','passport-cursor':''},s);click('passport-submit',s);record('passport-unknown-subject',read(['response-status','response-output','passport-results'],s))
# Confirm request-activity keyboard region cannot be reached by normal tab navigation.
o='ratahq-operator';record('operator-feed-keyboard',js('(()=>{const e=document.getElementById("activity-feed");return {scrollHeight:e.scrollHeight,clientHeight:e.clientHeight,tabindex:e.getAttribute("tabindex"),role:e.getAttribute("role"),tag:e.tagName,focusableChildren:e.querySelectorAll("a[href],button,input,[tabindex]").length}})()',o))
fill({'approvals-filter':'all'},o);click('approvals-refresh',o);record('approvals-all',read(['approvals-list','approvals-meta'],o))
# The visible Check control for a real approval chooses the wrong read route.
record('approval-history-check',js('(()=>{const row=[...document.querySelectorAll("#operations-body tr")].find(r=>r.innerText.includes("registration-approve"));row.querySelector("button").click();return row.innerText})()',o));time.sleep(.6);record('approval-check-result',read(['lookup-result'],o))
# Enumerate every shipped control and page load result in a fresh browser session.
inventory=[]
for path in ['/','/workbench','/join','/consumer','/operator']:
 p='ratahq-inventory';goto(path,p,path=='/operator')
 if path=='/operator':fill({'gate-token':'browser-sweep-disposable-token-20260928'},p);click('gate-submit',p)
 inventory.append({'path':path,'controls':js('[...document.querySelectorAll("input,textarea,select,button,a")].map(e=>({tag:e.tagName,id:e.id,type:e.type,name:e.name,href:e.getAttribute("href"),label:e.getAttribute("aria-label")||[...(e.labels||[])].map(l=>l.innerText).join(" ")||e.innerText,visible:e.getClientRects().length>0}))',p)})
record('control-inventory',inventory)
# Session invalidation on the real shell; next polling should return to the gate.
js('(async()=>{const r=await fetch("/operator/session");const d=await r.json();const logout=await fetch("/operator/session",{method:"DELETE",headers:{"x-csrf-token":d.csrf_token}});return {status:logout.status}})()',o);time.sleep(6);record('operator-session-expired',snap('operator-session-expired',o))
