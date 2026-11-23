'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs');
const bytes=fs.readFileSync('target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm');
let interrupt=()=>false,now=null;
const runtime=new WebAssembly.Instance(new WebAssembly.Module(bytes),{host:{wall_time_ms:()=>Date.now(),monotonic_time_ms:()=>now??performance.now(),interrupt_requested:()=>Number(interrupt()),random_bytes:()=>crypto.getRandomValues(new BigUint64Array(1))[0],read_resource:()=>3}}).exports;
const encoder=new TextEncoder(),decoder=new TextDecoder();
function request(payload){const input=encoder.encode(JSON.stringify(payload));const pointer=runtime.repl_input_resize(input.length);new Uint8Array(runtime.memory.buffer,pointer,input.length).set(input);const size=runtime.repl_evaluate();return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),size)));}
let checks=require('../../tests/wasm/memo.cjs')(request,()=>runtime.repl_reset(),fn=>{interrupt=fn;});
now=0;runtime.repl_reset();
const source='workspace:///Expiry.rsc',workspace={active:source,modules:[{source,code:'module Expiry import util::Memo; int calls=0; @memo=expireAfter(seconds=3) int f(int x){calls+=1;return calls;}'}]};
function run(expected){const result=request({source:'test:///memo-expiry',code:'f(1);',workspace});assert.equal(result.diagnostic,null,JSON.stringify(result));assert.equal(result.value,expected);checks++;}
run('1');now=2000;run('1');now=4000;run('1');now=7000;run('2');now=7001;run('2');
const result={checks,scope:'Memo JVM cases, retained functions, reset, interruption and recovery, controlled idle expiration in production Wasm. No browser/full Wasm suite.'};
fs.writeFileSync('experiments/memo/wasm-results.json',JSON.stringify(result,null,2)+'\n');console.log(result);
