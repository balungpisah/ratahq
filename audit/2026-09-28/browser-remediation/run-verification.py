"""Repository-native integration checks with explicit per-command outcomes."""
import argparse,json,pathlib,subprocess,sys,time
P=pathlib.Path(__file__).resolve().parent;ROOT=P.parents[2]
parser=argparse.ArgumentParser();parser.add_argument('group',choices=['static','rust','contracts','process']);args=parser.parse_args()
commands={
 'static':[
  ['python3',str(P/'static-semantics.py')],
  *[['node','--check',f'engine/ratahq-shell/static/{name}.js'] for name in ['app','consumer','join','operator']],
  ['git','diff','--check'],
 ],
 'rust':[
  ['cargo','fmt','--manifest-path','engine/Cargo.toml','--all','--','--check'],
  ['cargo','clippy','--manifest-path','engine/Cargo.toml','--workspace','--all-targets','--all-features','--','-D','warnings'],
  ['cargo','check','--manifest-path','engine/Cargo.toml','--workspace','--all-targets'],
  ['cargo','test','--manifest-path','engine/Cargo.toml','--workspace','--lib'],
  ['cargo','test','--manifest-path','engine/Cargo.toml','-p','ratahq-shell'],
 ],
 'contracts':[
  ['bash','scripts/production-consumer/run-scoped-gates.sh','contract','public-contract','surface','config','packaging','runbook','diff-hygiene','contract-audit','observability'],
  ['bash','scripts/development/check-edge-route-contract.sh'],
 ],
 'process':[
  ['bash','scripts/production-consumer/run-scoped-gates.sh','postgres','process'],
  ['bash','scripts/development/check-real-edge-journey.sh'],
 ],
}
results=[]
try:
 for i,command in enumerate(commands[args.group],1):
  logfile=P/'evidence'/f'{args.group}-{i}.log';start=time.monotonic()
  print('RUN',args.group,i,command[0:3],flush=True)
  with logfile.open('w') as log:
   result=subprocess.run(command,cwd=ROOT,stdout=log,stderr=subprocess.STDOUT,timeout=2400)
  item={'command':command,'exit_code':result.returncode,'seconds':round(time.monotonic()-start,2),'log':str(logfile.relative_to(P))};results.append(item)
  print('PASS' if result.returncode==0 else 'FAIL',args.group,i,flush=True)
  if result.returncode:sys.exit(result.returncode)
finally:
 (P/'evidence'/f'{args.group}-checks.json').write_text(json.dumps(results,indent=2)+'\n')
print(args.group.upper()+'_CHECKS_OK',len(results),flush=True)
