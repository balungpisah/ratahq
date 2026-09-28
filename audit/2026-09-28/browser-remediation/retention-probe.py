"""Expired history is unreadable even before bounded physical deletion reaches it."""
from browser import *
import importlib.util,urllib.parse
spec=importlib.util.spec_from_file_location('bench',pathlib.Path.cwd()/'scripts/production-consumer/benchmark-concurrency.py');b=importlib.util.module_from_spec(spec);spec.loader.exec_module(b)
S=json.loads((OUT/'journey-state.json').read_text());client=b.Client(b.Edge(urllib.parse.urlparse(ENV['api_url']).port),json.loads(pathlib.Path(S['credential_file']).read_text()),ENV['bootstrap']['token_audience']);client.exchange_token()
def call(path,body):
 status,data,_=client.request('POST',path,body);return status,json.loads(data)
def sql(statement):return subprocess.run(['docker','exec','-i',ENV['container'],'psql','-U','postgres','-d','browser_remediation','-X','-A','-t','-q','-v','ON_ERROR_STOP=1'],input=statement,text=True,capture_output=True,check=True).stdout.strip()
quote=lambda s:"'"+s.replace("'","''")+"'"
status,page=call('/api/v1/history',{'limit':200});assert status==200
item=next(e for e in page['events'] if e['kind']=='claim-submitted');event_id=item['event_id'];condition='event_id='+quote(event_id)
old=sql('SELECT event::text FROM business_history WHERE '+condition+';');assert old
expired=int(time.time())-366*86400
sql(f"UPDATE business_history SET recorded_at_unix_seconds={expired},event=jsonb_set(event,'{{recorded_at_unix_seconds}}','{expired}') WHERE {condition};")
try:
 status,filtered=call('/api/v1/history',{'limit':200,'query':event_id});assert status==200 and not filtered['events'],(status,filtered)
 detail_status,_=call('/api/v1/history/detail',{'event_id':event_id});assert detail_status==404,detail_status
 assert sql('SELECT count(*) FROM business_history WHERE '+condition+';')=='1','probe row was physically deleted'
finally:sql(f"UPDATE business_history SET recorded_at_unix_seconds={item['recorded_at_unix_seconds']},event={quote(old)}::jsonb WHERE {condition};")
record('history-effective-retention',{'expired_row_physically_present':True,'list_events':len(filtered['events']),'detail_status':detail_status,'default_retention_days':365})
print('HISTORY_EFFECTIVE_RETENTION_OK')
