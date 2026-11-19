// Focused browser checks. These checks do not build or execute the Rust runtime.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const { chromium } = require('../betterrascal/node_modules/playwright');
const root = path.resolve(__dirname, '..');

async function main() {
  const server = http.createServer((req, res) => {
    res.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
    res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
    if (req.url === '/') {
      res.setHeader('Content-Type', 'text/html');
      res.end('<!doctype html><title>Adapter checks</title><main style="height:400px"></main>');
      return;
    }
    const pathname = new URL(req.url, 'http://localhost').pathname;
    if (!pathname.startsWith('/browser/') && !pathname.startsWith('/experiments/browser-adapter-study/')) {
      res.writeHead(404).end(); return;
    }
    const file = path.join(root, pathname);
    res.setHeader('Content-Type', file.endsWith('.js') ? 'text/javascript' : 'application/json');
    fs.readFile(file, (error, data) => { if (error) res.writeHead(404).end(); else res.end(data); });
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  let browser;
  try {
    browser = await chromium.launch({ headless: true, executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium', args: ['--no-sandbox'] });
    const page = await browser.newPage();
    await page.goto(`http://127.0.0.1:${server.address().port}`);
    // Check the client queue without a Wasm build.
    const clientFacts = await page.evaluate(async () => {
      const OriginalWorker = window.Worker;
      const workers = [];
      window.Worker = class {
        messages = [];
        constructor() { workers.push(this); }
        postMessage(message) { this.messages.push(message); }
        terminate() { this.terminated = true; }
        reply(data) { this.onmessage({ data }); }
      };
      try {
        const { RascalRuntime } = await import('/browser/runtime-client.js');
        const runtime = new RascalRuntime({ wasmURL: '/mock.wasm' });
        const worker = workers[0];
        const flag = new Int32Array(worker.messages[0].interruptBuffer);
        worker.reply({ type: 'ready', capabilities: { interactiveContent: true } });
        await runtime.ready;
        const evaluation = runtime.evaluate({ source: 'test', code: '1', captureContent: true });
        const canceled = runtime.content({ op: 'request', handle: 'p1', path: '/' }).catch(error => error.kind);
        const disposal = runtime.disposePreview('p1');
        const sameDisposal = disposal === runtime.disposePreview('p1');
        const unrelatedFlag = Atomics.load(flag, 0);
        const evaluationMessage = worker.messages.at(-1);
        const serialCount = worker.messages.length;
        worker.reply({ type: 'result', id: evaluationMessage.id, result: { value: '1' } });
        await evaluation;
        const disposeMessage = worker.messages.at(-1);
        worker.reply({ type: 'result', id: disposeMessage.id, result: { disposed: true } });
        await disposal;
        const active = runtime.content({ op: 'request', handle: 'p2', path: '/' }).catch(error => error.kind);
        const message = worker.messages.at(-1);
        const disposal2 = runtime.disposePreview('p2');
        const matchingFlag = Atomics.load(flag, 0);
        worker.reply({ type: 'result', id: message.id, result: {} });
        const message2 = worker.messages.at(-1);
        const resetFlag = Atomics.load(flag, 0);
        worker.reply({ type: 'result', id: message2.id, result: { disposed: true } });
        await disposal2;
        const pending = runtime.evaluate({ source: 'test', code: '2' }).catch(error => error.message);
        runtime.dispose();
        return { sameDisposal, unrelatedFlag, serialCount, canceled: await canceled, active: await active,
          matchingFlag, resetFlag, terminated: worker.terminated, busy: runtime.busy, pending: await pending,
          capture: evaluationMessage.request.captureContent, disposeOp: disposeMessage.request.op };
      } finally { window.Worker = OriginalWorker; }
    });
    assert.deepEqual(clientFacts, { sameDisposal: true, unrelatedFlag: 0, serialCount: 2, canceled: 'ExpiredPreview',
      active: 'ExpiredPreview', matchingFlag: 1, resetFlag: 0, terminated: true, busy: false,
      pending: 'The runtime is disposed.', capture: true, disposeOp: 'dispose' });
    console.log('PASS: runtime queue, preview disposal, capture, and interruption ownership.');
  } finally {
    await browser?.close();
    await new Promise(resolve => server.close(resolve));
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
