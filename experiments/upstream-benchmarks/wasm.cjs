'use strict';
const fs=require('node:fs'),{performance}=require('node:perf_hooks');
const manifest=JSON.parse(fs.readFileSync(process.argv[2]));
const compiled=new WebAssembly.Module(fs.readFileSync(process.argv[3]));
const encoder=new TextEncoder(),decoder=new TextDecoder();
for(const test of manifest.cases){
 if(process.argv[4]&&process.argv[4]!==test.name)continue;
 // A fresh instance gives each case a separate Session and parser cache.
 const runtime=new WebAssembly.Instance(compiled,{host:{wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested:()=>0,read_resource:()=>3}}).exports;
 function evaluate(code){const bytes=encoder.encode(JSON.stringify({source:'benchmark:///run',code,workspace:{active:test.active,modules:manifest.modules}}));const pointer=runtime.repl_input_resize(bytes.length);new Uint8Array(runtime.memory.buffer,pointer,bytes.length).set(bytes);const length=runtime.repl_evaluate();return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),length)));}
 const start=performance.now();const load=evaluate('true;');const setupMs=performance.now()-start;let diagnostic=load.diagnostic,actual=null;const samplesMs=[];
 if(!diagnostic)for(let i=0;i<1+(test.category==='coverage-only'?0:manifest.warmups+manifest.samples);i++){
  const start=performance.now(),result=evaluate(test.command),elapsed=performance.now()-start;diagnostic=result.diagnostic;actual=result.value;
  if(diagnostic||actual!==test.expected)break;if(i>manifest.warmups)samplesMs.push(elapsed);
 }
 console.log(JSON.stringify({name:test.name,status:diagnostic?'diagnostic':actual!==test.expected?'wrong-result':'ok',category:test.category,batch:test.batch,setupMs,actual,diagnostic,samplesMs}));
}
