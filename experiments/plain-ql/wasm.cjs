'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const root=path.resolve(__dirname,'../..');
const here=__dirname;
const bytes=fs.readFileSync(path.join(root,'examples/plain-ql/dist/rascal_wasm_interpreter.wasm'));
const runtime=new WebAssembly.Instance(new WebAssembly.Module(bytes),{host:{read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested:()=>0}}).exports;
const encoder=new TextEncoder(),decoder=new TextDecoder();
function request(payload,operation='repl_evaluate') {
 const bytes=encoder.encode(JSON.stringify(payload));
 const pointer=runtime.repl_input_resize(bytes.length);
 new Uint8Array(runtime.memory.buffer,pointer,bytes.length).set(bytes);
 const length=runtime[operation]();
 return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),length)));
}
const workspace=JSON.parse(fs.readFileSync(path.join(root,'examples/plain-ql/generated/modules.json')));
const result=request({source:'test:///plain-ql',code:'main();',workspace,captureContent:true});
assert.equal(result.diagnostic,null,JSON.stringify(result));
assert.ok(result.preview);
const steps=[];
for (const [name,url,payload] of [
 ['boot','/'],['init','/QL/init'],
 ['show','/QL/msg',{id:6,type:'nothing',maps:''}],
 ['price','/QL/msg',{id:11,type:'string',value:'120',maps:''}],
 ['debt','/QL/msg',{id:9,type:'string',value:'20',maps:''}],
]) {
 const response=request({op:'request',handle:result.preview.handle,path:url,parameters:payload?{payload:JSON.stringify(payload)}:{}},'content_request');
 assert.equal(response.diagnostic,null,JSON.stringify(response));
 assert.equal(response.response.status,'ok');
 const body=response.response.body;
 fs.writeFileSync(path.join(here,`wasm-${name}.${name==='boot'?'html':'json'}`),body);
 if (name!=='boot') {
  assert.deepEqual(JSON.parse(body),JSON.parse(fs.readFileSync(path.join(here,`${name}-json.json`))),name);
 }
 steps.push({name,status:'passed',reference:name==='boot'?'DOM comparison in browser':'equal JSON object'});
}
assert.equal(request({op:'dispose',handle:result.preview.handle},'content_request').disposed,true);
workspace.modules.push({source:'example:///NewLanguage.rsc',code:'module NewLanguage lexical Digit=[0-9]; start syntax Number=Digit+;'});
for(const code of ['import NewLanguage;','import ParseTree;','n=parse(#Number,"123");','"<n>"=="123";']) {
 const result=request({source:'test:///new-grammar',code,workspace});
 assert.equal(result.diagnostic,null,JSON.stringify(result));
 if(code.endsWith('=="123";'))assert.equal(result.value,'true');
}
fs.writeFileSync(path.join(here,'wasm-results.json'),JSON.stringify({steps,dynamicModule:'passed without a new Wasm instance',node:process.version,bytes:bytes.length},null,2)+'\n');
console.log('Plain QL Wasm callbacks and dynamic grammar import passed.');
