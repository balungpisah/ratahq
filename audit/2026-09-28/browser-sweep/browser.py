import subprocess,json,pathlib,time,sys,os
OUT=pathlib.Path(__file__).resolve().parent
ENV=json.loads((OUT/'environment.json').read_text())
SESSION='ratahq-audit'
def gc(*args,session=None):
 r=subprocess.run(['ghostchrome','-s',session or SESSION,*map(str,args)],capture_output=True,text=True,timeout=70)
 text=r.stdout.strip()
 with (OUT/'evidence/commands.log').open('a') as f: f.write(json.dumps({'args':list(args),'session':session or SESSION,'returncode':r.returncode,'stdout':text,'stderr':r.stderr})+'\n')
 if r.returncode: raise RuntimeError(text+' '+r.stderr)
 return text
def js(code,session=None):
 p=pathlib.Path('/tmp')/f'ratahq-audit-probe-{os.getpid()}.js';p.write_text('Promise.resolve('+code+').then(value=>JSON.stringify(value))')
 raw=gc('eval','--script',str(p),'--raw',session=session)
 try:return json.loads(raw)
 except:return raw
def snap(name,session=None):
 text=gc('extract','--level','content',session=session);(OUT/f'evidence/{name}.txt').write_text(text);return text
def shot(name,session=None):return gc('screenshot','--full','--output',str(OUT/f'evidence/{name}.png'),session=session)
def goto(path,session=None,operator=False):return gc('goto',(ENV['operator_url'] if operator else ENV['url'])+path,session=session)
def fill(values,session=None):return js('(()=>{const vals='+json.dumps(values)+';for(const [id,v] of Object.entries(vals)){const e=document.getElementById(id);e.value=v;e.dispatchEvent(new Event("input",{bubbles:true}));e.dispatchEvent(new Event("change",{bubbles:true}));}return true})()',session)
def click(id,session=None):
 r=js('document.getElementById('+json.dumps(id)+').click()',session);time.sleep(.35);return r
def read(ids,session=None):return js('Object.fromEntries('+json.dumps(ids)+'.map(id=>{const e=document.getElementById(id);return [id,e?{text:e.innerText,value:e.value,disabled:e.disabled}:null]}))',session)
def record(name,data):
 (OUT/f'evidence/{name}.json').write_text(json.dumps(data,indent=2)+'\n');print(name,json.dumps(data)[:12000],flush=True)
if __name__=='__main__':
 print(ENV['url'],ENV['operator_url'])
 print(goto('/'));print(snap('landing'));shot('landing-desktop')
 print(goto('/workbench'));print(snap('workbench'))

def observe(session=None):
 return js("(()=>{window.auditResponses=[];window.auditErrors=[];const orig=window.fetch;window.fetch=async(...args)=>{const r=await orig(...args);r.clone().text().then(body=>window.auditResponses.push({path:args[0],status:r.status,body}));return r};addEventListener('error',e=>window.auditErrors.push(e.message));addEventListener('unhandledrejection',e=>window.auditErrors.push(String(e.reason)));return true})()",session)
