"""Real keyboard activation, authenticated result semantics, and credential Lock."""
from browser import *
s='ratahq-remediation-keyboard';goto('/consumer',s);gc('viewport',1366,900,session=s)
file=str(pathlib.Path(ENV['fixture'])/ENV['bootstrap']['files']['demo_credential']);gc('upload','--selector','#consumer-file',file,session=s)
def tab_to(target):
 for _ in range(120):
  gc('press','Tab',session=s)
  if js('document.activeElement.id',s)==target:return
 raise AssertionError('keyboard target unreachable '+target)
tab_to('consumer-unlock');gc('press','Enter',session=s);wait('!document.getElementById("consumer-claim-submit").disabled',s)
tab_to('consumer-history-load');gc('press','Enter',session=s);wait('document.getElementById("consumer-history-result").textContent.includes("History loaded.")',s)
gc('eval','--script','/tmp/ratahq-browser-axe/package/axe.min.js','--raw',session=s)
axe=js('axe.run(document,{runOnly:{type:"tag",values:["wcag2a","wcag2aa","wcag21aa","wcag22aa"]}}).then(r=>({violations:r.violations.map(v=>({id:v.id,nodes:v.nodes.map(n=>n.target)})),incomplete:r.incomplete.map(v=>v.id),passes:r.passes.length}))',s);assert not axe['violations'],axe
record('axe-consumer-authenticated',axe)
tab_to('consumer-lock');gc('press','Enter',session=s);wait('document.getElementById("consumer-client-id").value===""',s)
record('keyboard-console',{'file_selection':'automation supplies local fixture file','actions':'Tab and Enter only for unlock, authenticated history, and Lock','passed':True,'native_screen_reader':'not exercised'})
print('KEYBOARD_CONSOLE_OK')
