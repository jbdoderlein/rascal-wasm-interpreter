'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '../../..');
const bytes = fs.readFileSync(path.join(root, 'web/rascal_wasm_interpreter.wasm'));
const runtime = new WebAssembly.Instance(new WebAssembly.Module(bytes), {
  host: {read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested: () => 0},
}).exports;
const encoder = new TextEncoder(), decoder = new TextDecoder();
const active = 'test:///Description.rsc';
const workspace = {active, modules: [{source: active,
  code: fs.readFileSync(path.join(__dirname, 'modules/Description.rsc'), 'utf8')}]};
const cases = JSON.parse(fs.readFileSync(path.join(__dirname, 'cases.json')));
const observations = [];
for (const test of cases) {
  if (test.freshSession) runtime.repl_reset();
  const source = `test:///${test.name}`;
  const input = encoder.encode(JSON.stringify({source, code: test.command, workspace}));
  const pointer = runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer, pointer, input.length).set(input);
  const length = runtime.repl_evaluate();
  const result = JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), length)));
  if (test.expectedError) {
    assert.equal(result.diagnostic?.kind, test.expectedError, test.name);
    assert.equal(result.diagnostic.location.source, source, test.name);
  } else {
    assert.equal(result.diagnostic, null, `${test.name}: ${JSON.stringify(result)}`);
    assert.equal(result.value ?? 'void', test.expected, test.name);
  }
  observations.push({name: test.name, passed: true});
}
fs.writeFileSync(path.join(__dirname, 'wasm-results.json'), JSON.stringify({bytes: bytes.length, observations}, null, 2) + '\n');
console.log(`${observations.length} Wasm checks passed.`);
