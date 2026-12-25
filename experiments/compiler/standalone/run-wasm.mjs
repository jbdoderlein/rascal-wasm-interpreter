// Run a standalone Wasm program. Usage: node run-wasm.mjs PROGRAM.wasm [REPEATS]
// With REPEATS, print the best times of the compilation and of the run in milliseconds.
import { readFileSync, writeSync } from 'node:fs';

const [path, repeats] = process.argv.slice(2);
const bytes = readFileSync(path);
const best = { compile: Infinity, run: Infinity };
let status = 0;
for (let i = 0; i < Number(repeats ?? 1); i++) {
  let memory;
  const host = {
    write(stream, start, length) {
      if (!repeats) writeSync(stream, new Uint8Array(memory.buffer, start, length));
    },
    exit(value) {
      status = value;
    },
    wall_time_ms: () => Date.now(),
    monotonic_time_ms: () => performance.now(),
    random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0],
  };
  const start = performance.now();
  const module = new WebAssembly.Module(bytes);
  const compiled = performance.now();
  const { exports } = new WebAssembly.Instance(module, { host });
  memory = exports.memory;
  exports.main(0, 0);
  best.compile = Math.min(best.compile, compiled - start);
  best.run = Math.min(best.run, performance.now() - compiled);
}
if (repeats) console.log(JSON.stringify(best));
else process.exitCode = status;
