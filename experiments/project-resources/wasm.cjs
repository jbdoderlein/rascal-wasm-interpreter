'use strict';
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const root=path.resolve(__dirname,'../..');
let interrupt=()=>false;
const reader=require('./node-host.cjs')({'resource-reference':path.join(__dirname,'reference/fixtures')},()=>runtime);
const runtime=new WebAssembly.Instance(new WebAssembly.Module(fs.readFileSync(path.join(root,'web/rascal_wasm_interpreter.wasm'))),
  {host:{read_resource:reader,wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested:()=>Number(interrupt())}}).exports;
const source='test:///ResourceGrammar.rsc';
const workspace={active:source,modules:[{source,code:fs.readFileSync(path.join(__dirname,'reference/fixtures/ResourceGrammar.rsc'),'utf8')}]};
const encoder=new TextEncoder(),decoder=new TextDecoder();
function request(code) {
  const input=encoder.encode(JSON.stringify({source:'test:///resource-reference',code,workspace}));
  const pointer=runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer,pointer,input.length).set(input);
  const length=runtime.repl_evaluate();
  return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),length)));
}
for(const code of ['import IO;','import Exception;','import ParseTree;']) assert.equal(request(code).diagnostic,null);
const cases=JSON.parse(fs.readFileSync(path.join(__dirname,'reference/cases.json')));
const results=[];
for(const test of cases) {
  const command=test.command.replace(/;$/,'');
  let code;
  if(test.expected!==undefined) code=`(bool(){try {value actual=${command}; return actual==${test.expected};} catch RuntimeException caught: return caught==${test.expected};})();`;
  else if(test.expectedConstructor) code=`(bool(){try {${command}; return false;} catch RuntimeException caught: return caught is ${test.expectedConstructor};})();`;
  else code=command;
  const unsupported=['utf16-default','read-unsupported','parse-unsupported'].includes(test.name);
  const result=request(unsupported?command:code);
  if(unsupported || test.expectedError) assert.equal(result.diagnostic?.kind,unsupported?'UnsupportedOperation':test.expectedError,test.name);
  else {assert.equal(result.diagnostic,null,`${test.name}: ${JSON.stringify(result)}`);assert.equal(result.value,'true',test.name);}
  results.push({name:test.name,status:unsupported?'unsupported':'matched',result});
}
fs.writeFileSync(path.join(__dirname,'wasm-results.json'),JSON.stringify(results,null,2)+'\n');
console.log(`${results.filter(r=>r.status==='matched').length} resource Wasm comparisons passed; ${results.filter(r=>r.status==='unsupported').length} explicit unsupported cases.`);
