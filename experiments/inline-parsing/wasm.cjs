'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const resourceReader = require('../project-resources/node-host.cjs');
let interrupt = () => false;
const runtime = new WebAssembly.Instance(new WebAssembly.Module(fs.readFileSync(
  'target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm'
)), {host: {
  wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(),
  random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0],
  interrupt_requested: () => Number(interrupt()),
  read_resource: resourceReader({inline:path.join(__dirname,'fixtures')}, () => runtime),
}}).exports;
const encoder = new TextEncoder(), decoder = new TextDecoder();
function request(code, modules) {
  const payload = {source:'test:///inline-wasm', code};
  if (modules) payload.workspace = {active:modules[0].source, modules};
  const input = encoder.encode(JSON.stringify(payload));
  const pointer = runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer,pointer,input.length).set(input);
  const size = runtime.repl_evaluate();
  return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer,runtime.repl_output_ptr(),size)));
}
let checks = 0;
function value(code, expected, modules) {
  const result = request(code, modules);
  assert.equal(result.diagnostic,null,JSON.stringify(result));
  assert.equal(result.value ?? 'void',expected,code);
  checks++;
}
const modules = [{source:'workspace:///Shell.rsc',code:'module Shell'},
  ...['InlineCases','BootstrapInline'].map(name => ({source:`workspace:///${name}.rsc`,
    code:fs.readFileSync(path.join(__dirname,`${name}.rsc`),'utf8')}))];
for (const test of require('./cases.json')) {
  if (test.expectedError) {
    assert.equal(request(test.command,modules).diagnostic?.kind,test.expectedError,test.name);
    checks++;
  } else value(test.command,test.expected,modules);
}
runtime.repl_reset();
const changing = [{source:'workspace:///Changing.rsc',code:`@bootstrapParser
module Changing
syntax Module=local:"@@";
int effects=0;
bool make(){effects+=1;Module tree=[Module] "module DummyModule";return tree has header;}
int count()=effects;`}];
value('1;','1',changing);
let polls = 0;
interrupt = () => ++polls >= 50000;
assert.equal(request('make();').diagnostic?.kind,'Interrupted'); checks++;
interrupt = () => false;
value('count();','1');
value('make();','true');
value('count();','2');
request('saved=make;');
changing[0].code = changing[0].code.replace('@bootstrapParser','')
  .replace('"module DummyModule"','"@@"').replace('tree has header','tree is local');
value('make();','true',changing);
value('saved();','true');
runtime.repl_reset();
value('make();','true',changing);
assert.equal(request('saved;').diagnostic?.kind,'UndeclaredVariable'); checks++;
runtime.repl_reset();
const ambiguous = [{source:'workspace:///Ambiguous.rsc',code:'module Ambiguous syntax Amb=first:"x"|second:"x";'}];
assert.equal(request('[Amb] "x";',ambiguous).diagnostic?.kind,'Ambiguity'); checks++;
const result = {checks,scope:'19 JVM fixture observations; interruption, effects, recovery, defining grammar after reload, Reset, and explicit ambiguity rejection. No browser or full suite.'};
fs.writeFileSync(path.join(__dirname,'wasm-results.json'),JSON.stringify(result,null,2)+'\n');
console.log(result);
