'use strict';

// Run after the build: python3 scripts/build-standalone.py --example drambiguity && node tests/drambiguity.cjs
// Dr Ambiguity runs unchanged from libraries/drambiguity on the grammar in examples/drambiguity.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { spawn } = require('node:child_process');
const { chromium } = require('playwright');

const root = path.resolve(__dirname, '..');
const artifacts = path.join(__dirname, 'artifacts');
const timeout = 180000;

async function main() {
  const errors = [];
  const external = [];
  let browser, server, serverLog = '';
  fs.mkdirSync(artifacts, { recursive: true });
  try {
    server = spawn('python3', [path.join(root, 'scripts/serve-standalone.py'), '--example', 'drambiguity', '--port', '0'], { cwd: root });
    server.stderr.on('data', chunk => { serverLog += chunk; });
    const url = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(Error(`The standalone server did not start.\n${serverLog}`)), 15000);
      server.stdout.on('data', chunk => {
        serverLog += chunk;
        const match = serverLog.match(/http:\/\/127\.0\.0\.1:\d+/);
        if (match) { clearTimeout(timer); resolve(match[0]); }
      });
      server.once('exit', code => { clearTimeout(timer); reject(Error(`The server exited with code ${code}.\n${serverLog}`)); });
    });
    browser = await chromium.launch();
    const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
    page.on('console', message => {
      if (message.type() === 'error' && !message.location().url.endsWith('/favicon.ico')) errors.push(message.text());
    });
    page.on('pageerror', error => errors.push(error.stack || error.message));
    // The CDN URLs in DrAmbiguity.rsc must resolve to the vendored assets.
    page.on('request', request => {
      if (!request.url().startsWith(url) && !request.url().startsWith('data:') && !request.url().startsWith('blob:')) {
        external.push(request.url());
      }
    });
    await page.goto(`${url}/`);
    const frame = page.locator('iframe').first().contentFrame();
    await frame.getByText('Diagnosis', { exact: true }).waitFor({ timeout });
    await page.locator('.logo-loader').waitFor({ state: 'detached', timeout: 30000 });
    const content = page.frames().find(candidate => candidate !== page.mainFrame());
    const styles = await content.evaluate(() => ({
      jquery: typeof window.jQuery,
      bootstrap: typeof window.jQuery?.fn?.modal,
      font: getComputedStyle(document.body).fontFamily,
    }));
    assert.equal(styles.jquery, 'function', 'jQuery loads.');
    assert.equal(styles.bootstrap, 'function', 'The Bootstrap bundle loads.');
    assert.match(styles.font, /Segoe UI/, 'The Bootstrap stylesheet applies.');

    const tab = async name => {
      await frame.getByText(name, { exact: true }).first().click();
    };
    await tab('Sentence');
    await frame.getByText(/ambiguous, and it has no nested ambiguity/).waitFor({ timeout });
    await tab('Graphic');
    await frame.getByText('This tree is ambiguous, and it has no nested ambiguity.').waitFor({ timeout });
    await tab('Diagnosis');
    await frame.getByText('e+(e+e)').waitFor({ timeout });
    await frame.getByText('(e+e)+e').waitFor({ timeout });
    await page.screenshot({ path: path.join(artifacts, 'drambiguity-diagnosis.png') });

    // Grammar: Format calls lang::rascal::format::Rascal. Commit adds a version.
    await tab('Grammar');
    const editor = frame.locator('textarea').first();
    await editor.waitFor({ timeout });
    await editor.fill('syntax E = "e" | E "+" E | "(" E ")";');
    await frame.getByText('Format', { exact: true }).click();
    await frame.locator('textarea').first().evaluate((node, timeout) => new Promise((resolve, reject) => {
      const deadline = performance.now() + timeout;
      (function poll() {
        // The JVM formatter also leaves a blank line after the module header that formatGrammar removes.
        if (node.value.includes('syntax E\n    = "e"\n    | E "+" E\n')) return resolve();
        if (performance.now() > deadline) return reject(Error(`Format did not change the grammar: ${JSON.stringify(node.value)}`));
        requestAnimationFrame(poll);
      })();
    }), timeout);
    const versions = frame.getByRole('button', { name: 'revert' });
    await versions.first().waitFor({ timeout });
    const before = await versions.count();
    // DrAmbiguity.rsc enables Commit only with a commit message.
    const message = frame.locator('input.list-group-item');
    await message.fill('add brackets');
    await message.press('Tab');
    await frame.locator('button:not(.disabled)', { hasText: 'Commit' }).click({ timeout });
    const deadline = Date.now() + timeout;
    while (await versions.count() <= before) {
      if (Date.now() > deadline) {
        await page.screenshot({ path: path.join(artifacts, 'drambiguity-commit.png') });
        throw Error('Commit did not add a grammar version.');
      }
      await page.waitForTimeout(250);
    }
    await page.screenshot({ path: path.join(artifacts, 'drambiguity-grammar.png') });

    // File > Save... writes the model with IO::iprintToString (salix::util::SaveLoad).
    const download = page.waitForEvent('download', { timeout });
    await frame.getByText('File', { exact: true }).click();
    await frame.getByText('Save...', { exact: true }).click();
    const saved = await download;
    assert.equal(saved.suggestedFilename(), 'state.dra');
    const model = fs.readFileSync(await saved.path(), 'utf8');
    assert.match(model, /^model\(\n/, 'The saved model is indented text.');
    assert.match(model, /add brackets/, 'The saved model contains the committed version.');

    // File > Load... reads the saved model with ValueIO::readTextValueString.
    const chooser = page.waitForEvent('filechooser', { timeout });
    await frame.getByText('File', { exact: true }).click();
    await frame.getByText('Load...', { exact: true }).click();
    await (await chooser).setFiles(await saved.path());
    await frame.getByText('add brackets', { exact: true }).waitFor({ timeout });

    assert.deepEqual(external, [], 'The page requests only local files.');
    assert.deepEqual(errors, [], 'The browser reported an error.');
    console.log('Dr Ambiguity browser check passed.');
  } finally {
    await browser?.close();
    server?.kill();
  }
}

main().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
