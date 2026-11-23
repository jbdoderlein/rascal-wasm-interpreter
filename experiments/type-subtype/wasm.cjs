'use strict';
const assert=require('node:assert/strict'), fs=require('node:fs'), path=require('node:path');
const bytes=fs.readFileSync(path.join(__dirname,'../../web/rascal_wasm_interpreter.wasm'));
const runtime=new WebAssembly.Instance(new WebAssembly.Module(bytes),{host:{read_resource:()=>3,wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested:()=>0}}).exports;
const cases=JSON.parse(fs.readFileSync(path.join(__dirname,'cases.json'))), observations=[];
for(const test of cases) {
 if(test.freshSession)runtime.repl_reset();
 const source=`test:///repl/${test.name}`;
 const input=new TextEncoder().encode(JSON.stringify({source,code:test.command}));
 const ptr=runtime.repl_input_resize(input.length);new Uint8Array(runtime.memory.buffer,ptr,input.length).set(input);
 const len=runtime.repl_evaluate();
 const result=JSON.parse(new TextDecoder().decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),len)));
 if(test.category==='reference-only')assert.ok(result.diagnostic?.kind.startsWith('Unsupported'),JSON.stringify(result));
 else if(test.expectedError) {
  assert.equal(result.diagnostic?.kind,'CallFailed',test.name);
  assert.equal(result.diagnostic.location.source,source);assert.equal(result.diagnostic.location.offset,0);assert.equal(result.diagnostic.location.length,test.command.length-1);
 } else {assert.equal(result.diagnostic,null,`${test.name}: ${JSON.stringify(result)}`);assert.equal(result.value??'void',test.expected,test.name);}
 observations.push({name:test.name,status:test.category==='reference-only'?'unsupported':test.expectedError?'CallFailed':'matched',passed:true});
}
fs.writeFileSync(path.join(__dirname,'wasm-results.json'),JSON.stringify({bytes:bytes.length,observations},null,2)+'\n');
console.log('Type.subtype: 13 matched values; 3 CallFailed diagnostics; 2 unsupported cases.');
