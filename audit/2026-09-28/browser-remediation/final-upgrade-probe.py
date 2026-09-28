"""Apply final additive migrations and exact grants to the existing synthetic fixture."""
from browser import *
import importlib.util,signal,urllib.parse,urllib.request,urllib.error
spec=importlib.util.spec_from_file_location('bench',pathlib.Path.cwd()/'scripts/production-consumer/benchmark-concurrency.py');b=importlib.util.module_from_spec(spec);spec.loader.exec_module(b)
endpoint=subprocess.run(['docker','port',ENV['container'],'5432/tcp'],capture_output=True,text=True,check=True).stdout.strip().splitlines()[0]
api=str(pathlib.Path.cwd()/'engine/target/debug/ratahq-api');env={k:v for k,v in os.environ.items() if not k.startswith('RATAHQ_')};admin_password=subprocess.run(['docker','exec',ENV['container'],'printenv','POSTGRES_PASSWORD'],capture_output=True,text=True,check=True).stdout.strip();env['RATAHQ_DATABASE_URL']=f'postgres://postgres:{admin_password}@{endpoint}/browser_remediation'
migration=subprocess.run([api,'--migrate-only'],env=env,capture_output=True,text=True)
assert migration.returncode==0,migration.stderr
b.sql(ENV['container'],'browser_remediation',b.GRANTS)
marker=OUT/'evidence/restart.json';marker.unlink(missing_ok=True);os.kill(ENV['pid'],signal.SIGUSR1)
deadline=time.monotonic()+60
while not marker.exists():
 assert time.monotonic()<deadline,'final API readiness timeout';time.sleep(.1)
boot=ENV['bootstrap'];manager=b.Client(b.Edge(urllib.parse.urlparse(ENV['api_url']).port),json.loads((pathlib.Path(ENV['fixture'])/boot['files']['manager_credential']).read_text()),boot['token_audience']);manager.exchange_token()
status,body,_=manager.request('GET','/api/v1/management/history?limit=200');assert status==200,(status,body);history=json.loads(body)
S=json.loads((OUT/'journey-state.json').read_text());affected=[x for x in history['events'] if x['target']['resource_id'] in ['client-'+S['application'],S['application']] or x['scope'].get('client_id')=='client-'+S['application']]
assert any(x['kind']=='registration-approved' and x['scope'].get('client_id')=='client-'+S['application'] for x in affected),affected
assert any(x['kind']=='client-disabled' and x['scope'].get('client_id')=='client-'+S['application'] for x in affected),affected
# Original applicant file authorizes status even after its workload client was disabled.
spec=importlib.util.spec_from_file_location('proofs',OUT/'status-probes.py');p=importlib.util.module_from_spec(spec);spec.loader.exec_module(p)
ch=p.challenge();status,data=p.check(ch,p.proof(ch));assert status==200 and data['status']=='approved',(status,data)
q="SELECT json_build_object('history',(SELECT count(*) FROM business_history),'maximum',(SELECT max(event_position) FROM business_history),'high_water',(SELECT max(event_position) FROM business_history_high_water),'migrations',(SELECT json_agg(version ORDER BY version) FROM _sqlx_migrations));"
summary=json.loads(b.sql(ENV['container'],'browser_remediation',q));assert summary['high_water']>=summary['maximum']
record('final-upgrade',{'database':summary,'affected_client_events':sorted(set(x['kind'] for x in affected)),'manager_tenant_scope':True,'original_file_status_after_client_disabled':data['status'],'ready':True})
os.kill(ENV['pid'],signal.SIGUSR2)
# Wait for embedded final shell assets after the controlled restart.
deadline=time.monotonic()+20
while True:
 try:
  with urllib.request.urlopen(ENV['url']+'/join',timeout=1) as response:assert response.status==200
  break
 except (OSError,AssertionError):
  assert time.monotonic()<deadline,'shell readiness timeout';time.sleep(.1)
ch=p.challenge();body=json.dumps({'challenge_id':ch['challenge_id'],'proof':p.proof(ch,headers={'typ':'JWT'})}).encode()
req=urllib.request.Request(ENV['url']+'/join/status',body,{'Content-Type':'application/json'})
try:
 with urllib.request.urlopen(req,timeout=10) as response:raise AssertionError('invalid status proof was accepted')
except urllib.error.HTTPError as error:
 problem=json.load(error);assert error.code==422 and problem['code']=='registration-status-invalid',(error.code,problem)
 record('bff-status-problem-code',{'status':error.code,'code':problem['code']})
print('FINAL_UPGRADE_OK')
