'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const {spawn}=require('node:child_process');
const {once}=require('node:events');
const {chromium}=require('playwright');
async function main(){
  const root=path.resolve(__dirname,'..');
  const server=spawn('python3',[path.join(root,'scripts/serve-standalone.py'),'--port','0']);
  const base=await new Promise((resolve,reject)=>{let output='';server.stdout.on('data',chunk=>{output+=chunk;const match=output.match(/http:\/\/127\.0\.0\.1:\d+/);if(match)resolve(match[0]);});server.on('error',reject);server.on('exit',code=>reject(Error(`Server exited ${code}`)));});
  server.stderr.resume();let browser;
  try{
    browser=await chromium.launch({headless:true,executablePath:process.env.CHROMIUM_PATH||'/usr/bin/chromium',args:['--no-sandbox']});
    const page=await browser.newPage({viewport:{width:1280,height:800}});
    const errors=[],requests=[];page.on('pageerror',error=>errors.push(error.message));page.on('request',request=>requests.push(new URL(request.url()).pathname));
    await page.goto(base);
    await page.waitForFunction(()=>!!globalThis.application,{},{timeout:60000});
    const frame=page.frameLocator('iframe');
    assert.equal(await frame.locator('span').textContent(),'0');
    assert.equal(await page.locator('#editor,#userinput,#output').count(),0);
    assert.equal(await page.locator('iframe').getAttribute('sandbox'),'allow-scripts allow-downloads');
    assert.equal(await page.evaluate(()=>crossOriginIsolated),true);
    assert.equal(await page.evaluate(()=>document.querySelector('iframe').contentDocument===null),true);
    const bounds=await page.locator('iframe').boundingBox();assert.equal(bounds.width,1280);assert.equal(bounds.height,800);
    await frame.locator('button').first().evaluate(node=>{for(let i=0;i<10;i++)node.click();});
    await frame.locator('span').filter({hasText:/^10$/}).waitFor({timeout:30000});
    await frame.locator('button').last().evaluate(node=>{for(let i=0;i<3;i++)node.click();});
    await frame.locator('span').filter({hasText:/^7$/}).waitFor({timeout:30000});
    assert.ok(await frame.locator('script').count()>0);
    assert.equal(await frame.locator('body').evaluate(()=>!!window.$salix),true);
    assert.ok(!requests.some(p=>p.startsWith('/salix/')||p.startsWith('/root/')));
    // Fragment-only links stay in the application document, as in a JVM-served Salix page. Element handlers still run.
    await frame.locator('body').evaluate(()=>{
      document.body.insertAdjacentHTML('beforeend','<a id="inert" href="#">inert</a><a id="jump" href="#target">jump</a><div style="height:3000px"></div><p id="target">target</p>');
      document.getElementById('inert').addEventListener('click',()=>{document.body.dataset.inert='clicked';});
    });
    await frame.locator('#inert').click();
    await frame.locator('#jump').click();
    assert.equal(await frame.locator('body').evaluate(()=>document.body.dataset.inert),'clicked');
    assert.equal(await frame.locator('#target').evaluate(node=>node.getBoundingClientRect().top<innerHeight),true);
    assert.equal(await frame.locator('span').textContent(),'7');
    await frame.locator('button').first().click();
    await frame.locator('span').filter({hasText:/^8$/}).waitFor({timeout:30000});
    await frame.locator('button').last().click();
    await frame.locator('span').filter({hasText:/^7$/}).waitFor({timeout:30000});
    // An event with an error does not stop the application. The next event is not lost.
    await frame.locator('body').evaluate(()=>{
      $salix.queue.push({message:{type:'nothing',id:999999}});$salix.doSome();
    });
    await page.getByRole('alert').filter({hasText:'This action failed and was ignored'}).waitFor();
    assert.equal(await frame.locator('span').textContent(),'7');
    await frame.locator('body').evaluate(()=>{
      $salix.queue.push({message:{type:'nothing',id:999999}});$salix.doSome();
      document.querySelectorAll('button')[0].click();
    });
    await frame.locator('span').filter({hasText:/^8$/}).waitFor({timeout:30000});
    await page.waitForFunction(()=>!document.querySelector('[role=alert]'));
    await frame.locator('button').last().click();
    await frame.locator('span').filter({hasText:/^7$/}).waitFor({timeout:30000});
    assert.deepEqual(errors,[]);
    const artifacts=path.join(__dirname,'artifacts');fs.mkdirSync(artifacts,{recursive:true});
    await page.screenshot({path:path.join(artifacts,'standalone-counter.png'),fullPage:true});
    await page.evaluate(()=>application.runtime.disposePreview(application.preview.handle));
    await frame.locator('button').first().click();
    await page.getByRole('alert').waitFor();
    assert.match(await page.getByRole('alert').textContent(),/Application stopped/);
    assert.equal(await frame.locator('span').textContent(),'7');
    await page.evaluate(()=>application.close());assert.equal(await page.locator('iframe').count(),0);
    assert.equal(await page.getByRole('alert').count(),0);
    const report={checks:26,browser:await browser.version(),errors,requests,counter:'0 -> 10 -> 7',standalone:true};
    fs.writeFileSync(path.join(artifacts,'standalone-results.json'),JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify(report,null,2));
  }finally{if(browser)await browser.close();server.kill();await once(server,'exit');}
}
main().catch(error=>{console.error(error);process.exitCode=1;});
