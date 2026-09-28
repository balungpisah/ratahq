"""Live >50 record history/projection paging, replay and scope/cursor checks."""
from browser import *
import importlib.util,urllib.parse,uuid
spec=importlib.util.spec_from_file_location('bench',pathlib.Path.cwd()/'scripts/production-consumer/benchmark-concurrency.py');b=importlib.util.module_from_spec(spec);spec.loader.exec_module(b)
S=json.loads((OUT/'journey-state.json').read_text());C=S['sessions']['consumer'];credential=json.loads(pathlib.Path(S['credential_file']).read_text());port=urllib.parse.urlparse(ENV['api_url']).port
client=b.Client(b.Edge(port),credential,ENV['bootstrap']['token_audience']);client.exchange_token()
manager=b.Client(b.Edge(port),json.loads((pathlib.Path(ENV['fixture'])/ENV['bootstrap']['files']['manager_credential']).read_text()),ENV['bootstrap']['token_audience']);manager.exchange_token()
other=b.Client(b.Edge(port),json.loads((pathlib.Path(ENV['fixture'])/ENV['bootstrap']['files']['demo_credential']).read_text()),ENV['bootstrap']['token_audience']);other.exchange_token()
def call(who,method,path,body=None,headers=None):
 status,data,_=who.request(method,path,body,headers);return status,json.loads(data) if data else None
claim=json.loads(js('document.getElementById("consumer-claim").value',C));batch=uuid.uuid4().hex[:10];expected=[];replay=None
for i in range(55):
 value=dict(claim,receipt=f'receipt-page-{batch}-{i:03}',contest_path=f'consumer://pagination/{batch}/{i}',claim='Complete long record '+('browser evidence ' * 70)+str(i))
 headers={'Idempotency-Key':f'pagination-{batch}-{i:012}', 'Expected-Participation-Epoch':'1','Owner-Presentation-Grant-Id':'owner-grant-remediation-00000001'}
 status,data=call(client,'POST','/api/v1/contribution/typed-claims',value,headers);assert status==200,(status,data)
 expected.append(data['result']['claim_id'] if 'result' in data else data['claim_id']);replay=(value,headers,data)
value,headers,original=replay;status,data=call(client,'POST','/api/v1/contribution/typed-claims',value,headers);assert status==200 and data==original,(status,data)
status,_=call(client,'POST','/api/v1/contribution/typed-claims',dict(value,claim='changed'),headers);assert status==409,status
seen=[];cursor=None;upper=None;first=None;pages=[]
while True:
 body={'limit':50};
 if cursor:body['cursor']=cursor
 status,data=call(client,'POST','/api/v1/history',body);assert status==200,(status,data)
 if first is None:first=data
 if upper is None:upper=data['upper_revision']
 assert data['upper_revision']==upper,data
 ids=[e['event_id'] for e in data['events']];assert not set(ids)&set(seen);seen+=ids;pages.append(len(ids));cursor=data['next_cursor']
 if not cursor:break
assert len(seen)>=69,(len(seen),pages)
assert sum(e['summary'].get('idempotency_key')==headers['Idempotency-Key'] for e in data['events']+first['events'])==1
cursor=first['next_cursor'];assert cursor
status,_=call(other,'POST','/api/v1/history',{'limit':50,'cursor':cursor});assert status>=400,status
status,_=call(client,'POST','/api/v1/history',{'limit':50,'cursor':cursor,'kind':'claim-submitted'});assert status>=400,status
raw=bytearray(__import__('base64').urlsafe_b64decode(cursor+'='*((-len(cursor))%4)));raw[len(raw)//2]^=1;tampered=__import__('base64').urlsafe_b64encode(raw).decode().rstrip('=')
status,_=call(client,'POST','/api/v1/history',{'limit':50,'cursor':tampered});assert status>=400,status
status,_=call(other,'POST','/api/v1/history/detail',{'event_id':first['events'][0]['event_id']});assert status==404,status
record('history-pagination-scope-replay',{'pages':pages,'unique_events':len(seen),'upper_revision':upper,'identical_replay':'same result and one event','semantic_replay':409,'cross_scope_cursor':'rejected','filter_change':'rejected','tamper':'rejected','cross_scope_detail':404})
(OUT/'pagination-state.json').write_text(json.dumps({'subject':S['subject'],'batch':batch,'expected_claim_ids':expected,'history_count':len(seen)},indent=2))
print('PAGINATION_SCOPE_REPLAY_OK')
