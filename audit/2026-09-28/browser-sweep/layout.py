from browser import *
s='ratahq-layout';rows=[]
for route in ['/','/workbench','/join','/consumer','/operator']:
 operator=route=='/operator';goto(route,s,operator)
 if operator:
  fill({'gate-token':'browser-sweep-disposable-token-20260928'},s);click('gate-submit',s)
 name=route.strip('/') or 'landing'
 for width in [1366,768,390,320]:
  gc('viewport',str(width),'844' if width<1000 else '900',session=s)
  js('scrollTo(0,0)',s)
  data=js('({viewport:innerWidth,scrollWidth:document.documentElement.scrollWidth,overflow:[...document.querySelectorAll("body *")].filter(e=>{const r=e.getBoundingClientRect();return r.width&&r.right>innerWidth+1&&getComputedStyle(e).position!=="fixed"}).slice(0,20).map(e=>({tag:e.tagName,id:e.id,cls:e.className,width:e.getBoundingClientRect().width,right:e.getBoundingClientRect().right})),smallTargets:[...document.querySelectorAll("a,button,input,select")].filter(e=>{const r=e.getBoundingClientRect();return r.width&&r.height<24}).map(e=>({id:e.id,text:e.innerText,height:e.getBoundingClientRect().height})),navHeight:document.querySelector(".topbar").getBoundingClientRect().height})',s)
  rows.append({'route':route,'width':width,'data':data})
  if width in [1366,390]: gc('screenshot','--output',str(OUT/f'evidence/{name}-{width}.png'),session=s)
 # Axe runs inside Chrome controlled solely via GhostChrome.
 raw=gc('eval','--script','/tmp/ratahq-browser-axe/package/axe.min.js','--raw',session=s)
 result=js('axe.run(document,{runOnly:{type:"tag",values:["wcag2a","wcag2aa","wcag21aa","best-practice"]}}).then(r=>({violations:r.violations.map(v=>({id:v.id,impact:v.impact,description:v.description,nodes:v.nodes.map(n=>({target:n.target,summary:n.failureSummary}))})),incomplete:r.incomplete.map(v=>({id:v.id,nodes:v.nodes.length})),passes:r.passes.length}))',s)
 record('axe-'+name,result)
 # Keyboard skip link works and anchor not covered by sticky nav.
 gc('press','Control+Home',session=s) if False else None
 goto(route,s,operator);gc('press','Tab',session=s);record('keyboard-'+name,js('({active:document.activeElement.outerHTML,outline:getComputedStyle(document.activeElement).outline,boxShadow:getComputedStyle(document.activeElement).boxShadow})',s));gc('press','Enter',session=s)
 record('skip-'+name,js('({hash:location.hash,active:document.activeElement.id,scrollY})',s))
record('responsive-layout',rows)
