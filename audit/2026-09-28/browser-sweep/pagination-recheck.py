from browser import *
s='ratahq-final';goto('/workbench',s);fill({'passport-limit':'2'},s);click('passport-submit',s)
def settle():
 return js('(async()=>{for(let i=0;i<100;i++){if(!document.getElementById("passport-submit").disabled&&!document.getElementById("exchange-state").innerText.includes("Sending")&&document.getElementById("response-status").innerText!=="Not received")return true;await new Promise(r=>setTimeout(r,100))}return false})()',s)
settle();pages=[]
for i in range(40):
 d=js('({status:document.getElementById("response-status").innerText,page:document.getElementById("passport-page-status").innerText,nextDisabled:document.getElementById("passport-next").disabled,ids:[...document.querySelectorAll("#passport-results .signal")].map(e=>e.innerText.match(/Claim (\S+)/)?.[1])})',s);pages.append(d)
 if d['nextDisabled']:break
 click('passport-next',s);settle()
record('passport-complete-pagination',pages)
assert all(x['status']=='200 OK' for x in pages),pages
assert pages[-1]['nextDisabled']
ids=[x for p in pages for x in p['ids']];assert len(ids)==len(set(ids))
record('pagination-verified',{'pages':len(pages),'signals':len(ids),'unique':len(set(ids))})
