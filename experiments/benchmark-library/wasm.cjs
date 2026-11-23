'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const bytes=fs.readFileSync('target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm');
const module_=new WebAssembly.Module(bytes);
const clocks={wall:()=>Date.now(),monotonic:()=>performance.now()};
const runtime=new WebAssembly.Instance(module_,{host:{interrupt_requested:()=>0,read_resource:()=>3,wall_time_ms: () => clocks.wall(), monotonic_time_ms: () => clocks.monotonic(), random_bytes:()=>crypto.getRandomValues(new BigUint64Array(1))[0]}}).exports;
const encoder=new TextEncoder(),decoder=new TextDecoder();
function request(payload){
 const input=encoder.encode(JSON.stringify(payload));
 const pointer=runtime.repl_input_resize(input.length);
 new Uint8Array(runtime.memory.buffer,pointer,input.length).set(input);
 const size=runtime.repl_evaluate();
 return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),size)));
}
let checks=require('../../tests/wasm/benchmark-clocks.cjs')(request,()=>runtime.repl_reset());
function run(code){return request({source:'test:///fixed-clocks',code});}
assert.equal(run('import util::Benchmark;').diagnostic,null);checks++;
clocks.wall=()=>1700000000123;
clocks.monotonic=()=>2.25;
for(const [code,expected] of [['realTime();','1700000000123'],['getMilliTime();','1700000000123'],['getNanoTime();','2250000']]){
 assert.equal(run(code).value,expected);checks++;
}
let tick=100;
clocks.wall=()=>tick+=5;
assert.equal(run('void action(){}').diagnostic,null);checks++;
assert.equal(run('realTimeOf(action);').value,'5');checks++;
for(const invalid of [NaN,Infinity,-Infinity,1e40]){
 clocks.wall=()=>invalid;
 assert.equal(run('realTime();').diagnostic?.kind,'ClockError');checks++;
}
clocks.wall=()=>-123;
assert.equal(run('realTime();').value,'-123');checks++;
const result={checks,scope:'Live Benchmark clocks and source helpers, controlled clock units and duration, invalid host values, unsupported JVM services and recovery. No full suite.'};
fs.writeFileSync('experiments/benchmark-library/wasm-results.json',JSON.stringify(result,null,2)+'\n');
console.log(result);
