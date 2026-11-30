'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const directory=__dirname;
const inventory=JSON.parse(fs.readFileSync(path.join(directory,'inventory.json')));
const cases=JSON.parse(fs.readFileSync(path.join(directory,'cases.json')));
const native=JSON.parse(fs.readFileSync(process.argv[2]));
const bytes=fs.readFileSync(path.join(directory,'../../web/rascal_wasm_interpreter.wasm'));
const module_=new WebAssembly.Module(bytes);
let work=0, limit=1_000_000;
const runtime=new WebAssembly.Instance(module_,{host:{read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested:()=>Number(++work>=limit)}}).exports;
const encoder=new TextEncoder(),decoder=new TextDecoder();
function evaluate(source,code,workspace){
  work=0;
  const input=encoder.encode(JSON.stringify({source,code,workspace}));
  const pointer=runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer,pointer,input.length).set(input);
  const length=runtime.repl_evaluate();
  return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),length)));
}
assert.equal(cases.length,inventory.tests.length);
assert.equal(cases.length,native.tests.length);
let checks=0;
for(let i=0;i<cases.length;i++){
  const test=inventory.tests[i], spec=cases[i], expected=native.tests[i];
  assert.equal(test.name,spec.name);
  assert.equal(test.name,expected.name);
  const declaration=inventory.declarations.find(d=>d.id===test.declaration);
  runtime.repl_reset();
  let phase='test_declaration';
  let result=evaluate(`exercise:///declaration/${declaration.id}`,declaration.command);
  if(!result.diagnostic){
    for(const dependency of inventory.declarations.filter(d=>!d.test&&spec.dependencies.includes(d.name))){
      phase='dependency';
      result=evaluate(`exercise:///declaration/${dependency.id}`,dependency.command);
      if(result.diagnostic)break;
    }
    if(!result.diagnostic){phase='call';result=evaluate(`exercise:///call/${test.name}`,`${test.name}()`);}
  }
  assert.equal(phase,expected.phase,test.name);
  assert.equal(result.value,expected.value,test.name);
  assert.deepEqual(result.diagnostic,expected.diagnostic,test.name);
  assert.equal(result.output,'',test.name);
  checks++;
}
runtime.repl_reset();
limit=150_000_000;
const active=`workspace:///${inventory.source.slice('modules/'.length)}`;
const fullModule=evaluate('exercise:///module-main','main([]);',{
  active, modules:[{source:active, code:fs.readFileSync(path.join(directory,inventory.source),'utf8')}],
});
assert.deepEqual(fullModule,native.full_module,'unchanged module main');
console.log(JSON.stringify({checks,comparison:'Wasm values, diagnostics, locations, and stopping phases match the native run',full_module:fullModule,node:process.version,wasm_bytes:bytes.length},null,2));
