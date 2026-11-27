'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const cases = require('./cases.json');

const bytes = fs.readFileSync('target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm');
const runtime = new WebAssembly.Instance(new WebAssembly.Module(bytes), {
  host: {
    wall_time_ms: () => Date.now(),
    monotonic_time_ms: () => performance.now(),
    random_bytes: () => 0n,
    interrupt_requested: () => 0,
    read_resource: () => 3,
  },
}).exports;
const encoder = new TextEncoder();
const decoder = new TextDecoder();

for (const test of cases) {
  const source = `test:///tree/${test.name}`;
  const input = encoder.encode(JSON.stringify({source, code: test.command}));
  const pointer = runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer, pointer, input.length).set(input);
  const length = runtime.repl_evaluate();
  const output = new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), length);
  const result = JSON.parse(decoder.decode(output));
  if (test.nativeError) {
    assert.equal(result.diagnostic?.kind, test.nativeError, test.name);
    assert.equal(result.diagnostic.location.source, source);
  } else {
    assert.equal(result.diagnostic, null, `${test.name}: ${JSON.stringify(result)}`);
    assert.equal(result.value ?? 'void', test.expected, test.name);
  }
}
console.log(`${cases.length} Wasm cases passed`);
