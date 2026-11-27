'use strict';
// Browser check for the grammar playground page in dist/site. Build it with scripts/build-site.py.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const http = require('node:http');
const {chromium, firefox} = require('playwright');

(async () => {
  const root = path.resolve(__dirname, '..');
  const dist = path.join(root, 'dist/site');
  const prefix = '/rascal-wasm-interpreter/';
  let browser;
  const server = http.createServer((request, response) => {
    const name = decodeURIComponent(new URL(request.url, 'http://localhost').pathname);
    if (!name.startsWith(prefix)) { response.writeHead(404).end(); return; }
    const file = path.resolve(dist, name.slice(prefix.length) + (name.endsWith('/') ? 'index.html' : ''));
    if (!file.startsWith(dist + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) { response.writeHead(404).end(); return; }
    const types = {'.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm'};
    response.setHeader('Content-Type', types[path.extname(file)] || 'text/plain');
    response.end(fs.readFileSync(file));
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  try {
    browser = process.argv.includes('--firefox') ? await firefox.launch({headless: true})
      : await chromium.launch({headless: true, args: ['--no-sandbox'], ...(process.env.CHROMIUM_PATH ? {executablePath: process.env.CHROMIUM_PATH} : {})});
    const page = await browser.newPage({viewport: {width: 1360, height: 900}});
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    const base = `http://127.0.0.1:${server.address().port}${prefix}`;

    // Wait for a completed analysis after an edit.
    const settle = async () => {
      await page.waitForTimeout(400);
      await page.waitForFunction(() => /^(Parsed in|Error|Interrupted)/.test(document.getElementById('status').textContent), null, {timeout: 60000});
      return page.locator('#status').textContent();
    };
    const rows = selector => page.locator(`#tree ${selector}`).allTextContents();
    const doc = id => page.evaluate(id => playground[id].state.doc.toString(), id);
    const replace = (id, text) => page.evaluate(([id, text]) => {
      const view = playground[id];
      view.dispatch({changes: {from: 0, to: view.state.doc.length, insert: text}});
    }, [id, text]);
    const fill = async (id, text) => { await replace(id, text); return settle(); };
    const tokens = (id, cls) => page.locator(`#${id} .tok-${cls}`).allTextContents();
    const waitTokens = (id, cls, text) => page.waitForFunction(([id, cls, text]) =>
      [...document.querySelectorAll(`#${id} .tok-${cls}`)].some(e => e.textContent === text), [id, cls, text], {timeout: 60000});

    await page.goto(base + 'examples/grammar/');
    assert.match(await settle(), /^Parsed in/);
    assert.equal(await page.evaluate(() => crossOriginIsolated), true);
    assert.deepEqual(await page.locator('#start option').allTextContents(), ['Machine']);
    assert.equal(await page.locator('#tree .row').first().locator('.sort').textContent(), 'start[Machine]');
    assert.deepEqual(await rows('.label'), ['machine', 'state', 'transition', 'state', 'transition', 'transition', 'state', 'transition']);
    assert.ok((await rows('.field')).includes('events:'));
    assert.ok((await rows('.sort')).includes('{Id ","}+'));
    assert.equal(await page.locator('#tree .layout').count(), 0);
    await page.locator('#show-layout').check();
    assert.ok(await page.locator('#tree .layout').count() > 0);
    await page.locator('#show-layout').uncheck();

    // Program colors come from keyword literals and @category tags in the user grammar.
    assert.deepEqual([...new Set(await tokens('program', 'keyword'))].sort(), ['end', 'events', 'initial', 'state', 'statemachine']);
    assert.deepEqual(await tokens('program', 'comment'), ['// Events that the machine accepts.']);
    // Grammar colors come from the official Rascal grammar.
    await waitTokens('grammar', 'keyword', 'module');
    for (const keyword of ['layout', 'lexical', 'keyword', 'start', 'syntax']) assert.ok((await tokens('grammar', 'keyword')).includes(keyword), keyword);
    assert.ok((await tokens('grammar', 'string')).includes('"statemachine"'));
    assert.ok((await tokens('grammar', 'comment')).some(text => text.startsWith('// The @category tag')));

    // Keyboard input updates the tree and the colors.
    await page.locator('#program .cm-content').click();
    await page.keyboard.press('Control+End');
    await page.keyboard.type('// typed here');
    assert.match(await settle(), /^Parsed in/);
    assert.ok((await tokens('program', 'comment')).includes('// typed here'));

    // Hover highlights the code-point range of a node, including after non-ASCII text.
    const machine = await doc('program');
    await fill('program', machine.replace('// Events', '// café ✓ 𝄞 Events'));
    await page.locator('#tree .lexical', {hasText: '"yellow"'}).first().hover();
    assert.deepEqual(await page.locator('#program .cm-hover-range').allTextContents(), ['yellow']);
    await page.locator('#tree .lexical', {hasText: '"yellow"'}).first().click();
    assert.equal(await page.evaluate(() => { const s = playground.program.state; return s.sliceDoc(s.selection.main.from, s.selection.main.to); }), 'yellow');

    // The program cursor selects the deepest tree row.
    await page.evaluate(() => {
      const view = playground.program, offset = view.state.doc.toString().indexOf('reset => red') + 1;
      view.dispatch({selection: {anchor: offset}});
    });
    assert.equal(await page.locator('#tree .row.current .text').textContent(), '"reset"');

    // A parse error marks the program and keeps the last tree as stale.
    assert.equal(await fill('program', 'statemachine M\nevents a\ninitial s\nstate s a => end\n'), 'Error');
    assert.match(await page.locator('#program-problem').textContent(), /^Parse error \(line 4, column 17\)$/);
    assert.equal(await page.locator('#program .cm-error-range, #program .cm-error-caret').count(), 1);
    assert.equal(await page.locator('#tree.stale').count(), 1);
    assert.match(await fill('program', machine), /^Parsed in/);
    assert.equal(await page.locator('#tree.stale').count(), 0);
    assert.equal(await page.locator('#program-problem').isHidden(), true);

    // Rapid edits interrupt older analyses. The final tree matches the final text.
    for (const name of ['a', 'ab', 'abc', 'abcd']) await replace('program', machine.replace('TrafficLight', name));
    assert.match(await settle(), /^Parsed in/);
    assert.equal(await page.locator('#tree .lexical .text').first().textContent(), '"abcd"');

    // A grammar error is reported in the grammar panel.
    const grammar = await doc('grammar');
    assert.equal(await fill('grammar', grammar.replace('syntax State =', 'syntax State == ')), 'Error');
    assert.match(await page.locator('#grammar-problem').textContent(), /\(line \d+, column \d+\)$/);
    assert.equal(await page.locator('#grammar .cm-error-range, #grammar .cm-error-caret').count(), 1);
    assert.equal(await page.locator('#program-problem').isHidden(), true);

    // Priorities and associativity in the second example.
    await page.locator('#example').selectOption({label: 'Expressions'});
    assert.match(await settle(), /^Parsed in/);
    assert.deepEqual(await rows('.label'), ['assign', 'add', 'number', 'multiply', 'number', 'number',
      'assign', 'subtract', 'divide', 'subtract', 'variable', 'number', 'number', 'number']);
    assert.deepEqual(await tokens('program', 'number'), ['1', '2', '3', '4', '2', '1']);
    await page.locator('#example').selectOption({label: 'Entities'});
    assert.match(await settle(), /^Parsed in/);
    assert.deepEqual(await rows('.label'), ['datatype', 'datatype', 'entity', 'feature', 'feature', 'feature', 'entity', 'feature']);

    // An ambiguous program shows its clusters and their alternatives.
    await replace('grammar', 'module Amb\nlayout W = [\\ ]* !>> [\\ ];\nlexical N = [0-9]+ !>> [0-9];\nstart syntax E = N | E "-" E;\n');
    assert.match(await fill('program', '1 - 2 - 3'), /^Parsed in \d+ ms · ambiguous$/);
    assert.match(await page.locator('#program-problem').textContent(), /^Ambiguous: 1 cluster has more than one parse tree/);
    assert.deepEqual(await page.locator('#program .cm-ambiguity-range').allTextContents(), ['1 - 2 - 3']);
    assert.deepEqual(await rows('.ambiguity'), ['ambiguous · 2 alternatives']);
    assert.deepEqual((await rows('.alternative')).sort(), ['alternative 1', 'alternative 2']);
    assert.equal(await page.locator('#tree.stale').count(), 0);
    // A list cluster has alternatives without source locations. The page places them at the cluster.
    await replace('grammar', 'module Items\nlayout W = [\\ ]* !>> [\\ ];\nstart syntax L = A* items;\nsyntax A = single: "a" | pair: "a" "a";\n');
    assert.match(await fill('program', 'aaa'), /· ambiguous$/);
    assert.deepEqual(await rows('.ambiguity'), ['ambiguous · 2 alternatives', 'ambiguous · 2 alternatives']);
    await page.locator('#tree .row.amb').first().hover();
    assert.deepEqual(await page.locator('#program .cm-hover-range').allTextContents(), ['aaa']);
    await page.locator('#tree .row.amb').nth(1).hover();
    assert.deepEqual(await page.locator('#program .cm-hover-range').allTextContents(), ['aa']);

    // A grammar without a start nonterminal gets an explanation.
    await replace('grammar', 'module NoStart\nsyntax E = "x";\n');
    await page.waitForTimeout(600);
    assert.match(await page.locator('#grammar-problem').textContent(), /start syntax/);

    await page.locator('#example').selectOption({label: 'State machine'});
    assert.match(await settle(), /^Parsed in/);
    await waitTokens('grammar', 'keyword', 'module');
    await page.mouse.move(0, 0);
    await page.screenshot({path: path.join(root, 'tests/artifacts/grammar-playground.png')});
    await page.setViewportSize({width: 390, height: 844});
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
    await page.screenshot({path: path.join(root, 'tests/artifacts/grammar-playground-mobile.png'), fullPage: true});

    // The home page links to the playground.
    await page.setViewportSize({width: 1360, height: 900});
    await page.goto(base);
    await page.locator('.menu summary').click();
    await page.getByRole('link', {name: 'Grammar playground', exact: true}).click();
    assert.match(await settle(), /^Parsed in/);
    assert.deepEqual(errors, []);
    console.log('Grammar playground: examples, tree options, colors, typing, hover, cursor, errors, ambiguity, rapid edits, mobile layout, and navigation pass.');
  } finally { await browser?.close(); await new Promise(resolve => server.close(resolve)); }
})().catch(error => { console.error(error); process.exitCode = 1; });
