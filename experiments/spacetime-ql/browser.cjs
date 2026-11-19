'use strict';
// Execute the original client and widget with recorded JVM boot/init replies.
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const http=require('node:http');
const root=path.resolve(__dirname,'../..');
const {chromium}=require('playwright');
async function main(){
 const server=http.createServer((req,res)=>{
  res.setHeader('Cross-Origin-Opener-Policy','same-origin');res.setHeader('Cross-Origin-Embedder-Policy','require-corp');res.setHeader('Access-Control-Allow-Origin','*');res.setHeader('Cross-Origin-Resource-Policy','cross-origin');
  if(req.url==='/'){res.setHeader('Content-Type','text/html');res.end('<!doctype html><main style="height:600px"></main>');return;}
  const name=new URL(req.url,'http://localhost').pathname;
  let file;
  if(name.startsWith('/browser/')||name.startsWith('/experiments/spacetime-ql/')) file=path.join(root,name);
  else if(name==='/spacetime/layout.js'||name==='/spacetime/spacetime.css')file=path.join(root,'libraries/spacetime/assets',name);
  else if(name==='/vendor/cytoscape.umd.js')file=path.join(root,'experiments/spacetime-frame/assets/cytoscape-3.23.0.umd.js');
  else{res.writeHead(404).end();return;}
  res.setHeader('Content-Type',name.endsWith('.js')?'text/javascript':name.endsWith('.css')?'text/css':'text/plain');
  fs.readFile(file,(error,bytes)=>{if(error)res.writeHead(404).end();else res.end(bytes);});
 });
 await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));let browser;
 try{
  browser=await chromium.launch({headless:true,executablePath:process.env.CHROMIUM_PATH||'/usr/bin/chromium',args:['--no-sandbox']});
  const page=await browser.newPage();await page.goto(`http://127.0.0.1:${server.address().port}`);
  const result=await page.evaluate(async()=>{
   const {mountContent}=await import('/browser/content-host.js');
   const html=await fetch('/experiments/spacetime-ql/boot-html.html').then(r=>r.text());
   const initial=await fetch('/experiments/spacetime-ql/init-json.json').then(r=>r.text());
   class RecordedReplies extends EventTarget{
    ready=Promise.resolve({interactiveContent:true});capabilities={interactiveContent:true};busy=false;disposed=[];messages=[];
    disposePreview(handle){this.disposed.push(handle);return Promise.resolve({disposed:true});}
    content({path,parameters}){let body=path==='/'?html:initial;if(path==='/QL/msg'){this.messages.push(JSON.parse(parameters.payload));body=JSON.stringify({commands:[],subs:[],patch:{pos:-1,edits:[]}});}return Promise.resolve({response:{status:'ok',mimeType:path==='/'?'text/html':'application/json',header:{},body},output:'',diagnostic:null});}
   }
   const runtime=window.recordedRuntime=new RecordedReplies();
   window.recordedController=await mountContent({runtime,preview:{handle:'recorded',applicationId:'QL',title:'SpaceTime'},target:document.querySelector('main'),assetRoots:{'https://cdn.jsdelivr.net/npm/cytoscape@3.23.0/dist/':'/vendor/'}});
   return{status:'mounted'};
  });
  assert.equal(result.status,'mounted');
  const child=page.frames().find(frame=>frame!==page.mainFrame());
  assert.equal(await child.locator('input[type=checkbox]').count(),3);
  const graph=await child.evaluate(()=>{const cy=document.getElementById('cyto_trace')._cyreg.cy;return{nodes:cy.nodes().map(n=>n.id()),classes:cy.getElementById('0').classes(),client:!!window.$salix};});
  assert.deepEqual(graph.nodes,['0']);assert.equal(graph.client,true);assert.ok(graph.classes.includes('current'));
  const toggle=child.locator('.st-toggle').first();await toggle.click();assert.equal(await toggle.getAttribute('aria-expanded'),'false');await toggle.click();
  assert.deepEqual(await page.evaluate(()=>recordedRuntime.messages),[]);
  await child.evaluate(()=>document.getElementById('cyto_trace')._cyreg.cy.getElementById('0').emit('click'));
  await page.waitForFunction(()=>recordedRuntime.messages.length===1);
  assert.deepEqual(await page.evaluate(()=>recordedRuntime.messages[0]),{id:12,maps:'',type:'string',value:'0'});
  assert.equal(await page.evaluate(()=>document.querySelector('iframe').contentDocument===null),true);
  await page.screenshot({path:path.join(__dirname,'recorded-frame.png'),fullPage:true});
  await page.evaluate(()=>recordedController.close());
  assert.deepEqual(await page.evaluate(()=>recordedRuntime.disposed),['recorded']);
  const report={...result,graph,browser:await browser.version(),scope:'Original Salix client, CSS, layout, and Cytoscape against JVM boot/init replies. The node click receives an explicit test-only no-change reply. No Wasm QL execution.',passed:true};
  fs.writeFileSync(path.join(__dirname,'browser-results.json'),JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify(report,null,2));
 }finally{if(browser)await browser.close();await new Promise(resolve=>server.close(resolve));}
}
main().catch(error=>{console.error(error);process.exitCode=1;});
