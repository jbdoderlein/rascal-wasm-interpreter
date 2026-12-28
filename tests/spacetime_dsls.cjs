'use strict';

// Run after the coordinator builds the gallery: node tests/spacetime_dsls.cjs
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { chromium } = require('playwright');

const root = path.resolve(__dirname, '..');
const artifacts = path.join(__dirname, 'artifacts');
const resultsPath = path.join(root, 'experiments/spacetime-dsls/browser-results.json');
const dsls = ['QL', 'Kata', 'Logo', 'SSLogo', 'MetaLogo'];
const slugs = ['ql', 'kata', 'logo', 'sslogo', 'metalogo'];
const timeout = 180000;

async function main() {
  const started = Date.now();
  const report = { passed: false, checks: [], console: [], pageErrors: [], screenshots: [] };
  let browser, page, server, serverExit, stage = 'server';
  let serverLog = '';
  fs.mkdirSync(artifacts, { recursive: true });

  async function screenshot(name) {
    const target = path.join(artifacts, `spacetime-dsls-${name}.png`);
    await page.screenshot({ path: target, fullPage: true });
    report.screenshots.push(path.relative(root, target));
  }

  function capture(target, name) {
    target.on('console', message => report.console.push({ page: name, type: message.type(), text: message.text(), location: message.location() }));
    target.on('pageerror', error => report.pageErrors.push({ page: name, message: error.stack || error.message }));
  }

  async function healthy(target = page) {
    assert.deepEqual(await target.locator('[role=alert]').allTextContents(), [], 'An application reported an error.');
    assert.equal(await target.evaluate(() => [...applications.values()].some(app => app.controller.closed)), false,
      'An application controller closed.');
    assert.deepEqual(report.pageErrors, [], 'The browser reported an uncaught error.');
    // The standalone page has no favicon. Keep its message in the report.
    assert.deepEqual(report.console.filter(row => row.type === 'error' &&
      !row.location.url.endsWith('/favicon.ico')), [], 'The browser console reported an error.');
  }

  async function ready(target, dsl, slug) {
    await target.waitForFunction(({ dsl, slug }) => {
      const errors = [...document.querySelectorAll('[role=alert]')].map(node => node.textContent);
      if (errors.length) throw Error(errors.join('\n'));
      const app = globalThis.applications?.get(dsl);
      if (app?.controller.closed) throw Error(`${dsl} controller closed.`);
      return !!app && !!document.querySelector(`#panel-${slug} iframe`);
    }, { dsl, slug }, { timeout });
    const frame = await target.locator(`#panel-${slug} iframe`).contentFrame();
    // The Content host returns after client initialization. Wait for the graph too.
    await frame.locator('#cyto_trace canvas').first().waitFor({ timeout });
    return frame;
  }

  async function select(index) {
    const tab = page.locator(`#tab-${slugs[index]}`);
    await tab.click();
    await page.waitForFunction(slug => location.hash === `#${slug}` &&
      document.querySelector(`#tab-${slug}`).getAttribute('aria-selected') === 'true', slugs[index]);
    const frame = await ready(page, dsls[index], slugs[index]);
    await healthy();
    return frame;
  }

  async function remember(index) {
    await page.evaluate(({ dsl, slug }) => {
      const app = applications.get(dsl);
      const iframe = document.querySelector(`#panel-${slug} iframe`);
      const record = { app, runtime: app.runtime, controller: app.controller, iframe, window: iframe.contentWindow, callbacks: [] };
      __galleryTest.apps.set(dsl, record);
      const content = app.runtime.content.bind(app.runtime);
      app.runtime.content = async request => {
        try {
          const result = await content(request);
          record.callbacks.push({ request, result });
          return result;
        } catch (error) {
          record.callbacks.push({ request, error: error.message });
          throw error;
        }
      };
    }, { dsl: dsls[index], slug: slugs[index] });
  }

  async function isolation(target, slug) {
    assert.equal(await target.evaluate(() => crossOriginIsolated), true);
    assert.equal(await target.locator(`#panel-${slug} iframe`).getAttribute('sandbox'), 'allow-scripts allow-downloads');
    assert.equal(await target.locator(`#panel-${slug} iframe`).evaluate(node => node.contentDocument === null), true);
  }

  async function graphs(frame) {
    return frame.locator('[id^="cyto_trace"]').evaluateAll(nodes => nodes.map(node => {
      const cy = node._cyreg?.cy;
      return { id: node.id, nodes: cy?.nodes().filter(n => !n.hasClass('box')).map(n => n.id()).sort(),
        edges: cy?.edges().map(e => e.id()).sort(), current: cy?.nodes('.current').map(n => n.id()).sort() };
    }));
  }

  async function waitGraphChange(frame, before) {
    await frame.locator(`#${before.id}`).evaluate((node, before) => new Promise((resolve, reject) => {
      const deadline = performance.now() + 60000;
      function poll() {
        const cy = document.getElementById(before.id)?._cyreg?.cy;
        const nodes = cy?.nodes().filter(n => !n.hasClass('box')).map(n => n.id()).sort();
        const edges = cy?.edges().map(e => e.id()).sort();
        if (nodes && (JSON.stringify(nodes) !== JSON.stringify(before.nodes) || JSON.stringify(edges) !== JSON.stringify(before.edges))) return resolve();
        if (performance.now() > deadline) return reject(Error(`Trace ${before.id} did not change.`));
        requestAnimationFrame(poll);
      }
      poll();
    }), before);
  }

  async function idle(frame) {
    // Use the original client's queue. A completed callback can schedule another send.
    await frame.locator('body').evaluate(() => new Promise((resolve, reject) => {
      const deadline = performance.now() + 60000;
      let quiet = 0;
      function poll() {
        const client = window.$salix;
        quiet = client && !client.renderRequested && client.queue.length === 0 ? quiet + 1 : 0;
        if (quiet >= 3) return resolve();
        if (performance.now() > deadline) return reject(Error('The Salix client did not become idle.'));
        requestAnimationFrame(poll);
      }
      poll();
    }));
    await healthy();
  }

  async function lines(frame) {
    return frame.locator('.logo-canvas svg line').evaluateAll(nodes => nodes.map(node =>
      ['x1', 'y1', 'x2', 'y2'].map(name => node.getAttribute(name))));
  }

  async function changeSlider(frame) {
    const slider = frame.locator('.logo-app input[type=range]:enabled').first();
    // Expand only the panels that contain this input, from the outside to the inside.
    await slider.evaluate(node => {
      const panels = [];
      for (let parent = node.parentElement; parent; parent = parent.parentElement) {
        if (parent.matches('.st-panel.st-collapsed')) panels.unshift(parent);
      }
      for (const panel of panels) panel.querySelector(':scope > .st-panel-head [data-st-toggle]').click();
    });
    await slider.waitFor({ state: 'visible' });
    const value = await slider.evaluate(node => String(Number(node.value) < Number(node.max) ? Number(node.value) + 1 : Number(node.value) - 1));
    // These applications bind onChange. Dispatch the same event after setting the input property.
    await slider.fill(value);
    await slider.dispatchEvent('change');
    return value;
  }

  try {
    server = spawn('python3', [path.join(root, 'scripts/serve-standalone.py'), '--example', 'spacetime-dsls', '--port', '0'], { cwd: root });
    serverExit = new Promise(resolve => server.once('exit', resolve));
    server.stderr.on('data', chunk => { serverLog += chunk; });
    const base = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(Error('The standalone server did not start.')), 15000);
      server.stdout.on('data', chunk => {
        serverLog += chunk;
        const match = serverLog.match(/http:\/\/127\.0\.0\.1:\d+/);
        if (match) { clearTimeout(timer); resolve(match[0]); }
      });
      server.once('error', error => { clearTimeout(timer); reject(error); });
      server.once('exit', code => { clearTimeout(timer); reject(Error(`The server exited with code ${code}.\n${serverLog}`)); });
    });
    stage = 'Chromium';
    browser = await chromium.launch({ headless: true, executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium', args: ['--no-sandbox'] });
    report.browser = await browser.version();
    page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
    page.setDefaultTimeout(60000);
    capture(page, 'gallery');
    await page.addInitScript(() => {
      globalThis.__galleryTest = { apps: new Map(), framesAdded: [] };
      new MutationObserver(records => {
        for (const record of records) for (const node of record.addedNodes) {
          if (node.nodeType !== Node.ELEMENT_NODE) continue;
          const frames = node.matches('iframe') ? [node] : [...node.querySelectorAll('iframe')];
          for (const frame of frames) __galleryTest.framesAdded.push(frame);
        }
      }).observe(document, { childList: true, subtree: true });
    });

    stage = 'default entry and lazy start';
    await page.goto(base);
    let frame = await ready(page, 'QL', 'ql');
    assert.deepEqual(await page.evaluate(() => [...applications.keys()]), ['QL']);
    assert.equal(await page.locator('iframe').count(), 1);
    assert.equal(await page.locator('#tab-ql').getAttribute('aria-selected'), 'true');
    for (const slug of slugs.slice(1)) assert.equal(await page.locator(`#panel-${slug}`).evaluate(node => node.hidden), true);
    await remember(0);
    await isolation(page, 'ql');
    await idle(frame);
    report.checks.push('Default entry starts QL only. The host is isolated and the frame has an opaque origin.');

    stage = 'QL answer';
    const qlBefore = (await graphs(frame))[0];
    const checkbox = frame.locator('input[type=checkbox]').first();
    await checkbox.setChecked(!await checkbox.isChecked());
    await waitGraphChange(frame, qlBefore);
    await idle(frame);
    report.checks.push('A QL answer creates a trace transition.');

    stage = 'QL source edit from a past state';
    await frame.locator('#cyto_trace').evaluate(node => node._cyreg.cy.getElementById('0').emit('click'));
    await frame.getByRole('button', {name:'Go live', exact:true}).waitFor();
    await idle(frame);
    const beforeEdit = (await graphs(frame))[0];
    const source = frame.locator('textarea.st-code:not([readonly])').first();
    const code = await source.inputValue();
    assert.ok(code.includes('Tax Office example'));
    await source.fill(code.replace('Tax Office example', 'Tax Office branch'));
    await frame.getByRole('button', {name:'Commit', exact:true}).waitFor();
    await waitGraphChange(frame, beforeEdit);
    await idle(frame);
    await frame.getByRole('button', {name:'Commit', exact:true}).click();
    await idle(frame);
    assert.equal(await frame.getByRole('button', {name:'Commit', exact:true}).count(), 0);
    assert.ok((await graphs(frame))[0].nodes.length > qlBefore.nodes.length + 1);
    const live = frame.getByRole('button', {name:'Go live', exact:true});
    if (await live.count()) { await live.click(); await idle(frame); }
    const qlChecked = await checkbox.isChecked();
    const qlGraph = await graphs(frame);
    await screenshot('ql');
    report.checks.push('Editing QL source from a past state creates and commits an aligned branch.');

    stage = 'Kata object';
    frame = await select(1);
    await remember(1);
    await idle(frame);
    const kataBefore = (await graphs(frame))[0];
    const rows = frame.locator('table tbody tr');
    const rowCount = await rows.count();
    await frame.getByRole('button', { name: 'Add', exact: true }).click();
    await waitGraphChange(frame, kataBefore);
    await idle(frame);
    assert.equal(await rows.count(), rowCount + 1);
    await screenshot('kata');
    report.checks.push('Kata Add creates an object and a trace transition.');

    stage = 'Kata type error';
    const kataSource = frame.locator('textarea.st-code:not([readonly])').first();
    const kataCode = await kataSource.inputValue();
    const wrongCode = kataCode.replace('age + 2', 'age + unknown');
    assert.notEqual(wrongCode, kataCode);
    await kataSource.fill(wrongCode);
    await frame.getByText('Type Checking Error').first().waitFor();
    await kataSource.fill(kataCode);
    await frame.getByText('Type Checking Error').first().waitFor({ state: 'detached' });
    await idle(frame);
    assert.equal(await page.locator('[role=alert]').count(), 0);
    await frame.getByRole('button', { name: 'Add', exact: true }).click();
    await rows.nth(rowCount + 1).waitFor();
    await idle(frame);
    const kataGraph = await graphs(frame);
    report.checks.push('An unknown name in the Kata source shows a type error, and Kata continues.');

    stage = 'Logo slider';
    frame = await select(2);
    await remember(2);
    await idle(frame);
    const logoBefore = (await graphs(frame))[0];
    const logoLinesBefore = await lines(frame);
    const logoValue = await changeSlider(frame);
    await waitGraphChange(frame, logoBefore);
    await idle(frame);
    assert.notDeepEqual(await lines(frame), logoLinesBefore);
    const logoLines = await lines(frame);
    const logoGraph = await graphs(frame);
    await screenshot('logo');
    report.checks.push('A Logo slider change changes SVG lines and the trace.');

    stage = 'SSLogo scheduled steps';
    frame = await select(3);
    await remember(3);
    await idle(frame);
    const ssBefore = (await graphs(frame))[0];
    const ssLinesBefore = await lines(frame);
    const ssValue = await changeSlider(frame);
    await waitGraphChange(frame, ssBefore);
    await idle(frame);
    assert.notDeepEqual(await lines(frame), ssLinesBefore);
    const scheduled = await page.evaluate(() => __galleryTest.apps.get('SSLogo').callbacks.map(row => {
      if (!row.result?.response?.mimeType.startsWith('application/json')) return null;
      return JSON.parse(row.result.response.body);
    }).filter(Boolean));
    assert.ok(scheduled.filter(reply => reply.commands?.some(cmd => cmd.name === 'send')).length >= 2,
      'SSLogo must schedule successive doStep messages through send commands.');
    assert.ok(scheduled.length >= 3, 'SSLogo must process the scheduled callbacks.');
    const ssLines = await lines(frame);
    const ssGraph = await graphs(frame);
    await screenshot('sslogo');
    report.checks.push('SSLogo changes the slider, processes successive send commands, and draws the completed run.');

    stage = 'Meta Logo nested controls';
    frame = await select(4);
    await remember(4);
    await idle(frame);
    await frame.locator('#cyto_trace1 canvas').first().waitFor();
    assert.equal(await frame.locator('.st-app .st-app').count(), 1);
    assert.ok(await frame.getByRole('button', { name: 'Pause', exact: true }).count() >= 2);
    // spacetime2 starts with an empty Control program. Both source editors must exist.
    assert.ok(await frame.locator('textarea').count() >= 2);
    const metaBefore = await graphs(frame);
    assert.deepEqual(metaBefore.map(graph => graph.id).sort(), ['cyto_trace', 'cyto_trace1']);
    const metaLinesBefore = await lines(frame);
    const metaValue = await changeSlider(frame);
    for (const graph of metaBefore) await waitGraphChange(frame, graph);
    await idle(frame);
    assert.notDeepEqual(await lines(frame), metaLinesBefore);
    const metaLines = await lines(frame);
    const metaGraph = await graphs(frame);
    await screenshot('metalogo');
    report.checks.push('Meta Logo contains nested SpaceTime controls. Its slider changes SVG lines and both traces.');

    stage = 'keyboard navigation and retained state';
    // End, wrap in both directions, Home, and adjacent navigation reuse all five applications.
    await page.locator('#tab-metalogo').focus();
    for (const [key, index] of [['ArrowRight', 0], ['ArrowLeft', 4], ['Home', 0], ['End', 4], ['ArrowLeft', 3], ['ArrowLeft', 2], ['ArrowLeft', 1]]) {
      await page.keyboard.press(key);
      const slug = slugs[index];
      await page.waitForFunction(slug => document.activeElement?.id === `tab-${slug}` && location.hash === `#${slug}` &&
        document.querySelector(`#tab-${slug}`).getAttribute('aria-selected') === 'true', slug);
      assert.equal(await page.locator('[role=tab][aria-selected=true]').count(), 1);
      assert.equal(await page.locator('[role=tab][tabindex="0"]').count(), 1);
      assert.equal(await page.locator(`#panel-${slug}`).evaluate(node => node.hidden), false);
    }
    const saved = [qlGraph, kataGraph, logoGraph, ssGraph, metaGraph];
    for (let index = 0; index < dsls.length; index++) {
      frame = await select(index);
      await idle(frame);
      assert.equal(await page.evaluate(({ dsl, slug }) => {
        const saved = __galleryTest.apps.get(dsl), app = applications.get(dsl);
        const iframe = document.querySelector(`#panel-${slug} iframe`);
        return app === saved.app && app.runtime === saved.runtime && app.controller === saved.controller &&
          iframe === saved.iframe && iframe.contentWindow === saved.window;
      }, { dsl: dsls[index], slug: slugs[index] }), true, `${dsls[index]} lost its application or frame identity.`);
      await isolation(page, slugs[index]);
      assert.deepEqual(await graphs(frame), saved[index]);
      if (index === 0) assert.equal(await frame.locator('input[type=checkbox]').first().isChecked(), qlChecked);
      if (index === 1) assert.equal(await frame.locator('table tbody tr').count(), rowCount + 2);
      if (index >= 2) {
        assert.equal(await frame.locator('.logo-app input[type=range]:enabled').first().inputValue(), [logoValue, ssValue, metaValue][index - 2]);
        assert.deepEqual(await lines(frame), [logoLines, ssLines, metaLines][index - 2]);
      }
    }
    assert.deepEqual(await page.evaluate(() => [...applications.keys()]), dsls);
    assert.equal(await page.evaluate(() => __galleryTest.framesAdded.length), 5, 'Each DSL must create its frame only once.');
    assert.equal(await page.evaluate(() => new Set([...applications.values()].map(app => app.runtime)).size), 5);
    assert.equal(await page.evaluate(() => new Set([...applications.values()].map(app => app.controller)).size), 5);
    report.checks.push('Tab keys select and focus tabs. Each application retains its state, runtime, controller, and frame.');

    stage = 'direct hash entry';
    const entry = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
    capture(entry, 'hash-entry');
    try {
      await entry.goto(`${base}/#logo`);
      const entryFrame = await ready(entry, 'Logo', 'logo');
      assert.deepEqual(await entry.evaluate(() => [...applications.keys()]), ['Logo']);
      assert.equal(await entry.locator('iframe').count(), 1);
      assert.equal(await entry.locator('#tab-logo').getAttribute('aria-selected'), 'true');
      await isolation(entry, 'logo');
      await entryFrame.locator('.logo-app input[type=range]').first().waitFor();
      await healthy(entry);
    } finally {
      await entry.evaluate(() => Promise.all([...applications.values()].map(app => app.close()))).catch(() => {});
      await entry.close();
    }
    report.checks.push('Direct #logo entry starts Logo only.');

    stage = 'final diagnostics';
    await healthy();
    report.callbacks = await page.evaluate(() => Object.fromEntries([...__galleryTest.apps].map(([dsl, record]) => [dsl, record.callbacks])));
    for (const [dsl, callbacks] of Object.entries(report.callbacks)) {
      assert.ok(callbacks.length > 0, `${dsl} did not execute a callback.`);
      assert.ok(callbacks.every(row => !row.error && !row.result.diagnostic), `${dsl} reported a callback error.`);
    }
    report.passed = true;
    report.visualQA = 'Screenshots are available for coordinator review. This test does not perform visual approval.';
    console.log(`${report.checks.length} SpaceTime DSL gallery checks passed.`);
  } catch (error) {
    report.error = error.stack || String(error);
    if (page && !page.isClosed()) {
      await screenshot('failure').catch(() => {});
      report.applicationErrors = await page.locator('[role=alert]').allTextContents().catch(() => []);
      report.callbacks = await page.evaluate(() => Object.fromEntries([...(__galleryTest?.apps || [])].map(([dsl, record]) => [dsl, record.callbacks]))).catch(() => ({}));
    }
    throw error;
  } finally {
    report.stage = stage;
    report.elapsedMs = Date.now() - started;
    report.serverLog = serverLog;
    if (browser) await browser.close();
    if (server && server.exitCode === null && server.signalCode === null) {
      server.kill();
      await serverExit;
    }
    fs.writeFileSync(resultsPath, JSON.stringify(report, null, 2) + '\n');
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
