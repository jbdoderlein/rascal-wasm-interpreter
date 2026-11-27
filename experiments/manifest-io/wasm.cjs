'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const resourceReader = require('../project-resources/node-host.cjs');

const bytes = fs.readFileSync('target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm');
const runtime = new WebAssembly.Instance(new WebAssembly.Module(bytes), {
  host: {
    wall_time_ms: () => Date.now(),
    monotonic_time_ms: () => performance.now(),
    random_bytes: () => 0n,
    interrupt_requested: () => 0,
    read_resource: resourceReader({manifest: path.join(__dirname, 'fixtures')}, () => runtime),
  },
}).exports;
const modules = [
  {source: 'workspace:///Shell.rsc', code: 'module Shell'},
  {source: 'workspace:///ManifestCases.rsc', code: fs.readFileSync(path.join(__dirname, 'ManifestCases.rsc'), 'utf8')},
];
const encoder = new TextEncoder();
const decoder = new TextDecoder();

const cases = require('./cases.json');
for (const test of cases) {
  const input = encoder.encode(JSON.stringify({
    source: `test:///manifest/${test.name}`,
    code: test.command,
    workspace: {active: modules[0].source, modules},
  }));
  const pointer = runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer, pointer, input.length).set(input);
  const length = runtime.repl_evaluate();
  const output = new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), length);
  const result = JSON.parse(decoder.decode(output));
  assert.equal(result.diagnostic, null, `${test.name}: ${JSON.stringify(result)}`);
  assert.equal(result.value ?? 'void', test.expected, test.name);
}
console.log(`${cases.length} Wasm cases passed`);
