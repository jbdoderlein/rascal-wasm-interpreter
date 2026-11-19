'use strict';
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {spawn}=require('node:child_process'),{once}=require('node:events');
const {chromium}=require('playwright');
const root=path.resolve(__dirname,'../..');
const output=path.resolve(process.env.PERF_OUTPUT||__dirname);fs.mkdirSync(output,{recursive:true});
const sampling=process.env.PROFILE!=='0', suffix=sampling?'':'-timing';
async function main(){
 const server=spawn('python3',[path.join(root,'scripts/serve-standalone.py'),'--example','spacetime-ql','--port','0']);
 const base=await new Promise((resolve,reject)=>{let s='';server.stdout.on('data',chunk=>{s+=chunk;const m=s.match(/http:\/\/127\.0\.0\.1:\d+/);if(m)resolve(m[0]);});server.on('error',reject);});server.stderr.resume();
 let browser;const rows=[],network=[],errors=[],profiles=[];const started=performance.now();
 try{
  browser=await chromium.launch({headless:true,executablePath:'/usr/bin/chromium',args:['--no-sandbox']});
  const context=await browser.newContext();
  const page=await context.newPage();
  const cdp=await context.newCDPSession(page);
  let serial=1;const pending=new Map();
  function send(sessionId,method,params={}){return new Promise((resolve,reject)=>{const id=serial++;pending.set(id,{resolve,reject});cdp.send('Target.sendMessageToTarget',{sessionId,message:JSON.stringify({id,method,params})}).catch(reject);});}
  cdp.on('Target.receivedMessageFromTarget',event=>{const data=JSON.parse(event.message);if(data.id&&pending.has(data.id)){const p=pending.get(data.id);pending.delete(data.id);data.error?p.reject(Error(JSON.stringify(data.error))):p.resolve(data.result);}});
  cdp.on('Target.attachedToTarget',event=>{
   if(event.targetInfo.type!=='worker')return;
   const task=(async()=>{await send(event.sessionId,'Profiler.enable');await send(event.sessionId,'Profiler.setSamplingInterval',{interval:1000});await send(event.sessionId,'Profiler.start');await send(event.sessionId,'Runtime.runIfWaitingForDebugger');return event;})();
   profiles.push(task);task.catch(e=>errors.push('Profiler: '+e.message));
  });
  if(sampling)await cdp.send('Target.setAutoAttach',{autoAttach:true,waitForDebuggerOnStart:true,flatten:false});
  context.on('requestfinished',request=>{const timing=request.timing();network.push({url:request.url().replace(base,''),...timing});});
  page.on('console',message=>{const text=message.text();if(text.startsWith('__PERF__')){const row={...JSON.parse(text.slice(8)),observedMs:performance.now()-started};rows.push(row);console.log(JSON.stringify(row));}});
  page.on('pageerror',e=>errors.push(e.message));
  await context.route('**/runtime/runtime-worker.js',async route=>{
   const response=await route.fetch();let code=await response.text();
   code=code.replace('function exchange(name, request) {','function rawExchange(name, request) {');code=code.replace('interrupt_requested: () => Atomics.load(flag, 0)', 'interrupt_requested: () => {interruptCalls++;return Atomics.load(flag,0);}');
   code+=`\nlet interruptCalls=0;function exchange(name, request) {const start=performance.now(),before=interruptCalls;try {const result=rawExchange(name,request);console.log('__PERF__'+JSON.stringify({phase:name,ms:performance.now()-start,checkpoints:interruptCalls-before,heapBytes:runtime.memory.buffer.byteLength,moduleCount:request.workspace?.modules?.length,missing:result.missingModules?.map(m=>m.name),path:request.path,parameters:request.parameters,code:request.code,diagnostic:result.diagnostic?.kind}));return result;} catch(error){console.log('__PERF__'+JSON.stringify({phase:name,ms:performance.now()-start,error:String(error)}));throw error;}}\n`;
   code=code.replace('const response = await fetch(wasmURL);','const wasmStart=performance.now(); const response = await fetch(wasmURL);');
   code=code.replace('runtime = instance.exports;',"console.log('__PERF__'+JSON.stringify({phase:'wasm-load-and-instantiate',ms:performance.now()-wasmStart}));runtime = instance.exports;");
   await route.fulfill({response,body:code});
  });
  const bootStart=performance.now();await page.goto(base);
  await page.waitForFunction(()=>{const err=document.querySelector('body>pre');if(err?.textContent.startsWith('Cannot start'))throw Error(err.textContent);return !!window.application;},{},{timeout:240000});
  const readyMs=performance.now()-bootStart;
  const workerProfiles=[];
  for(const task of profiles){const event=await task;const {profile}=await send(event.sessionId,'Profiler.stop');workerProfiles.push({url:event.targetInfo.url,phase:'startup',profile});await send(event.sessionId,'Profiler.start');}
  const child=page.frames().find(f=>f!==page.mainFrame());
  const eventTimes=[];
  for(const [index,checked] of [[0,true],[0,false],[2,true],[2,false]]){
   const old=rows.filter(r=>r.phase==='content_request'&&r.path?.endsWith('/msg')).length;
   const start=performance.now();await child.locator('input[type=checkbox]').nth(index).setChecked(checked,{timeout:30000});
   await page.waitForFunction(()=>!application.runtime.busy,{},{timeout:90000});
   // Wait for the bridge request and its reply, then let the original client render.
   while(rows.filter(r=>r.phase==='content_request'&&r.path?.endsWith('/msg')).length===old)await new Promise(r=>setTimeout(r,50));
   await child.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
   eventTimes.push({index,checked,ms:performance.now()-start});
  }
  for(const task of profiles){const event=await task;const {profile}=await send(event.sessionId,'Profiler.stop');workerProfiles.push({url:event.targetInfo.url,phase:'events',profile});}
  fs.writeFileSync(path.join(output,'profiles'+suffix+'.json'),JSON.stringify(workerProfiles));
  const report={readyMs,eventTimes,rows,network,errors,browser:await browser.version(),wasmBytes:fs.statSync(path.join(root,'examples/spacetime-ql/dist/rascal_wasm_interpreter.wasm')).size,scope:'Cold browser context. Production Wasm. Worker exchange timers. Instrumentation changes JavaScript only.',sampling};
  fs.writeFileSync(path.join(output,'browser-results'+suffix+'.json'),JSON.stringify(report,null,2)+'\n');
  console.log(JSON.stringify({readyMs,eventTimes,rows,errors,profiles:workerProfiles.map(x=>({url:x.url,phase:x.phase,samples:x.profile.samples?.length}))},null,2));
  assert.deepEqual(errors,[]);assert.ok(rows.every(row=>!row.diagnostic&&!row.error),JSON.stringify(rows));await page.evaluate(()=>application.close());
 }finally{if(browser)await browser.close();server.kill();await once(server,'exit');}
}
main().catch(e=>{console.error(e);process.exitCode=1;});
