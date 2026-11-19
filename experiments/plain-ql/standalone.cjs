'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const {spawn}=require('node:child_process');
const {once}=require('node:events');
const root=path.resolve(__dirname,'../..');
const {chromium}=require('playwright');
async function main(){
 const server=spawn('python3',[path.join(root,'scripts/serve-standalone.py'),'--example','plain-ql','--port','0']);
 const base=await new Promise((resolve,reject)=>{let output='';server.stdout.on('data',chunk=>{output+=chunk;const match=output.match(/http:\/\/127\.0\.0\.1:\d+/);if(match)resolve(match[0]);});server.on('error',reject);server.on('exit',code=>reject(Error(`Server exited ${code}`)));});
 server.stderr.resume();let browser;
 try{
  browser=await chromium.launch({headless:true,executablePath:process.env.CHROMIUM_PATH||'/usr/bin/chromium',args:['--no-sandbox']});
  const page=await browser.newPage({viewport:{width:1280,height:800}});
  const errors=[],requests=[];page.on('pageerror',e=>errors.push(e.message));page.on('request',r=>requests.push(new URL(r.url()).pathname));
  await page.goto(base);
  await page.waitForFunction(()=>!!globalThis.application,{},{timeout:120000});
  const frame=page.frameLocator('iframe');
  assert.equal(await frame.locator('input[type=checkbox]').count(),3);
  assert.equal(await frame.locator('input[type=number]').count(),0);
  await frame.locator('input[type=checkbox]').nth(2).check();
  await frame.locator('input[type=number]').nth(2).waitFor({timeout:30000});
  await frame.locator('input[type=number]').nth(1).fill('120');
  await waitValue(frame.locator('input[type=number]').nth(2),'120');
  await frame.locator('input[type=number]').nth(0).fill('20');
  await waitValue(frame.locator('input[type=number]').nth(2),'100');
  await frame.locator('input[type=number]').nth(1).evaluate(dom=>{
   dom.value='150';dom.dispatchEvent(new Event('input',{bubbles:true}));
   dom.value='160';dom.dispatchEvent(new Event('input',{bubbles:true}));
  });
  await waitValue(frame.locator('input[type=number]').nth(2),'140');
  await frame.locator('input[type=checkbox]').nth(2).uncheck();
  await frame.locator('input[type=number]').first().waitFor({state:'detached',timeout:30000});
  await frame.locator('input[type=checkbox]').nth(2).check();
  await frame.locator('input[type=number]').nth(2).waitFor();
  assert.equal(await frame.locator('input[type=number]').nth(1).inputValue(),'160');
  assert.equal(await frame.locator('input[type=number]').nth(2).inputValue(),'140');
  assert.equal(await page.evaluate(()=>crossOriginIsolated),true);
  assert.equal(await page.locator('iframe').getAttribute('sandbox'),'allow-scripts');
  assert.equal(await page.evaluate(()=>document.querySelector('iframe').contentDocument===null),true);
  assert.ok(!requests.some(url=>url==='/salix/salix.js'));
  assert.ok(!requests.some(url=>url.endsWith('/modules.json')));
  const sourceRequests=requests.filter(url=>url.endsWith('.rsc'));
  assert.ok(!sourceRequests.some(url=>url.includes('/lang/') || url.includes('/util/Memo') || url.includes('/vis/Text')));
  assert.equal(sourceRequests.filter(url=>url.startsWith('/src/plainql/')).length,3);
  assert.equal(sourceRequests.filter(url=>url.startsWith('/lib/salix/')).length,7);
  assert.equal(new Set(sourceRequests).size,sourceRequests.length);
  assert.deepEqual(errors,[]);
  await page.screenshot({path:path.join(__dirname,'standalone.png')});
  await page.evaluate(()=>application.close());
  assert.equal(await page.locator('iframe').count(),0);
  const result={status:'passed',sourceModules:15,fetchedProjectAndLibrarySources:10,bundledStandardDependencies:5,computed:'100',rapidInputComputed:'140',hideAndRestore:'passed',sandbox:'allow-scripts',applicationScriptsExecuted:true,browser:await browser.version()};
  fs.writeFileSync(path.join(__dirname,'standalone-results.json'),JSON.stringify(result,null,2)+'\n');
  console.log(JSON.stringify(result,null,2));
 }finally{if(browser)await browser.close();server.kill('SIGTERM');await once(server,'exit');}
}
async function waitValue(locator,expected){
 await locator.evaluate(async(dom,expected)=>{const deadline=Date.now()+30000;while(dom.value!==expected){if(Date.now()>deadline)throw Error(`Expected ${expected}, got ${dom.value}`);await new Promise(r=>setTimeout(r,20));}},expected);
}
main().catch(e=>{console.error(e);process.exitCode=1;});
