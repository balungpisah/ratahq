"""Real refusal/effective-expiry and timestamp-compatible registration retry."""
from browser import *
import importlib.util,urllib.parse,uuid
spec=importlib.util.spec_from_file_location('bench',pathlib.Path.cwd()/'scripts/production-consumer/benchmark-concurrency.py');b=importlib.util.module_from_spec(spec);spec.loader.exec_module(b)
spec=importlib.util.spec_from_file_location('proofs',OUT/'status-probes.py');p=importlib.util.module_from_spec(spec);spec.loader.exec_module(p)
port=urllib.parse.urlparse(ENV['api_url']).port;boot=ENV['bootstrap'];fixture=pathlib.Path(ENV['fixture'])
def client(name):
 c=b.Client(b.Edge(port),json.loads((fixture/boot['files'][name]).read_text()),boot['token_audience']);c.exchange_token();return c
filer=client('demo_credential');manager=client('manager_credential')
def call(c,path,body,key):
 status,data,_=c.request('POST',path,body,{'Idempotency-Key':key});return status,json.loads(data)
def status_for(app,key):
 p.S={'application':app};p.key=key;p.pub=p.b64(key.public_key().public_bytes(p.Encoding.Raw,p.PublicFormat.Raw));p.credential={'client_id':'client-'+app,'key_id':'key-states'}
 ch=p.challenge();status,data=p.check(ch,p.proof(ch));assert status==200,(status,data);return data
results=[]
for expected in ['refused','expired']:
 app='state-'+uuid.uuid4().hex[:10];key=p.Ed25519PrivateKey.generate();pub=p.b64(key.public_key().public_bytes(p.Encoding.Raw,p.PublicFormat.Raw));idem='registration-state-'+uuid.uuid4().hex
 body={'created_at_unix_seconds':int(time.time()),'application_id':app,'key_id':'key-states','verifying_key':pub,'contact':'status@example.invalid','subjects':['subject-'+app]}
 status,data=call(filer,'/api/v1/registration-requests',body,idem);assert status==200,(status,data);original=data;request=data.get('result',data)['request_id']
 # Recreate the shell's fresh wrapper timestamp without changing any business input.
 later=dict(body,created_at_unix_seconds=body['created_at_unix_seconds']+1)
 status,replayed=call(filer,'/api/v1/registration-requests',later,idem)
 results.append({'probe':'timestamp-only-replay','status':status,'same_result':replayed==original})
 assert status==200 and replayed==original,(status,replayed)
 status,_=call(filer,'/api/v1/registration-requests',dict(later,contact='changed@example.invalid'),idem);assert status==409,status
 if expected=='refused':
  status,data=call(manager,f'/api/v1/management/registration-requests/{request}/refuse',{'created_at_unix_seconds':int(time.time()),'reason':'Synthetic registration refused for regression test'},'refuse-'+uuid.uuid4().hex);assert status==200,(status,data)
 else:
  # Move only this synthetic archive's filing/expiry into the past; proves status derives
  # effective expiry without waiting seven days or requiring active-queue maintenance.
  old_sql=f"SELECT archive::text FROM registration_archives WHERE request_id='{request}';"
  old=subprocess.run(['docker','exec','-i',ENV['container'],'psql','-U','postgres','-d','browser_remediation','-At'],input=old_sql,text=True,capture_output=True,check=True).stdout.strip()
  now=int(time.time());query=f"UPDATE registration_archives SET filed_at_unix_seconds={now-700000},pending_expires_at_unix_seconds={now-1},archive=jsonb_set(jsonb_set(archive,'{{filed_at_unix_seconds}}','{now-700000}'),'{{pending_expires_at_unix_seconds}}','{now-1}') WHERE request_id='{request}';"
  subprocess.run(['docker','exec','-i',ENV['container'],'psql','-U','postgres','-d','browser_remediation','-v','ON_ERROR_STOP=1'],input=query,text=True,capture_output=True,check=True)
 try:
  status=status_for(app,key);assert status['status']==expected,status
 finally:
  if expected=='expired':
   original_archive=json.loads(old);escaped=old.replace("'","''")
   restore=f"UPDATE registration_archives SET filed_at_unix_seconds={original_archive['filed_at_unix_seconds']},pending_expires_at_unix_seconds={original_archive['pending_expires_at_unix_seconds']},archive='{escaped}'::jsonb WHERE request_id='{request}';"
   subprocess.run(['docker','exec','-i',ENV['container'],'psql','-U','postgres','-d','browser_remediation','-v','ON_ERROR_STOP=1'],input=restore,text=True,capture_output=True,check=True)
 results.append({'probe':expected,'request_id':request,'status':status['status'],'expiry_fixture':expected=='expired'})
record('registration-retry-refused-expired',results)
print('REGISTRATION_STATES_RETRY_OK')
