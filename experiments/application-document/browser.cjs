'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),http=require('node:http');
const {chromium}=require('playwright');
const root=path.resolve(__dirname,'../..');
async function main(){
 const requests=[],checks=[],errors=[];
 const routes={
  '/assets/style.css':['text/css','#styled{color:rgb(17,34,51)}'],
  '/assets/order.js':['text/javascript','window.order.push("external");'],
  '/assets/module.js':['text/javascript','import {answer} from "./dep.js";window.moduleValue=answer;const r=await fetch("/demo/echo?text=hello+world");document.getElementById("echo").textContent=await r.text();'],
  '/assets/dep.js':['text/javascript','export const answer=42;'],
 };
 const server=http.createServer((req,res)=>{
  const url=new URL(req.url,'http://localhost');requests.push(url.pathname);
  res.setHeader('Cross-Origin-Opener-Policy','same-origin');res.setHeader('Cross-Origin-Embedder-Policy','require-corp');
  if(!url.pathname.startsWith('/assets/'))res.setHeader('Cross-Origin-Resource-Policy','cross-origin');
  res.setHeader('Access-Control-Allow-Origin','*');
  if(url.pathname==='/'){res.setHeader('Content-Type','text/html');res.end('<!doctype html><main style="height:700px"></main>');return;}
  if(routes[url.pathname]){res.setHeader('Content-Type',routes[url.pathname][0]);res.end(routes[url.pathname][1]);return;}
  if(url.pathname.startsWith('/browser/')){
   const file=path.join(root,url.pathname);res.setHeader('Content-Type',url.pathname.endsWith('.json')?'application/json':'text/javascript');
   fs.readFile(file,(error,bytes)=>{if(error)res.writeHead(404).end();else res.end(bytes);});return;
  }
  res.writeHead(404).end();
 });
 await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));let browser;
 try{
  browser=await chromium.launch({headless:true,executablePath:process.env.CHROMIUM_PATH||'/usr/bin/chromium',args:['--no-sandbox']});
  const page=await browser.newPage();page.on('pageerror',error=>errors.push(error.message));
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.evaluate(async()=>{
   const {mountContent}=await import('/browser/content-host.js');window.mountContent=mountContent;
   class Backend extends EventTarget {
    ready=Promise.resolve({interactiveContent:true});busy=false;disposed=[];calls=[];active=0;maxActive=0;
    disposePreview(handle){this.disposed.push(handle);return Promise.resolve({disposed:true});}
    async content(request){
     if(request.path!=='/' && this.failCallback)return{diagnostic:{kind:'UnexpectedType',message:'Test callback failed.'}};
     if(request.path.endsWith('/pause-once') && !this.pausedOnce){this.pausedOnce=true;return{diagnostic:{kind:'PreviewPaused',message:'Paused before execution.'}};}
     this.calls.push(request);this.active++;this.maxActive=Math.max(this.maxActive,this.active);
     try{
      if(request.path==='/')return{diagnostic:null,response:{status:'ok',mimeType:'text/html',header:{},body:`<!doctype html><html><head><link rel="stylesheet" href="/app/style.css"><script>window.order=['head'];try{parent.document.body}catch(e){window.parentDenied=e.name==='SecurityError';}<\/script><script src="/app/order.js"><\/script><script type="module" src="/app/module.js"><\/script></head><body><output id="echo"></output><div id="styled" style="padding:13px">Styled</div><button id="inline" onclick="this.dataset.clicked='yes'">Inline</button><script>order.push('body');<\/script></body></html>`}};
      await new Promise(resolve=>setTimeout(resolve,20));
      return{diagnostic:null,response:{status:request.path.endsWith('/missing')?'notFound':'ok',mimeType:'text/plain',header:{'X-Test':'bridge'},body:request.parameters.text||request.path}};
     }finally{this.active--;}
    }
   }
   window.backend=new Backend();window.controller=await mountContent({runtime:backend,preview:{handle:'test',applicationId:'demo'},target:document.querySelector('main'),assetRoots:{'/app/':'/assets/'}});
  });
  const child=page.frames().find(frame=>frame!==page.mainFrame());
  const check=async(name,fn)=>{await fn();checks.push({name,passed:true});};
  await check('inline-classic-module-and-relative-import-order',async()=>{assert.deepEqual(await child.evaluate(()=>({order,moduleValue,parentDenied})),{order:['head','external','body'],moduleValue:42,parentDenied:true});});
  await check('css-and-inline-style',async()=>{assert.deepEqual(await child.locator('#styled').evaluate(node=>({color:getComputedStyle(node).color,padding:getComputedStyle(node).padding})),{color:'rgb(17, 34, 51)',padding:'13px'});});
  await check('inline-event-handler',async()=>{await child.locator('#inline').click();assert.equal(await child.locator('#inline').getAttribute('data-clicked'),'yes');});
  await check('fetch-query-response-and-no-http-callback',async()=>{assert.equal(await child.locator('#echo').textContent(),'hello world');assert.ok(!requests.some(p=>p.startsWith('/demo/')));assert.equal(await page.evaluate(()=>crossOriginIsolated),true);assert.equal(await page.evaluate(()=>document.querySelector('iframe').contentDocument===null),true);});
  await check('callback-http-status-and-headers',async()=>{assert.deepEqual(await child.evaluate(async()=>{const r=await fetch('/demo/missing');return{status:r.status,ok:r.ok,mime:r.headers.get('content-type'),test:r.headers.get('x-test'),body:await r.text()};}),{status:404,ok:false,mime:'text/plain',test:'bridge',body:'/demo/missing'});});
  await check('serial-concurrent-callbacks',async()=>{assert.deepEqual(await child.evaluate(async()=>Promise.all([1,2,3].map(async n=>(await fetch('/demo/echo?text='+n)).text()))),['1','2','3']);assert.equal(await page.evaluate(()=>backend.maxActive),1);});
  await check('duplicate-parameters-and-method-errors',async()=>{assert.equal(await child.evaluate(async()=>{try{await fetch('/demo/echo?x=1&x=2');return false;}catch(e){return e.message.includes('Duplicate');}}),true);assert.equal(await child.evaluate(async()=>(await fetch('/demo/echo',{method:'POST',body:'x'})).status),405);});
  await check('freeze-and-resume',async()=>{await page.evaluate(()=>controller.freeze('Paused'));await child.locator('#inline').evaluate(n=>{n.dataset.clicked='no';n.click();});assert.equal(await child.locator('#inline').getAttribute('data-clicked'),'no');await page.evaluate(()=>controller.resume());await child.locator('#inline').click();assert.equal(await child.locator('#inline').getAttribute('data-clicked'),'yes');});
  await check('paused-callback-resumes-without-a-synthetic-response',async()=>{
   await child.evaluate(()=>{window.pausedResult=null;fetch('/demo/pause-once').then(r=>r.text()).then(text=>pausedResult=text);});
   await page.waitForFunction(()=>document.querySelector('iframe').title==='Paused before execution.');
   assert.equal(await child.evaluate(()=>pausedResult),null);await page.evaluate(()=>controller.resume());
   await child.waitForFunction(()=>pausedResult==='/demo/pause-once');
  });
  await check('close-revokes-attachment',async()=>{await page.evaluate(()=>controller.close());assert.equal(await page.locator('iframe').count(),0);assert.deepEqual(await page.evaluate(()=>backend.disposed),['test']);});
  await check('native-diagnostic-freezes-and-revokes-without-http-reply',async()=>{
   await page.evaluate(async()=>{backend.disposed=[];window.hostError=null;controller=await mountContent({runtime:backend,preview:{handle:'failure',applicationId:'demo'},target:document.querySelector('main'),assetRoots:{'/app/':'/assets/'},onError:error=>hostError={kind:error.kind,message:error.message}});backend.failCallback=true;});
   const failed=page.frames().find(frame=>frame!==page.mainFrame());
   await failed.evaluate(()=>{window.settled=false;fetch('/demo/failure').then(()=>settled=true,()=>settled=true);});
   await page.waitForFunction(()=>controller.closed);
   assert.equal(await failed.evaluate(()=>settled),false);
   assert.deepEqual(await page.evaluate(()=>hostError),{kind:'UnexpectedType',message:'Test callback failed.'});
   assert.deepEqual(await page.evaluate(()=>backend.disposed),['failure']);
   assert.equal(await page.locator('iframe').count(),1);await page.evaluate(()=>controller.close());
   assert.deepEqual(await page.evaluate(()=>backend.disposed),['failure']);
  });
  await check('missing-script-rejects-mount-and-disposes',async()=>{
   const result=await page.evaluate(async()=>{
    const disposed=[];const runtime={ready:Promise.resolve({interactiveContent:true}),busy:false,disposePreview:handle=>{disposed.push(handle);return Promise.resolve();},content:async()=>({response:{status:'ok',mimeType:'text/html',body:'<script src="/missing.js"><\/script>'}})};
    try{await mountContent({runtime,preview:{handle:'missing',applicationId:'demo'},target:document.querySelector('main')});return{error:null};}catch(error){return{error:error.message,disposed};}
   });
   assert.match(result.error,/Cannot load application asset/);assert.deepEqual(result.disposed,['missing']);assert.equal(await page.locator('iframe').count(),0);
  });
  assert.deepEqual(errors,[]);
  fs.writeFileSync(path.join(__dirname,'results.json'),JSON.stringify({checks,requests,errors,browser:await browser.version(),scope:'Real document loader and fetch bridge with an explicit test backend. No Wasm application.',passed:true},null,2)+'\n');
  console.log(`${checks.length} application document checks passed.`);
 }finally{if(browser)await browser.close();await new Promise(resolve=>server.close(resolve));}
}
main().catch(error=>{console.error(error);process.exitCode=1;});
