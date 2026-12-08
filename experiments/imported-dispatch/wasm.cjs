'use strict';
const assert=require('node:assert/strict'), fs=require('node:fs'), path=require('node:path');
const root=path.resolve(__dirname,'../..');
const bytes=fs.readFileSync(path.join(root,'target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm'));
const runtime=new WebAssembly.Instance(new WebAssembly.Module(bytes),{host:{read_resource:()=>3,wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested:()=>0}}).exports;
const cases=JSON.parse(fs.readFileSync(path.join(__dirname,'cases.json')));
const checks=JSON.parse(fs.readFileSync(path.join(__dirname,'checks.json')));
const active='test:///Main.rsc';
const workspace={active,modules:[{source:active,code:'module Main'},...fs.readdirSync(path.join(__dirname,'fixtures')).map(file=>({source:`test:///${file}`,code:fs.readFileSync(path.join(__dirname,'fixtures',file),'utf8')}))]};
const observations=[];
for(const test of cases) {
 if(test.freshSession)runtime.repl_reset();
 const source=`test:///repl/${test.name}`;
 const input=new TextEncoder().encode(JSON.stringify({source,code:test.command,workspace}));
 const ptr=runtime.repl_input_resize(input.length);new Uint8Array(runtime.memory.buffer,ptr,input.length).set(input);
 const len=runtime.repl_evaluate();
 const result=JSON.parse(new TextDecoder().decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),len)));
 const unsupported=Object.hasOwn(checks.unsupported,test.name);
 if(unsupported) assert.ok(['UnsupportedOperation','UnsupportedOverloading'].includes(result.diagnostic?.kind),`${test.name}: ${JSON.stringify(result)}`);
 else if(test.expectedError) {
  assert.equal(result.diagnostic?.kind,checks.runtimeErrors[test.name]??test.expectedError,test.name);
  const location=result.diagnostic.location;
  if(test.name==='overload-wrong-type') {
   assert.equal(location.source,'test:///IDXY.rsc');
   assert.deepEqual(location.begin,{line:11,column:14});
  } else if(test.name==='constructor-wrong-type') {
   assert.equal(location.source,'test:///IDCtor.rsc');
   assert.deepEqual(location.begin,{line:6,column:20});
  } else if(test.name==='qualified-unavailable-module') {
   assert.equal(location.source,source);assert.equal(location.offset,0);
  } else if(test.name==='narrow-overloaded-value') {
   assert.equal(location.source,'test:///IDXY.rsc');
   assert.deepEqual(location.begin,{line:12,column:20});
   assert.equal(location.length,1);
  }
  if(test.name!=='narrow-overloaded-value')assert.equal(location.length,test.name==='constructor-wrong-type'?11:6);
 } else {assert.equal(result.diagnostic,null,`${test.name}: ${JSON.stringify(result)}`);assert.equal(result.value??'void',test.expected,test.name);}
 observations.push({name:test.name,status:unsupported?'unsupported':'matched',passed:true});
}
fs.writeFileSync(path.join(__dirname,'wasm-results.json'),JSON.stringify({bytes:bytes.length,observations},null,2)+'\n');
console.log(`Imported dispatch: ${checks.matched.length} matched JVM cases, ${Object.keys(checks.unsupported).length} explicit unsupported cases.`);
