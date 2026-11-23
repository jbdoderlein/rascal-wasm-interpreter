'use strict';
// Inspect the current runtime. This probe does not implement a browser host.
const fs=require('node:fs');
const path=require('node:path');
const root=path.resolve(__dirname,'../..');
const fixture=JSON.parse(fs.readFileSync(path.join(root,'experiments/content-runtime/counter-source.json')));
for(const module of fixture.modules.filter(m=>m.source!==fixture.active)) {
  const actual=fs.readFileSync(path.join(root,module.source.replace('test:///','')),'utf8');
  if(actual!==module.code)throw new Error(`Source fixture differs: ${module.source}`);
}
const source='test:///BrowserAdapterStudy.rsc';
const workspace={active:source,modules:[{source,code:fs.readFileSync(path.join(__dirname,'modules/BrowserAdapterStudy.rsc'),'utf8')},...fixture.modules.filter(m=>m.source!==fixture.active)]};
const encoder=new TextEncoder(),decoder=new TextDecoder();
const runtime=new WebAssembly.Instance(new WebAssembly.Module(fs.readFileSync(path.join(root,'web/rascal_wasm_interpreter.wasm'))),{host:{read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested:()=>0}}).exports;
const results=[];
for(const code of ['documentJSON();','initialJSON();','incrementJSON();']) {
  const bytes=encoder.encode(JSON.stringify({source:'test:///browser-adapter-study',code,workspace}));
  const ptr=runtime.repl_input_resize(bytes.length);
  new Uint8Array(runtime.memory.buffer,ptr,bytes.length).set(bytes);
  const length=runtime.repl_evaluate();
  const result=JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),length)));
  if(result.diagnostic)throw new Error(JSON.stringify(result));
  results.push({command:code,actual:result.value});
}
fs.writeFileSync(path.join(__dirname,'wasm-results.json'),JSON.stringify(results,null,2)+'\n');
console.log('Collected three current Wasm payloads.');
