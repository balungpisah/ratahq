import { createRequire } from 'node:module';
import { readFile, writeFile } from 'node:fs/promises';
const require=createRequire(import.meta.url);
const playwright=require(process.env.RATAHQ_PLAYWRIGHT_PATH || '/Users/laptopdp/.npm/_npx/f403495c3e985d95/node_modules/playwright');
const env=JSON.parse(await readFile(new URL('./environment.json',import.meta.url)));
const journey=JSON.parse(await readFile(new URL('./journey-state.json',import.meta.url)));
const results=[];
for (const engine of ['chromium','firefox','webkit']) {
  const browser=await playwright[engine].launch();
  try {
    const page=await browser.newPage({viewport:{width:1366,height:900}});
    for(const path of ['/','/join','/consumer','/workbench','/operator']) {
      const errors=[]; const listener=e=>errors.push(e.message);page.on('pageerror',listener);
      const response=await page.goto((path==='/operator'?env.operator_url:env.url)+path,{waitUntil:'networkidle'});
      await page.locator('main').waitFor();
      const data=await page.evaluate(()=>({title:document.title,mainCount:document.querySelectorAll('main').length,width:innerWidth,scrollWidth:document.documentElement.scrollWidth,headings:[...document.querySelectorAll('h1')].map(e=>e.textContent)}));
      const result={engine,path,status:response.status(),errors,...data};results.push(result);
      if(response.status()!==200 || errors.length || data.mainCount!==1 || data.scrollWidth>data.width+1)throw Error(JSON.stringify(result));
      page.off('pageerror',listener);
    }
    await page.goto(env.url+'/consumer');
    await page.locator('#consumer-file').setInputFiles(journey.credential_file);
    await page.locator('#consumer-unlock').click();
    await page.waitForFunction(()=>document.getElementById('consumer-session-state').textContent==='Unlocked');
    await page.locator('#consumer-history-load').click();
    await page.waitForFunction(()=>document.getElementById('consumer-history-result').textContent.includes('History loaded.'));
    const authenticated=await page.evaluate(()=>({client:document.getElementById('consumer-client-id').value,history:document.getElementById('consumer-history-list').children.length}));
    if(authenticated.client!=='client-'+journey.application || !authenticated.history)throw Error('authenticated console failed '+engine);
    await page.locator('#consumer-lock').click();
    await page.waitForFunction(()=>document.getElementById('consumer-client-id').value==='');
    results.push({engine,journey:'credential signing, authenticated history, lock',passed:true});
  } finally {await browser.close();}
}
await writeFile(new URL('./evidence/cross-browser.json',import.meta.url),JSON.stringify(results,null,2)+'\n');
console.log('CROSS_BROWSER_SMOKE_OK '+results.length);
