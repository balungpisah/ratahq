from browser import *
s='ratahq-layout'
for route in ['/','/workbench','/join','/consumer','/operator']:
 goto(route,s,route=='/operator');gc('viewport','390','844',session=s)
 name=route.strip('/') or 'landing'
 gc('eval','--script','/tmp/ratahq-browser-axe/package/axe.min.js','--raw',session=s)
 result=js('axe.run(document,{runOnly:{type:"tag",values:["wcag2a","wcag2aa","wcag21aa","best-practice"]}}).then(r=>({violations:r.violations.map(v=>({id:v.id,impact:v.impact,description:v.description,nodes:v.nodes.map(n=>({target:n.target,summary:n.failureSummary}))})),incomplete:r.incomplete.map(v=>({id:v.id,nodes:v.nodes.length})),passes:r.passes.length}))',s)
 record('axe-'+name,result)
 if route=='/operator':
  record('operator-mobile-overflow',js('({innerWidth,clientWidth:document.documentElement.clientWidth,scrollWidth:document.documentElement.scrollWidth,visualViewport:{width:visualViewport.width,scale:visualViewport.scale},overflow:[...document.querySelectorAll("body *")].filter(e=>{const r=e.getBoundingClientRect();return r.width&&r.right>document.documentElement.clientWidth+1}).map(e=>({tag:e.tagName,id:e.id,cls:typeof e.className==="string"?e.className:"svg",width:e.getBoundingClientRect().width,right:e.getBoundingClientRect().right})).slice(0,30)})',s))
  continue
 # Internal links exist; no dead fragments.
 record('links-'+name,js('[...document.querySelectorAll("a")].map(a=>({text:a.innerText,href:a.getAttribute("href"),targetExists:!a.hash||Boolean(document.getElementById(a.hash.slice(1)))}))',s))
 # Jump to first workflow through ordinary link, inspect sticky header overlap.
 anchor={'/':'#integrate','/workbench':'#capture','/join':'#generate','/consumer':'#claim'}[route]
 js('document.querySelector(\'a[href="'+anchor+'"]\').click()',s);time.sleep(.5)
 record('anchor-'+name,js('({hash:location.hash,headerBottom:document.querySelector(".topbar").getBoundingClientRect().bottom,targetTop:document.querySelector(location.hash).getBoundingClientRect().top,headingTop:document.querySelector(location.hash+" h2")?.getBoundingClientRect().top})',s))
