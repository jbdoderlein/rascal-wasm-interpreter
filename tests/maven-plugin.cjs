// Check the web application of maven-plugin/example in Chromium. Run `mvn package` in the example first.
// Supply a URL to check a running `mvn rascal-wasm:serve`. Otherwise, the test serves the files.
// Its server sends no isolation headers and uses a subdirectory, as GitHub Pages does.
// With --compiled-stub, check the compiled mode of the plugin with a stub of the compile script. This needs no browser.
const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const fs = require('node:fs');
const http = require('node:http');
const os = require('node:os');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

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

function compiledStub() {
  const directory = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'rascal-wasm-maven-')));
  try {
    // The space and the letter check the file URIs in compiler errors.
    const example = path.join(directory, 'my \u00e9xample');
    const source = path.join(__dirname, '../maven-plugin/example');
    fs.cpSync(source, example, { recursive: true, filter: file => file !== path.join(source, 'target') });
    const site = path.join(example, 'target/rascal-wasm');
    const checkout = path.join(directory, 'checkout');
    const script = path.join(checkout, 'scripts/compile-standalone.sh');
    const record = path.join(checkout, 'arguments');
    fs.mkdirSync(path.join(checkout, 'src/compiler'), { recursive: true });
    fs.mkdirSync(path.dirname(script));
    fs.writeFileSync(path.join(checkout, 'Cargo.toml'), '');
    const stub = text => fs.writeFileSync(script, `#!/bin/sh\nprintf '%s\\n' "$@" > '${record}'\n${text}\n`, { mode: 0o755 });
    const build = (...options) => {
      const result = spawnSync('mvn', ['-B', '-f', path.join(example, 'pom.xml'), 'rascal-wasm:package', ...options],
        { encoding: 'utf8' });
      if (result.error) throw result.error;
      return { status: result.status, log: result.stdout + result.stderr };
    };
    const compiled = '-Drascal-wasm.compiled=true';
    const runtime = `-Drascal-wasm.runtimeCheckout=${checkout}`;

    stub('printf compiled > "$4"');
    let result = build(compiled, runtime);
    assert.equal(result.status, 0, result.log);
    const work = path.join(example, 'target/rascal-wasm-work');
    const modules = path.join(work, 'modules');
    assert.deepEqual(fs.readFileSync(record, 'utf8').trimEnd().split('\n'), ['--application', 'notesWebApp()', '-Os',
      path.join(work, 'application.wasm'), path.join(modules, 'demo/Notes.rsc'), modules]);
    assert.ok(fs.existsSync(path.join(modules, 'salix/App.rsc')));
    assert.equal(fs.readFileSync(path.join(site, 'runtime/rascal_wasm_interpreter.wasm'), 'utf8'), 'compiled');
    assert.deepEqual(fs.readdirSync(site, { recursive: true }).filter(name => name.endsWith('.rsc')), []);
    for (const name of ['assets/demo/style.css', 'project/src/main/rascal/demo/notes.txt', 'runtime/index.js']) {
      assert.ok(fs.existsSync(path.join(site, name)), name);
    }
    const page = fs.readFileSync(path.join(site, 'index.html'), 'utf8');
    assert.doesNotMatch(page, /entryModule|moduleRoots|@[A-Z]+@/);
    assert.match(page, /expression: "notesWebApp\(\)",/);

    const uri = pathToFileURL(path.join(modules, 'demo/Notes.rsc'));
    stub(`echo 'Unsupported First at ${uri}:12:3' >&2\necho 'Unsupported Second at ${uri}:14:5' >&2\nexit 1`);
    result = build(compiled, runtime);
    assert.notEqual(result.status, 0);
    assert.match(result.log, /\[ERROR\] Unsupported First at src\/main\/rascal\/demo\/Notes\.rsc:12:3\n/);
    assert.match(result.log, /\[ERROR\] Unsupported Second at src\/main\/rascal\/demo\/Notes\.rsc:14:5\n/);
    assert.ok(!fs.existsSync(site), 'A rejected application must not have a site.');

    result = build(compiled);
    assert.notEqual(result.status, 0);
    assert.match(result.log, /The compiled mode requires runtimeCheckout\./);
    fs.rmSync(script);
    result = build(compiled, runtime);
    assert.notEqual(result.status, 0);
    assert.match(result.log, /runtimeCheckout is not a checkout .* does not contain scripts\/compile-standalone\.sh\./);

    result = build();
    assert.equal(result.status, 0, result.log);
    assert.ok(fs.existsSync(path.join(site, 'src/demo/Notes.rsc')));
    assert.match(fs.readFileSync(path.join(site, 'index.html'), 'utf8'),
      /entryModule: "demo::Notes",\n    moduleRoots: \['\.\/src\/'\],\n[^]*expression: "notesWebApp\(\);",/);
    console.log('Maven plugin with a compiler stub: arguments, site, errors, checkout, and interpreter mode passed.');
  } finally {
    fs.rmSync(directory, { recursive: true });
  }
}

async function browserTest() {
  const { chromium } = require('playwright');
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
}

(async () => process.argv[2] === '--compiled-stub' ? compiledStub() : browserTest())()
  .catch(error => { console.error(error); process.exitCode = 1; });
