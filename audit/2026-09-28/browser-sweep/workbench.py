from browser import *
goto('/workbench');gc('viewport','1366','900')
record('viewport',js('({width:innerWidth,height:innerHeight,dpr:devicePixelRatio,scrollWidth:document.documentElement.scrollWidth})'))
results=[];claims=[]
for kind in ['community','collaboration','marketplace','learning','credential','inference']:
 fill({'capture-example':kind});click('capture-submit');time.sleep(.2)
 state=read(['response-status','response-output','exchange-state','dispute-claim-id']);results.append({'kind':kind,'state':state})
 try:claims.append(json.loads(state['response-output']['text'])['result']['claim_id'])
 except:pass
record('workbench-examples',results)
(OUT/'claims.json').write_text(json.dumps(claims))
shot('workbench-desktop')
fill({'passport-limit':'1'});click('passport-submit');time.sleep(.2)
record('passport-first',read(['response-status','passport-summary','passport-results','passport-next','passport-previous']))
click('passport-next');record('passport-next',read(['response-status','passport-summary','passport-results','passport-cursor','passport-next','passport-previous']))
click('passport-previous');record('passport-previous',read(['response-status','passport-summary','passport-cursor','passport-next','passport-previous']))
fill({'lifecycle-kind':'Dispute'});click('lifecycle-submit');record('lifecycle-dispute',read(['response-status','response-output','dispute-summary','lifecycle-body']))
click('dispute-submit');record('dispute-read',read(['response-status','response-output','dispute-summary']))
fill({'capture-body':'{broken json'});click('capture-submit');record('invalid-json',read(['exchange-state','response-status','response-output']))
fill({'capture-example':'community','capture-grant':'wrong-grant'});click('capture-submit');record('invalid-grant',read(['exchange-state','response-status','response-output']))
fill({'passport-grant':'wrong-grant'});click('passport-submit');record('passport-error',read(['response-status','passport-results','passport-summary','passport-next','passport-previous']))
record('workbench-errors',gc('errors',ENV['url']+'/workbench'))
