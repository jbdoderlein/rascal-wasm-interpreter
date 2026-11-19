import {CAPACITY, HEADER_BYTES, EMPTY, DATA, DONE, HTTP, FAILED, CANCELED,
  STATE, LENGTH, STATUS, CHUNKS} from './protocol.js';

const active = new Map();

async function serve(request) {
  const {id, url, buffer} = request;
  const header = new Int32Array(buffer, 0, 4);
  const payload = new Uint8Array(buffer, HEADER_BYTES);
  const controller = new AbortController();
  active.set(id, {controller, header});
  const timer = setTimeout(() => controller.abort(), 8000);
  const live = () => !controller.signal.aborted && Atomics.load(header, STATE) !== CANCELED;
  async function empty() {
    while (live() && Atomics.load(header, STATE) !== EMPTY) {
      await Atomics.waitAsync(header, STATE, DATA, 50).value;
    }
    if (!live()) throw Error('Canceled');
  }
  function publish(state) {
    const accepted = Atomics.compareExchange(header, STATE, EMPTY, state) === EMPTY;
    Atomics.notify(header, STATE);
    return accepted;
  }
  try {
    const response = await fetch(url, {signal: controller.signal, cache: 'no-store'});
    postMessage({type: 'headers', id, status: response.status});
    if (!response.ok) {
      Atomics.store(header, STATUS, response.status);
      publish(HTTP);
      await response.body?.cancel();
      return;
    }
    const reader = response.body.getReader();
    for (;;) {
      const {value, done} = await reader.read();
      if (done) break;
      for (let offset = 0; offset < value.length; offset += CAPACITY) {
        await empty();
        const piece = value.subarray(offset, offset + CAPACITY);
        payload.set(piece);
        Atomics.store(header, LENGTH, piece.length);
        Atomics.add(header, CHUNKS, 1);
        if (!publish(DATA)) throw Error('Canceled');
      }
    }
    await empty();
    publish(DONE);
  } catch (error) {
    if (controller.signal.aborted || Atomics.load(header, STATE) === CANCELED) {
      postMessage({type: 'aborted', id, signalAborted: controller.signal.aborted});
      // Inject a completion after cancellation. It must fail during the next read.
      setTimeout(() => {
        const accepted = publish(DONE);
        postMessage({type: 'late', id, accepted});
      }, 150);
    } else {
      await empty();
      publish(FAILED);
      postMessage({type: 'fetch-error', id, message: error.message});
    }
  } finally {
    clearTimeout(timer);
    active.delete(id);
  }
}

onmessage = ({data}) => {
  if (data.type === 'init') {
    data.port.onmessage = ({data}) => { void serve(data); };
    postMessage({type: 'ready'});
  } else if (data.type === 'cancel') {
    active.get(data.id)?.controller.abort();
    postMessage({type: 'cancel-received', id: data.id});
  }
};
