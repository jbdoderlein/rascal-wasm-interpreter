'use strict';
// D58: time saved-module checks in BetterRascal. Build its dist/ first.
// Usage: node prepared_browser.cjs BETTERRASCAL_DIRECTORY source|prepared
const {spawn} = require('node:child_process');
const {once} = require('node:events');
const path = require('node:path');

const [directory, mode] = process.argv.slice(2);
const {chromium} = require(path.resolve(directory, 'node_modules/playwright'));

const large = count => ['module Main', 'import List;', 'data Shape = circle(int radius) | square(int side);',
  ...Array.from({length: count}, (_, i) => `int f${i}(Shape s, list[int] xs) {\n  int total = ${i};\n  for (x <- xs, x > 0) total += x;\n  if (circle(r) := s) return total + r + size(xs);\n  switch (s) { case square(n): return n; }\n  return ${i > 0 ? `f${i - 1}(s, xs)` : 'total'};\n}`),
  ''].join('\n');
const small = 'module Main\nimport Map;\npublic set[int] keys(map[int,str] input) = domain(input);\n';

async function main() {
  const server = spawn('python3', [path.resolve(directory, 'scripts/serve.py'), '--port', '0']);
  server.stderr.resume();
  let browser;
  try {
    let output = '';
    for await (const chunk of server.stdout) {
      output += chunk;
      if (/http:\/\/127\.0\.0\.1:\d+/.test(output)) break;
    }
    browser = await chromium.launch({executablePath: '/usr/bin/chromium', args: ['--no-sandbox']});
    const context = await browser.newContext({serviceWorkers: 'block'});
    if (mode === 'source') {
      await context.route('**/js/checker.js', async route => {
        const response = await route.fetch();
        const body = (await response.text()).replace(/^\s*preparedModules:.*\n/m, '');
        await route.fulfill({response, body});
      });
    }
    const page = await context.newPage();
    let artifactRequests = 0;
    context.on('request', request => { if (request.url().endsWith('/modules.prepared')) artifactRequests++; });
    await page.goto(output.match(/http:\/\/127\.0\.0\.1:\d+/)[0]);
    await page.waitForFunction(() => document.getElementById('status').textContent === 'Ready');
    await page.getByRole('button', {name: 'Settings and help'}).click();
    await page.getByRole('checkbox', {name: 'Type check on save'}).check();
    await page.getByRole('button', {name: 'Close settings and help'}).click();
    const editor = page.locator('.code-box:not([hidden]) .cm-content');
    const report = {mode};
    const save = async (name, source) => {
      await page.evaluate(code => editors[current_editor()].setValue(code), source);
      await page.waitForFunction(() => !/No errors|\d+ errors?|Cannot check/.test(document.getElementById('checker-status').textContent));
      const start = Date.now();
      await editor.press('Control+s');
      await page.waitForFunction(() => /No errors|\d+ errors?|Cannot check/.test(document.getElementById('checker-status').textContent), null, {timeout: 600000});
      report[name] = {ms: Date.now() - start, status: await page.locator('#checker-status').textContent()};
      console.error(name, JSON.stringify(report[name]));
    };
    await save('firstSave', small);
    await save('secondSave', small + '\n');
    await save('large10Save', large(10));
    report.artifactRequests = artifactRequests;
    console.log(JSON.stringify(report));
  } finally {
    await browser?.close();
    if (server.exitCode === null) { server.kill(); await once(server, 'exit'); }
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
