'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const http=require('node:http');
const path=require('node:path');
const {chromium,firefox}=require('playwright');
const root=path.resolve(__dirname,'../..');
(async()=>{
 const server=http.createServer((req,res)=>{
  res.setHeader('Cross-Origin-Opener-Policy','same-origin');
  res.setHeader('Cross-Origin-Embedder-Policy','require-corp');
  if(req.url==='/'){res.setHeader('Content-Type','text/html');res.end('<!doctype html><title>Benchmark clocks</title>');return;}
  const file=req.url==='/runtime.wasm'?path.join(root,'target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm'):/^\/browser\/[a-z-]+\.js$/.test(req.url)?path.join(root,req.url):null;
  if(!file || !fs.existsSync(file)){res.writeHead(404).end();return;}
  res.setHeader('Content-Type',req.url.endsWith('.wasm')?'application/wasm':'text/javascript');
  fs.createReadStream(file).pipe(res);
 });
 await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
 const records=[];
 try{
  for(const [name,engine] of [['chromium',chromium],['firefox',firefox]]){
   const browser=await engine.launch({headless:true});
   try{
    const page=await browser.newPage();
    const errors=[];page.on('pageerror',error=>errors.push(error.message));
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    const result=await page.evaluate(async()=>{
     const {RascalRuntime}=await import('/browser/runtime-client.js');
     const runtime=new RascalRuntime({wasmURL:'/runtime.wasm'});
     let checks=0;
     try{
      await runtime.ready;
      async function run(code,value){
       const result=await runtime.evaluate({source:'test:///browser-clock',code});
       if(result.diagnostic || value!==undefined && result.value!==value)throw Error(`${code}: ${JSON.stringify(result)}`);
       checks++;
      }
      await run('import util::Benchmark;');
      const wall=await runtime.evaluate({source:'test:///browser-wall',code:'realTime();'});
      if(wall.diagnostic || Math.abs(Number(wall.value)-Date.now())>10000)throw Error(JSON.stringify(wall));checks++;
      await run('getMilliTime() > 1700000000000;','true');
      await run('int before=getNanoTime();');
      await new Promise(resolve=>setTimeout(resolve,30));
      await run('getNanoTime()-before >= 10000000;','true');
      await run('int calls=0;');
      await run('void action(){calls+=1;}');
      await run('realTimeOf(action)>=0 && calls==1;','true');
      await run('benchmark(("one":action))["one"]>=0 && calls==2;','true');
      const unsupported=await runtime.evaluate({source:'test:///browser-cpu',code:'cpuTime();'});
      if(unsupported.diagnostic?.kind!=='UnsupportedOperation')throw Error(JSON.stringify(unsupported));checks++;
      await run('calls;','2');
      return {checks,worker:'browser/runtime-worker.js'};
     }finally{runtime.dispose();}
    });
    assert.deepEqual(errors,[]);
    records.push({browser:name,...result});
   }finally{await browser.close();}
  }
 }finally{await new Promise(resolve=>server.close(resolve));}
 fs.writeFileSync(path.join(__dirname,'browser-results.json'),JSON.stringify(records,null,2)+'\n');
 console.log(records);
})().catch(error=>{console.error(error);process.exitCode=1;});
