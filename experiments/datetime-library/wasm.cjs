'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const cases = require('./cases.json');

let clock = Date.UTC(2024, 1, 29, 12, 34, 56, 789);
const bytes = fs.readFileSync('target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm');
const runtime = new WebAssembly.Instance(new WebAssembly.Module(bytes), {
  host: {
    wall_time_ms: () => clock,
    monotonic_time_ms: () => performance.now(),
    random_bytes: () => 0n,
    interrupt_requested: () => 0,
    read_resource: () => 3,
  },
}).exports;
const encoder = new TextEncoder();
const decoder = new TextDecoder();

function evaluate(source, code) {
  const input = encoder.encode(JSON.stringify({source, code}));
  const pointer = runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer, pointer, input.length).set(input);
  const length = runtime.repl_evaluate();
  const output = new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), length);
  return JSON.parse(decoder.decode(output));
}

for (const test of cases) {
  const result = evaluate(`test:///datetime-library/${test.name}`, test.command);
  if (test.nativeError) {
    assert.equal(result.diagnostic?.kind, test.nativeError, test.name);
    assert.equal(result.diagnostic.location.source, "stdlib:///DateTime.rsc");
  } else {
    assert.equal(result.diagnostic, null, `${test.name}: ${JSON.stringify(result)}`);
    assert.equal(result.value ?? 'void', test.expected, test.name);
  }
}
assert.equal(evaluate('test:///clock', 'now();').value, '$2024-02-29T12:34:56.789+00:00$');
clock = -1;
assert.equal(evaluate('test:///clock', 'now();').value, '$1969-12-31T23:59:59.999+00:00$');
console.log(`${cases.length + 2} Wasm cases passed`);
