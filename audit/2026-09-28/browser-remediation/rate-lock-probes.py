from browser import *
import importlib.util,uuid
S=json.loads((OUT/'journey-state.json').read_text());C=S['sessions']['consumer'];J='ratahq-remediation-rate'
spec=importlib.util.spec_from_file_location('probes',OUT/'reliability-probes.py');probes=importlib.util.module_from_spec(spec);spec.loader.exec_module(probes)
# Reload clears the earlier deliberate projection outage wrapper.
goto('/consumer',C);observe(C);gc('upload','--selector','#consumer-file',S['credential_file'],session=C)
probes.lock_during_verify(C)
goto('/join',J);observe(J)
# Malformed requests consume the public filing bucket without creating applications.
limits=js('Promise.all([1,2,3].map(async()=>{const r=await fetch("/join/requests",{method:"POST",headers:{"Content-Type":"application/json"},body:"{}"});return {status:r.status,retry:r.headers.get("Retry-After")}}))',J)
fill({'join-application':'rate-'+uuid.uuid4().hex[:10],'join-key-id':'key-rate','join-contact':'rate@example.invalid','join-subjects':'subject-rate'},J)
click('join-generate',J);wait('!document.getElementById("join-download").disabled',J);click('join-download',J);click('join-submit',J)
wait('window.auditResponses.some(r=>r.path==="/join/requests"&&r.status===429)',J)
wait('document.getElementById("join-request-result").innerText.includes("rate limited")',J)
record('B20-live-retry-after',{'response_status':429,'retry_header':js('window.auditResponses.filter(r=>r.path==="/join/requests"&&r.status===429).at(-1).retryAfter',J),'result':read(['join-request-result','join-submit'],J),'bucket_requests':limits})
print('RATE_LOCK_PROBES_OK')
