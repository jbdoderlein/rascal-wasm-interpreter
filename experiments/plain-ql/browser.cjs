'use strict';
// Check the frame with recorded JVM replies. This does not execute QL in Wasm.
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const http=require('node:http');
const root=path.resolve(__dirname,'../..');
const {chromium}=require('playwright');
async function main(){
 const server=http.createServer((req,res)=>{
  res.setHeader('Cross-Origin-Opener-Policy','same-origin');res.setHeader('Cross-Origin-Embedder-Policy','require-corp');res.setHeader('Cross-Origin-Resource-Policy','cross-origin');res.setHeader('Access-Control-Allow-Origin','*');
  if(req.url==='/'){res.setHeader('Content-Type','text/html');res.end('<!doctype html><main style="height:600px"></main>');return;}
  const name=new URL(req.url,'http://localhost').pathname;
  if(!name.startsWith('/browser/')&&!name.startsWith('/experiments/plain-ql/')){res.writeHead(404).end();return;}
  const file=path.join(root,name);res.setHeader('Content-Type',name.endsWith('.js')?'text/javascript':'text/plain');
  fs.readFile(file,(error,bytes)=>{if(error)res.writeHead(404).end();else res.end(bytes);});
 });
 await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));let browser;
 try{
  browser=await chromium.launch({headless:true,executablePath:process.env.CHROMIUM_PATH||'/usr/bin/chromium',args:['--no-sandbox']});
  const page=await browser.newPage();await page.goto(`http://127.0.0.1:${server.address().port}`);
  const result=await page.evaluate(async()=>{
   const {mountContent}=await import('/browser/content-host.js');
   const html=await fetch('/experiments/plain-ql/boot-html.html').then(r=>r.text());
   const initial=await fetch('/experiments/plain-ql/init-json.json').then(r=>r.text());
   const replies=await Promise.all(['show','price','debt'].map(name=>fetch(`/experiments/plain-ql/${name}-json.json`).then(r=>r.text())));
   class RecordedReplies extends EventTarget{
    ready=Promise.resolve({interactiveContent:true});capabilities={interactiveContent:true};busy=false;disposed=[];messages=[];
    disposePreview(handle){this.disposed.push(handle);return Promise.resolve({disposed:true});}
    content({path,parameters}){const body=path==='/'?html:path==='/QL/init'?initial:replies[this.messages.push(JSON.parse(parameters.payload))-1]; if(body===undefined)throw Error('No recorded reply.');return Promise.resolve({response:{status:'ok',mimeType:path==='/'?'text/html':'application/json',header:{},body},output:'',diagnostic:null});}
   }
   const runtime=globalThis.recordedRuntime=new RecordedReplies();
   globalThis.recordedController=await mountContent({runtime,preview:{handle:'recorded',applicationId:'QL',title:'QL'},target:document.querySelector('main')});
   return {status:'mounted'};
  });
  assert.equal(result.status,'mounted');
  const frame=page.frameLocator('iframe');
  assert.equal(await frame.locator('input[type=checkbox]').count(),3);
  assert.equal(await frame.locator('input[type=number]').count(),0);
  assert.equal(await frame.locator('input[type=checkbox]').first().isChecked(),false);
  await frame.locator('input[type=checkbox]').nth(2).check();
  await frame.locator('input[type=number]').nth(2).waitFor();
  assert.equal(await frame.locator('input[type=checkbox]').nth(2).isChecked(),true);
  await frame.locator('input[type=number]').nth(1).fill('120');
  await page.waitForFunction(()=>recordedRuntime.messages.length===2);
  await frame.locator('input[type=number]').nth(0).fill('20');
  await page.waitForFunction(()=>recordedRuntime.messages.length===3);
  await frame.locator('input[type=number]').nth(2).evaluate(async dom=>{
    const deadline=Date.now()+10000;
    while(dom.value!=='100') {if(Date.now()>deadline)throw Error('Computed answer did not update.');await new Promise(r=>setTimeout(r,20));}
  });
  const state=await page.evaluate(async()=>{await recordedController.close();return {messages:recordedRuntime.messages,disposed:recordedRuntime.disposed};});
  assert.deepEqual(state.messages,[{id:6,type:'nothing',maps:''},{id:11,type:'string',value:'120',maps:''},{id:9,type:'string',value:'20',maps:''}]);
  assert.deepEqual(state.disposed,['recorded']);
  const report={...result,...state,computed:'100',browser:await browser.version(),scope:'Frame rendering and events against recorded JVM replies. This is not a running Wasm QL app.'};
  fs.writeFileSync(path.join(__dirname,'browser-results.json'),JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify(report,null,2));
 }finally{if(browser)await browser.close();await new Promise(resolve=>server.close(resolve));}
}
main().catch(error=>{console.error(error);process.exitCode=1;});
