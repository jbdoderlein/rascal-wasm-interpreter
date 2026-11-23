'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '../../..');
const runtime = new WebAssembly.Instance(new WebAssembly.Module(
  fs.readFileSync(path.join(root, 'web/rascal_wasm_interpreter.wasm'))),
  {host: {read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested: () => 0}}).exports;
const encoder = new TextEncoder(), decoder = new TextDecoder();
const active = 'test:///Main.rsc';
const workspace = {active, modules: [{source: active, code: 'module Main'},
  ...fs.readdirSync(path.join(__dirname, 'modules')).sort().map(name => ({
    source: `test:///${name}`, code: fs.readFileSync(path.join(__dirname, 'modules', name), 'utf8'),
  }))]};
function request(code, source) {
  const input = encoder.encode(JSON.stringify({source, code, workspace}));
  const pointer = runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer, pointer, input.length).set(input);
  const length = runtime.repl_evaluate();
  return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), length)));
}
const cases = JSON.parse(fs.readFileSync(path.join(__dirname, 'cases.json')));
const reference = JSON.parse(fs.readFileSync(path.join(__dirname, 'results.json')));
const observations = [];
assert.equal(cases.length, reference.length);
for (let i = 0; i < cases.length; i++) {
  const test = cases[i], expected = reference[i];
  assert.equal(test.name, expected.name);
  assert.equal(expected.passed, true);
  if (test.freshSession) runtime.repl_reset();
  const source = `test:///repl/${test.name}`;
  const result = request(test.command, source);
  if (test.expectedError) {
    assert.equal(result.diagnostic?.kind, test.expectedError, test.name);
    const match = expected.errorLocation.match(/^\|(.+)\|\((\d+),(\d+),/);
    assert.ok(match, expected.errorLocation);
    const expectedSource = match[1].startsWith('file:') ? `test:///${match[1].split('/').pop()}` : source;
    assert.equal(result.diagnostic.location.source, expectedSource, test.name);
    if (test.expectedError === 'UndeclaredVariable') {
      assert.equal(result.diagnostic.location.offset, Number(match[2]), test.name);
      assert.equal(result.diagnostic.location.length, Number(match[3]), test.name);
    }
  } else {
    assert.equal(result.diagnostic, null, `${test.name}: ${JSON.stringify(result)}`);
    assert.equal(result.value ?? 'void', test.expected, test.name);
  }
  observations.push({name: test.name, result: result.result ?? result, passed: true});
}
fs.writeFileSync(path.join(__dirname, 'wasm-results.json'), JSON.stringify(observations, null, 2) + '\n');
console.log(`${observations.length} private type Wasm comparisons passed.`);
