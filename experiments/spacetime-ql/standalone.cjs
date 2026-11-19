'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {spawn}=require('node:child_process'),{once}=require('node:events');
const {chromium}=require('playwright');
const root=path.resolve(__dirname,'../..');
async function main(){
 const server=spawn('python3',[path.join(root,'scripts/serve-standalone.py'),'--example','spacetime-ql','--port','0']);
 const base=await new Promise((resolve,reject)=>{let s='';server.stdout.on('data',chunk=>{s+=chunk;const m=s.match(/http:\/\/127\.0\.0\.1:\d+/);if(m)resolve(m[0]);});server.on('error',reject);server.on('exit',code=>reject(Error('Server exited '+code)));});
 server.stderr.resume();let browser,page,stage='factory';const started=Date.now(),errors=[],checks=[];
 try{
  browser=await chromium.launch({headless:true,executablePath:process.env.CHROMIUM_PATH||'/usr/bin/chromium',args:['--no-sandbox']});
  page=await browser.newPage({viewport:{width:1280,height:900}});page.on('pageerror',error=>errors.push(error.message));
  await page.goto(base);
  await page.waitForFunction(()=>{const error=document.querySelector('body>pre');if(error?.textContent.startsWith('Cannot start the application:'))throw Error(error.textContent);return !!window.application;},{},{timeout:180000});
  const child=page.frames().find(frame=>frame!==page.mainFrame());
  await page.evaluate(()=>{
   window.callbacks=[];const original=application.runtime.content.bind(application.runtime);
   application.runtime.content=async function(request){const result=await original(request);if(request.op==='request')callbacks.push({request,result});return result;};
  });
  const graph=()=>child.evaluate(()=>{const cy=document.getElementById('cyto_trace')._cyreg.cy;return{nodes:cy.nodes().map(n=>n.id()),edges:cy.edges().map(e=>e.id()),current:cy.nodes('.current').map(n=>n.id())};});
  async function waitForGraph(count){
   await Promise.race([
    child.waitForFunction(count=>document.getElementById('cyto_trace')?._cyreg?.cy.nodes().filter(n=>!n.hasClass('box')).length===count,count,{timeout:30000}),
    page.getByRole('alert').waitFor({timeout:30000}).then(async()=>{throw Error(await page.getByRole('alert').textContent());}),
   ]);
  }
  stage='initial';assert.deepEqual((await graph()).nodes,['0']);assert.equal(await child.locator('input[type=checkbox]').count(),3);
  assert.equal(await page.evaluate(()=>document.querySelector('iframe').contentDocument===null),true);assert.equal(await page.evaluate(()=>crossOriginIsolated),true);checks.push('initial original Salix client and Cytoscape');
  stage='layout';const toggle=child.locator('.st-toggle').first();await toggle.click();assert.equal(await toggle.getAttribute('aria-expanded'),'false');await toggle.click();assert.deepEqual(await page.evaluate(()=>callbacks),[]);checks.push('local panel toggle');
  stage='answer';await child.locator('input[type=checkbox]').first().check();await waitForGraph(2);assert.deepEqual((await graph()).current,['1']);checks.push('QL answer creates a trace transition');
  stage='select-snapshot';await child.evaluate(()=>document.getElementById('cyto_trace')._cyreg.cy.getElementById('0').emit('click'));
  await child.getByRole('button',{name:'Go live',exact:true}).waitFor({timeout:30000});assert.deepEqual((await graph()).current,['0']);assert.equal(await child.locator('input[type=checkbox]').first().isChecked(),false);checks.push('graph selection displays the earlier QL state');
  stage='go-live';await child.getByRole('button',{name:'Go live',exact:true}).click();await child.getByRole('button',{name:'Go live',exact:true}).waitFor({state:'detached',timeout:30000});assert.deepEqual((await graph()).current,['1']);assert.equal(await child.locator('input[type=checkbox]').first().isChecked(),true);checks.push('go live restores the current QL state');
  stage='pause';await child.getByRole('button',{name:'Pause',exact:true}).click();await child.getByRole('button',{name:'Run',exact:true}).waitFor({timeout:30000});await child.getByRole('button',{name:'Run',exact:true}).click();await child.getByRole('button',{name:'Pause',exact:true}).waitFor({timeout:30000});checks.push('pause and run');
  await page.screenshot({path:path.join(__dirname,'standalone.png'),fullPage:true});
  const callbacks=await page.evaluate(()=>window.callbacks);assert.ok(callbacks.length>=5);assert.ok(callbacks.every(row=>!row.result.diagnostic),JSON.stringify(callbacks));assert.deepEqual(errors,[]);
  await page.evaluate(()=>application.close());assert.equal(await page.locator('iframe').count(),0);checks.push('close disposes the frame');
  fs.writeFileSync(path.join(__dirname,'standalone-results.json'),JSON.stringify({scope:'Actual Wasm SpaceTime application with the original Salix client, layout, CSS, and Cytoscape. Saved-image persistence is omitted.',checks,callbacks,errors,browser:await browser.version(),elapsedMs:Date.now()-started,passed:true},null,2)+'\n');
  console.log(`${checks.length} real Wasm SpaceTime browser checks passed.`);
 }catch(error){const callbacks=page?await page.evaluate(()=>window.callbacks||[]).catch(()=>[]):[];fs.writeFileSync(path.join(__dirname,'standalone-results.json'),JSON.stringify({passed:false,stage,callbacks,errors,elapsedMs:Date.now()-started,error:error.stack},null,2)+'\n');throw error;}
 finally{if(browser)await browser.close();server.kill();await once(server,'exit');}
}
main().catch(error=>{console.error(error);process.exitCode=1;});
