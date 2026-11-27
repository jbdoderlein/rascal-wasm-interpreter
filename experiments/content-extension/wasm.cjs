'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const root = path.join(__dirname, '../..');
const bytes = fs.readFileSync('target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm');
let interrupted = () => false;
const runtime = new WebAssembly.Instance(new WebAssembly.Module(bytes), {host: {
  read_resource: () => 3,
  wall_time_ms: () => Date.now(),
  monotonic_time_ms: () => performance.now(),
  random_bytes: () => 0n,
  interrupt_requested: () => Number(interrupted()),
}}).exports;
const encoder = new TextEncoder();
const decoder = new TextDecoder();
function request(payload) {
  const bytes = encoder.encode(JSON.stringify(payload));
  const pointer = runtime.repl_input_resize(bytes.length);
  new Uint8Array(runtime.memory.buffer, pointer, bytes.length).set(bytes);
  const size = runtime.repl_evaluate();
  return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), size)));
}
function checkExtension(fixture, names) {
  runtime.repl_reset();
  const fixtures = path.join(root, 'experiments', fixture);
  const active = 'workspace:///Shell.rsc';
  const modules = [{source: active, code: 'module Shell'}];
  for (const name of names) {
    modules.push({source: `workspace:///${name}.rsc`, code: fs.readFileSync(path.join(fixtures, name + '.rsc'), 'utf8')});
  }
  const cases = require(path.join(fixtures, 'cases.json'));
  for (const test of cases) {
    if (test.freshSession) runtime.repl_reset();
    const source = `test:///repl/${test.name}`;
    const result = request({source, code: test.command, workspace: {active, modules}});
    if (test.expectedError) {
      assert.equal(result.diagnostic?.kind, test.expectedError, test.name);
      assert.equal(result.diagnostic.location.source, source, test.name);
      assert.equal(result.diagnostic.location.length, 4, test.name);
    } else {
      assert.equal(result.diagnostic, null, JSON.stringify(result));
      assert.equal(result.value ?? 'void', test.expected, test.name);
    }
  }
  return cases.length;
}

const contentExtensionCases = checkExtension('content-extension', ['ContentFacade', 'ContentChain', 'ContentImportOnly']);
const parseTreeExtensionCases = checkExtension('parsetree-extension', ['TreeFacade', 'TreeChain']);
const contentChecks = require(path.join(root, 'tests/wasm/content-runtime.cjs'))(
  request, () => runtime.repl_reset(), predicate => { interrupted = predicate; },
);
console.log(JSON.stringify({contentExtensionCases, parseTreeExtensionCases, contentChecks}));
