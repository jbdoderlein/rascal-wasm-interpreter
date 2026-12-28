/** Connect one application document to its retained Content callback. */
export function frameBootstrap({ nonce, applicationId, callbackOrigin, assetRoots }) {
  const nativeFetch = window.fetch.bind(window);
  let port, paused = false, frozen = false, failed = false, active = null;
  let nextId = 1, loaded = false, ready = false, failureMessage;
  const pending = new Map(), queue = [];
  const prefix = `/${applicationId}/`;
  function resolveAsset(url) {
    for (const [source, target] of assetRoots) {
      const key = source.startsWith('/') ? url.origin === callbackOrigin && url.pathname.startsWith(source) ? source : null
        : url.href.startsWith(source) ? source : null;
      if (key) {
        if (source.startsWith('/')) return new URL(target + url.pathname.slice(key.length) + url.search + url.hash);
        return new URL(target + url.href.slice(key.length));
      }
    }
    return url;
  }
  function pump() {
    if (!port || paused || frozen || failed || active !== null) return;
    while (queue.length) {
      const id = queue.shift(), request = pending.get(id);
      if (!request) continue;
      active = id;
      port.postMessage({ type: 'request', id, path: request.path, parameters: request.parameters });
      break;
    }
  }
  window.fetch = async function fetch(input, options) {
    const request = new Request(input instanceof Request ? input : new URL(input, document.baseURI), options);
    const url = new URL(request.url);
    if (url.origin !== callbackOrigin || !decodeURIComponent(url.pathname).startsWith(prefix)) {
      const resolved = resolveAsset(url);
      return nativeFetch(resolved.href === url.href ? request : new Request(resolved, request));
    }
    if (failed) return Promise.reject(new Error('The Content attachment has stopped.'));
    if (request.method !== 'GET') return Promise.resolve(new Response('Content callback transport supports GET requests.', { status: 405 }));
    if (request.signal.aborted) return Promise.reject(new DOMException('The request was aborted.', 'AbortError'));
    const parameters = {};
    for (const [name, value] of url.searchParams) {
      if (Object.hasOwn(parameters, name)) return Promise.reject(new Error('Duplicate Content query parameters are not supported.'));
      Object.defineProperty(parameters, name, { value, enumerable: true });
    }
    return new Promise((resolve, reject) => {
      const id = nextId++;
      const abort = () => {
        pending.delete(id);
        if (active === id) {
          frozen = true;
          port?.postMessage({ type: 'abort', id });
        }
        reject(new DOMException('The request was aborted.', 'AbortError'));
      };
      request.signal.addEventListener('abort', abort, { once: true });
      pending.set(id, { path: decodeURIComponent(url.pathname), parameters,
        resolve, reject, cleanup: () => request.signal.removeEventListener('abort', abort) });
      queue.push(id); pump();
    });
  };
  function fail(message) {
    if (failed) return;
    failed = true; frozen = true; failureMessage = message;
    port?.postMessage({ type: 'error', message });
  }
  window.addEventListener('error', event => {
    const target = event.target;
    if (target !== window) {
      if (target?.localName === 'script' || target?.localName === 'link' && target.rel === 'stylesheet') {
        fail(`Cannot load application asset: ${target.src || target.href}`);
      }
    } else fail(event.message || 'The application script failed.');
  }, true);
  window.addEventListener('unhandledrejection', event => {
    if (!failed) fail(event.reason?.message || String(event.reason));
  });
  // The frame base is the host page, so a fragment-only link such as href="#" would load the host page in the frame.
  // In a Salix page served by the JVM, the same link stays in its document. Keep it there and run element handlers first.
  window.addEventListener('click', event => {
    const link = event.target instanceof Element ? event.target.closest('a[href]') : null;
    const href = link?.getAttribute('href');
    if (event.defaultPrevented || !href?.startsWith('#')) return;
    event.preventDefault();
    const id = decodeURIComponent(href.slice(1));
    if (id) document.getElementById(id)?.scrollIntoView();
  });
  for (const type of ['click','dblclick','input','change','keydown','keyup','mousedown','mouseup','pointerdown','pointerup','submit']) {
    window.addEventListener(type, event => {
      if (frozen || failed) { event.preventDefault(); event.stopImmediatePropagation(); }
    }, true);
  }
  function reportReady() {
    if (ready || failed || !loaded || !port) return;
    // Salix applies its first patch after the init fetch and its promise callbacks.
    if (pending.size || window.$salix?.renderRequested) {
      requestAnimationFrame(reportReady); return;
    }
    ready = true;
    port.postMessage({ type: 'ready' });
  }
  window.addEventListener('load', () => { loaded = true; requestAnimationFrame(reportReady); }, { once: true });
  window.addEventListener('pagehide', () => {
    for (const item of pending.values()) item.cleanup();
    pending.clear(); queue.length = 0; port?.close();
  }, { once: true });
  function receive({ data }) {
    if (failed) return;
    switch (data.type) {
      case 'response': {
        const item = pending.get(data.id);
        if (!item) return;
        pending.delete(data.id); item.cleanup(); active = null;
        try {
          const body = [204, 304].includes(data.status) ? null : data.body;
          item.resolve(new Response(body, { status: data.status, headers: data.headers }));
        } catch (error) { item.reject(error); }
        pump(); reportReady(); break;
      }
      case 'failed': {
        const item = pending.get(data.id);
        if (!item) return;
        pending.delete(data.id); item.cleanup(); active = null;
        if (window.$salix && item.path === `${prefix}msg`) {
          // Salix keeps its last model and view. Its client replaces the document after an error
          // reply. Leave the request without a reply, and let the client send the next event.
          window.$salix.renderRequested = false;
          requestAnimationFrame(() => window.$salix.doSome());
        } else item.resolve(new Response(data.message, { status: 404 }));
        pump(); break;
      }
      case 'pause': paused = data.value; pump(); break;
      case 'freeze':
        frozen = true; if(document.body)document.body.title = data.message;
        if (data.terminal) {
          failed = true;
          // A failed callback returned no Content response. Release the stopped bridge roots.
          for (const item of pending.values()) item.cleanup();
          pending.clear(); queue.length=0;active=null;
        }
        break;
      case 'resume': frozen = false; document.body?.removeAttribute('title'); pump(); break;
      default: fail('The frame transport operation is invalid.');
    }
  }
  function connect(event) {
    if (port || event.source !== parent || event.data?.nonce !== nonce || event.ports.length !== 1) return;
    window.removeEventListener('message', connect);
    port = event.ports[0]; port.onmessage = receive;
    port.postMessage({ type: 'connected' });
    if (failed) port.postMessage({ type: 'error', message: failureMessage });
    else { pump(); reportReady(); }
  }
  window.addEventListener('message', connect);
  parent.postMessage({ type: 'content-ready', nonce }, '*');
}
