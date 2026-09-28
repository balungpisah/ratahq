"""History survives receipt pruning; new key generations remain independent and conflicts stay healthy."""
from browser import *
import importlib.util,urllib.parse,uuid
spec=importlib.util.spec_from_file_location('bench',pathlib.Path.cwd()/'scripts/production-consumer/benchmark-concurrency.py');b=importlib.util.module_from_spec(spec);spec.loader.exec_module(b)
boot=ENV['bootstrap'];client=b.Client(b.Edge(urllib.parse.urlparse(ENV['api_url']).port),json.loads((pathlib.Path(ENV['fixture'])/boot['files']['demo_credential']).read_text()),boot['token_audience']);client.exchange_token()
# workbench-journey.py supplies one accepted original payload and logical key.
W='ratahq-remediation-workbench';body=json.loads(js('document.getElementById("capture-body").value',W));key=js('document.getElementById("capture-key").value',W)
def sql(query):return b.sql(ENV['container'],'browser_remediation',query).strip()
quote=lambda s:"'"+s.replace("'","''")+"'"
old_id=sql("SELECT operation_id FROM business_history WHERE summary->>'idempotency_key'="+quote(key)+' ORDER BY event_position LIMIT 1;');assert old_id
before=sql('SELECT event::text FROM business_history WHERE operation_id='+quote(old_id)+';');assert before
# This isolated fixture removal models the operation-replay purge; no history/archive row is touched.
sql('DELETE FROM operations WHERE operation_id='+quote(old_id)+';')
claim=body
claim['receipt']='receipt-reused-key-'+uuid.uuid4().hex[:12];claim['claim']='A distinct later business action after its replay receipt has expired.'
status,data,_=client.request('POST','/api/v1/contribution/typed-claims',claim,{'Idempotency-Key':key,'Expected-Participation-Epoch':'1','Owner-Presentation-Grant-Id':boot['owner_presentation_grant_id']})
assert status==200,(status,data)
new=json.loads(data);new=new.get('result',new);new_id=new['operation_id'];assert new_id!=old_id,(old_id,new_id)
assert sql('SELECT event::text FROM business_history WHERE operation_id='+quote(old_id)+';')==before
# A changed command under the newly retained receipt conflicts without poisoning service.
conflict=dict(claim);conflict['receipt']='receipt-conflict-'+uuid.uuid4().hex[:12]
conflict_status,_,_=client.request('POST','/api/v1/contribution/typed-claims',conflict,{'Idempotency-Key':key,'Expected-Participation-Epoch':'1','Owner-Presentation-Grant-Id':boot['owner_presentation_grant_id']})
assert conflict_status==409,conflict_status
fresh_key='retention-fresh-'+uuid.uuid4().hex
fresh_status,fresh_data,_=client.request('POST','/api/v1/contribution/typed-claims',conflict,{'Idempotency-Key':fresh_key,'Expected-Participation-Epoch':'1','Owner-Presentation-Grant-Id':boot['owner_presentation_grant_id']})
assert fresh_status==200,(fresh_status,fresh_data)
count=int(sql('SELECT count(*) FROM business_history WHERE operation_id IN ('+quote(old_id)+','+quote(new_id)+');'));assert count==2,count
assert sql('SELECT event::text FROM business_history WHERE operation_id='+quote(old_id)+';')==before
record('history-after-replay-prune',{'post_prune_reused_key_status':status,'retained_receipt_conflict_status':conflict_status,'fresh_key_status':fresh_status,'old_history_unchanged':True,'distinct_operation_ids':True,'retained_events':count,'service_remains_available':True,'simulation':'Only synthetic operation receipt removed to model shorter replay retention.'})
print('HISTORY_REPLAY_RETENTION_INDEPENDENT_OK')
