'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '../..');
const bytes = fs.readFileSync(path.join(root, 'web/rascal_wasm_interpreter.wasm'));
let interrupt=()=>false;
const runtime = new WebAssembly.Instance(new WebAssembly.Module(bytes), {
  host: {read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested: () => Number(interrupt())},
}).exports;
const encoder = new TextEncoder(), decoder = new TextDecoder();
const active = 'test:///Main.rsc';
const workspace = {active, modules: [{source: active, code: 'module Main'}]};
const cases = JSON.parse(fs.readFileSync(path.join(__dirname, 'cases.json')));
const observations = [];
function request(code, source='test:///closure') {
  const input = encoder.encode(JSON.stringify({source, code, workspace}));
  const pointer = runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer, pointer, input.length).set(input);
  const length = runtime.repl_evaluate();
  return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), length)));
}
for (const test of cases) {
  if (test.freshSession) runtime.repl_reset();
  const source = `test:///${test.name}`;
  const result = request(test.command,source);
  if (test.expectedError) {
    assert.equal(result.diagnostic?.kind, test.nativeError ?? test.expectedError, test.name);
    assert.equal(result.diagnostic.location.source, source, test.name);
  } else {
    assert.equal(result.diagnostic, null, `${test.name}: ${JSON.stringify(result)}`);
    assert.equal(result.value ?? 'void', test.expected, test.name);
  }
  observations.push({name: test.name, passed: true});
}
runtime.repl_reset();
assert.equal(request('int kept=7;').diagnostic,null);
assert.equal(request('rel[int,int] edges={};').diagnostic,null);
let polls=0;
interrupt=()=>{polls++;return false;};
assert.equal(request('edges+;').diagnostic,null);
const baseline=polls;
interrupt=()=>false;
assert.equal(request('edges={<x,x+1>|x<-[0..500]};').diagnostic,null);
polls=0;interrupt=()=>++polls>baseline+5000;
assert.equal(request('edges+;').diagnostic?.kind,'Interrupted');
interrupt=()=>false;
assert.equal(request('kept;').value,'7');
assert.equal(request('edges+;').diagnostic?.kind,'ResourceLimit');
assert.equal(request('edges=={<x,x+1>|x<-[0..500]};').value,'true');
fs.writeFileSync(path.join(__dirname, 'wasm-results.json'), JSON.stringify({bytes: bytes.length, observations,
  interruption:'passed',limit:'passed',preservedInput:'passed'}, null, 2) + '\n');
console.log(`${observations.length} Wasm checks passed.`);
