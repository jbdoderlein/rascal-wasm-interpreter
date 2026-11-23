'use strict';
const fs = require('node:fs');
const assert = require('node:assert/strict');
const runtime = new WebAssembly.Instance(new WebAssembly.Module(fs.readFileSync(
  'target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm'
)), {host:{wall_time_ms:()=>Date.now(),monotonic_time_ms:()=>performance.now(),
  random_bytes:()=>crypto.getRandomValues(new BigUint64Array(1))[0],
  interrupt_requested:()=>0,read_resource:()=>3}}).exports;
const encoder = new TextEncoder(), decoder = new TextDecoder();
const modules = [{source:'workspace:///SelectionCases.rsc',code:fs.readFileSync(
  'experiments/relation-selection/SelectionCases.rsc','utf8')}];
let checks = 0;
for (const [index,test] of require('./cases.json').entries()) {
  const input = encoder.encode(JSON.stringify({source:`test:///repl/${test.name}`,code:test.command,
    workspace:{active:modules[0].source,modules}}));
  const pointer = runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer,pointer,input.length).set(input);
  const length = runtime.repl_evaluate();
  const result = JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),length)));
  if (test.expectedError) {
    assert.equal(result.diagnostic?.kind,test.expectedError,test.name);
    const reference = require('./reference-results.json')[index];
    const fields = reference.errorLocation.split('|(')[1].split(',');
    assert.equal(result.diagnostic.location.offset,Number(fields[0]),test.name);
    assert.equal(result.diagnostic.location.length,Number(fields[1]),test.name);
  } else {
    assert.equal(result.diagnostic,null,JSON.stringify(result));
    assert.equal(result.value ?? 'void',test.expected,test.name);
  }
  checks++;
}
const result = {checks,scope:'Pinned JVM relation selection values, definedness, key evaluation order, and diagnostic offsets and lengths. No browser or full suite.'};
fs.writeFileSync('experiments/relation-selection/wasm-results.json',JSON.stringify(result,null,2)+'\n');
console.log(result);
