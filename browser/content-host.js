import { startLoader } from './logo-loader.js';
import { applicationDocument } from './document-source.js';
import { RascalRuntime } from './runtime-client.js';

const statusCodes = {ok:200,created:201,accepted:202,noContent:204,partialContent:206,redirect:302,
  notModified:304,badRequest:400,unauthorized:401,forbidden:403,notFound:404,rangeNotSatisfiable:416,internalError:500};

/**
 * Mount the application document. Its scripts use the Content fetch bridge.
 * An error in an event does not stop the application. `onEventError` receives the error,
 * and `null` after the next event without an error. `onError` receives the error that stops the application.
 */
export async function mountContent({ runtime, preview, target, onError, onEventError, assetBaseURL = document.baseURI, assetRoots = {} }) {
  if (!(target instanceof Element)) throw new Error('The preview target must be a DOM element.');
  if (!(await runtime.ready).interactiveContent) throw new Error('Interactive Content is disabled in this runtime.');
  const frame = document.createElement('iframe');
  // D46: allow-downloads lets salix downloadTextFile save a file. No allow-same-origin.
  frame.setAttribute('sandbox', 'allow-scripts allow-downloads');
  frame.title = preview.title || preview.applicationId;
  Object.assign(frame.style, { width:'100%', height:'100%', border:'0', display:'block' });
  const nonce = crypto.randomUUID().replaceAll('-', '');
  let port, timer, closed = false, frozen = false, started = false, eventFailed = false, active = null, lastId = 0, disposePromise;
  const queue = [];
  let resolveReady, rejectReady;
  const ready = new Promise((resolve,reject) => { resolveReady=resolve; rejectReady=reject; });
  // Boot errors can occur before the ready promise is awaited.
  ready.catch(() => {});
  function deadline(milliseconds, message) {
    clearInterval(timer);
    let remaining = milliseconds, previous = performance.now();
    let visible = false;
    timer = setInterval(() => {
      const now = performance.now();
      const current = !document.hidden && frame.getClientRects().length > 0;
      if (visible && current) remaining -= now - previous;
      previous = now; visible = current;
      if (remaining <= 0) fail(new Error(message));
    }, 250);
  }
  function send(data) { if (!closed) port?.postMessage(data); }
  function revoke() {
    if (!disposePromise) disposePromise = runtime.disposePreview(preview.handle);
    disposePromise.catch(() => {}); return disposePromise;
  }
  function detach() {
    clearInterval(timer); queue.length = 0;
    window.removeEventListener('message', handshake);
    runtime.removeEventListener?.('busychange', busyChange);
    runtime.removeEventListener?.('dispose', runtimeDisposed);
    runtime.removeEventListener?.('fatal', runtimeStopped);
    port?.close();
  }
  function fail(error) {
    if (closed) return;
    frame.title = error.message; send({type:'freeze',message:error.message,terminal:true});
    closed = true; detach(); rejectReady(error); revoke(); onError?.(error);
  }
  function runtimeDisposed() { controller.close().catch(() => {}); }
  function runtimeStopped({error}) { fail(error); }
  function busyChange() { send({type:'pause',value:runtime.busy}); pump(); }
  function response(id, result) {
    const code = statusCodes[result.status];
    if (!code) throw new Error(`The Content status ${result.status} is not supported.`);
    const headers = {...result.header};
    if (!Object.keys(headers).some(key => key.toLowerCase()==='content-type')) headers['Content-Type']=result.mimeType;
    send({type:'response',id,status:code,headers,body:result.body});
  }
  async function pump() {
    if (closed || frozen || active || runtime.busy || !queue.length) return;
    const item = active = queue.shift();
    try {
      const result = await runtime.content({op:'request',handle:preview.handle,path:item.path,parameters:item.parameters});
      if (closed) return;
      if (result.diagnostic?.kind === 'PreviewPaused') {
        queue.unshift(item); controller.freeze(result.diagnostic.message); return;
      }
      if (result.diagnostic) {
        const error = Object.assign(new Error(result.diagnostic.message),{kind:result.diagnostic.kind,diagnostic:result.diagnostic});
        if (!started || !result.retained) throw error;
        eventFailed = true; send({type:'failed',id:item.id,message:error.message}); onEventError?.(error); return;
      }
      if (!result.response || typeof result.response.body !== 'string') throw new Error('The Content response is invalid.');
      response(item.id, result.response);
      if (eventFailed) { eventFailed = false; onEventError?.(null); }
    } catch (error) {
      if (!closed) fail(error);
    } finally { active=null; pump(); }
  }
  function receive({data}) {
    if (closed) return;
    if (data.type === 'connected') {
      deadline(30000, 'The application did not become ready.');
      busyChange(); if (frozen) send({type:'freeze',message:frame.title});
    } else if (data.type === 'ready') { clearInterval(timer); started = true; resolveReady(); }
    else if (data.type === 'request') {
      if (!Number.isSafeInteger(data.id) || data.id <= lastId || typeof data.path !== 'string'
          || !data.path.startsWith(`/${preview.applicationId}/`) || !data.parameters
          || typeof data.parameters !== 'object' || Array.isArray(data.parameters)
          || Object.values(data.parameters).some(value => typeof value !== 'string')) {
        fail(new Error('The application callback request is invalid.')); return;
      }
      lastId=data.id; queue.push(data); pump();
    } else if (data.type === 'abort') {
      if (active?.id === data.id) fail(new Error('The active Content callback was aborted.'));
      else { const index=queue.findIndex(item=>item.id===data.id); if(index>=0)queue.splice(index,1); }
    } else if (data.type === 'error') fail(new Error(data.message));
  }
  function handshake(event) {
    if (closed || port || event.source!==frame.contentWindow || event.data?.type!=='content-ready' || event.data.nonce!==nonce) return;
    window.removeEventListener('message',handshake);
    const channel=new MessageChannel();port=channel.port1;port.onmessage=receive;
    frame.contentWindow.postMessage({nonce},'*',[channel.port2]);
  }
  const controller = {
    get closed() { return closed; },
    close() {
      if (!closed) { closed=true; detach(); rejectReady(new Error('The preview is closed.')); }
      frame.remove(); return revoke();
    },
    freeze(message='The preview is paused.') {
      if (closed) return; frozen=true;frame.title=message;send({type:'freeze',message});
    },
    resume() {
      if (closed) return;frozen=false;frame.title=preview.title||preview.applicationId;
      send({type:'resume'});busyChange();
    },
  };
  runtime.addEventListener?.('busychange',busyChange);
  runtime.addEventListener?.('dispose',runtimeDisposed);
  runtime.addEventListener?.('fatal',runtimeStopped);
  try {
    const result=await runtime.content({op:'request',handle:preview.handle,path:'/',parameters:{}});
    if (result.diagnostic) throw Object.assign(new Error(result.diagnostic.message),{diagnostic:result.diagnostic,kind:result.diagnostic.kind});
    const response=result.response;
    if (closed) throw new Error('The preview is closed.');
    if (!response || response.status!=='ok') throw new Error(`The Content callback returned ${response?.status||'no response'}.`);
    const mime=response.mimeType.split(';')[0].trim();let html=response.body;
    if (mime==='text/plain') { const body=document.createElement('body');body.textContent=html;html=body.outerHTML; }
    else if (mime!=='text/html') throw new Error('The document MIME type is not supported.');
    const source=applicationDocument(html,{nonce,applicationId:preview.applicationId,assetBaseURL,assetRoots});
    window.addEventListener('message',handshake);
    deadline(10000, 'The preview handshake timed out.');
    frame.srcdoc=source;target.appendChild(frame);
    await ready;return controller;
  } catch (error) { fail(error);frame.remove();throw error; }
}

/** Launch a supplied workspace without an IDE. */
export async function launchSalix({ target, wasmURL, workspace, entryModule, moduleRoots, projectRoots = {}, assetBaseURL = document.baseURI, assetRoots = {}, expression }) {
  if (!(target instanceof Element)) throw new Error('The application target must be a DOM element.');
  if (workspace && entryModule) throw new Error('Supply an editor workspace or an entry module.');
  const finishLoading = startLoader(target.querySelector(':scope > .logo-loader'));
  let runtime;
  let preview;
  let controller;
  let errorBox;
  let stopped = false;
  const previousLayout = { display: target.style.display, flexDirection: target.style.flexDirection };
  function hideError() {
    errorBox?.remove(); errorBox = null; Object.assign(target.style, previousLayout);
    const frame = target.querySelector('iframe');
    if (frame) Object.assign(frame.style, { flex: '', minHeight: '', height: '100%' });
  }
  function showError(message) {
    if (!controller) return;
    hideError();
    errorBox = document.createElement('pre');
    errorBox.setAttribute('role', 'alert');
    errorBox.textContent = message;
    Object.assign(errorBox.style, { whiteSpace: 'pre-wrap', flex: 'none', margin: '0', padding: '1rem' });
    Object.assign(target.style, { display: 'flex', flexDirection: 'column' });
    const frame = target.querySelector('iframe');
    if (frame) Object.assign(frame.style, { flex: '1', minHeight: '0', height: '0' });
    // Below the frame, the box does not move the control that the user operates.
    target.append(errorBox);
  }
  try {
    runtime = new RascalRuntime({ wasmURL, entryModule, moduleRoots, projectRoots });
    const capabilities = await runtime.ready;
    if (!capabilities.interactiveContent) throw new Error('Interactive Content is disabled in this runtime.');
    const result = await runtime.evaluate({ source: 'repl:///standalone', code: expression, workspace, captureContent: true });
    if (result.diagnostic) throw Object.assign(new Error(result.diagnostic.message), { diagnostic: result.diagnostic });
    preview = result.preview;
    if (!preview) throw new Error('The expression did not return interactive Content.');
    controller = await mountContent({ runtime, preview, target, assetBaseURL, assetRoots,
      onError(error) { stopped = true; showError(`Application stopped: ${error.message}`); },
      onEventError(error) {
        if (stopped) return;
        if (error) showError(`This action failed and was ignored: ${error.message}`); else hideError();
      } });
    await finishLoading();
    return { runtime, preview, controller, async close() {
      try { await controller.close(); } finally { hideError(); runtime.dispose(); }
    } };
  } catch (error) {
    if (preview) await runtime.disposePreview(preview.handle).catch(() => {});
    runtime?.dispose();
    await finishLoading();
    throw error;
  }
}
