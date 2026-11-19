'use strict';
const assert = require('node:assert/strict');
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const {chromium} = require('playwright');

const LARGE_SIZE = 1024 * 1024 + 37;
const bytes = size => Buffer.from(Array.from({length: size}, (_, i) => (i * 31 + (i >>> 8)) & 255));

async function main() {
  const requests = [], timers = new Set(), checks = [];
  const later = (fn, ms) => {
    const timer = setTimeout(() => { timers.delete(timer); fn(); }, ms);
    timers.add(timer);
  };
  const server = http.createServer((req, res) => {
    const record = {path: req.url, at: Date.now()};
    requests.push(record);
    res.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
    res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
    res.setHeader('Cache-Control', 'no-store');
    res.on('close', () => { record.closedAt = Date.now(); record.closedBeforeEnd = !res.writableEnded; });
    if (req.url.startsWith('/data/')) {
      if (req.url === '/data/404' || req.url === '/data/500') {
        res.writeHead(Number(req.url.slice(-3))); res.end('failure');
      } else if (req.url === '/data/network') {
        req.socket.destroy();
      } else if (req.url.startsWith('/data/cancel-')) {
        if (req.url === '/data/cancel-body') { res.writeHead(200); res.write(bytes(13)); }
        later(() => { record.lateServerAttempt = true; res.end(bytes(97)); }, 1800);
      } else {
        later(() => { res.writeHead(200); res.end(bytes(req.url === '/data/large' ? LARGE_SIZE : 97)); }, 500);
      }
      return;
    }
    const file = req.url === '/' ? 'index.html' : req.url.slice(1);
    if (!['index.html', 'protocol.js', 'interpreter.js', 'io.js'].includes(file)) { res.writeHead(404); res.end(); return; }
    res.setHeader('Content-Type', file.endsWith('.js') ? 'text/javascript' : 'text/html');
    res.end(fs.readFileSync(path.join(__dirname, file)));
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  let browser, page;
  const watchdog = setTimeout(() => {
    void browser?.close();
    server.closeAllConnections();
  }, 60000);
  const report = {scope: 'Independent Chromium probe. Synchronous JavaScript host-call simulation. No Rust or Wasm integration. No production interface selected.',
    channel: {payloadBytes: 4096, headerBytes: 16, interruptBytes: 4, lifetime: 'One fixed-size shared response buffer per read.'},
    limits: {hostCallMs: 8000, waitPollMs: 50, testWaitMs: 10000, interruptMs: 500, maximumFileBytes: 2097152}, checks};
  try {
    browser = await chromium.launch({headless: true, executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium', args: ['--no-sandbox']});
    report.browser = await browser.version();
    page = await browser.newPage();
    page.setDefaultTimeout(10000);
    page.on('pageerror', error => checks.push({name: 'page-error', error: error.message}));
    await page.goto(`http://127.0.0.1:${server.address().port}/`);
    await page.waitForFunction(() => window.probe?.events.filter(e => e.type === 'ready').length === 2);
    assert.equal((await page.evaluate(() => probe.stats())).isolated, true);
    assert.equal(requests.filter(r => r.path.startsWith('/data/')).length, 0);
    checks.push({name: 'isolation-and-no-preload', passed: true});

    async function start(url) { return page.evaluate(url => probe.start(url), url); }
    async function event(type, id) {
      await page.waitForFunction(({type, id}) => probe.events.some(e => e.type === type && e.id === id), {type, id});
      return page.evaluate(({type, id}) => probe.events.find(e => e.type === type && e.id === id), {type, id});
    }
    async function result(id, size) {
      await event('result', id);
      return page.evaluate(({id, size}) => {
        const r = probe.result(id);
        const exact = !!r.bytes && r.bytes.length === size && r.bytes.every((b, i) => b === ((i * 31 + (i >>> 8)) & 255));
        const {bytes, ...rest} = r;
        return {...rest, length: bytes?.length, exact};
      }, {id, size});
    }
    let before = 0, after = 0;
    function markers(r, success) {
      assert.equal(r.session.before, ++before);
      if (success) after++;
      assert.equal(r.session.after, after);
      assert.deepEqual(r.local, {id: r.id, value: before * 17});
    }

    for (const [url, size] of [['/data/small', 97], ['/data/large', LARGE_SIZE]]) {
      const id = await start(url);
      await event('waiting', id);
      const initial = await page.evaluate(() => probe.stats());
      await page.click('#pulse');
      await page.waitForFunction(ticks => probe.stats().ticks >= ticks + 10, initial.ticks);
      assert.equal(await page.evaluate(id => !!probe.result(id), id), false);
      const responsive = await page.evaluate(() => probe.stats());
      assert.equal(responsive.clicks, initial.clicks + 1);
      const r = await result(id, size);
      assert.equal(r.exact, true); assert.equal(r.sharedBytes, 4112);
      assert.ok(r.chunks >= Math.ceil(size / 4096));
      assert.ok(r.elapsedMs >= 450);
      markers(r, true);
      checks.push({name: url.slice(6), passed: true, ...r,
        pageTicksDuringWait: responsive.ticks - initial.ticks, clickDuringWait: true});
    }
    for (const code of [404, 500]) {
      const id = await start(`/data/${code}`);
      const r = await result(id);
      assert.equal(r.error, `HTTP${code}`); markers(r, false);
      checks.push({name: `http-${code}`, passed: true, ...r});
    }
    const networkId = await start('/data/network');
    const network = await result(networkId);
    assert.equal(network.error, 'FetchFailed'); markers(network, false);
    checks.push({name: 'network-failure', passed: true, ...network});

    for (const kind of ['headers', 'body']) {
      const id = await start(`/data/cancel-${kind}`);
      await event('waiting', id);
      const requestDeadline = Date.now() + 3000;
      while (!requests.some(r => r.path === `/data/cancel-${kind}`)) {
        if (Date.now() > requestDeadline) throw Error('Request did not reach server');
        await new Promise(resolve => setTimeout(resolve, 10));
      }
      if (kind === 'body') {
        const first = await event('first-chunk', id);
        assert.equal(first.length, 13);
      }
      const cancelAt = await page.evaluate(() => probe.cancel());
      const r = await result(id);
      const completed = await event('result', id);
      assert.equal(r.error, 'Interrupted'); markers(r, false);
      const wakeMs = completed.at - cancelAt;
      assert.ok(wakeMs < 500, `Interrupt took ${wakeMs} ms`);
      const aborted = await event('aborted', id);
      assert.equal(aborted.signalAborted, true);
      const abortMs = aborted.at - cancelAt;
      assert.ok(abortMs < 500, `Fetch abort took ${abortMs} ms`);
      const closedDeadline = Date.now() + 500;
      while (!requests.find(r => r.path === `/data/cancel-${kind}`)?.closedBeforeEnd) {
        if (Date.now() > closedDeadline) throw Error('Server did not observe prompt fetch abort');
        await new Promise(resolve => setTimeout(resolve, 10));
      }
      const nextId = await start(`/data/next-${kind}`);
      await event('waiting', nextId);
      const late = await event('late', id);
      assert.equal(late.accepted, false);
      assert.equal(await page.evaluate(id => !!probe.result(id), nextId), false);
      const next = await result(nextId, 97);
      assert.equal(next.exact, true); markers(next, true);
      checks.push({name: `interrupt-during-${kind}`, passed: true, wakeMs, abortMs, ...r,
        fetchAbortObserved: true, lateInjectionRejectedDuringNextRead: true, next});
    }

    await page.waitForFunction(() => probe.events.filter(e => e.type === 'late').length === 2);
    const lateDeadline = Date.now() + 4000;
    while (requests.filter(r => r.path.startsWith('/data/cancel-') && r.lateServerAttempt).length !== 2) {
      if (Date.now() > lateDeadline) throw Error('Late server attempt timed out');
      await new Promise(resolve => setTimeout(resolve, 10));
    }
    for (const r of requests.filter(r => r.path.startsWith('/data/cancel-'))) assert.equal(r.closedBeforeEnd, true);
    const errors = await page.evaluate(() => probe.events.filter(e => e.type === 'worker-error'));
    assert.deepEqual(errors, []);
    assert.ok(checks.every(check => check.passed));
    assert.equal(requests.filter(r => r.path.startsWith('/data/') && !r.path.endsWith('/network')).length, 8);
    checks.push({name: 'server-observed-abort-and-late-response-attempts', passed: true});
    report.passed = true;
  } catch (error) {
    report.passed = false;
    report.error = error.stack;
    process.exitCode = 1;
  } finally {
    clearTimeout(watchdog);
    if (page && !page.isClosed()) {
      report.events = await page.evaluate(() => window.probe?.events.map(({buffer, ...event}) => event)).catch(() => []);
      await page.evaluate(() => window.probe?.dispose()).catch(() => {});
    }
    if (browser) await browser.close();
    for (const timer of timers) clearTimeout(timer);
    timers.clear();
    server.closeAllConnections();
    await new Promise(resolve => server.close(resolve));
    report.requests = requests;
    report.cleanup = {browserClosed: !browser || !browser.isConnected(), serverClosed: !server.listening, pendingServerTimers: timers.size};
    report.recordedAt = new Date().toISOString();
    fs.writeFileSync(path.join(__dirname, 'results.json'), JSON.stringify(report, null, 2) + '\n');
    console.log(JSON.stringify({passed: report.passed, checks: checks.length, error: report.error, cleanup: report.cleanup}, null, 2));
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
