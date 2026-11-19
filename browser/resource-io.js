import { CAPACITY, HEADER_BYTES, MAX_BYTES, TIMEOUT_MS, STATE, LENGTH, STATUS,
  EMPTY, DATA, DONE, CANCELED, FAILED, OK, NOT_FOUND, IO, UNSUPPORTED, LIMIT,
  resourceURL } from './resource-protocol.js';

const encoder = new TextEncoder();
const active = new Map();
let roots;

async function serve({ id, uri, buffer }) {
  const header = new Int32Array(buffer, 0, 3);
  const payload = new Uint8Array(buffer, HEADER_BYTES);
  const controller = new AbortController();
  active.set(id, controller);
  const deadline = performance.now() + TIMEOUT_MS;
  const timer = setTimeout(() => controller.abort(), TIMEOUT_MS);
  let reader;
  const live = () => !controller.signal.aborted && ![CANCELED, FAILED].includes(Atomics.load(header, STATE));
  async function empty() {
    while (live() && Atomics.load(header, STATE) !== EMPTY && performance.now() < deadline) {
      // Keep this worker available for direct abort messages from the main thread.
      await new Promise(resolve => setTimeout(resolve, 4));
    }
    if (!live() || performance.now() >= deadline) throw new Error('The resource read stopped.');
  }
  function publish(state) {
    if (Atomics.compareExchange(header, STATE, EMPTY, state) !== EMPTY) throw new Error('The resource read stopped.');
    Atomics.notify(header, STATE);
  }
  async function finish(status, message = '') {
    await empty();
    const bytes = encoder.encode(message);
    payload.set(bytes);
    Atomics.store(header, LENGTH, bytes.length);
    Atomics.store(header, STATUS, status);
    publish(DONE);
  }
  try {
    let url;
    try { url = resourceURL(uri, roots); }
    catch { await finish(UNSUPPORTED, 'The project resource URI is not supported.'); return; }
    const response = await fetch(url, { signal: controller.signal, cache: 'no-store', redirect: 'error' });
    reader = response.body?.getReader();
    if (response.status === 404) { await finish(NOT_FOUND); return; }
    if (!response.ok) { await finish(IO, `The resource request returned HTTP ${response.status}.`); return; }
    const declared = response.headers.get('content-length');
    if (declared !== null && Number(declared) > MAX_BYTES) {
      await finish(LIMIT, 'The resource exceeds 8 MiB.'); return;
    }
    let total = 0;
    while (reader) {
      const { value, done } = await reader.read();
      if (done) break;
      total += value.length;
      if (total > MAX_BYTES) { await finish(LIMIT, 'The resource exceeds 8 MiB.'); return; }
      for (let offset = 0; offset < value.length; offset += CAPACITY) {
        await empty();
        const piece = value.subarray(offset, offset + CAPACITY);
        payload.set(piece);
        Atomics.store(header, LENGTH, piece.length);
        publish(DATA);
      }
    }
    await finish(OK);
  } catch {
    // Main-thread cancellation and failure states cannot be replaced by completion.
    if (live() && performance.now() < deadline) {
      try { await finish(IO, 'The resource fetch failed.'); } catch { /* The read stopped. */ }
    } else {
      for (;;) {
        const state = Atomics.load(header, STATE);
        if ([CANCELED, FAILED].includes(state)) break;
        if (Atomics.compareExchange(header, STATE, state, FAILED) === state) break;
      }
      Atomics.notify(header, STATE);
    }
  } finally {
    clearTimeout(timer);
    controller.abort();
    await reader?.cancel().catch(() => {});
    active.delete(id);
  }
}

self.onmessage = ({ data }) => {
  if (data.type === 'initialize') {
    roots = data.projectRoots;
    self.postMessage({ type: 'ready' });
  } else if (data.type === 'cancel') {
    active.get(data.id)?.abort();
  } else if (data.type === 'read' && roots) {
    void serve(data);
  }
};
