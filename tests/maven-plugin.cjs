// Check the web application of maven-plugin/example in Chromium. Run `mvn package` in the example first.
// Supply a URL to check a running `mvn rascal-wasm:serve`. Otherwise, the test serves the files.
// Its server sends no isolation headers and uses a subdirectory, as GitHub Pages does.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const { chromium } = require('playwright');

const root = path.join(__dirname, '../maven-plugin/example/target/rascal-wasm');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm' };
const server = http.createServer((request, response) => {
  const name = decodeURIComponent(new URL(request.url, 'http://localhost').pathname);
  const file = path.join(root, name.replace(/^\/app\//, '/').replace(/\/$/, '/index.html'));
  if (!name.startsWith('/app/') || !file.startsWith(root) || !fs.existsSync(file)) {
    response.writeHead(404).end();
    return;
  }
  response.writeHead(200, { 'Content-Type': types[path.extname(file)] || 'text/plain', 'Access-Control-Allow-Origin': '*' });
  fs.createReadStream(file).pipe(response);
});

(async () => {
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium' });
  try {
    const page = await browser.newPage();
    page.on('console', message => message.type() === 'error' && console.error(message.text()));
    await page.goto(process.argv[2] || `http://127.0.0.1:${server.address().port}/app/`);
    const app = page.frameLocator('iframe');
    await Promise.race([
      app.locator('li').first().waitFor({ timeout: 40000 }),
      page.locator('pre[role=alert]').waitFor({ timeout: 40000 })
        .then(async () => { throw new Error(await page.locator('pre[role=alert]').textContent()); }),
    ]);
    assert.deepEqual(await app.locator('li').allTextContents(), ['Read a file of the project.']);
    assert.equal(await app.locator('body').evaluate(body => getComputedStyle(body).color), 'rgb(20, 60, 90)');
    await app.locator('input').fill('Add a note.');
    await app.locator('button').click();
    await app.locator('li').nth(1).waitFor({ timeout: 10000 });
    assert.deepEqual(await app.locator('li').allTextContents(), ['Read a file of the project.', 'Add a note.']);
    console.log('Maven plugin example: project file, stylesheet, input, and update passed.');
  } finally {
    await browser.close();
    server.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
