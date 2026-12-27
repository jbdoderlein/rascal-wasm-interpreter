import { ProjectResources } from './resource-host.js';

/** One interpreter worker and one serial request queue per interpreter session. */
export class RascalRuntime extends EventTarget {
  constructor({ wasmURL, workerURL = new URL('./runtime-worker.js', import.meta.url), preparedModules, entryModule, moduleRoots = [], projectRoots = {} }) {
    super();
    this.capabilities = null;
    this.busy = false;
    this.onBusyChange = null;
    this.onFatal = null;
    this._queue = [];
    this._active = null;
    this._nextId = 1;
    this._disposed = false;
    this._revoked = new Map();
    this.ready = new Promise((resolve, reject) => {
      this._resolveReady = resolve;
      this._rejectReady = reject;
    });
    try {
      if (!globalThis.crossOriginIsolated || typeof SharedArrayBuffer === 'undefined') {
        throw new Error('The runtime requires cross-origin isolation and SharedArrayBuffer.');
      }
      this._resources = new ProjectResources(projectRoots, globalThis.location.href);
      this._flag = new Int32Array(new SharedArrayBuffer(4));
      this._worker = new Worker(workerURL, { type: 'module' });
      this._worker.onmessage = ({ data }) => this._receive(data);
      this._worker.onerror = event => this._fatal(new Error(event.message || 'The worker failed.'));
      this._worker.onmessageerror = () => this._fatal(new Error('The worker message is invalid.'));
      this._worker.postMessage({ type: 'initialize', wasmURL: new URL(wasmURL, globalThis.location.href).href,
        interruptBuffer: this._flag.buffer,
        preparedModules: preparedModules && new URL(preparedModules, globalThis.location.href).href,entryModule,projectRoots:this._resources.roots,
        moduleRoots:moduleRoots.map(root=>{
          const url=new URL(root,globalThis.location.href);
          if (!['http:','https:'].includes(url.protocol) || url.search || url.hash) throw new Error('Module roots must be HTTP directories without a query or fragment.');
          if (!url.pathname.endsWith('/')) url.pathname+='/';
          return url.href;
        }) });
    } catch (error) {
      queueMicrotask(() => this._fatal(error));
    }
  }

  evaluate({ source, code, workspace, captureContent = false }) {
    return this._enqueue('evaluate', { source, code, workspace, captureContent });
  }

  content(request) {
    if (request.op === 'dispose') return this.disposePreview(request.handle);
    if (this._revoked.has(request.handle)) return Promise.reject(expired());
    return this._enqueue('content', request);
  }

  interrupt() {
    if (this._active && this._flag) {
      Atomics.store(this._flag, 0, 1);
      this._resources?.interrupt();
      this._worker.postMessage({type:'interrupt',id:this._active.id});
    }
  }

  disposePreview(handle) {
    if (this._revoked.has(handle)) return this._revoked.get(handle);
    const error = expired();
    this._queue = this._queue.filter(item => {
      if (item.type === 'content' && item.request.handle === handle) {
        item.reject(error);
        return false;
      }
      return true;
    });
    if (this._active?.type === 'content' && this._active.request.op === 'request'
        && this._active.request.handle === handle) {
      this.interrupt();
      this._active.reject(error);
    }
    const result = this._enqueue('content', { op: 'dispose', handle });
    this._revoked.set(handle, result);
    return result;
  }

  dispose() {
    if (this._disposed) return;
    this._stop(new Error('The runtime is disposed.'));
    this.dispatchEvent(new Event('dispose'));
  }

  _stop(error) {
    this._disposed = true;
    this._resources?.dispose();
    this._worker?.terminate();
    this._rejectReady(error);
    this._active?.reject(error);
    this._active = null;
    for (const item of this._queue.splice(0)) item.reject(error);
    this._setBusy(false);
  }

  _enqueue(type, request) {
    if (this._disposed) return Promise.reject(new Error('The runtime is disposed.'));
    return new Promise((resolve, reject) => {
      this._queue.push({ id: this._nextId++, type, request, resolve, reject });
      this._setBusy(true);
      this._pump();
    });
  }

  _pump() {
    if (!this.capabilities || this._active || this._disposed) return;
    const item = this._queue.shift();
    if (!item) { this._setBusy(false); return; }
    this._active = item;
    Atomics.store(this._flag, 0, 0);
    try {
      this._worker.postMessage({ id: item.id, type: item.type, request: item.request });
    } catch (error) { this._fatal(error); }
  }

  _receive(data) {
    if (this._disposed) return;
    if (this._resources?.receive(data, Atomics.load(this._flag, 0) !== 0)) return;
    if (data.type === 'fatal') { this._fatal(new Error(data.message)); return; }
    if (data.type === 'ready') {
      this.capabilities = Object.freeze(data.capabilities);
      this._resolveReady(this.capabilities);
      this._pump();
    } else if (data.type === 'result' && data.id === this._active?.id) {
      const item = this._active;
      this._active = null;
      item.resolve(data.result);
      this._pump();
    }
  }

  _setBusy(value) {
    if (this.busy === value) return;
    this.busy = value;
    this.dispatchEvent(new Event('busychange'));
    this.onBusyChange?.(value);
  }

  _fatal(error) {
    if (this._disposed) return;
    this._stop(error);
    this.dispatchEvent(Object.assign(new Event('fatal'), { error }));
    this.onFatal?.(error);
  }
}

function expired() {
  return Object.assign(new Error('The preview is expired.'), { kind: 'ExpiredPreview' });
}
