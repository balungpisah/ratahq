"""Restore synthetic backup, boot API on it, and read retained status/history."""
from browser import *
import importlib.util,signal
assert ENV['container'].startswith('ratahq-benchmark-')
container=ENV['container'];restored='browser_remediation_restored';original='browser_remediation_before_restore'
def sql(db,statement):
 return subprocess.run(['docker','exec','-i',container,'psql','-U','postgres','-d',db,'-X','-A','-t','-q','-v','ON_ERROR_STOP=1'],input=statement,text=True,capture_output=True,check=True).stdout.strip()
marker=OUT/'evidence/restart.json';api_pid=json.loads(marker.read_text())['pid']
command=subprocess.run(['ps','-p',str(api_pid),'-o','command='],capture_output=True,text=True,check=True).stdout.strip()
assert command==str(pathlib.Path.cwd()/'engine/target/debug/ratahq-api'),command
os.kill(api_pid,signal.SIGTERM)
deadline=time.monotonic()+20
while sql('postgres',"SELECT count(*) FROM pg_stat_activity WHERE datname='browser_remediation';")!='0':
 assert time.monotonic()<deadline,'API database connections did not close';time.sleep(.1)
query="SELECT json_build_object('history',(SELECT count(*) FROM business_history),'archives',(SELECT count(*) FROM registration_archives),'revision',(SELECT max(revision) FROM service_snapshots));"
before=json.loads(sql('browser_remediation',query))
with tempfile.TemporaryFile() as backup:
 subprocess.run(['docker','exec',container,'pg_dump','-U','postgres','-Fc','browser_remediation'],stdout=backup,check=True);backup.seek(0)
 sql('postgres','CREATE DATABASE '+restored+';')
 subprocess.run(['docker','exec','-i',container,'pg_restore','-U','postgres','-d',restored,'--exit-on-error'],stdin=backup,capture_output=True,check=True)
after=json.loads(sql(restored,query));assert after==before,(before,after)
sql('postgres',f'ALTER DATABASE browser_remediation RENAME TO {original}; ALTER DATABASE {restored} RENAME TO browser_remediation;')
marker.unlink(missing_ok=True);os.kill(ENV['pid'],signal.SIGUSR1);deadline=time.monotonic()+30
while not marker.exists():
 assert time.monotonic()<deadline,'restored API failed startup';time.sleep(.1)
spec=importlib.util.spec_from_file_location('proofs',OUT/'status-probes.py');p=importlib.util.module_from_spec(spec);spec.loader.exec_module(p)
challenge=p.challenge();status,data=p.check(challenge,p.proof(challenge));assert status==200 and data['status']=='approved',(status,data)
# Restored workload credentials still authorize history reads.
spec=importlib.util.spec_from_file_location('bench',pathlib.Path.cwd()/'scripts/production-consumer/benchmark-concurrency.py');b=importlib.util.module_from_spec(spec);spec.loader.exec_module(b)
from urllib.parse import urlparse
client=b.Client(b.Edge(urlparse(ENV['api_url']).port),p.credential,ENV['bootstrap']['token_audience']);client.exchange_token();status,body,_=client.request('POST','/api/v1/history',{'limit':200});assert status==200,status
history=json.loads(body);assert len(history['events'])>=69,len(history['events'])
sql('postgres','DROP DATABASE '+original+';')
record('backup-restore-api',{'before':before,'restored':after,'ready':True,'applicant_status':data['status'],'authorized_history_events':len(history['events'])})
print('BACKUP_RESTORE_API_OK')
