"""GhostChrome probes with observable waits and secret-free command logs."""
import json, os, pathlib, subprocess, tempfile, time
OUT=pathlib.Path(__file__).resolve().parent
ENV=json.loads((OUT/'environment.json').read_text())
SESSION='ratahq-remediation'
GC='/Users/laptopdp/.ghostchrome/bin/ghostchrome'
def gc(*args,session=None):
    result=subprocess.run([GC,'-s',session or SESSION,*map(str,args)],capture_output=True,text=True,timeout=75)
    # Log command name and status only: eval/upload can reference sensitive fixtures.
    with (OUT/'evidence/commands.jsonl').open('a') as f:
        f.write(json.dumps({'command':args[0], 'session':session or SESSION,'returncode':result.returncode})+'\n')
    if result.returncode: raise RuntimeError(result.stdout+' '+result.stderr)
    return result.stdout.strip()
def js(code,session=None):
    with tempfile.NamedTemporaryFile(mode='w',suffix='.js',prefix='ratahq-probe-',delete=False) as f:
        f.write('Promise.resolve('+code+').then(value=>JSON.stringify(value === undefined ? null : value))'); path=f.name
    try:
        raw=gc('eval','--script',path,'--raw',session=session)
        return json.loads(raw)
    finally: pathlib.Path(path).unlink(missing_ok=True)
def wait(expression,session=None,timeout=20):
    deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        value=js(expression,session)
        if value:return value
        time.sleep(.1)
    raise AssertionError('Browser condition did not become true: '+expression)
def goto(path,session=None,operator=False):
    return gc('goto',(ENV['operator_url'] if operator else ENV['url'])+path,session=session)
def fill(values,session=None):
    return js('(()=>{const vals='+json.dumps(values)+';for(const [id,v] of Object.entries(vals)){const e=document.getElementById(id);if(!e)throw Error("missing field "+id);e.value=v;e.dispatchEvent(new Event("input",{bubbles:true}));e.dispatchEvent(new Event("change",{bubbles:true}));}return true})()',session)
def click(id,session=None):return js('document.getElementById('+json.dumps(id)+').click()',session)
def read(ids,session=None):return js('Object.fromEntries('+json.dumps(ids)+'.map(id=>{const e=document.getElementById(id);return [id,e?{text:e.innerText,value:e.value,disabled:e.disabled}:null]}))',session)
def record(name,data):
    (OUT/'evidence'/f'{name}.json').write_text(json.dumps(data,indent=2)+'\n')
    print(name, json.dumps(data)[:1800],flush=True)
def shot(name,session=None):return gc('screenshot','--output',str(OUT/'evidence'/f'{name}.png'),session=session)
def snap(name,session=None):
    value=gc('extract','--level','content',session=session)
    (OUT/'evidence'/f'{name}.txt').write_text(value)
    return value

def observe(session=None):
    return js("(()=>{window.auditResponses=[];window.auditErrors=[];const orig=window.fetch;window.fetch=async(...args)=>{const r=await orig(...args);r.clone().text().then(body=>window.auditResponses.push({path:String(args[0]),status:r.status,retryAfter:r.headers.get('Retry-After'),body}));return r};addEventListener('error',e=>window.auditErrors.push(e.message));addEventListener('unhandledrejection',e=>window.auditErrors.push(String(e.reason)));return true})()",session)
