'use strict';
const fs=require('node:fs');
const path=require('node:path');
const bytes=fs.readFileSync(process.argv[2]??'target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm');
let interrupt=()=>false;
const runtime=new WebAssembly.Instance(new WebAssembly.Module(bytes),{host:{interrupt_requested:()=>Number(interrupt()),read_resource:()=>3,wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes:()=>crypto.getRandomValues(new BigUint64Array(1))[0]}}).exports;
const encoder=new TextEncoder(),decoder=new TextDecoder();
function request(payload) {
  const input=encoder.encode(JSON.stringify(payload));
  const pointer=runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer,pointer,input.length).set(input);
  const size=runtime.repl_evaluate();
  return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),size)));
}
const started=performance.now();
const reducedChecks=require('../../tests/wasm/grammar-repeated-priority.cjs')(request,()=>runtime.repl_reset());
const suite=require('../../tests/wasm/official-module-trees.cjs');
const observations=suite.run(request,()=>runtime.repl_reset(),fn=>{interrupt=fn;},suite.fixture());
const record={checks:reducedChecks+observations.length,reducedChecks,observations,elapsedMs:performance.now()-started,memoryBytes:runtime.memory.buffer.byteLength,node:process.version,scope:'Complete official Module corpus through typed Rascal traversal, rejected ranges, input interruption and retained context. No browser or full-suite run.'};
fs.writeFileSync(path.join(__dirname,'module-wasm-results.json'),JSON.stringify(record,null,2)+'\n');
console.log(JSON.stringify({...record,observations:undefined}));
