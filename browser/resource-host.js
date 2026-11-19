import { CAPACITY, HEADER_BYTES, MAX_BYTES, TIMEOUT_MS, STATE, LENGTH, STATUS,
  EMPTY, DATA, DONE, CANCELED, FAILED, OK, NOT_FOUND, IO, UNSUPPORTED, INTERRUPTED, LIMIT,
  resourceURL, resolveProjectRoots } from './resource-protocol.js';

/** Own the IO worker so cancellation does not depend on the interpreter event loop. */
export class ProjectResources {
  constructor(projectRoots, base) {
    this.roots = resolveProjectRoots(projectRoots, base);
    this.reads = new Map();
    this.ready = false;
    this.failed = false;
    if (!Object.keys(this.roots).length) return;
    try {
      this.worker = new Worker(new URL('./resource-io.js', import.meta.url), { type: 'module' });
      this.worker.onmessage = ({ data }) => {
        if (data.type !== 'ready' || this.failed || this.ready) return;
        this.ready = true;
        clearTimeout(this.startupTimer);
        for (const read of this.reads.values()) this.send(read);
      };
      this.worker.onerror = event => { event.preventDefault(); this.fail(); };
      this.worker.onmessageerror = () => this.fail();
      this.startupTimer = setTimeout(() => this.fail(), 5000);
      this.worker.postMessage({ type: 'initialize', projectRoots: this.roots });
    } catch { this.fail(); }
  }

  receive(data, interrupted) {
    if (data.type === 'resource-finished') {
      const read = this.reads.get(data.id);
      if (read) this.release(read);
      return true;
    }
    if (data.type !== 'resource-read') return false;
    if (!(data.buffer instanceof SharedArrayBuffer) || data.buffer.byteLength !== HEADER_BYTES + CAPACITY) return true;
    const read = { id: data.id, uri: data.uri, buffer: data.buffer, header: new Int32Array(data.buffer, 0, 3) };
    this.reads.set(read.id, read);
    read.timer = setTimeout(() => this.stop(read, FAILED), TIMEOUT_MS);
    if (interrupted || Atomics.load(read.header, STATE) === CANCELED) this.stop(read, CANCELED);
    else if (this.failed || !this.worker) this.stop(read, FAILED);
    else if (this.ready) this.send(read);
    return true;
  }

  send(read) {
    if ([CANCELED, FAILED].includes(Atomics.load(read.header, STATE))) return;
    try { this.worker.postMessage({ type: 'read', id: read.id, uri: read.uri, buffer: read.buffer }); }
    catch { this.fail(); }
  }

  stop(read, state) {
    clearTimeout(read.timer);
    for (;;) {
      const current = Atomics.load(read.header, STATE);
      if (current === CANCELED) break;
      if (Atomics.compareExchange(read.header, STATE, current, state) === current) break;
    }
    Atomics.notify(read.header, STATE);
    try { this.worker?.postMessage({ type: 'cancel', id: read.id }); }
    catch { this.fail(); }
  }

  release(read) {
    this.stop(read, CANCELED);
    this.reads.delete(read.id);
  }

  interrupt() {
    for (const read of this.reads.values()) this.stop(read, CANCELED);
  }

  fail() {
    if (this.failed) return;
    this.failed = true;
    clearTimeout(this.startupTimer);
    this.worker?.terminate();
    this.worker = null;
    for (const read of this.reads.values()) {
      if (Atomics.load(read.header, STATE) !== CANCELED) this.stop(read, FAILED);
    }
  }

  dispose() {
    this.interrupt();
    this.reads.clear();
    clearTimeout(this.startupTimer);
    this.worker?.terminate();
    this.worker = null;
    this.failed = true;
  }
}

const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });

/** Read on the current Wasm stack. Only this worker blocks. */
export function createResourceReader({ exports, flag, roots, post }) {
  let nextId = 1;
  return (uriPtr, uriLen) => {
    const runtime = exports();
    function result(status, bytes = new Uint8Array()) {
      let pointer = runtime.resource_result_resize(bytes.length);
      if (pointer === 0) {
        status = LIMIT;
        bytes = encoder.encode('The resource result buffer is unavailable.');
        pointer = runtime.resource_result_resize(bytes.length);
        if (pointer === 0) return status;
      }
      // The resize operation can grow Wasm memory.
      new Uint8Array(runtime.memory.buffer, pointer, bytes.length).set(bytes);
      return status;
    }
    const error = (status, message) => result(status, encoder.encode(message));
    if (Atomics.load(flag, 0)) return result(INTERRUPTED);
    let uri;
    try {
      uri = decoder.decode(new Uint8Array(runtime.memory.buffer, uriPtr, uriLen));
      resourceURL(uri, roots);
    } catch {
      return error(UNSUPPORTED, 'The project resource URI is not supported.');
    }
    const id = nextId++;
    const buffer = new SharedArrayBuffer(HEADER_BYTES + CAPACITY);
    const header = new Int32Array(buffer, 0, 3);
    const payload = new Uint8Array(buffer, HEADER_BYTES);
    const deadline = performance.now() + TIMEOUT_MS;
    const bytes = new Uint8Array(MAX_BYTES);
    let total = 0;
    function stop(status, message) {
      Atomics.store(header, STATE, CANCELED);
      Atomics.notify(header, STATE);
      return message ? error(status, message) : result(status);
    }
    try {
      post({ type: 'resource-read', id, uri, buffer });
      for (;;) {
        const state = Atomics.load(header, STATE);
        if (Atomics.load(flag, 0) || state === CANCELED) return stop(INTERRUPTED);
        if (performance.now() >= deadline) return stop(IO, 'The resource read timed out.');
        if (state === FAILED) return stop(IO, 'The resource IO operation failed.');
        if (state === EMPTY) {
          Atomics.wait(header, STATE, EMPTY, Math.min(25, Math.max(1, deadline - performance.now())));
          continue;
        }
        const length = Atomics.load(header, LENGTH);
        if (length < 0 || length > CAPACITY) return stop(IO, 'The resource response is invalid.');
        if (state === DATA) {
          if (!length) return stop(IO, 'The resource chunk is empty.');
          if (total + length > MAX_BYTES) return stop(LIMIT, 'The resource exceeds 8 MiB.');
          bytes.set(payload.subarray(0, length), total);
          total += length;
          Atomics.compareExchange(header, STATE, DATA, EMPTY);
          Atomics.notify(header, STATE);
          continue;
        }
        if (state !== DONE) return stop(IO, 'The resource channel state is invalid.');
        const status = Atomics.load(header, STATUS);
        if (![OK, NOT_FOUND, IO, UNSUPPORTED, INTERRUPTED, LIMIT].includes(status)) {
          return stop(IO, 'The resource status is invalid.');
        }
        const output = status === OK ? bytes.subarray(0, total) : payload.slice(0, length);
        if (Atomics.load(flag, 0) || Atomics.load(header, STATE) === CANCELED) return stop(INTERRUPTED);
        return result(status, output);
      }
    } catch {
      return stop(IO, 'The resource read failed.');
    } finally {
      post({ type: 'resource-finished', id });
    }
  };
}
