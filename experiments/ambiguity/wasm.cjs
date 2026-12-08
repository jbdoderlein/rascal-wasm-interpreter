'use strict';
// Run the ambiguity JVM cases, option errors, and interruption with the production Wasm binary.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
let interrupt = () => false;
const runtime = new WebAssembly.Instance(new WebAssembly.Module(fs.readFileSync(
  'target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm'
)), {host: {
  wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(),
  random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0],
  interrupt_requested: () => Number(interrupt()),
  read_resource: () => -1,
}}).exports;
const encoder = new TextEncoder(), decoder = new TextDecoder();
const modules = [{source: 'workspace:///Shell.rsc', code: 'module Shell'},
  {source: 'workspace:///AmbCases.rsc', code: fs.readFileSync(path.join(__dirname, 'AmbCases.rsc'), 'utf8')}];
function request(code) {
  const input = encoder.encode(JSON.stringify({source: 'test:///ambiguity-wasm', code,
    workspace: {active: modules[0].source, modules}}));
  const pointer = runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer, pointer, input.length).set(input);
  const size = runtime.repl_evaluate();
  return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), size)));
}
let checks = 0;
function value(code, expected) {
  const result = request(code);
  assert.equal(result.diagnostic, null, `${code}: ${JSON.stringify(result.diagnostic)}`);
  assert.equal(result.value ?? 'void', expected, code);
  checks++;
}
for (const test of require('./cases.json')) value(test.command, test.expected);
value('import ParseTree;', 'void');
value('E(value,loc) forest = parser(#E, allowAmbiguity=true);', 'E(value,loc);');
value('E(value,loc) pruned = parser(#E, allowAmbiguity=true, maxAmbDepth=0);', 'E(value,loc);');
value('amb({_,_}) := forest("1-2-3", |test:///input|, allowAmbiguity=false);', 'true');
value('!(amb(_) := pruned("1-2-3", |test:///input|));', 'true');
value('parse(#E, "1", allowRecovery=true) == parse(#E, "1");', 'true');
value('parse(#E, "1", unknown=true) == parse(#E, "1");', 'true');
for (const [code, kind] of [
  ['parse(#E, "!", allowRecovery=true);', 'ParseError'],
  ['parse(#E, "!", allowRecovery=true, maxRecoveryAttempts=0);', 'ParseError'],
  ['parse(#E, "1-!", allowRecovery=true, maxRecoveryTokens=0);', 'ParseError'],
  ['parser(#E, maxAmbDepth=2147483648);', 'Java'],
]) {
  assert.equal(request(code).diagnostic?.kind, kind, code);
  checks++;
}
const deep = 'depth(parse(#E, "1-2-3-4-5-6-7", allowAmbiguity=true, maxAmbDepth=-1));';
let polls = 0;
interrupt = () => ++polls >= 2000;
assert.equal(request(deep).diagnostic?.kind, 'Interrupted'); checks++;
interrupt = () => false;
value(deep, '5');
runtime.repl_reset();
value('import lang::rascal::tests::concrete::recovery::BasicRecoveryTests;', 'void');
for (const name of ['basicOk', 'abx', 'axc']) {
  value(`${name}();`, 'true');
}
runtime.repl_reset();
value('import lang::rascal::tests::concrete::recovery::NonAsciiTest;', 'void');
value('nonAsciiError();', 'true');
console.log(JSON.stringify({checks}));
