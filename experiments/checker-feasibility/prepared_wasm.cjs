'use strict';
// D58: compare checker startup from source and from prepared modules in Wasm.
// Usage: node prepared_wasm.cjs WASM CHECKER_DIRECTORY source|prepared [MODULE_FILE]
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');

const [wasmPath, directory, mode, only] = process.argv.slice(2);
const encoder = new TextEncoder();
const decoder = new TextDecoder();

const large = count => ['module Large', 'import List;', 'data Shape = circle(int radius) | square(int side);',
  ...Array.from({length: count}, (_, i) => `int f${i}(Shape s, list[int] xs) {\n  int total = ${i};\n  for (x <- xs, x > 0) total += x;\n  if (circle(r) := s) return total + r + size(xs);\n  switch (s) { case square(n): return n; }\n  return ${i > 0 ? `f${i - 1}(s, xs)` : 'total'};\n}`),
  ''].join('\n');

const cases = {
  valid: 'module Main\nimport Map;\npublic set[int] keys(map[int,str] input) = domain(input);\n',
  invalid: 'module Main\nimport Map;\nint f()="oops";\n',
  large10: large(10).replace('module Large', 'module Main'),
};

async function main() {
  let runtime;
  const bytes = () => new Uint8Array(runtime.memory.buffer);
  const readResource = (pointer, length) => {
    const uri = decoder.decode(bytes().slice(pointer, pointer + length));
    const file = path.join(directory, 'models', uri.replace('project://checker-models/', ''));
    const found = fs.existsSync(file);
    const data = found ? fs.readFileSync(file) : new Uint8Array();
    const target = runtime.resource_result_resize(data.length) >>> 0;
    bytes().set(data, target);
    return found ? 0 : 1;
  };
  const {instance} = await WebAssembly.instantiate(fs.readFileSync(wasmPath), {host: {
    wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(),
    random_bytes: () => crypto.randomBytes(8).readBigUInt64LE(), interrupt_requested: () => 0,
    read_resource: readResource,
  }});
  runtime = instance.exports;
  const call = (name, input) => {
    const pointer = runtime.repl_input_resize(input.length) >>> 0;
    bytes().set(input, pointer);
    const length = runtime[name]();
    const output = runtime.repl_output_ptr() >>> 0;
    return JSON.parse(decoder.decode(bytes().slice(output, output + length)));
  };
  const workspace = JSON.parse(fs.readFileSync(path.join(directory, 'workspace.json'), 'utf8'));
  const evaluate = code => {
    const result = call('repl_evaluate', encoder.encode(JSON.stringify({source: 'checker:///saved-module', code, workspace})));
    if (result.diagnostic) throw new Error(JSON.stringify(result.diagnostic));
    return result;
  };
  const report = {mode};
  const time = (name, job) => {
    const start = performance.now();
    const value = job();
    report[name] = Math.round(performance.now() - start);
    console.error(name, report[name]);
    return value;
  };
  if (mode === 'prepared') {
    const artifact = fs.readFileSync(path.join(directory, 'modules.prepared'));
    const {error} = time('decodeMs', () => call('module_load_prepared', artifact));
    if (error) throw new Error(error);
  }
  time('startupMs', () => evaluate('true;'));
  if (only) {
    for (const name of Object.keys(cases)) delete cases[name];
    cases.only = fs.readFileSync(only, 'utf8');
  }
  const outputs = {};
  for (const [name, source] of Object.entries(cases)) {
    for (const run of name.startsWith('large') ? ['first'] : ['first', 'second']) {
      const code = `checkSavedModule("Main", ("Main":${JSON.stringify(source).replace(/[<>]/g, c => '\\' + c)}));`;
      const output = time(`${name}_${run}Ms`, () => evaluate(code)).output.trimEnd().split('\n').at(-1);
      outputs[name] = JSON.parse(output);
    }
  }
  report.diagnostics = Object.fromEntries(Object.entries(outputs).map(([name, o]) => [name, o.diagnostics?.map(d => d.message)]));
  report.outputSha256 = crypto.createHash('sha256').update(JSON.stringify(outputs)).digest('hex');
  report.memoryMiB = Math.round(runtime.memory.buffer.byteLength / 1048576);
  console.log(JSON.stringify(report));
}

main().catch(error => { console.error(error.stack || error); process.exitCode = 1; });
