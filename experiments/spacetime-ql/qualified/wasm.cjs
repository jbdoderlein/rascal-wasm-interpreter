'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '../../..');
const runtime = new WebAssembly.Instance(new WebAssembly.Module(
  fs.readFileSync(path.join(root, 'web/rascal_wasm_interpreter.wasm'))
), {host: {read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested: () => 0}}).exports;
const encoder = new TextEncoder();
const decoder = new TextDecoder();
let checks = 0;
function evaluate(code, workspace) {
  const bytes = encoder.encode(JSON.stringify({source: 'test:///qualified-wasm', code, ...(workspace ? {workspace} : {})}));
  const pointer = runtime.repl_input_resize(bytes.length);
  new Uint8Array(runtime.memory.buffer, pointer, bytes.length).set(bytes);
  const length = runtime.repl_evaluate();
  return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), length)));
}
function ok(code, expected, workspace) {
  const result = evaluate(code, workspace);
  assert.equal(result.diagnostic, null, JSON.stringify(result));
  if (expected !== undefined) assert.equal(result.value, expected, code);
  checks++;
}
ok('data Shape = shape(int n, int extra=7);');
ok('Shape(int) f=Shape::shape;');
ok('f(3).extra;', '7');
ok('Shape::shape(4,extra=9)==shape(4,extra=9);', 'true');
ok('data Box[&T]=box(&T item);');
ok('Box::box(3)==box(3);', 'true');
ok('import Content;');
ok('Request::get("/")==get("/");', 'true');
ok('Content::content("app", Response(Request r){return response("ok");}) is content;', 'true');
ok('Content::html("x")==html("x");', 'true');
ok('Response::response("x")==response("x");', 'true');
const missing = evaluate('Content::get("/");');
assert.equal(missing.diagnostic.kind, 'UndeclaredVariable');
assert.equal(missing.diagnostic.location.source, 'test:///qualified-wasm');
assert.equal(missing.diagnostic.location.offset, 0);
assert.equal(missing.diagnostic.location.length, 12);
checks++;
runtime.repl_reset();
const modules = [
  ['Main', 'module Main import Root; import Self; import Sub; data Msg=own(); Msg(Msg) retained()=Msg::selfMessage; bool check()=Msg::selfMessage(Msg::subMessage(Msg::own()))==selfMessage(subMessage(own())); bool returned()=retained()(own())==selfMessage(own());'],
  ['Root', 'module Root data Msg=base();'],
  ['Self', 'module Self import Root; data Msg=selfMessage(Msg msg);'],
  ['Sub', 'module Sub import Root; data Msg=subMessage(Msg msg);'],
].map(([name,code]) => ({source:`workspace:///${name}.rsc`,code}));
const workspace = {active:'workspace:///Main.rsc',modules};
ok('check();', 'true', workspace);
ok('returned();', 'true', workspace);
const report = {status:'passed', checks, node:process.version};
fs.writeFileSync(path.join(__dirname, 'wasm-results.json'), JSON.stringify(report,null,2)+'\n');
console.log(JSON.stringify(report));
