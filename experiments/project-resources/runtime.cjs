'use strict';
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const {chromium} = require('playwright');

const ROOT = path.resolve(__dirname, '../..');
const WASM = fs.readFileSync(path.join(ROOT, 'web/rascal_wasm_interpreter.wasm'));
const LARGE_SIZE = 1024 * 1024 + 37;
const LARGE = 'abcdefghijklmnopqrstuvwxyz'.repeat(Math.ceil(LARGE_SIZE / 26)).slice(0, LARGE_SIZE);
const UNICODE = 'A😀B\r\n';
const WAIT_MS = 12000;
const INTERRUPT_MS = 1000;

async function main() {
  const requests = [], checks = [], pageErrors = [], timers = new Set();
  const report = {
    scope: 'Actual Rust/Wasm in Chromium through production browser/RascalRuntime. No mock exports or host imports.',
    wasm: {file: 'web/rascal_wasm_interpreter.wasm', bytes: WASM.length,
      sha256: crypto.createHash('sha256').update(WASM).digest('hex')},
    limits: {testWaitMs: WAIT_MS, interruptMs: INTERRUPT_MS, watchdogMs: 90000,
      largeFileBytes: LARGE_SIZE, oversizedDeclaredBytes: 8 * 1024 * 1024 + 1},
    checks, pageErrors,
  };
  const later = (fn, ms) => {
    const timer = setTimeout(() => { timers.delete(timer); fn(); }, ms);
    timers.add(timer);
  };
  const server = http.createServer((req, res) => {
    const resource = req.url.startsWith('/launcher/sub/data/') || req.url.startsWith('/launcher/parent/');
    const record = {path: req.url, resource, at: Date.now(), cacheControl: req.headers['cache-control']};
    requests.push(record);
    res.on('close', () => { record.closedAt = Date.now(); record.closedBeforeEnd = !res.writableEnded; });
    res.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
    res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
    res.setHeader('Cache-Control', 'no-store');
    if (req.url === '/launcher/sub/index.html') {
      res.setHeader('Content-Type', 'text/html');
      res.end('<!doctype html><title>Runtime resource checks</title><button id="pulse">Pulse</button>');
      return;
    }
    if (req.url === '/interpreter.wasm') {
      res.setHeader('Content-Type', 'application/wasm'); res.end(WASM); return;
    }
    if (/^\/browser\/[a-z-]+\.js$/.test(req.url)) {
      res.setHeader('Content-Type', 'text/javascript');
      fs.readFile(path.join(ROOT, req.url), (error, data) => {
        if (error) res.writeHead(404).end(); else res.end(data);
      });
      return;
    }
    if (!resource) { res.writeHead(404).end(); return; }
    const name = req.url.split('/').pop();
    if (name === 'missing.txt') { res.writeHead(404).end('missing'); return; }
    if (name === 'error.txt') { res.writeHead(500).end('failure'); return; }
    if (name === 'oversized.txt') {
      res.writeHead(200, {'Content-Length': 8 * 1024 * 1024 + 1});
      res.flushHeaders();
      record.bodyBytesSent = 0;
      return;
    }
    if (name === 'network.txt') { req.socket.destroy(); return; }
    if (name === 'redirect.txt') { res.writeHead(302, {Location: '/outside-root.txt'}).end(); return; }
    if (name === 'slow.txt' || name.startsWith('cancel-') || name.startsWith('next-') || name === 'dispose.txt') {
      if (name === 'cancel-body.txt') {
        res.writeHead(200); res.write('first'); record.firstBodyAt = Date.now();
      }
      const canceled = name.startsWith('cancel-') || name === 'dispose.txt';
      later(() => {
        record.lateServerAttemptAt = Date.now();
        res.end(canceled ? 'obsolete' : 'fresh');
      }, canceled ? 1100 : name.startsWith('next-') ? 1500 : 850);
      return;
    }
    if (name === 'fresh.txt') {
      res.end(String(requests.filter(r => r.path === req.url).length)); return;
    }
    const fixtures = {
      'a%20b.txt': UNICODE, 'unicode.txt': UNICODE, 'bom.txt': '\ufeff' + UNICODE,
      'hello.txt': 'hello', 'bad.txt': '123', 'empty.txt': '', 'large.txt': LARGE,
    };
    if (!Object.hasOwn(fixtures, name)) { res.writeHead(404).end(); return; }
    res.end(fixtures[name]);
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  let browser, page;
  const watchdog = setTimeout(() => {
    report.watchdogExpired = true;
    void browser?.close();
    for (const timer of timers) clearTimeout(timer);
    timers.clear();
    server.closeAllConnections();
  }, 90000);
  const waitFor = async (predicate, message, timeout = WAIT_MS) => {
    const deadline = Date.now() + timeout;
    while (!predicate()) {
      if (Date.now() >= deadline) throw new Error(message);
      await new Promise(resolve => setTimeout(resolve, 10));
    }
  };
  async function check(name, fn) {
    const started = Date.now();
    try {
      const details = await fn();
      checks.push({name, passed: true, elapsedMs: Date.now() - started, ...details});
      console.log(`PASS: ${name}`);
    } catch (error) {
      checks.push({name, passed: false, elapsedMs: Date.now() - started, error: error.stack});
      console.error(`FAIL: ${name}: ${error.message}`);
    }
  }
  async function evaluate(code, expected) {
    const result = await page.evaluate(async ({code, timeout}) => {
      let timer;
      try {
        return await Promise.race([
          runtime.evaluate({source: 'test:///browser-resource-checks', code}),
          new Promise((_, reject) => { timer = setTimeout(() => reject(new Error('Evaluation timed out.')), timeout); }),
        ]);
      } finally { clearTimeout(timer); }
    }, {code, timeout: WAIT_MS});
    if (expected !== undefined) {
      assert.equal(result.diagnostic, null, JSON.stringify(result));
      assert.equal(result.value, expected, code);
    }
    return result;
  }
  async function pendingResult() {
    await page.waitForFunction(() => window.pendingResult !== null);
    return page.evaluate(() => window.pendingResult);
  }
  async function startRead(code) {
    await page.evaluate(code => {
      window.pendingResult = null;
      window.pendingError = null;
      runtime.evaluate({source: 'test:///pending-resource', code}).then(
        result => { window.pendingResult = result; },
        error => { window.pendingError = error.message; window.pendingResult = {rejected: error.message}; });
    }, code);
  }
  try {
    const module = new WebAssembly.Module(WASM);
    assert(WebAssembly.Module.imports(module).some(i => i.module === 'host' && i.name === 'read_resource'));
    assert(WebAssembly.Module.exports(module).some(e => e.name === 'resource_result_resize'));
    browser = await chromium.launch({headless: true, executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium', args: ['--no-sandbox']});
    report.browser = await browser.version();
    page = await browser.newPage();
    page.setDefaultTimeout(WAIT_MS);
    page.on('pageerror', error => pageErrors.push(error.message));
    await page.goto(`http://127.0.0.1:${server.address().port}/launcher/sub/index.html`);
    await page.evaluate(async timeout => {
      const {RascalRuntime} = await import('/browser/runtime-client.js');
      window.Runtime = RascalRuntime;
      window.runtime = new RascalRuntime({wasmURL: '/interpreter.wasm', projectRoots: {
        sample: './data/', parent: '../parent/',
      }});
      window.runtimes = [runtime];
      window.ticks = 0; window.clicks = 0;
      window.heartbeat = setInterval(() => ticks++, 10);
      document.querySelector('#pulse').onclick = () => clicks++;
      let timer;
      try {
        await Promise.race([runtime.ready, new Promise((_, reject) => {
          timer = setTimeout(() => reject(new Error('Runtime startup timed out.')), timeout);
        })]);
      } finally { clearTimeout(timer); }
    }, WAIT_MS);
    for (const command of ['import IO;', 'import Exception;', 'import String;', 'import ParseTree;', 'lexical S = [a-z]+;']) {
      const result = await evaluate(command);
      assert.equal(result.diagnostic, null, JSON.stringify(result));
    }
    await check('actual-wasm-isolation-and-no-resource-preload', async () => {
      assert.equal(await page.evaluate(() => crossOriginIsolated), true);
      assert.equal(requests.filter(r => r.resource).length, 0);
      return {wasmLoads: requests.filter(r => r.path === '/interpreter.wasm').length};
    });
    await check('computed-encoded-space-and-launcher-relative-root', async () => {
      await evaluate('str filename = "a b.txt";');
      await evaluate('readFile(|project://sample/| + filename) == "A😀B\\r\\n";', 'true');
      assert.equal(requests.filter(r => r.path === '/launcher/sub/data/a%20b.txt').length, 1);
    });
    await check('parent-relative-root', async () => {
      await evaluate('readFile(|project://parent/hello.txt|);', '"hello"');
      assert.equal(requests.filter(r => r.path === '/launcher/parent/hello.txt').length, 1);
    });
    for (const file of ['unicode.txt', 'bom.txt', 'empty.txt']) {
      await check(`${file}-default-and-options`, async () => {
        const expected = file === 'empty.txt' ? '""' : '"A😀B\\r\\n"';
        for (const options of ['', ', charset="UTF-8"', ', inferCharset=false', ', charset="UTF-8", inferCharset=false']) {
          await evaluate(`readFile(|project://sample/${file}|${options});`, expected);
        }
        return {variants: 4};
      });
    }
    await check('unicode-location-region', async () => {
      await evaluate('readFile(|project://sample/a%20b.txt|(1,1));', '"😀"');
    });
    await check('file-parse-keeps-logical-source-uri', async () => {
      await evaluate('parse(#S, |project://sample/hello.txt|).src.top == |project://sample/hello.txt|;', 'true');
      await evaluate('"<parse(#S, |project://sample/hello.txt|)>";', '"hello"');
    });
    await check('catchable-parse-error-and-source-location', async () => {
      await evaluate('(bool(){try {parse(#S,|project://sample/bad.txt|);} catch ParseError(loc at): return at.top == |project://sample/bad.txt|; return false;})();', 'true');
      const result = await evaluate('parse(#S,|project://sample/bad.txt|);');
      assert.equal(result.diagnostic?.kind, 'ParseError');
      assert.equal(result.diagnostic.location.source, 'project://sample/bad.txt');
      assert.equal(result.diagnostic.location.offset, 0);
      return {diagnostic: result.diagnostic};
    });
    await check('multi-chunk-large-text-exact-size', async () => {
      await evaluate(`(bool(){str text=readFile(|project://sample/large.txt|); return size(text)==${LARGE_SIZE} && text[0..26]=="${LARGE.slice(0,26)}" && text[${LARGE_SIZE-26}..]=="${LARGE.slice(-26)}";})();`, 'true');
      return {bytes: LARGE_SIZE, minimumChunks: Math.ceil(LARGE_SIZE / 65536)};
    });
    await check('http-404-is-catchable-path-not-found', async () => {
      await evaluate('(bool(){try {readFile(|project://sample/missing.txt|);} catch PathNotFound(loc at): return at == |project://sample/missing.txt|; return false;})();', 'true');
    });
    await check('http-500-is-catchable-io', async () => {
      await evaluate('(bool(){try {readFile(|project://sample/error.txt|);} catch IO(str message): return size(message)>0; return false;})();', 'true');
    });
    await check('oversized-content-length-is-resource-limit', async () => {
      const result = await evaluate('readFile(|project://sample/oversized.txt|);');
      assert.equal(result.diagnostic?.kind, 'ResourceLimit', JSON.stringify(result));
      await waitFor(() => requests.find(r => r.path.endsWith('/oversized.txt'))?.closedBeforeEnd, 'The oversized response did not close.');
      assert.equal(requests.find(r => r.path.endsWith('/oversized.txt')).bodyBytesSent, 0);
      return {diagnostic: result.diagnostic, bodyBytesSent: 0};
    });
    for (const file of ['network.txt', 'redirect.txt']) {
      await check(`${file}-is-io`, async () => {
        await evaluate(`(bool(){try {readFile(|project://sample/${file}|);} catch IO(str message): return size(message)>0; return false;})();`, 'true');
        assert(!requests.some(r => r.path === '/outside-root.txt'));
      });
    }
    await check('unsupported-paths-do-not-fetch', async () => {
      const before = requests.filter(r => r.resource).length;
      for (const uri of ['project://sample/../secret', 'project://sample/%2e%2e/secret', 'project://sample/hello.txt?x=1', 'project://sample/hello.txt#x', 'project://absent/hello.txt', 'https://example.invalid/file']) {
        const result = await evaluate(`readFile(|${uri}|);`);
        assert.equal(result.diagnostic?.kind, 'UnsupportedOperation', JSON.stringify(result));
      }
      assert.equal(requests.filter(r => r.resource).length, before);
    });
    await check('no-resource-cache', async () => {
      await evaluate('readFile(|project://sample/fresh.txt|);', '"1"');
      await evaluate('readFile(|project://sample/fresh.txt|);', '"2"');
      const reads = requests.filter(r => r.path.endsWith('/fresh.txt'));
      assert.equal(reads.length, 2);
      assert(reads.every(r => /no-cache|no-store/.test(r.cacheControl)));
    });
    await evaluate('int before=0;'); await evaluate('int after=0;'); await evaluate('int retained=73;');
    await check('delayed-read-keeps-page-responsive-without-replay', async () => {
      await startRead('{before+=1; println("before"); str input=readFile(|project://sample/slow.txt|); after+=1; println(input);}');
      await waitFor(() => requests.some(r => r.path.endsWith('/slow.txt')), 'The delayed read did not start.');
      const initial = await page.evaluate(() => ({ticks, clicks}));
      await page.click('#pulse');
      await page.waitForFunction(tick => ticks >= tick + 10, initial.ticks);
      const during = await page.evaluate(() => ({ticks, clicks, pending: pendingResult,
        sharedBytes: [...runtime._resources.reads.values()][0]?.buffer.byteLength}));
      assert.equal(during.pending, null);
      assert.equal(during.clicks, initial.clicks + 1);
      assert.equal(during.sharedBytes, 65536 + 12);
      const result = await pendingResult();
      assert.equal(result.diagnostic, null, JSON.stringify(result));
      assert.equal(result.output, 'before\nfresh\n');
      await evaluate('<before,after,retained>;', '<1,1,73>');
      return {pageTicksDuringWait: during.ticks-initial.ticks, clickDuringWait: true,
        sharedBytes: during.sharedBytes, output: result.output};
    });
    for (const [index, kind] of ['headers', 'body'].entries()) {
      await check(`interrupt-during-${kind}-preserves-session-and-isolates-late-response`, async () => {
        const canceledPath = `/launcher/sub/data/cancel-${kind}.txt`;
        await startRead(`{before+=1; println("before"); readFile(|project://sample/cancel-${kind}.txt|); after+=1;}`);
        await waitFor(() => requests.some(r => r.path === canceledPath), 'The canceled read did not reach the server.');
        if (kind === 'body') await page.waitForFunction(() => {
          const read = [...runtime._resources.reads.values()][0];
          return read && Atomics.load(read.header, 1) > 0 && Atomics.load(read.header, 0) === 0;
        });
        const canceledAt = await page.evaluate(() => { runtime.interrupt(); return Date.now(); });
        const result = await pendingResult();
        const wakeMs = Date.now() - canceledAt;
        assert.equal(result.diagnostic?.kind, 'Interrupted', JSON.stringify(result));
        assert.equal(result.output, 'before\n');
        assert(wakeMs < INTERRUPT_MS, `The interrupt took ${wakeMs} ms.`);
        await waitFor(() => requests.find(r => r.path === canceledPath)?.closedBeforeEnd,
          'The server did not observe a prompt fetch abort.', INTERRUPT_MS);
        const record = requests.find(r => r.path === canceledPath);
        assert(record.closedAt-canceledAt < INTERRUPT_MS);
        await evaluate('<before,after,retained>;', `<${index+2},1,73>`);
        await startRead(`readFile(|project://sample/next-${kind}.txt|);`);
        await waitFor(() => record.lateServerAttemptAt, 'The late server response did not occur.');
        assert.equal(await page.evaluate(() => pendingResult), null);
        const next = await pendingResult();
        assert.equal(next.diagnostic, null, JSON.stringify(next));
        assert.equal(next.value, '"fresh"');
        return {wakeMs, networkAbortMs: record.closedAt-canceledAt,
          nextReadPendingDuringLateResponse: true, diagnostic: result.diagnostic};
      });
    }
    await check('content-callback-reads-through-the-same-provider', async () => {
      // String and Content declare different functions with the name "delete".
      await page.evaluate(async () => {
        window.primaryRuntime = runtime;
        window.runtime = new Runtime({wasmURL: '/interpreter.wasm', projectRoots: {sample: './data/'}});
        runtimes.push(runtime);
        await runtime.ready;
      });
      try {
        for (const code of ['import IO;', 'import Content;']) {
          const imported = await evaluate(code);
          assert.equal(imported.diagnostic, null, JSON.stringify(imported));
        }
        const preview = await page.evaluate(() => runtime.evaluate({source: 'test:///resource-content',
          code: 'content("io",Response(Request r){return plain(readFile(|project://sample/unicode.txt|));});', captureContent: true}));
        assert.equal(preview.diagnostic, null, JSON.stringify(preview));
        assert(preview.preview?.handle, JSON.stringify(preview));
        const response = await page.evaluate(handle => runtime.content({op: 'request', handle, path: '/', parameters: {}}), preview.preview.handle);
        assert.equal(response.diagnostic, null, JSON.stringify(response));
        assert.equal(response.response?.body, UNICODE);
        assert.equal(response.response.status, 'ok');
        await page.evaluate(handle => runtime.disposePreview(handle), preview.preview.handle);
        return {body: response.response.body, mimeType: response.response.mimeType,
          imports: ['IO', 'Content']};
      } finally {
        await page.evaluate(() => { runtime.dispose(); window.runtime = primaryRuntime; });
      }
    });
    await check('io-worker-failure-returns-io-and-keeps-runtime', async () => {
      await page.evaluate(() => runtime._resources.worker.dispatchEvent(new ErrorEvent('error', {
        cancelable: true, message: 'Injected IO worker failure.',
      })));
      await evaluate('(bool(){try {readFile(|project://sample/hello.txt|);} catch IO(str message): return size(message)>0; return false;})();', 'true');
      await evaluate('retained;', '73');
      assert.equal(await page.evaluate(() => runtime._disposed), false);
      return {failureInjection: 'An error event exercises the production IO worker failure handler.'};
    });
    await check('dispose-aborts-pending-io-and-closes-workers', async () => {
      await page.evaluate(async () => {
        runtime.dispose();
        window.runtime = new Runtime({wasmURL: '/interpreter.wasm', projectRoots: {sample: './data/'}});
        runtimes.push(runtime);
        await runtime.ready;
      });
      const imported = await evaluate('import IO;'); assert.equal(imported.diagnostic, null);
      await startRead('readFile(|project://sample/dispose.txt|);');
      await waitFor(() => requests.some(r => r.path.endsWith('/dispose.txt')), 'The disposal read did not start.');
      await page.evaluate(() => runtime.dispose());
      const result = await pendingResult();
      assert.match(result.rejected, /disposed/);
      await waitFor(() => requests.find(r => r.path.endsWith('/dispose.txt'))?.closedBeforeEnd,
        'Disposal did not abort the network request.', INTERRUPT_MS);
      assert.deepEqual(await page.evaluate(() => ({disposed: runtime._disposed, busy: runtime.busy,
        ioWorker: !!runtime._resources.worker, reads: runtime._resources.reads.size})),
      {disposed: true, busy: false, ioWorker: false, reads: 0});
    });
    assert.deepEqual(pageErrors, []);
    report.passed = checks.every(check => check.passed);
    if (!report.passed) process.exitCode = 1;
  } catch (error) {
    report.passed = false; report.error = error.stack; process.exitCode = 1;
  } finally {
    clearTimeout(watchdog);
    if (page && !page.isClosed()) await page.evaluate(() => {
      clearInterval(window.heartbeat);
      for (const runtime of window.runtimes || []) runtime.dispose();
    }).catch(() => {});
    if (browser) await browser.close();
    for (const timer of timers) clearTimeout(timer);
    timers.clear();
    server.closeAllConnections();
    await new Promise(resolve => server.close(resolve));
    report.requests = requests;
    report.cleanup = {browserClosed: !browser || !browser.isConnected(), serverClosed: !server.listening,
      pendingServerTimers: timers.size};
    report.recordedAt = new Date().toISOString();
    fs.writeFileSync(path.join(__dirname, 'runtime-results.json'), JSON.stringify(report, null, 2) + '\n');
    console.log(JSON.stringify({passed: report.passed, checks: checks.length,
      failures: checks.filter(check => !check.passed).map(check => check.name), error: report.error,
      cleanup: report.cleanup}, null, 2));
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
