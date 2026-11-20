'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const http = require('node:http');
const {chromium} = require('playwright');
(async () => {
  const root = path.resolve(__dirname, '../browser');
  const markup = fs.readFileSync(path.join(root, 'logo-loader.html'), 'utf8');
  const server = http.createServer((req, res) => {
    if (req.url === '/') {
      res.setHeader('Content-Type', 'text/html');
      res.end(`<!doctype html><link rel="stylesheet" href="/logo-loader.css"><style>.panel{position:relative;width:400px;height:300px}.panel .logo-loader{position:absolute}</style><div class="panel" id="one">${markup}</div><div class="panel" id="two">${markup}</div><button id="button">Ready</button><script type="module">import {startLoader} from '/logo-loader.js';window.finishes=[...document.querySelectorAll('.logo-loader')].map(startLoader);</script>`);
      return;
    }
    const file = path.join(root, req.url);
    if (!/^\/[a-z-]+\.(js|css)$/.test(req.url) || !fs.existsSync(file)) { res.writeHead(404).end(); return; }
    res.setHeader('Content-Type', req.url.endsWith('.js') ? 'text/javascript' : 'text/css');
    res.end(fs.readFileSync(file));
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  let browser;
  try {
    browser = await chromium.launch({executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium', args:['--no-sandbox']});
    const page = await browser.newPage();
    const errors = []; page.on('pageerror', error => errors.push(error.message));
    const base = `http://127.0.0.1:${server.address().port}`;
    await page.goto(base); await page.waitForFunction(() => window.finishes);
    assert.equal(await page.locator('.logo-loader').count(), 2);
    assert.equal(await page.locator('svg path').count(), 24);
    await page.evaluate(async () => { const a=finishes[0](); if (a!==finishes[0]()) throw Error('finish must be idempotent'); await a; });
    assert.equal(await page.locator('#one .logo-loader').count(), 0);
    assert.equal(await page.locator('#two .logo-loader').count(), 1);
    await page.waitForFunction(() => document.querySelector('#two svg').classList.contains('ll-loop'));
    await page.evaluate(async () => { const finish=finishes[1](); document.querySelector('#two').hidden=true; await finish; });
    assert.equal(await page.locator('.logo-loader').count(), 0);
    await page.locator('#button').click();
    await page.emulateMedia({reducedMotion:'reduce'});
    await page.goto(base); await page.waitForFunction(() => window.finishes);
    const elapsed = await page.evaluate(async () => { const start=performance.now(); await Promise.all(finishes.map(f=>f())); return performance.now()-start; });
    assert.ok(elapsed<300, `Reduced motion completion took ${elapsed} ms.`);
    assert.equal(await page.locator('.logo-loader').count(), 0);
    await page.emulateMedia({reducedMotion:'no-preference'});
    await page.reload(); await page.waitForFunction(() => window.finishes);
    await page.clock.install();
    await page.evaluate(async () => {
      const {mountContent}=await import('/content-host.js');
      const target=document.querySelector('#two'); target.hidden=true;
      const runtime=Object.assign(new EventTarget(), {
        ready:Promise.resolve({interactiveContent:true}), busy:false,
        content:async()=>({response:{status:'ok',mimeType:'text/html',body:'<p>Frame ready</p>'}}),
        disposePreview:async()=>{},
      });
      window.frameErrors=[];
      window.pendingFrame=mountContent({runtime,preview:{handle:'p1',applicationId:'test'},target,onError:error=>frameErrors.push(error.message)});
    });
    await page.locator('#two iframe').waitFor({state:'attached'});
    await page.clock.fastForward(45000);
    assert.deepEqual(await page.evaluate(()=>frameErrors), []);
    await page.evaluate(()=>{document.querySelector('#two').hidden=false;});
    await page.evaluate(async()=>{await pendingFrame;});
    assert.deepEqual(await page.evaluate(()=>frameErrors), []);
    await page.emulateMedia({reducedMotion:'reduce'});
    await page.goto(base); await page.waitForFunction(() => window.finishes);
    const failure = await page.evaluate(async () => {
      const {launchSalix}=await import('/content-host.js');
      try { await launchSalix({target:document.querySelector('#one'),wasmURL:'missing.wasm',expression:'main();'}); return null; }
      catch (error) { return error.message; }
    });
    assert.ok(failure, 'The unisolated host must reject startup.');
    assert.equal(await page.locator('#one .logo-loader').count(), 0);
    assert.deepEqual(errors, []);
    console.log('Loading animation: independent panels, early completion, hidden completion, reduced motion, and input access pass.');
  } finally { await browser?.close(); await new Promise(resolve => server.close(resolve)); }
})().catch(error=>{console.error(error);process.exitCode=1;});
