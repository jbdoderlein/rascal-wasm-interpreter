'use strict';
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '../../..');
const runtime = new WebAssembly.Instance(new WebAssembly.Module(
  fs.readFileSync(path.join(root, 'web/rascal_wasm_interpreter.wasm'))),
  {host: {read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested: () => 0}}).exports;
const workspace = JSON.parse(fs.readFileSync(process.argv[2]));
const input = new TextEncoder().encode(JSON.stringify({workspace, source: 'test:///workspace-probe', code: process.argv[3]}));
const pointer = runtime.repl_input_resize(input.length);
new Uint8Array(runtime.memory.buffer, pointer, input.length).set(input);
const length = runtime.repl_evaluate();
const result = JSON.parse(new TextDecoder().decode(new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), length)));
fs.writeFileSync(path.join(__dirname, 'layout-wasm-results.json'), JSON.stringify(result, null, 2) + '\n');
