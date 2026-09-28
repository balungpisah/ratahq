"""Run last: disable only the synthetic applicant and verify browser locks on refusal."""
from browser import *
import importlib.util,urllib.parse,uuid
spec=importlib.util.spec_from_file_location('bench',pathlib.Path.cwd()/'scripts/production-consumer/benchmark-concurrency.py');b=importlib.util.module_from_spec(spec);spec.loader.exec_module(b)
S=json.loads((OUT/'journey-state.json').read_text());C=S['sessions']['consumer'];boot=ENV['bootstrap']
goto('/consumer',C);observe(C);gc('upload','--selector','#consumer-file',S['credential_file'],session=C);click('consumer-unlock',C);wait('!document.getElementById("consumer-claim-submit").disabled',C)
manager=b.Client(b.Edge(urllib.parse.urlparse(ENV['api_url']).port),json.loads((pathlib.Path(ENV['fixture'])/boot['files']['manager_credential']).read_text()),boot['token_audience']);manager.exchange_token()
client_id='client-'+S['application'];status,data,_=manager.request('POST','/api/v1/management/clients/'+client_id+'/lifecycle',{'created_at_unix_seconds':int(time.time()),'expected_client_epoch':1,'expected_key_epoch':1,'expected_grant_epoch':1,'action':{'action':'disable-authority'}},{'Idempotency-Key':'disable-remediation-'+uuid.uuid4().hex});assert status==200,(status,data)
click('consumer-history-load',C)
wait('document.getElementById("consumer-claim-submit").disabled && document.getElementById("consumer-client-id").value===""',C)
evidence=read(['consumer-session-state','consumer-unlock-result','consumer-history-result','consumer-claim-submit'],C);record('B09-revoked-client-lock',evidence)
print('REVOKED_CREDENTIAL_LOCK_OK')
