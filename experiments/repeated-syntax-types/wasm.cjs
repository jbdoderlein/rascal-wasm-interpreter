'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const encoder = new TextEncoder();
const decoder = new TextDecoder();
const checkerPath = process.argv[2];
const pollLimit = checkerPath ? 300_000_000 : 180_000_000;
let polls = 0;
const bytes = fs.readFileSync('target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm');
const runtime = new WebAssembly.Instance(new WebAssembly.Module(bytes), {
  host: {
    wall_time_ms: () => Date.now(),
    monotonic_time_ms: () => performance.now(),
    random_bytes: () => 0n,
    interrupt_requested: () => Number(++polls > pollLimit),
    read_resource: (pointer, length) => {
      const model = process.argv[4];
      if (!model) return 3;
      const uri = decoder.decode(new Uint8Array(runtime.memory.buffer, pointer, length));
      if (uri !== 'project://checker-models/Map.tpl') return 1;
      const data = fs.readFileSync(model);
      const output = runtime.resource_result_resize(data.length);
      if (!output) return 5;
      new Uint8Array(runtime.memory.buffer, output, data.length).set(data);
      return 0;
    },
  },
}).exports;

function evaluate(source, code, workspace) {
  const input = encoder.encode(JSON.stringify({source, code, workspace}));
  const pointer = runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer, pointer, input.length).set(input);
  const length = runtime.repl_evaluate();
  const output = new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), length);
  return JSON.parse(decoder.decode(output));
}

if (checkerPath) {
  const workspace = JSON.parse(fs.readFileSync(checkerPath, 'utf8'));
  const start = performance.now();
  const command = process.argv[3] ?? 'true;';
  let result, trap;
  try {
    result = evaluate('test:///checker-study', command, workspace);
  } catch (error) {
    trap = {name: error.name, message: error.message};
    process.exitCode = 1;
  }
  console.log(JSON.stringify({
    workspace: checkerPath, command, modules: workspace.modules.length, pollLimit, polls,
    elapsedMs: performance.now() - start, linearMemoryBytes: runtime.memory.buffer.byteLength,
    peakRssKiB: process.resourceUsage().maxRSS, result, trap,
  }));
} else {
  const active = 'workspace:///Shell.rsc';
  const workspace = {
    active,
    modules: [
      {source: active, code: 'module Shell'},
      {
        source: 'workspace:///RepeatedSyntax.rsc',
        code: fs.readFileSync(path.join(__dirname, 'RepeatedSyntax.rsc'), 'utf8'),
      },
    ],
  };
  const cases = require('./reference-results.json');
  for (const test of cases) {
    assert.equal(test.passed, true, test.name);
    const source = `test:///repl/${test.name}`;
    const result = evaluate(source, test.command, workspace);
    if (test.error) {
      assert.equal(result.diagnostic?.kind, test.error, test.name);
      assert.equal(result.diagnostic.location.source, source, test.name);
    } else {
      assert.equal(result.diagnostic, null, `${test.name}: ${JSON.stringify(result)}`);
      assert.equal(result.value ?? 'void', test.actual, test.name);
    }
  }
  console.log(`${cases.length} Wasm cases passed`);
}
