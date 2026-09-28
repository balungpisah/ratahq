"""Real public status proof isolation/replay/restart checks; no proof bytes in evidence."""
from browser import *
import base64,hashlib,urllib.request,urllib.error,uuid,signal
from concurrent.futures import ThreadPoolExecutor
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding,PublicFormat
S=json.loads((OUT/'journey-state.json').read_text());credential=json.loads(pathlib.Path(S['credential_file']).read_text())
b64=lambda b:base64.urlsafe_b64encode(b).decode().rstrip('=')
decode=lambda s:base64.urlsafe_b64decode(s+'='*((-len(s))%4))
key=Ed25519PrivateKey.from_private_bytes(decode(credential['seed']));pub=b64(key.public_key().public_bytes(Encoding.Raw,PublicFormat.Raw))
def post(path,body):
 req=urllib.request.Request(ENV['api_url']+path.replace('/join/status','/api/v1/registration-status'),json.dumps(body).encode(),{'Content-Type':'application/json'})
 try:
  with urllib.request.urlopen(req,timeout=20) as r:return r.status,json.load(r)
 except urllib.error.HTTPError as e:return e.code,json.load(e)
def challenge(app=None,public=None):
 status,data=post('/join/status/challenge',{'application_id':app or S['application'],'key_id':credential['key_id'],'verifying_key':public or pub});assert status==200,(status,data);return data

def proof(ch,headers=None,claims=None,signer=None):
 now=int(time.time());head={'alg':'EdDSA','typ':ch['proof_type'],'kid':credential['key_id']};head.update(headers or {})
 payload={'iss':credential['client_id'],'sub':credential['client_id'],'aud':ch['proof_audience'],'iat':now,'exp':min(now+120,ch['expires_at_unix_seconds']),'jti':uuid.uuid4().hex,'challenge_id':ch['challenge_id'],'nonce_digest':b64(hashlib.sha256(decode(ch['nonce'])).digest()),'key_id':credential['key_id'],'verifying_key':pub};payload.update(claims or {})
 data=b64(json.dumps(head,separators=(',',':')).encode())+'.'+b64(json.dumps(payload,separators=(',',':')).encode());return data+'.'+b64((signer or key).sign(data.encode()))
def check(ch,jwt):return post('/join/status',{'challenge_id':ch['challenge_id'],'proof':jwt})
def main():
 results=[]
 for name,headers,claims,signer in [('type',{'typ':'JWT'},None,None),('algorithm',{'alg':'HS256'},None,None),('audience',None,{'aud':'token'},None),('nonce',None,{'nonce_digest':b64(bytes(32))},None),('expired-proof',None,{'iat':int(time.time())-200,'exp':int(time.time())-1},None),('wrong-key',None,None,Ed25519PrivateKey.generate())]:
  ch=challenge();status,data=check(ch,proof(ch,headers,claims,signer));assert status>=400,(name,status,data)
  good,approved=check(ch,proof(ch));assert good==200 and approved['status']=='approved',(good,approved)
  results.append({'probe':name,'rejected_status':status,'valid_after_rejected':good})
 ch=challenge();now=int(time.time())
 expired_sql=f"UPDATE status_challenges SET issued_at_unix_seconds={now-121},expires_at_unix_seconds={now-1} WHERE challenge_id='{ch['challenge_id']}';"
 subprocess.run(['docker','exec','-i',ENV['container'],'psql','-U','postgres','-d','browser_remediation','-v','ON_ERROR_STOP=1'],input=expired_sql,text=True,capture_output=True,check=True)
 expired_status,_=check(ch,proof(ch));assert expired_status>=400
 results.append({'probe':'expired-db-challenge','status':expired_status,'clock_fixture':'only synthetic challenge timestamps moved to past'})
 ch=challenge();jwt=proof(ch)
 token_status,token_body=post('/api/v1/token',{'client_id':credential['client_id'],'client_assertion_type':'urn:ietf:params:oauth:client-assertion-type:jwt-bearer','client_assertion':jwt})
 assert token_status>=400 and 'access_token' not in token_body,(token_status,token_body)
 good,_=check(ch,jwt);assert good==200
 results.append({'probe':'status-proof-cannot-mint-workload-token','token_status':token_status,'status_still_valid':good})
 ch=challenge();jwt=proof(ch)
 with ThreadPoolExecutor(2) as pool: answers=list(pool.map(lambda _:check(ch,jwt),range(2)))
 assert sum(status==200 for status,_ in answers)==1,answers
 results.append({'probe':'simultaneous-replay','statuses':[status for status,_ in answers]})
 known=challenge();unknown=challenge('unknown-'+uuid.uuid4().hex[:10]);assert set(known)==set(unknown)
 results.append({'probe':'uniform-challenge-shape','keys':sorted(known)})
 # An attacker can get a challenge for their own key but cannot read the filed-key archive.
 attacker=Ed25519PrivateKey.generate();attacker_pub=b64(attacker.public_key().public_bytes(Encoding.Raw,PublicFormat.Raw));ch=challenge(public=attacker_pub)
 status,data=check(ch,proof(ch,claims={'verifying_key':attacker_pub},signer=attacker));assert status==404,(status,data)
 results.append({'probe':'unfiled-key-no-status','status':status})
 ch=challenge();jwt=proof(ch)
 restart_marker=OUT/'evidence/restart.json'
 restart_marker.unlink(missing_ok=True)
 os.kill(ENV['pid'],signal.SIGUSR1)
 # Wait for the API readiness through real status challenge issuance; retries do not send the held proof.
 deadline=time.monotonic()+30
 while True:
  try:
   if not restart_marker.exists():
    assert time.monotonic()<deadline,'restart marker timeout';time.sleep(.1);continue
   probe=challenge();break
  except (AssertionError,urllib.error.URLError):
   assert time.monotonic()<deadline,'restart readiness timeout';time.sleep(.2)
 status,data=check(ch,jwt);assert status==200 and data['status']=='approved',(status,data)
 status2,_=check(ch,jwt);assert status2>=400
 results.append({'probe':'challenge-survives-api-restart-single-use','first':status,'replay':status2})
 record('status-proof-live',results)
 print('STATUS_PROOFS_LIVE_OK')

if __name__ == "__main__":main()
