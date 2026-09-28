"""GhostChrome UI regressions with explicit mock transport, separate from live-service gates."""
import json,pathlib,subprocess,tempfile,time
P=pathlib.Path(__file__).resolve().parent
URL=json.loads((P/'evidence/static-preview.json').read_text())['url']
SESSION='ratahq-remediation-preflight'
def gc(*args):
    r=subprocess.run(['/Users/laptopdp/.ghostchrome/bin/ghostchrome','-s',SESSION,*args],capture_output=True,text=True,timeout=60)
    assert r.returncode==0,r.stdout+r.stderr
    return r.stdout.strip()
def js(code):
    with tempfile.NamedTemporaryFile('w',suffix='.js',delete=False) as f:f.write('Promise.resolve('+code+').then(v=>JSON.stringify(v===undefined?null:v))');name=f.name
    try:return json.loads(gc('eval','--script',name,'--raw'))
    finally:pathlib.Path(name).unlink()
def wait(code):
    end=time.monotonic()+10
    while time.monotonic()<end:
        if js(code):return
        time.sleep(.1)
    raise AssertionError(code)
def save(name,data):
    data={'transport':'mocked; static document only',**data};(P/'evidence'/f'{name}.json').write_text(json.dumps(data,indent=2));print(name,json.dumps(data))
gc('goto',URL+'/workbench')
js('(()=>{window.probeRequests=[];window.fetch=async(...a)=>{window.probeRequests.push(a[0]);return new Response(JSON.stringify({code:"unexpected-request"}),{status:502,headers:{"content-type":"application/problem+json"}})};return true})()')
js('(()=>{document.getElementById("passport-start").value="";document.getElementById("passport-start").dispatchEvent(new Event("input",{bubbles:true}));document.getElementById("passport-submit").click();return true})()')
data=js('({requests:window.probeRequests,result:document.getElementById("passport-results").innerText,startInvalid:document.getElementById("passport-start").getAttribute("aria-invalid"),focus:document.activeElement.id})')
assert data['requests']==[],data
save('B18-empty-date-frontend',data)
# A successful transport response must be shown adjacent to Capture and retain all result fields.
js('(()=>{window.fetch=async()=>new Response(JSON.stringify({result:{operation_id:"op-probe",claim_id:"claim-probe",state:"active",participation_epoch:2}}),{status:200,headers:{"content-type":"application/json","idempotency-key":"probe-stable-key"}});document.getElementById("capture-submit").click();return true})()')
wait('document.getElementById("capture-local-result").innerText.includes("claim-probe")')
data=js('({text:document.getElementById("capture-local-result").innerText,localPanel:document.getElementById("capture-local-result").closest("section").id})')
assert data['localPanel']=='capture' and 'op-probe' in data['text'],data
save('B08-B17-local-result-frontend',data)
print('FRONTEND_PROBES_OK')
gc('goto',URL+'/join')
js('''(()=>{window.probeRequests=[];HTMLAnchorElement.prototype.click=function(){if(!this.download)HTMLElement.prototype.click.call(this)};window.fetch=async(path,init)=>{window.probeRequests.push(String(path));return new Response(JSON.stringify({result:{request_id:"req-probe",application_id:"frontend-probe",status:"pending"}}),{status:200,headers:{"content-type":"application/json"}})};for(const [id,value]of Object.entries({"join-application":"frontend-probe","join-key-id":"key-v1","join-contact":"test@example.invalid","join-subjects":"subject-frontend-probe"})){const el=document.getElementById(id);el.value=value;el.dispatchEvent(new Event("input",{bubbles:true}))}document.getElementById("join-generate").click();return true})()''')
wait('!document.getElementById("join-download").disabled')
js('document.getElementById("join-download").click()')
js('document.getElementById("join-submit").click()')
wait('document.getElementById("join-request-result").innerText.includes("pending")')
js('document.getElementById("join-download").click()')
data=js('({requests:window.probeRequests,result:document.getElementById("join-request-result").innerText,submitDisabled:document.getElementById("join-submit").disabled,contactDisabled:document.getElementById("join-contact").disabled,contactReadOnly:document.getElementById("join-contact").readOnly})')
assert data['submitDisabled'] and data['requests']==['/join/requests'],data
save('B13-filed-redownload-frontend',data)
print('JOIN_FRONTEND_PROBES_OK')
gc('goto',URL+'/workbench')
js('''(()=>{window.probeRequests=[];window.fetch=async(...a)=>{window.probeRequests.push(a[0]);return new Response("{}",{status:500})};const editor=document.getElementById("lifecycle-body");const body=JSON.parse(editor.value);const event=body.event;event.target_claim_id="claim-probe";event.kind="Correction";event.replacement_claim_id="claim-replacement";editor.value=JSON.stringify(body);document.getElementById("lifecycle-submit").click();return true})()''')
data=js('({requests:window.probeRequests,result:document.getElementById("lifecycle-local-result").innerText})')
assert not data['requests'] and 'replacement' in data['result'],data
save('B05-correction-validation-frontend',data)
js('''(()=>{window.pageProbe=0;window.fetch=async()=>{window.pageProbe++;return window.pageProbe<3?new Response(JSON.stringify({signals:[],counts_by_type:{},next_cursor:window.pageProbe===1?"cursor-a":"cursor-b"}),{status:200,headers:{"content-type":"application/json"}}):new Response(JSON.stringify({code:"dependency-unavailable"}),{status:503,headers:{"content-type":"application/problem+json"}})};document.getElementById("passport-start").value="1";document.getElementById("passport-end").value="2";document.getElementById("passport-start").dispatchEvent(new Event("input",{bubbles:true}));document.getElementById("passport-end").dispatchEvent(new Event("input",{bubbles:true}));document.getElementById("passport-submit").click();return true})()''')
wait('!document.getElementById("passport-next").disabled')
js('document.getElementById("passport-next").click()')
wait('document.getElementById("passport-page-status").innerText.includes("cursor-b")')
js('document.getElementById("passport-next").click()')
wait('document.getElementById("passport-page-status").innerText.includes("reset")')
data=js('({cursor:document.getElementById("passport-cursor").value,status:document.getElementById("passport-page-status").innerText,previousDisabled:document.getElementById("passport-previous").disabled,nextDisabled:document.getElementById("passport-next").disabled})')
save('B19-failed-third-page-frontend',data)
assert data['cursor']=='' and data['previousDisabled'] and data['nextDisabled'],data
print('LIFECYCLE_PAGINATION_FRONTEND_OK')
