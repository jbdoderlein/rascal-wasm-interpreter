const encoder = new TextEncoder();
const decoder = new TextDecoder();
let runtime = null;
let initializing = false;

function fatal(error) {
  runtime = null;
  self.postMessage({ type: 'fatal', message: error instanceof Error ? error.message : String(error) });
}

self.onmessage = ({ data }) => {
  if (data.type === 'initialize') {
    if (initializing) return;
    initializing = true;
    initialize(data.interruptBuffer).catch(fatal);
    return;
  }
  if (data.type !== 'evaluate' || runtime === null) return;
  try {
    const input = encoder.encode(JSON.stringify({ source: data.source, code: data.code }));
    const inputPtr = runtime.repl_input_resize(input.length);
    new Uint8Array(runtime.memory.buffer, inputPtr, input.length).set(input);
    const outputLength = runtime.repl_evaluate();
    const outputPtr = runtime.repl_output_ptr();
    const output = new Uint8Array(runtime.memory.buffer, outputPtr, outputLength).slice();
    const result = JSON.parse(decoder.decode(output));
    self.postMessage({ id: data.id, type: 'result', result });
  } catch (error) {
    fatal(error);
  }
};

async function initialize(interruptBuffer) {
  if (!(interruptBuffer instanceof SharedArrayBuffer) || interruptBuffer.byteLength !== 4) {
    throw new Error('Initialization requires a shared interrupt buffer of 4 bytes.');
  }
  const flag = new Int32Array(interruptBuffer);
  const response = await fetch('./rascal_wasm_interpreter.wasm');
  if (!response.ok) throw new Error(`Wasm load failed: HTTP ${response.status}.`);
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer(), {
    host: { read_resource:()=>3, wall_time_ms: () => Date.now(), monotonic_time_ms: () => performance.now(), random_bytes: () => crypto.getRandomValues(new BigUint64Array(1))[0], interrupt_requested: () => Atomics.load(flag, 0) },
  });
  const exports = instance.exports;
  if (!(exports.memory instanceof WebAssembly.Memory)) throw new Error('The Wasm memory export is missing.');
  for (const name of ['repl_input_resize', 'repl_evaluate', 'repl_output_ptr', 'repl_reset']) {
    if (typeof exports[name] !== 'function') throw new Error(`The Wasm export ${name} is missing.`);
  }
  runtime = exports;
  self.postMessage({ type: 'ready' });
}

