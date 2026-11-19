import {CAPACITY, HEADER_BYTES, EMPTY, DATA, DONE, HTTP, FAILED, CANCELED,
  STATE, LENGTH, STATUS, CHUNKS} from './protocol.js';

let port, flag;
const session = {before: 0, after: 0};

// This synchronous JavaScript call stands in for a Wasm host import.
function read(id, url) {
  const buffer = new SharedArrayBuffer(HEADER_BYTES + CAPACITY);
  const header = new Int32Array(buffer, 0, 4);
  const payload = new Uint8Array(buffer, HEADER_BYTES);
  const parts = [];
  let total = 0;
  const deadline = performance.now() + 8000;
  postMessage({type: 'waiting', id, buffer});
  port.postMessage({id, url, buffer});
  for (;;) {
    if (Atomics.load(flag, 0) || Atomics.load(header, STATE) === CANCELED) throw Error('Interrupted');
    if (performance.now() > deadline) {
      Atomics.store(header, STATE, CANCELED);
      Atomics.notify(header, STATE);
      postMessage({type: 'timeout', id});
      throw Error('Timeout');
    }
    const state = Atomics.load(header, STATE);
    if (state === EMPTY) { Atomics.wait(header, STATE, EMPTY, 50); continue; }
    if (state === DATA) {
      const length = Atomics.load(header, LENGTH);
      if (length < 1 || length > CAPACITY || total + length > 2 * 1024 * 1024) throw Error('SizeLimit');
      parts.push(payload.slice(0, length));
      total += length;
      if (parts.length === 1) postMessage({type: 'first-chunk', id, length});
      Atomics.compareExchange(header, STATE, DATA, EMPTY);
      Atomics.notify(header, STATE);
      continue;
    }
    if (state === HTTP) throw Error(`HTTP${Atomics.load(header, STATUS)}`);
    if (state === FAILED) throw Error('FetchFailed');
    if (state !== DONE) throw Error('InvalidState');
    if (Atomics.load(flag, 0)) throw Error('Interrupted');
    const bytes = new Uint8Array(total);
    let offset = 0;
    for (const part of parts) { bytes.set(part, offset); offset += part.length; }
    return {bytes, chunks: Atomics.load(header, CHUNKS), sharedBytes: buffer.byteLength};
  }
}

onmessage = ({data}) => {
  if (data.type === 'init') {
    port = data.port;
    flag = new Int32Array(data.interrupt);
    postMessage({type: 'ready'});
    return;
  }
  const started = performance.now();
  session.before++;
  // A local value must survive the blocking call on this same stack.
  const local = {id: data.id, value: session.before * 17};
  try {
    const result = read(data.id, data.url);
    session.after++;
    postMessage({type: 'result', id: data.id, ...result, local,
      session: {...session}, elapsedMs: performance.now() - started}, [result.bytes.buffer]);
  } catch (error) {
    postMessage({type: 'cancel-io', id: data.id});
    postMessage({type: 'result', id: data.id, error: error.message, local,
      session: {...session}, elapsedMs: performance.now() - started});
  }
};
