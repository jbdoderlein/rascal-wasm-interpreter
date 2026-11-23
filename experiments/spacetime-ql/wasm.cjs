'use strict';
const fs=require('node:fs');
const path=require('node:path');
const root=path.resolve(__dirname,'../..');
const workspace=JSON.parse(fs.readFileSync(path.join(root,'examples/spacetime-ql/generated/modules.json')));
let polls=0;
const bytes=fs.readFileSync(path.join(root,'web/rascal_wasm_interpreter.wasm'));
const readResource=require('../project-resources/node-host.cjs')({spacetime:path.join(root,'examples/spacetime-ql/generated/project')},()=>runtime);
const runtime=new WebAssembly.Instance(new WebAssembly.Module(bytes),{host:{read_resource:readResource, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested:()=>Number(++polls>150000000)}}).exports;
function exchange(operation, request) {
 const input=new TextEncoder().encode(JSON.stringify(request));
 const ptr=runtime.repl_input_resize(input.length);
 new Uint8Array(runtime.memory.buffer,ptr,input.length).set(input);
 const length=runtime[operation]();
 return JSON.parse(new TextDecoder().decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),length)));
}
const capture=process.argv.includes('--content');
const result=exchange('repl_evaluate',{source:'test:///workspace-probe',code:'main();',workspace,captureContent:capture});
const output={result,polls};
if(capture) {
 output.requests=[];
 if(result.preview) for(const requestPath of ['/',`/${result.preview.applicationId}/init`]) {
  const response=exchange('content_request',{op:'request',handle:result.preview.handle,path:requestPath});
  output.requests.push({path:requestPath,result:response});
  if(response.diagnostic) break;
 }
 output.polls=polls;
}
fs.writeFileSync(path.join(__dirname,capture?'content-wasm-results.json':'wasm-results.json'),JSON.stringify(output,null,2)+'\n');
console.log(JSON.stringify(output,null,2));
