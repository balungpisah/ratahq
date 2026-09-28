from browser import *
import argparse
parser=argparse.ArgumentParser();parser.add_argument('--axe',default='/tmp/ratahq-browser-axe/package/axe.min.js');args=parser.parse_args()
s='ratahq-remediation-layout';rows=[];failures=[]
for route in ['/','/workbench','/join','/consumer','/operator']:
    operator=route=='/operator';goto(route,s,operator)
    if operator:
        fill({'gate-token':'browser-remediation-disposable-token-20260928'},s);click('gate-submit',s)
        wait('document.getElementById("gate").hidden || getComputedStyle(document.getElementById("gate")).display === "none"',s)
    name=route.strip('/') or 'landing'
    for width in [320,390,768,1366,1920]:
        gc('viewport',width,900,session=s)
        js('scrollTo(0,0)',s)
        data=js('({viewport:innerWidth,clientWidth:document.documentElement.clientWidth,scrollWidth:document.documentElement.scrollWidth,scale:visualViewport.scale,smallTargets:[...document.querySelectorAll("a,button,input,select")].filter(e=>{const r=e.getBoundingClientRect();return r.width&&r.height<24}).map(e=>({id:e.id,text:e.innerText,height:e.getBoundingClientRect().height}))})',s)
        rows.append({'route':route,'width':width,**data})
        if data['scrollWidth']>data['clientWidth']+1:failures.append(f'{route} overflow at {width}')
        if width in [390,1366]:shot(f'{name}-{width}',s)
    # CSS zoom probes enlargement/reflow; it is not reported as browser zoom or AT testing.
    gc('viewport',1366,900,session=s);js('document.documentElement.style.zoom="200%"',s)
    zoom=js('({zoom:getComputedStyle(document.documentElement).zoom,clientWidth:document.documentElement.clientWidth,scrollWidth:document.documentElement.scrollWidth})',s)
    record('css-zoom-'+name,zoom)
    if zoom['scrollWidth']>zoom['clientWidth']+1:failures.append(f'{route} CSS 200% zoom overflow')
    js('document.documentElement.style.zoom=""',s)
    gc('eval','--script',args.axe,'--raw',session=s)
    result=js('axe.run(document,{runOnly:{type:"tag",values:["wcag2a","wcag2aa","wcag21aa","wcag22aa"]}}).then(r=>({violations:r.violations.map(v=>({id:v.id,impact:v.impact,nodes:v.nodes.map(n=>({target:n.target,summary:n.failureSummary}))})),incomplete:r.incomplete.map(v=>({id:v.id,nodes:v.nodes.length})),passes:r.passes.length}))',s)
    record('axe-'+name,result)
    failures.extend(f'{route} axe {v["id"]}' for v in result['violations'])
    links=js('[...document.querySelectorAll("a")].filter(a=>a.getAttribute("href")?.startsWith("#")).map(a=>({text:a.textContent,href:a.getAttribute("href"),targetExists:Boolean(document.getElementById(a.hash.slice(1)))}))',s)
    record('links-'+name,links)
    failures.extend(f'{route} broken fragment {a["href"]}' for a in links if not a['targetExists'])
record('responsive-layout',rows);record('layout-failures',failures)
assert not failures,failures
print('LAYOUT_ACCESSIBILITY_OK')
