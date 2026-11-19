'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const http = require('node:http');
const {execFileSync} = require('node:child_process');
const {chromium} = require('playwright');

(async () => {
  const root = path.resolve(__dirname, '..');
  const checksums = JSON.parse(fs.readFileSync(path.join(root, 'dist/archives/checksums.json')));
  const archive = checksums.find(row => row.file.startsWith('rascal-wasm-runtime-'));
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'rascal-sdk-'));
  execFileSync('tar', ['xzf', path.join(root, 'dist/archives', archive.file), '-C', directory]);
  const runtimeDir = path.join(directory, 'runtime');
  const manifest = JSON.parse(fs.readFileSync(path.join(runtimeDir, 'manifest.json')));
  const {createHash} = require('node:crypto');
  for (const [name, expected] of Object.entries(manifest.files)) {
    assert.equal(createHash('sha256').update(fs.readFileSync(path.join(runtimeDir, name))).digest('hex'), expected, name);
  }
  assert.ok(!fs.existsSync(path.join(runtimeDir, 'assets')));
  fs.mkdirSync(path.join(directory, 'src'));
  fs.writeFileSync(path.join(directory, 'src/Numbers.rsc'), 'module Numbers\nlexical Digits=[0-9]+;\nstart syntax Number=Digits;\nint next(int n)=n+1;');
  fs.writeFileSync(path.join(directory, 'src/Unused.rsc'), 'module Unused');
  fs.writeFileSync(path.join(directory, 'src/Main.rsc'), 'module Main');
  const requests = [];
  const server = http.createServer((req, res) => {
    res.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
    res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
    requests.push(req.url);
    if (req.url === '/') { res.setHeader('Content-Type', 'text/html'); res.end('<!doctype html><title>SDK check</title>'); return; }
    const file = path.join(directory, new URL(req.url, 'http://localhost').pathname);
    if (!file.startsWith(directory + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) { res.writeHead(404).end(); return; }
    res.setHeader('Content-Type', file.endsWith('.wasm') ? 'application/wasm' : file.endsWith('.js') ? 'text/javascript' : 'text/plain');
    res.end(fs.readFileSync(file));
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  let browser;
  try {
    browser = await chromium.launch({headless:true, executablePath:process.env.CHROMIUM_PATH || '/usr/bin/chromium', args:['--no-sandbox']});
    const page = await browser.newPage();
    await page.goto(`http://127.0.0.1:${server.address().port}/`);
    await page.evaluate(async () => {
      const sdk = await import('./runtime/index.js');
      if (typeof sdk.mountContent !== 'function' || typeof sdk.launchSalix !== 'function' || !(sdk.wasmURL instanceof URL)) throw Error('Invalid SDK exports.');
      globalThis.runtime = new sdk.RascalRuntime({wasmURL:sdk.wasmURL, entryModule:'Main', moduleRoots:['./src/']});
      await runtime.ready;
    });
    const evaluate = code => page.evaluate(code => runtime.evaluate({source:'test:///sdk', code}), code);
    const ok = async (code, expected) => {
      const result = await evaluate(code);
      assert.equal(result.diagnostic, null, JSON.stringify(result));
      if (expected !== undefined) assert.equal(result.value, expected, code);
    };
    await ok('import List;');
    await ok('size([1,2,3])', '3');
    await ok('int left=0;', '0');
    await ok('int right=0;', '0');
    await ok('left=right=3;', '3');
    await ok('<left,right>;', '<3,3>');
    await ok('import Numbers;');
    await ok('next(4)', '5');
    await ok('import ParseTree;');
    await ok('"<parse(#Number,\"123\")>"', '"123"');
    await ok('int saved=42;', '42');
    const stopped = await page.evaluate(async () => {
      const result = runtime.evaluate({source:'test:///sdk',code:'{ while(true){int temporary=1;} }'});
      setTimeout(() => runtime.interrupt(), 100);
      return await result;
    });
    assert.equal(stopped.diagnostic.kind, 'Interrupted');
    await ok('saved', '42');
    assert.ok(!requests.some(url => url.includes('Unused.rsc')));
    assert.ok(!requests.some(url => url.includes('/salix/') || url.includes('/spacetime/')));
    await page.evaluate(() => runtime.dispose());
    console.log('Extracted SDK: hashes, exports, stdlib, chained assignment, dynamic grammar, lazy imports, and interrupt context passed.');
  } finally {
    if (browser) await browser.close();
    await new Promise(resolve => server.close(resolve));
    fs.rmSync(directory, {recursive:true, force:true});
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
