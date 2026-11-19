'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const http=require('node:http');
const {chromium}=require('playwright');
const root=path.resolve(__dirname,'../..');
async function main() {
 const requests=[];
 const started=Date.now();let stage='initialize';
 fs.rmSync(path.join(__dirname,'resource-browser-results.json'),{force:true});
 const server=http.createServer((req,res)=>{
  const pathname=new URL(req.url,'http://localhost').pathname;requests.push(pathname);
  res.setHeader('Cross-Origin-Opener-Policy','same-origin');res.setHeader('Cross-Origin-Embedder-Policy','require-corp');
  if(pathname==='/app/'){res.setHeader('Content-Type','text/html');res.end('<!doctype html><title>SpaceTime resource check</title>');return;}
  let file;
  if(pathname==='/runtime.wasm') {file=path.join(root,'web/rascal_wasm_interpreter.wasm');res.setHeader('Content-Type','application/wasm');}
  else if(pathname.startsWith('/browser/') && pathname.endsWith('.js')) {file=path.join(root,pathname);res.setHeader('Content-Type','text/javascript');}
  else if(pathname.startsWith('/modules/') && pathname.endsWith('.rsc')) file=path.join(root,'examples/spacetime-ql/generated',pathname);
  else if(pathname==='/project/src/main/rascal/spacetime/demo/ql/tax.myql') file=path.join(root,'examples/spacetime-ql/generated/project/src/main/rascal/spacetime/demo/ql/tax.myql');
  else {res.writeHead(404).end();return;}
  fs.readFile(file,(error,bytes)=>{if(error)res.writeHead(404).end();else res.end(bytes);});
 });
 await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
 let browser;
 const watchdog=setTimeout(()=>{void browser?.close();},180000);
 try {
  browser=await chromium.launch({headless:true,executablePath:process.env.CHROMIUM_PATH||'/usr/bin/chromium',args:['--no-sandbox']});
  const page=await browser.newPage();const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}/app/`);
  await page.evaluate(async()=>{
   const {RascalRuntime}=await import('/browser/runtime-client.js');
   window.runtime=new RascalRuntime({wasmURL:'/runtime.wasm',entryModule:'browser::SpacetimeQL',moduleRoots:['../modules/'],projectRoots:{spacetime:'../project/'}});await runtime.ready;
  });
  assert.deepEqual(requests.filter(p=>p.startsWith('/project/')),[]);
  stage='factory';
  const factory=await page.evaluate(()=>runtime.evaluate({source:'test:///workspace-probe',code:'main();',captureContent:true}));
  assert.equal(factory.diagnostic,null,JSON.stringify(factory));assert.equal(factory.preview.applicationId,'QL');
  assert.deepEqual(requests.filter(p=>p.startsWith('/project/')),['/project/src/main/rascal/spacetime/demo/ql/tax.myql']);
  stage='boot';
  const boot=await page.evaluate(handle=>runtime.content({op:'request',handle,path:'/'}),factory.preview.handle);
  assert.equal(boot.diagnostic,null,JSON.stringify(boot));assert.equal(boot.response.status,'ok');assert.equal(boot.response.mimeType,'text/html');
  stage='initialization';
  const initial=await page.evaluate(handle=>runtime.content({op:'request',handle,path:'/QL/init'}),factory.preview.handle);
  assert.equal(initial.diagnostic,null,JSON.stringify(initial));assert.equal(initial.response.status,'ok');assert.equal(initial.response.mimeType,'application/json');
  assert.deepEqual(errors,[]);
  await page.evaluate(()=>runtime.dispose());
  const report={scope:'Actual Wasm SpaceTime construction with on-demand module files and HTTP tax.myql; boot and initialization succeed. No application frame is mounted.',browser:await browser.version(),factory,requests:[{path:'/',result:boot},{path:'/QL/init',result:initial}],moduleRequests:requests.filter(p=>p.startsWith('/modules/')),projectRequests:requests.filter(p=>p.startsWith('/project/')),pageErrors:errors,elapsedMs:Date.now()-started,passed:true};
  fs.writeFileSync(path.join(__dirname,'resource-browser-results.json'),JSON.stringify(report,null,2)+'\n');
  require('node:child_process').execFileSync('python3',[path.join(__dirname,'compare-content.py'),path.join(__dirname,'resource-browser-results.json')],{stdio:'inherit'});
  console.log('PASS: SpaceTime reads tax.myql over HTTP; boot and initialization match the selected JVM replies.');
 } catch(error) {
  fs.writeFileSync(path.join(__dirname,'resource-browser-results.json'),JSON.stringify({passed:false,stage,elapsedMs:Date.now()-started,requests,error:error.stack},null,2)+'\n');throw error;
 } finally {
  clearTimeout(watchdog);
  if(browser)await browser.close();server.closeAllConnections();await new Promise(resolve=>server.close(resolve));
 }
}
main().catch(error=>{console.error(error);process.exitCode=1;});
