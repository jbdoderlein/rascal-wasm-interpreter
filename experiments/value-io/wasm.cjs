'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '../..');
const bytes = fs.readFileSync(path.join(root, 'web/rascal_wasm_interpreter.wasm'));
let interrupt = () => false;
const runtime = new WebAssembly.Instance(new WebAssembly.Module(bytes), {
  host: {read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested: () => Number(interrupt())},
}).exports;
const encoder = new TextEncoder(), decoder = new TextDecoder();
const active = 'test:///Main.rsc';
const workspace = {active, modules: [{source: active, code: 'module Main'},
  {source: 'test:///ValueProbe.rsc', code: fs.readFileSync(path.join(__dirname, 'modules/ValueProbe.rsc'), 'utf8')}]};
const cases = JSON.parse(fs.readFileSync(path.join(__dirname, 'cases.json')));
const observations = [];
function request(code, source='test:///value-io') {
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
    assert.equal(result.diagnostic?.kind, test.expectedError, test.name);
    assert.equal(result.diagnostic.location.source, source, test.name);
  } else {
    assert.equal(result.diagnostic, null, `${test.name}: ${JSON.stringify(result)}`);
    assert.equal(result.value ?? 'void', test.expected, test.name);
  }
  observations.push({name: test.name, passed: true});
}
assert.equal(request('str payload="[]";').diagnostic,null);
let polls=0;
interrupt=()=>{polls++;return false;};
assert.equal(request('readTextValueString(payload);').diagnostic,null);
const baseline=polls;
interrupt=()=>false;
assert.equal(request(`payload=${JSON.stringify('['+Array(2000).fill('0').join(',')+']')};`).diagnostic,null);
polls=0;
interrupt=()=>++polls>baseline+1000;
assert.equal(request('readTextValueString(payload);').diagnostic?.kind,'Interrupted');
interrupt=()=>false;
assert.equal(request('readTextValueString("[7]")==[7];').value,'true');
const nested='['.repeat(66)+'0'+']'.repeat(66);
assert.equal(request(`readTextValueString(${JSON.stringify(nested)});`).diagnostic?.kind,'ResourceLimit');
assert.equal(request('getFileLength(|memory:///file|);').diagnostic?.kind,'UnsupportedOperation');
runtime.repl_reset();
assert.equal(request('readTextValueString("1");').diagnostic?.kind,'UndeclaredVariable');
const codec={source:'test:///Codec.rsc',code:'module Codec import ValueIO; data Entry=entry(int number); value decode(type[Entry] t)=readTextValueString(t,"entry(1)");'};
workspace.modules.push(codec);
workspace.active=codec.source;
assert.equal(request('type[Entry] oldType=#Entry;').diagnostic,null);
codec.code=codec.code.replace('int number','int changed');
assert.equal(request('decode(oldType);').diagnostic?.kind,'UnsupportedOperation');
fs.writeFileSync(path.join(__dirname, 'wasm-results.json'), JSON.stringify({bytes: bytes.length, observations,
  interruption:'passed',limits:'passed',fileOperations:'explicitly unsupported',reset:'passed',changedSchema:'explicitly unsupported'}, null, 2) + '\n');
console.log(`${observations.length} Wasm checks passed.`);
