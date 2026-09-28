import importlib.util,json,os,pathlib,socket,subprocess,tempfile,time,signal
ROOT=pathlib.Path.cwd()
spec=importlib.util.spec_from_file_location('bench', ROOT/'scripts/production-consumer/benchmark-concurrency.py')
b=importlib.util.module_from_spec(spec);spec.loader.exec_module(b)
out=ROOT/'audit/2026-09-28/browser-sweep'
api=str(ROOT/'engine/target/debug/ratahq-api'); shell=str(ROOT/'engine/target/debug/ratahq-shell')
def port():
 with socket.socket() as s: s.bind(('127.0.0.1',0)); return s.getsockname()[1]
children=[]
def stop(*args): raise KeyboardInterrupt
signal.signal(signal.SIGTERM,stop)
try:
 with tempfile.TemporaryDirectory(prefix='ratahq-browser-sweep-') as tmp,b.postgres() as (container,endpoint):
  directory=pathlib.Path(tmp)/'fixture'; ap=port(); sp=port()
  b.run([api,'init','--directory',str(directory),'--public-origin','https://api.ratahq.test','--listen',f'127.0.0.1:{ap}'])
  boot=json.loads((directory/'bootstrap-summary.json').read_text())
  b.sql(container,'postgres',f"CREATE ROLE bench_runtime LOGIN PASSWORD '{b.RUNTIME_PASSWORD}'; CREATE DATABASE browser_sweep; REVOKE TEMPORARY ON DATABASE browser_sweep FROM PUBLIC; GRANT CONNECT ON DATABASE browser_sweep TO bench_runtime;")
  env={k:v for k,v in os.environ.items() if not k.startswith('RATAHQ_')}
  env['RATAHQ_DATABASE_URL']=f'postgres://postgres:{b.ADMIN_PASSWORD}@{endpoint}/browser_sweep'
  b.run([api,'--migrate-only'],env=env,timeout=120);b.sql(container,'browser_sweep',b.GRANTS)
  env.update(RATAHQ_DATABASE_URL=f'postgres://bench_runtime:{b.RUNTIME_PASSWORD}@{endpoint}/browser_sweep',RATAHQ_CONFIG_PATH=str(directory/boot['files']['runtime']))
  log=open(out/'evidence/server.log','w')
  child=subprocess.Popen([api],env=env,stdout=log,stderr=log);children.append(child);b.wait_ready(child,ap)
  manager=b.Client(b.Edge(ap),json.loads((directory/boot['files']['manager_credential']).read_text()),boot['token_audience']);manager.exchange_token()
  status,_,_=manager.request('POST','/api/v1/management/applications',{'created_at_unix_seconds':int(time.time()),'application_id':boot['demo_application_id']},{'Idempotency-Key':'browser-sweep-onboard-000000001'})
  assert status==200,status
  token=pathlib.Path(tmp)/'operator-token';token.write_text('browser-sweep-disposable-token-20260928');token.chmod(0o600)
  env.update(RATAHQ_SHELL_LISTEN=f'127.0.0.1:{sp}',RATAHQ_SHELL_BASE_URL=f'http://127.0.0.1:{ap}',RATAHQ_SHELL_TOKEN_AUDIENCE=boot['token_audience'],RATAHQ_SHELL_CREDENTIAL=str(directory/boot['files']['manager_credential']),RATAHQ_SHELL_CONTRIBUTION_CREDENTIAL=str(directory/boot['files']['demo_credential']),RATAHQ_SHELL_MANAGEMENT_BASE_URL=f'http://127.0.0.1:{ap}',RATAHQ_SHELL_OPERATOR_TOKEN_FILE=str(token))
  env['RATAHQ_SHELL_DEMO_ROUTES']='disabled'
  children.append(subprocess.Popen([shell],env=env,stdout=log,stderr=log))
  op=sp; sp=port()
  for k in ['RATAHQ_SHELL_MANAGEMENT_BASE_URL','RATAHQ_SHELL_OPERATOR_TOKEN_FILE','RATAHQ_SHELL_CONTRIBUTION_CREDENTIAL']: env.pop(k,None)
  env.update(RATAHQ_SHELL_DEMO_ROUTES='enabled',RATAHQ_SHELL_LISTEN=f'127.0.0.1:{sp}',RATAHQ_SHELL_CREDENTIAL=str(directory/boot['files']['demo_credential']))
  children.append(subprocess.Popen([shell],env=env,stdout=log,stderr=log))
  time.sleep(2)
  assert all(p.poll() is None for p in children), 'server exited'
  summary={'url':f'http://127.0.0.1:{sp}','operator_url':f'http://127.0.0.1:{op}','api_url':f'http://127.0.0.1:{ap}','fixture':str(directory),'pid':os.getpid(),'bootstrap':boot,'container':container}
  (out/'environment.json').write_text(json.dumps(summary,indent=2))
  print('FIXTURE_READY '+summary['url'],flush=True)
  while True: time.sleep(1)
except KeyboardInterrupt: pass
finally:
 for p in reversed(children): b.stop_child(p)
