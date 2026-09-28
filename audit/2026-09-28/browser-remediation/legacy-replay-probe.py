"""Replay an operation created by the earlier operation-ID writer after upgrading the API."""
from browser import *
import importlib.util,urllib.parse
spec=importlib.util.spec_from_file_location('bench',pathlib.Path.cwd()/'scripts/production-consumer/benchmark-concurrency.py');b=importlib.util.module_from_spec(spec);spec.loader.exec_module(b)
boot=ENV['bootstrap'];client=b.Client(b.Edge(urllib.parse.urlparse(ENV['api_url']).port),json.loads((pathlib.Path(ENV['fixture'])/boot['files']['demo_credential']).read_text()),boot['token_audience']);client.exchange_token()
W='ratahq-remediation-workbench';body=json.loads(js('document.getElementById("lifecycle-body").value',W));key=js('document.getElementById("lifecycle-key").value',W)
original=json.loads((OUT/'evidence/B05-live-correction-null.json').read_text())['result'];original=original.get('result',original)
before=b.sql(ENV['container'],'browser_remediation','SELECT count(*) FROM business_history;').strip()
status,data,_=client.request('POST','/api/v1/contribution/lifecycle-events',body,{'Idempotency-Key':key,'Expected-Participation-Epoch':'1','Owner-Presentation-Grant-Id':boot['owner_presentation_grant_id']});assert status==200,(status,data)
result=json.loads(data);result=result.get('result',result);assert result==original,(result,original)
after=b.sql(ENV['container'],'browser_remediation','SELECT count(*) FROM business_history;').strip();assert before==after,(before,after)
record('legacy-receipt-replay',{'status':status,'same_original_result':True,'same_original_operation_id':True,'no_additional_history':True,'operation_id':result['operation_id'],'fixture':'Workbench lifecycle receipt was written before the generation-v2 upgrade; exact request replayed afterward.'})
print('LEGACY_RECEIPT_REPLAY_OK')
