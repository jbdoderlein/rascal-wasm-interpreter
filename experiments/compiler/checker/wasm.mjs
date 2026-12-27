// Check cases in one session of a Wasm runtime. See README.md.
//
// Usage: node wasm.mjs DIRECTORY RUNTIME.wasm CASE.json...
// DIRECTORY is the output `wasm` of prepare.py. RUNTIME.wasm is the interpreter or the compiled
// CheckerApplication.rsc. The output has the format of CheckerProgram.rsc with `--time`.

import fs from 'node:fs';
import path from 'node:path';

const [directory, file, ...cases] = process.argv.slice(2);
const encoder = new TextEncoder();
const decoder = new TextDecoder();
const milliseconds = start => (performance.now() - start).toFixed(2);

let start = performance.now();
const program = new WebAssembly.Module(fs.readFileSync(file));
console.error(`compile: ${milliseconds(start)} ms`);
start = performance.now();
const { exports } = new WebAssembly.Instance(program, { host: {
  wall_time_ms: () => Date.now(),
  monotonic_time_ms: () => performance.now(),
  random_bytes: () => 1n,
  interrupt_requested: () => 0,
  read_resource(pointer, length) {
    const { host, pathname } = new URL(decoder.decode(view(pointer, length)));
    const model = path.join(directory, 'models', pathname);
    if (host !== 'checker-models' || !fs.existsSync(model)) return 1;
    const bytes = fs.readFileSync(model);
    view(exports.resource_result_resize(bytes.length), bytes.length).set(bytes);
    return 0;
  },
} });
function view(pointer, length) {
  return new Uint8Array(exports.memory.buffer, pointer, length);
}
function call(operation, input) {
  const bytes = typeof input === 'string' ? encoder.encode(input) : input;
  view(exports.repl_input_resize(bytes.length), bytes.length).set(bytes);
  const length = exports[operation]();
  return JSON.parse(decoder.decode(view(exports.repl_output_ptr(), length)));
}

const interpreter = 'module_load_prepared' in exports;
let workspace;
if (interpreter) {
  const { error } = call('module_load_prepared', fs.readFileSync(path.join(directory, 'modules.prepared')));
  if (error) throw new Error(error);
  workspace = JSON.parse(fs.readFileSync(path.join(directory, 'workspace.json'), 'utf8'));
}
/** The handle of a new application. */
function open() {
  const { preview, diagnostic } = call('repl_evaluate', JSON.stringify({
    source: 'repl:///checker', code: 'checkerApplication()', workspace, captureContent: true,
  }));
  if (!preview) throw new Error(JSON.stringify(diagnostic));
  return preview.handle;
}
let handle = open();
console.error(`start: ${milliseconds(start)} ms`);
for (const name of cases) {
  const [entry, sources] = JSON.parse(fs.readFileSync(name, 'utf8'));
  start = performance.now();
  const { output, diagnostic } = call('content_request', JSON.stringify({
    op: 'request', handle, path: `/${entry}`, parameters: sources,
  }));
  const time = Math.round((performance.now() - start) * 1e6);
  process.stdout.write(output);
  if (diagnostic) {
    console.log(`diagnostic: ${JSON.stringify(diagnostic)}`);
    handle = open(); // An error ends the application.
  }
  console.log(`nanoseconds: ${time}`);
}
console.error(`memory: ${(exports.memory.buffer.byteLength / 1e6).toFixed(1)} MB`);
