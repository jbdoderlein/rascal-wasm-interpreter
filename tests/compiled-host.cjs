'use strict';
// Check the host with small Wasm stubs: a file without module loading, and a Wasm trap.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const {chromium} = require('playwright');

const number = value => { const bytes=[]; do { bytes.push((value & 127) | (value > 127 ? 128 : 0)); value >>>= 7; } while (value); return bytes; };
const signed = value => { const bytes=[]; for (;;) { const byte=value & 127; value >>= 7; if (value===0 && !(byte & 64)) return [...bytes,byte]; bytes.push(byte|128); } };
const vector = items => [...number(items.length), ...items.flat()];
const text = value => vector([...Buffer.from(value)]);
const section = (id, body) => [id, ...number(body.length), ...body];

/** Make a runtime that gives fixed answers. The first content request asks for the capabilities,
 * the second one for the document. Each later one is a trap. */
function stub({moduleLoading = false, trapAtStart = false} = {}) {
  const answers = [
    {interactiveContent:true},
    {response:{status:'ok',mimeType:'text/html',header:{},body:'<!doctype html><html><head></head><body><p>Ready</p><button onclick="fetch(\'/app/msg\')">Event</button></body></html>'},output:'',diagnostic:null},
    {preview:{handle:'p1',applicationId:'app',title:'Stub'},display:null,value:null,output:'',diagnostic:null},
  ].map(answer => JSON.stringify(answer));
  const constant = value => [0x41, ...signed(value)];
  const answer = index => [...constant(index*1024), 0x24, 1, ...constant(answers[index].length)];
  const atCall = (count, index) => [0x23, 0, ...constant(count), 0x46, 0x04, 0x40, ...answer(index), 0x0f, 0x0b];
  const trap = [0x00];
  const functions = [
    ['repl_input_resize', 1, constant(65536)],
    ['resource_result_resize', 1, constant(65536)],
    ['repl_output_ptr', 0, [0x23, 1]],
    ['repl_evaluate', 0, trapAtStart ? trap : answer(2)],
    ['content_request', 0, [0x23, 0, ...constant(1), 0x6a, 0x24, 0, ...atCall(1,0), ...atCall(2,1), ...trap]],
    ...(moduleLoading ? [['module_prepare', 0, trap], ['module_load_prepared', 0, trap]] : []),
  ];
  return Buffer.from([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0,
    ...section(1, vector([[0x60, 0, 1, 0x7f], [0x60, 1, 0x7f, 1, 0x7f]])),
    ...section(3, vector(functions.map(([,type]) => [type]))),
    ...section(5, vector([[0, 2]])),
    ...section(6, vector([[0x7f, 1, 0x41, 0, 0x0b], [0x7f, 1, 0x41, 0, 0x0b]])),
    ...section(7, vector([[...text('memory'), 2, 0], ...functions.map(([name], index) => [...text(name), 0, index])])),
    ...section(10, vector(functions.map(([,,code]) => { const body=[0, ...code, 0x0b]; return [...number(body.length), ...body]; }))),
    ...section(11, vector(answers.map((value, index) => [0, ...constant(index*1024), 0x0b, ...text(value)]))),
  ]);
}

const files = {
  '/compiled.wasm': stub(),
  '/interpreter.wasm': stub({moduleLoading:true}),
  '/trap-at-start.wasm': stub({moduleLoading:true, trapAtStart:true}),
};

(async () => {
  const browserRoot = path.resolve(__dirname, '../browser');
  const server = http.createServer((req, res) => {
    res.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
    res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
    if (req.url === '/') { res.setHeader('Content-Type', 'text/html'); res.end('<!doctype html><main style="height:400px"></main>'); return; }
    if (files[req.url]) { res.setHeader('Content-Type', 'application/wasm'); res.end(files[req.url]); return; }
    const file = path.join(browserRoot, req.url);
    if (!/^\/[a-z-]+\.js$/.test(req.url) || !fs.existsSync(file)) { res.writeHead(404).end(); return; }
    res.setHeader('Content-Type', 'text/javascript');
    res.end(fs.readFileSync(file));
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  let browser, failures = 0;
  async function check(name, run) {
    const page = await browser.newPage();
    try {
      await page.goto(`http://127.0.0.1:${server.address().port}`);
      await run(page);
      console.log(`PASS: ${name}`);
    } catch (error) { failures++; console.error(`FAIL: ${name}\n${error.message}`); }
    finally { await page.close(); }
  }
  const launch = (page, options) => page.evaluate(async options => {
    const {launchSalix} = await import('/content-host.js');
    try { globalThis.application = await launchSalix({target:document.querySelector('main'),expression:'main()',...options}); return null; }
    catch (error) { return error.message; }
  }, options);
  try {
    browser = await chromium.launch({executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium', args:['--no-sandbox']});
    for (const wasmURL of ['interpreter.wasm', 'compiled.wasm']) {
      await check(`${wasmURL} starts, and a trap in an event shows an error above the frozen frame`, async page => {
        assert.equal(await launch(page, {wasmURL}), null);
        const frame = page.frameLocator('iframe');
        assert.equal(await frame.locator('p').textContent(), 'Ready');
        await frame.locator('button').click();
        await page.waitForFunction(() => application.controller.closed);
        assert.equal(await page.locator('[role=alert]').allTextContents().then(items => items.join('|')), 'Application stopped: unreachable');
        assert.equal(await page.locator('iframe').count(), 1);
        assert.equal(await frame.locator('p').textContent(), 'Ready');
      });
    }
    await check('A trap at the start gives its cause', async page => {
      assert.equal(await launch(page, {wasmURL:'trap-at-start.wasm'}), 'unreachable');
      assert.equal(await page.locator('iframe').count(), 0);
    });
    await check('A caller that disposes the runtime removes the frame without an error', async page => {
      assert.equal(await launch(page, {wasmURL:'interpreter.wasm'}), null);
      await page.evaluate(() => application.runtime.dispose());
      assert.equal(await page.locator('iframe').count(), 0);
      assert.equal(await page.locator('[role=alert]').count(), 0);
    });
    await check('Module loading requires its exports', async page => {
      for (const options of [{entryModule:'Main'}, {moduleRoots:['./src/']}]) {
        assert.equal(await launch(page, {wasmURL:'compiled.wasm',...options}), 'The Wasm export module_prepare is missing.');
      }
      assert.equal(await page.evaluate(async () => {
        const {RascalRuntime} = await import('/runtime-client.js');
        return new RascalRuntime({wasmURL:'compiled.wasm',preparedModules:'prepared.bin'}).ready.then(() => null, error => error.message);
      }), 'The Wasm export module_load_prepared is missing.');
    });
  } finally {
    if (browser) await browser.close();
    await new Promise(resolve => server.close(resolve));
  }
  if (failures) process.exitCode = 1;
})().catch(error => { console.error(error); process.exitCode = 1; });
