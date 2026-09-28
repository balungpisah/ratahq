"""Authenticated cursor remains valid as wall time advances and across API restart."""
from browser import *
import importlib.util,urllib.parse,signal
spec=importlib.util.spec_from_file_location('bench',pathlib.Path.cwd()/'scripts/production-consumer/benchmark-concurrency.py');b=importlib.util.module_from_spec(spec);spec.loader.exec_module(b)
S=json.loads((OUT/'journey-state.json').read_text());client=b.Client(b.Edge(urllib.parse.urlparse(ENV['api_url']).port),json.loads(pathlib.Path(S['credential_file']).read_text()),ENV['bootstrap']['token_audience']);client.exchange_token()
def page(body):
 status,data,_=client.request('POST','/api/v1/history',body);assert status==200,(status,data);return json.loads(data)
first=page({'limit':5});cursor=first['next_cursor'];assert cursor
# Crossing a real second is the independent variable this probe must exercise.
second=int(time.time())
while int(time.time())<=second:time.sleep(.05)
next_page=page({'limit':5,'cursor':cursor});assert not {e['event_id'] for e in first['events']}&{e['event_id'] for e in next_page['events']}
marker=OUT/'evidence/restart.json';marker.unlink(missing_ok=True);os.kill(ENV['pid'],signal.SIGUSR1)
deadline=time.monotonic()+60
while not marker.exists():
 assert time.monotonic()<deadline,'restart timeout';time.sleep(.2)
client.exchange_token();restarted=page({'limit':5,'cursor':cursor});assert [e['event_id'] for e in restarted['events']]==[e['event_id'] for e in next_page['events']]
assert restarted['upper_revision']==first['upper_revision']
record('history-cursor-restart',{'delayed_next_page':True,'cursor_survives_restart':True,'upper_revision':first['upper_revision'],'same_page_ids':True})
print('CURSOR_RESTART_OK')
