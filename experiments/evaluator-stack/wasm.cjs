'use strict';
const fs=require('node:fs');
const request=JSON.parse(fs.readFileSync(0,'utf8'));
let checks=0, threshold=Infinity;
const bytes=fs.readFileSync(process.argv[2]);
const runtime=new WebAssembly.Instance(new WebAssembly.Module(bytes),{host:{
  wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested:()=>++checks>=threshold ? 1 : 0,
  read_resource:()=>3,
}}).exports;
function evaluate(source,code,workspace) {
  const input=new TextEncoder().encode(JSON.stringify({source,code,...(workspace?{workspace}: {})}));
  const ptr=runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer,ptr,input.length).set(input);
  const length=runtime.repl_evaluate();
  return JSON.parse(new TextDecoder().decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),length)));
}
for(const test of request.cases) {
  if(test.freshSession) runtime.repl_reset();
  let parsing=0;
  if(test.cancel) {
    // The generated cancellation group starts in a new session.
    // Use a separate instance for calibration, so retained scopes remain intact.
    const scratch=new WebAssembly.Instance(new WebAssembly.Module(bytes),{host:{wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested:()=>{parsing++;return 0;},read_resource:()=>3}}).exports;
    const input=new TextEncoder().encode(JSON.stringify({source:test.source,code:test.command}));
    const ptr=scratch.repl_input_resize(input.length);
    new Uint8Array(scratch.memory.buffer,ptr,input.length).set(input);
    const len=scratch.repl_evaluate();
    const result=JSON.parse(new TextDecoder().decode(new Uint8Array(scratch.memory.buffer,scratch.repl_output_ptr(),len)));
    if(result.diagnostic?.kind!=='UndeclaredVariable') throw Error('Invalid cancellation calibration');
  }
  checks=0; threshold=test.cancel ? parsing+100000 : Infinity;
  const start=performance.now();
  const result=evaluate(test.source,test.command,{active:request.active,modules:request.modules});
  console.log(JSON.stringify({name:test.name,result,elapsedMs:performance.now()-start,checkpoints:checks,parseCheckpoints:parsing}));
}
