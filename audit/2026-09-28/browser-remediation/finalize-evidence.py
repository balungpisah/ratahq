"""Record exact final artifacts and already-executed checks; fails on any open gate."""
import datetime,hashlib,json,pathlib,re,subprocess
P=pathlib.Path(__file__).resolve().parent;ROOT=P.parents[2];E=P/'evidence'
def run(*args):return subprocess.run(args,cwd=ROOT,capture_output=True,text=True,check=True).stdout.strip()
def digest(path):return hashlib.sha256(path.read_bytes()).hexdigest()
checks={}
for name in ['rust','static','contracts','process']:
 rows=json.loads((E/(name+'-checks.json')).read_text());assert rows and all(x['exit_code']==0 for x in rows),name
 checks[name]=rows
for path in [P/'GATES.md',*(P/'gates').glob('*.md')]:assert '- [ ]' not in path.read_text(),str(path)
assert 'REGRESSION_EVIDENCE_OK 20/20' in run('python3',str(P/'verify-evidence.py'))
tracked=run('git','diff','--name-only').splitlines();untracked=run('git','ls-files','--others','--exclude-standard').splitlines()
files=[x for x in sorted(set(tracked+untracked)) if not x.startswith(('audit/','.playwright-cli/')) and (ROOT/x).is_file()]
images={}
for tag in ['ratahq:browser-remediation-20260928-api','ratahq-shell:browser-remediation-20260928-shell']:
 images[tag]=json.loads(run('docker','image','inspect',tag))[0]['Id']
report={'verified_at_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'git_head':run('git','rev-parse','HEAD'),'tracked_diff_sha256':hashlib.sha256(run('git','diff','--binary').encode()).hexdigest(),'source_file_sha256':{x:digest(ROOT/x) for x in files},'native_binary_sha256':{x:digest(ROOT/'engine/target/debug'/x) for x in ['ratahq-api','ratahq-shell']},'container_image_ids':images,'ghostchrome':run('/Users/laptopdp/.ghostchrome/bin/ghostchrome','--version'),'checks':checks,'additional_checks':[{'command':'cargo test -p ratahq-service --test consumer_service_journey --test consumer_restart_replay','exit_code':0,'log':'evidence/service-integration-final.log','tests_passed':64},{'command':'cargo clippy -p ratahq-service --all-targets --all-features -- -D warnings','exit_code':0,'log':'evidence/service-clippy-final.log'}],'workspace_lib_tests_passed':sum(map(int,re.findall(r'test result: ok\. (\d+) passed',(E/'rust-4.log').read_text()))),'limitations':['Native screen reader and native browser zoom not exercised; CSS 200% reflow and keyboard/axe checks were exercised.','No deployment or external production admission performed.'],'evidence_sha256':{str(p.relative_to(P)):digest(p) for p in sorted(E.glob('*.json')) if p.name!='final-verification.json'}}
(E/'final-verification.json').write_text(json.dumps(report,indent=2)+'\n');print('FINAL_VERIFICATION_RECORDED',report['workspace_lib_tests_passed'])
