'use strict';
const fs=require('node:fs');
const bytes=fs.readFileSync('target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm');
const runtime=new WebAssembly.Instance(new WebAssembly.Module(bytes),{host:{wall_time_ms:()=>Date.now(),monotonic_time_ms:()=>performance.now(),random_bytes:()=>crypto.getRandomValues(new BigUint64Array(1))[0],read_resource:()=>3,interrupt_requested:()=>0}}).exports;
const encoder=new TextEncoder(),decoder=new TextDecoder();
function request(payload){const input=encoder.encode(JSON.stringify(payload));const pointer=runtime.repl_input_resize(input.length);new Uint8Array(runtime.memory.buffer,pointer,input.length).set(input);const size=runtime.repl_evaluate();return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),size)));}
const checks=require('../../tests/wasm/datetime.cjs')(request,()=>runtime.repl_reset());
const result={checks,scope:'Datetime JVM values, containers, fields, comparisons, reification, text reading, error locations, unsupported default timezone and recovery. No browser/full suite.'};
fs.writeFileSync('experiments/datetime/wasm-results.json',JSON.stringify(result,null,2)+'\n');console.log(result);
