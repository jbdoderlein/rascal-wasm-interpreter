'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const bytes=fs.readFileSync('target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm');
const runtime=new WebAssembly.Instance(new WebAssembly.Module(bytes),{host:{interrupt_requested:()=>0,read_resource:()=>3,random_bytes:()=>crypto.getRandomValues(new BigUint64Array(1))[0]}}).exports;
const encoder=new TextEncoder(),decoder=new TextDecoder();
function request(code){
 const input=encoder.encode(JSON.stringify({source:'test:///benchmark-wasm',code}));
 const pointer=runtime.repl_input_resize(input.length);
 new Uint8Array(runtime.memory.buffer,pointer,input.length).set(input);
 const size=runtime.repl_evaluate();
 return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),size)));
}
let checks=0;
assert.equal(request('import util::Benchmark;').diagnostic,null);checks++;
assert.equal(request('int kept=42;').diagnostic,null);checks++;
for(const code of ['realTime();','getMilliTime();','getNanoTime();','cpuTime();','userTime();','systemTime();','getFreeMemory();','getTotalMemory();','getMaxMemory();','getUsedMemory();','getMaxFreeMemory();','heapDump(|memory:///heap|);','heapDump(|memory:///heap|,live=false);','gc();']){
 const result=request(code);
 assert.equal(result.diagnostic?.kind,'UnsupportedOperation',JSON.stringify(result));checks++;
 assert.equal(request('kept;').value,'42');checks++;
}
const result={checks,scope:'Benchmark import, explicit unsupported clocks and JVM services, session recovery. Browser clock imports await confirmation.'};
fs.writeFileSync('experiments/benchmark-library/wasm-results.json',JSON.stringify(result,null,2)+'\n');
console.log(result);
