import importlib.util,json,os,pathlib,socket,subprocess,tempfile,time,signal,urllib.request,urllib.error
ROOT=pathlib.Path.cwd()
spec=importlib.util.spec_from_file_location('bench', ROOT/'scripts/production-consumer/benchmark-concurrency.py')
b=importlib.util.module_from_spec(spec);spec.loader.exec_module(b)
out=ROOT/'audit/2026-09-28/browser-remediation'
api=str(ROOT/'engine/target/debug/ratahq-api'); shell=str(ROOT/'engine/target/debug/ratahq-shell')
def port():
 with socket.socket() as s: s.bind(('127.0.0.1',0)); return s.getsockname()[1]
children=[]
def stop(*args): raise KeyboardInterrupt
signal.signal(signal.SIGTERM,stop)
try:
 with tempfile.TemporaryDirectory(prefix='ratahq-browser-remediation-') as tmp,b.postgres() as (container,endpoint):
  directory=pathlib.Path(tmp)/'fixture'; ap=port(); sp=port()
  b.run([api,'init','--directory',str(directory),'--public-origin','https://api.ratahq.test','--listen',f'127.0.0.1:{ap}'])
  boot=json.loads((directory/'bootstrap-summary.json').read_text())
  b.sql(container,'postgres',f"CREATE ROLE bench_runtime LOGIN PASSWORD '{b.RUNTIME_PASSWORD}'; CREATE DATABASE browser_remediation; REVOKE TEMPORARY ON DATABASE browser_remediation FROM PUBLIC; GRANT CONNECT ON DATABASE browser_remediation TO bench_runtime;")
  env={k:v for k,v in os.environ.items() if not k.startswith('RATAHQ_')}
  env['RATAHQ_DATABASE_URL']=f'postgres://postgres:{b.ADMIN_PASSWORD}@{endpoint}/browser_remediation'
  b.run([api,'--migrate-only'],env=env,timeout=120);b.sql(container,'browser_remediation',b.GRANTS)
  env.update(RATAHQ_DATABASE_URL=f'postgres://bench_runtime:{b.RUNTIME_PASSWORD}@{endpoint}/browser_remediation',RATAHQ_CONFIG_PATH=str(directory/boot['files']['runtime']))
  api_env=dict(env)
  log=open(out/'evidence/server.log','w')
  child=subprocess.Popen([api],env=env,stdout=log,stderr=log);children.append(child);b.wait_ready(child,ap)
  manager=b.Client(b.Edge(ap),json.loads((directory/boot['files']['manager_credential']).read_text()),boot['token_audience']);manager.exchange_token()
  status,_,_=manager.request('POST','/api/v1/management/applications',{'created_at_unix_seconds':int(time.time()),'application_id':boot['demo_application_id']},{'Idempotency-Key':'browser-remediation-onboard-000000001'})
  assert status==200,status
  token=pathlib.Path(tmp)/'operator-token';token.write_text('browser-remediation-disposable-token-20260928');token.chmod(0o600)
  env.update(RATAHQ_SHELL_LISTEN=f'127.0.0.1:{sp}',RATAHQ_SHELL_BASE_URL=f'http://127.0.0.1:{ap}',RATAHQ_SHELL_TOKEN_AUDIENCE=boot['token_audience'],RATAHQ_SHELL_CREDENTIAL=str(directory/boot['files']['manager_credential']),RATAHQ_SHELL_CONTRIBUTION_CREDENTIAL=str(directory/boot['files']['demo_credential']),RATAHQ_SHELL_MANAGEMENT_BASE_URL=f'http://127.0.0.1:{ap}',RATAHQ_SHELL_OPERATOR_TOKEN_FILE=str(token))
  env['RATAHQ_SHELL_DEMO_ROUTES']='disabled'
  operator_env=dict(env)
  children.append(subprocess.Popen([shell],env=env,stdout=log,stderr=log))
  op=sp; sp=port()
  for k in ['RATAHQ_SHELL_MANAGEMENT_BASE_URL','RATAHQ_SHELL_OPERATOR_TOKEN_FILE','RATAHQ_SHELL_CONTRIBUTION_CREDENTIAL']: env.pop(k,None)
  env.update(RATAHQ_SHELL_DEMO_ROUTES='enabled',RATAHQ_SHELL_LISTEN=f'127.0.0.1:{sp}',RATAHQ_SHELL_CREDENTIAL=str(directory/boot['files']['demo_credential']))
  children.append(subprocess.Popen([shell],env=env,stdout=log,stderr=log))
  public_env=dict(env)
  for ready_port, ready_path in [(op,"/operator"),(sp,"/")]:
   deadline=time.monotonic()+30
   while True:
    assert all(p.poll() is None for p in children), 'server exited'
    try:
     with urllib.request.urlopen(f'http://127.0.0.1:{ready_port}{ready_path}',timeout=1) as response:
      if response.status==200: break
    except (urllib.error.URLError,TimeoutError): pass
    assert time.monotonic()<deadline, 'shell readiness timed out'
    time.sleep(.1)
  summary={'url':f'http://127.0.0.1:{sp}','operator_url':f'http://127.0.0.1:{op}','api_url':f'http://127.0.0.1:{ap}','fixture':str(directory),'pid':os.getpid(),'bootstrap':boot,'container':container}
  (out/'environment.json').write_text(json.dumps(summary,indent=2))
  print('FIXTURE_READY '+summary['url'],flush=True)
  def restart_api(*args):
   b.stop_child(children[0])
   children[0]=subprocess.Popen([api],env=api_env,stdout=log,stderr=log)
   try: b.wait_ready(children[0],ap)
   except Exception as error:
    print('RESTART_FAILED '+str(error),flush=True);return
   (out/'evidence/restart.json').write_text(json.dumps({'restarted_at':time.time(),'pid':children[0].pid}))
  def restart_shells(*args):
   for index, shell_env in [(1,operator_env),(2,public_env)]:
    b.stop_child(children[index]);children[index]=subprocess.Popen([shell],env=shell_env,stdout=log,stderr=log)
   print('SHELLS_RESTARTED',flush=True)
  signal.signal(signal.SIGUSR2,restart_shells)
  signal.signal(signal.SIGUSR1,restart_api)
  while True: signal.pause()
except KeyboardInterrupt: pass
finally:
 for p in reversed(children): b.stop_child(p)
