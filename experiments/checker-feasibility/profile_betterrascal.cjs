'use strict';

const assert = require('node:assert/strict');
const {spawn} = require('node:child_process');
const {once} = require('node:events');
const fs = require('node:fs');
const path = require('node:path');

async function main() {
  assert.equal(process.argv.length, 4, 'Pass the BetterRascal directory and JSON output path.');
  const cwd = path.resolve(process.argv[2]);
  const {chromium} = require(require.resolve('playwright', {paths: [cwd]}));
  const server = spawn('python3', ['scripts/serve.py', '--port', '0'], {cwd});
  server.stderr.resume();
  let browser;
  try {
    const [line] = await once(server.stdout, 'data');
    const url = line.toString().match(/http:\/\/127\.0\.0\.1:\d+/)[0];
    browser = await chromium.launch({
      executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium',
      args: ['--no-sandbox'],
    });
    const page = await browser.newPage();
    const requests = [];
    page.on('request', request => {
      const relative = new URL(request.url()).pathname;
      if (relative.includes('/checker/')) requests.push(relative);
    });
    await page.goto(url);
    await page.waitForFunction(() => document.getElementById('status').textContent === 'Ready');
    await page.getByRole('button', {name:'Settings and help'}).click();
    await page.getByRole('checkbox', {name:'Type check on save'}).check();
    await page.getByRole('button', {name:'Close settings and help'}).click();
    assert.deepEqual(requests, []);
    const source = 'module Main\nimport Map;\npublic set[int] keys(map[int,str] input) = domain(input);\n';
    await page.evaluate(code => editors[current_editor()].setValue(code), source);
    const saves = [];
    for (let index = 0; index < 6; index++) {
      await page.evaluate(() => {
        const status = document.getElementById('checker-status');
        const start = performance.now();
        const stages = [];
        window.savedTiming = new Promise(resolve => {
          const observer = new MutationObserver(() => {
            const message = status.textContent;
            stages.push({message, milliseconds: performance.now() - start});
            if (message.endsWith('No errors') || /Cannot check/.test(message)) {
              observer.disconnect();
              resolve(stages);
            }
          });
          observer.observe(status, {childList: true, subtree: true, characterData: true});
        });
      });
      await page.locator('.code-box:not([hidden]) .cm-content').press('Control+s');
      const timing = await page.evaluate(() => Promise.race([window.savedTiming, new Promise((_, reject) =>
        setTimeout(() => reject(new Error('Checker did not finish in time.')), 95000))]));
      assert.match(timing.at(-1).message, /Main\.rsc · No errors/);
      saves.push(timing);
    }
    assert.equal(requests.filter(path => path.endsWith('workspace.json')).length, 1);
    assert.ok(requests.includes('/runtime/checker/models/Map.tpl'));
    const report = {browser: browser.version(), source, saves, requests};
    fs.writeFileSync(process.argv[3], JSON.stringify(report, null, 2) + '\n');
    console.log(JSON.stringify(report));
  } finally {
    await browser?.close();
    if (server.exitCode === null) {
      server.kill();
      await once(server, 'exit');
    }
  }
}

main().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
