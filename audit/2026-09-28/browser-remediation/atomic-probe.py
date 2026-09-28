"""Inject a DB failure at history insertion and prove no partial business publication."""
from browser import *
import importlib.util,urllib.parse,uuid,signal
spec=importlib.util.spec_from_file_location('bench',pathlib.Path.cwd()/'scripts/production-consumer/benchmark-concurrency.py');b=importlib.util.module_from_spec(spec);spec.loader.exec_module(b)
S=json.loads((OUT/'journey-state.json').read_text());credential=json.loads(pathlib.Path(S['credential_file']).read_text());client=b.Client(b.Edge(urllib.parse.urlparse(ENV['api_url']).port),credential,ENV['bootstrap']['token_audience']);client.exchange_token()
def sql(statement):
 return subprocess.run(['docker','exec','-i',ENV['container'],'psql','-U','postgres','-d','browser_remediation','-X','-A','-t','-q','-v','ON_ERROR_STOP=1'],input=statement,text=True,capture_output=True,check=True).stdout.strip()
query="SELECT json_build_object('history',(SELECT count(*) FROM business_history),'operations',(SELECT count(*) FROM operations),'contributions',(SELECT count(*) FROM contribution_records),'revision',(SELECT max(revision) FROM service_snapshots));"
before=json.loads(sql(query));claim=json.loads(js('document.getElementById("consumer-claim").value',S['sessions']['consumer']));claim['receipt']='receipt-rollback-'+uuid.uuid4().hex[:10]
sql("CREATE FUNCTION browser_fail_history() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'synthetic atomic rollback probe'; END $$; CREATE TRIGGER browser_fail_history BEFORE INSERT ON business_history FOR EACH ROW EXECUTE FUNCTION browser_fail_history();")
try:
 status,_,_=client.request('POST','/api/v1/contribution/typed-claims',claim,{'Idempotency-Key':'rollback-'+uuid.uuid4().hex,'Expected-Participation-Epoch':'1','Owner-Presentation-Grant-Id':'owner-grant-remediation-00000001'});assert status==503,status
 after=json.loads(sql(query));assert after==before,(before,after)
finally:sql('DROP TRIGGER browser_fail_history ON business_history; DROP FUNCTION browser_fail_history();')
marker=OUT/'evidence/restart.json';marker.unlink(missing_ok=True);os.kill(ENV['pid'],signal.SIGUSR1)
deadline=time.monotonic()+30
while not marker.exists():
 assert time.monotonic()<deadline,'restart failed';time.sleep(.1)
record('history-atomic-rollback',{'failure_status':status,'before':before,'after':after,'api_restarted':True})
print('HISTORY_ATOMIC_ROLLBACK_OK')
