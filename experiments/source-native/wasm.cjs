'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '../..');
const bytes = fs.readFileSync(path.join(root, 'web/rascal_wasm_interpreter.wasm'));
let interrupt=()=>false;
const runtime = new WebAssembly.Instance(new WebAssembly.Module(bytes), {
  host: {read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested: () => Number(interrupt())},
}).exports;
const encoder = new TextEncoder(), decoder = new TextDecoder();
const active = 'test:///Main.rsc';
const workspace = {active, modules: [{source: active, code: 'module Main'}]};
const cases = JSON.parse(fs.readFileSync(path.join(__dirname, 'cases.json')));
const observations = [];
function request(code,source='test:///source-native') {
  const input = encoder.encode(JSON.stringify({source, code, workspace}));
  const pointer = runtime.repl_input_resize(input.length);
  new Uint8Array(runtime.memory.buffer, pointer, input.length).set(input);
  const length = runtime.repl_evaluate();
  return JSON.parse(decoder.decode(new Uint8Array(runtime.memory.buffer, runtime.repl_output_ptr(), length)));
}
for (const test of cases) {
  if (test.freshSession) runtime.repl_reset();
  const source = `test:///${test.name}`;
  const result = request(test.command,source);
  if (test.expectedError) {
    assert.equal(result.diagnostic?.kind, test.expectedError, test.name);
    assert.equal(result.diagnostic.location.source, source, test.name);
  } else {
    assert.equal(result.diagnostic, null, `${test.name}: ${JSON.stringify(result)}`);
    assert.equal(result.value ?? 'void', test.expected, test.name);
  }
  observations.push({name: test.name, passed: true});
}
runtime.repl_reset();
const fixture=fs.readFileSync(path.join(__dirname,'fixtures/Graph.rsc'),'utf8');
workspace.modules=[{source:active,code:'module Main import analysis::graphs::Graph;'},
  {source:'test:///Graph.rsc',code:fixture}];
assert.equal(request('import analysis::graphs::Graph;').output,'init\n');
assert.equal(request('int kept=7;').diagnostic,null);
assert.equal(request('list[int](rel[int,int],int,int) saved=marked;').diagnostic,null);
for(const [from,to] of [['org.rascalmpl.library.Prelude','unknown.Class'],['java list[&T]','java set[&T]']]) {
  workspace.modules[1].code=fixture.replace(from,to);
  const result=request('kept=99;');
  assert.equal(result.diagnostic?.kind,'UnsupportedOperation');
  assert.equal(result.diagnostic.location.source,'test:///Graph.rsc');
  assert.equal(result.output,'');
  workspace.modules[1].code=fixture;
  assert.equal(request('kept;').value,'7');
}
workspace.modules[1].code=fixture.replace('return 3;','return 4;');
assert.equal(request('marked({<1,2>},1,2)==[1,2,4] && saved({<1,2>},1,2)==[1,2,3];').value,'true');
assert.equal(request('rel[int,int] edges={<0,1>};').diagnostic,null);
let polls=0;interrupt=()=>{polls++;return false;};
assert.equal(request('shortestPathPair(edges,0,9999);').value,'[]');
const baseline=polls;interrupt=()=>false;
assert.equal(request('edges={<x,x+1>|x<-[0..1000]};').diagnostic,null);
polls=0;interrupt=()=>++polls>baseline+5000;
assert.equal(request('shortestPathPair(edges,0,9999);').diagnostic?.kind,'Interrupted');
interrupt=()=>false;
assert.equal(request('kept==7 && edges=={<x,x+1>|x<-[0..1000]};').value,'true');
runtime.repl_reset();
assert.equal(request('saved({<1,2>},1,2);').diagnostic?.kind,'UndeclaredVariable');
fs.writeFileSync(path.join(__dirname, 'wasm-results.json'), JSON.stringify({bytes: bytes.length, observations,
  failedReload:'passed',retainedScope:'passed',interruption:'passed',reset:'passed'}, null, 2) + '\n');
console.log(`${observations.length} Wasm checks passed.`);
