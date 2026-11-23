'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const {chromium, firefox} = require('playwright');
const suite = require('../../tests/wasm/official-module-trees.cjs');
const wasm = path.resolve(process.argv[2] ?? 'target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm');
(async () => {
  const server = http.createServer((request,response) => {
    response.setHeader('Cross-Origin-Opener-Policy','same-origin');
    response.setHeader('Cross-Origin-Embedder-Policy','require-corp');
    if (request.url === '/runtime.wasm') {
      response.setHeader('Content-Type','application/wasm');
      fs.createReadStream(wasm).pipe(response);
    } else {
      response.setHeader('Content-Type','text/html');
      response.end('<!doctype html><title>Official Module tree check</title>');
    }
  });
  await new Promise(resolve => server.listen(0,'127.0.0.1',resolve));
  const records = [];
  try {
    for (const [name, engine] of [['chromium',chromium],['firefox',firefox]]) {
      const browser = await engine.launch({headless:true});
      try {
        const page = await browser.newPage();
        await page.goto(`http://127.0.0.1:${server.address().port}/`);
        const record = await page.evaluate(async ({data,runSource}) => {
          const start = performance.now();
          let interrupt = () => false;
          const {instance} = await WebAssembly.instantiate(await (await fetch('/runtime.wasm')).arrayBuffer(),{host:{interrupt_requested:()=>Number(interrupt()),read_resource:()=>3,wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes:()=>crypto.getRandomValues(new BigUint64Array(1))[0]}});
          const runtime=instance.exports, encoder=new TextEncoder(), decoder=new TextDecoder();
          function request(payload) {
            const input=encoder.encode(JSON.stringify(payload));
            const pointer=runtime.repl_input_resize(input.length);
            new Uint8Array(runtime.memory.buffer,pointer,input.length).set(input);
            const length=runtime.repl_evaluate();
            return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),length)));
          }
          const run=eval(`(${runSource})`);
          const observations=run(request,()=>runtime.repl_reset(),fn=>{interrupt=fn;},data);
          return {observations,elapsedMs:performance.now()-start,memoryBytes:runtime.memory.buffer.byteLength,isolated:crossOriginIsolated};
        },{data:suite.fixture(),runSource:suite.run.toString()});
        assert.ok(record.observations.every(x=>x.passed));
        records.push({browser:name,version:browser.version(),...record});
        console.log(`${name}: ${record.observations.length} checks passed`);
      } finally {await browser.close();}
    }
  } finally {await new Promise(resolve=>server.close(resolve));}
  fs.writeFileSync(path.join(__dirname,'module-browser-results.json'),JSON.stringify(records,null,2)+'\n');
})().catch(error=>{console.error(error);process.exitCode=1;});
