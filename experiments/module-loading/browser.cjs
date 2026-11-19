'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const http=require('node:http');
const root=path.resolve(__dirname,'../..');
const {chromium}=require('playwright');
const files=new Map(Object.entries({
 'Main':'module Main import Left; import Right; import Side; public int initialized=next(); int count()=Side::count;',
 'Left':'module Left import Side; public int left=next();',
 'Right':'module Right import Side; public int right=next();',
 'Side':'module Side public int count=0; int next(){count+=1;return count;}',
 'Numbers':'module Numbers import ParseTree; lexical Digits=[0-9]+; start syntax Number=Digits; Number readNumber(str input)=parse(#Number,input);',
 'Broken':'module Broken import Missing; import IO; public int x=init(); int init(){println("initialize once");return 1;}',
 'Bad':'module Wrong',
 'Unused':'module Unused public int unused=1;',
}));
const requests=[];let seenSlow;const slowSeen=new Promise(r=>{seenSlow=r;});
async function main(){
 const server=http.createServer((req,res)=>{
  requests.push(req.url);
  res.setHeader('Cross-Origin-Opener-Policy','same-origin');res.setHeader('Cross-Origin-Embedder-Policy','require-corp');
  if(req.url==='/'){res.setHeader('Content-Type','text/html');res.end('<!doctype html><title>Module loading</title>');return;}
  if(req.url==='/interpreter.wasm'){res.setHeader('Content-Type','application/wasm');res.end(fs.readFileSync(path.join(root,'examples/plain-ql/dist/rascal_wasm_interpreter.wasm')));return;}
  if(req.url.startsWith('/browser/') && /^\/browser\/[a-z-]+\.js$/.test(req.url)){
   res.setHeader('Content-Type','text/javascript');res.end(fs.readFileSync(path.join(root,req.url)));return;
  }
  if(req.url==='/fixtures/src/Slow.rsc'){seenSlow();return;}
  if(req.url==='/fixtures/src/ServerError.rsc'){res.writeHead(500).end();return;}
  const match=/^\/fixtures\/src\/([A-Za-z]+)\.rsc$/.exec(req.url);
  if(match && files.has(match[1])){res.setHeader('Content-Type','text/plain');res.end(files.get(match[1]));return;}
  res.writeHead(404).end();
 });
 await new Promise(r=>server.listen(0,'127.0.0.1',r));let browser;
 try{
  browser=await chromium.launch({headless:true,executablePath:process.env.CHROMIUM_PATH||'/usr/bin/chromium',args:['--no-sandbox']});
  const page=await browser.newPage();const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}`);
  await page.evaluate(async()=>{
   const {RascalRuntime}=await import('/browser/runtime-client.js');
   globalThis.runtime=new RascalRuntime({wasmURL:'/interpreter.wasm',workerURL:'/browser/runtime-worker.js',entryModule:'Main',moduleRoots:['/fixtures/src/','/fixtures/lib/']});
   await runtime.ready;
  });
  const evaluate=code=>page.evaluate(code=>runtime.evaluate({source:'test:///load',code}),code);
  const ok=async(code,value)=>{const result=await evaluate(code);assert.equal(result.diagnostic,null,JSON.stringify(result));if(value!==undefined)assert.equal(result.value,value,code);return result;};
  await ok('count();','3');await ok('count();','3');
  for(const name of ['Main','Left','Right','Side'])assert.equal(requests.filter(p=>p===`/fixtures/src/${name}.rsc`).length,1,name);
  assert.ok(!requests.some(p=>p.includes('Unused')));
  await ok('int retained=7;','7');
  let failed=await evaluate('import Broken;');assert.equal(failed.diagnostic.kind,'ModuleImport');assert.equal(failed.output,'');
  assert.equal(failed.diagnostic.location.source,'http://127.0.0.1:'+server.address().port+'/fixtures/src/Broken.rsc');
  await ok('retained;','7');await ok('count();','3');
  files.set('Missing','module Missing');
  const imported=await ok('import Broken;');assert.equal(imported.output,'initialize once\n');
  assert.equal((await ok('import Broken;')).output,'');
  assert.equal(requests.filter(p=>p==='/fixtures/src/Broken.rsc').length,1);
  failed=await evaluate('import Bad;');assert.equal(failed.diagnostic.kind,'ModuleNameMismatch');
  files.set('Bad','module Bad int answer()=42;');
  await ok('import Bad;');await ok('Bad::answer();','42');
  assert.equal(requests.filter(p=>p==='/fixtures/src/Bad.rsc').length,2);
  failed=await evaluate('import ServerError;');assert.equal(failed.diagnostic.kind,'ModuleFetch');
  assert.ok(!requests.includes('/fixtures/lib/ServerError.rsc'));
  await ok('import Numbers;');await ok('import ParseTree;');
  await ok('"<parse(#Number,\"123\")>"=="123";','true');
  await ok('"<readNumber(\"456\")>"=="456";','true');
  assert.equal(requests.filter(p=>p==='/fixtures/src/Numbers.rsc').length,1);
  const pending=evaluate('import Slow;');await slowSeen;const started=Date.now();
  await page.evaluate(()=>runtime.interrupt());failed=await pending;
  assert.equal(failed.diagnostic.kind,'Interrupted');assert.ok(Date.now()-started<3000);
  await ok('retained;','7');
  assert.deepEqual(errors,[]);await page.evaluate(()=>runtime.dispose());
  const result={status:'passed',diamond:'fetched once',initializers:'execute once after complete preparation',unused:'not fetched',lateGrammar:'same Wasm instance',missing:'old context preserved',nameMismatch:'rejected and retryable',httpFailure:'reported without trying another root',interrupt:'aborted fetch and preserved context',browser:await browser.version(),requests};
  fs.writeFileSync(path.join(__dirname,'browser-results.json'),JSON.stringify(result,null,2)+'\n');console.log(JSON.stringify(result,null,2));
 }finally{if(browser)await browser.close();server.closeAllConnections();await new Promise(r=>server.close(r));}
}
main().catch(error=>{console.error(error);process.exitCode=1;});
