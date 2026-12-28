// Measure the Wasm checker in Chromium. See README.md.
//
// Usage: node browser.cjs DIRECTORY ROUNDS VARIANT=RUNTIME.wasm...
// DIRECTORY is the output `wasm` of prepare.py, for the revision of the runtime. The variant
// `interpreter` loads the prepared modules. Each measurement starts a new browser. A session
// checks one module eight times. Each number is the best of ROUNDS, in milliseconds.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const { chromium } = require('playwright');

const [directory, rounds, ...variants] = process.argv.slice(2);
const root = path.resolve(__dirname, '../../..');
const read = file => fs.readFileSync(path.join(root, file), 'utf8');
const MODULES = {
  small: 'module Small\n\nint increment(int n) = n + 1;\nstr s = 1;\n',
  Rich: read('experiments/compiler/inputs/Rich.rsc'),
  Graph: read('stdlib/analysis/graphs/Graph.rsc'),
};
const models = path.join(directory, 'models');
const names = fs.readdirSync(models, { recursive: true }).filter(name => name.endsWith('.tpl'));
const contents = names.map(name => fs.readFileSync(path.join(models, name)));

/** The program of the worker. */
async function work({ interpreter, text }) {
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  const load = async name => new Uint8Array(await (await fetch(name)).arrayBuffer());
  const files = new Map();
  const all = await load('/models');
  let at = 0;
  for (const [name, length] of await (await fetch('/names')).json()) {
    files.set(`project://checker-models/${name}`, all.subarray(at, at += length));
  }
  const prepared = interpreter && await load('/modules.prepared');
  const workspace = interpreter ? JSON.parse(decoder.decode(await load('/workspace.json'))) : undefined;
  const bytes = await load('/runtime.wasm');
  const row = { times: [] };
  let start = performance.now();
  const module = await WebAssembly.compile(bytes);
  row.compile = performance.now() - start;
  start = performance.now();
  const { exports } = new WebAssembly.Instance(module, { host: {
    wall_time_ms: () => Date.now(),
    monotonic_time_ms: () => performance.now(),
    random_bytes: () => 1n,
    interrupt_requested: () => 0,
    read_resource(pointer, length) {
      const file = files.get(decoder.decode(view(pointer, length)));
      if (!file) return 1;
      view(exports.resource_result_resize(file.length), file.length).set(file);
      return 0;
    },
  } });
  function view(pointer, length) {
    return new Uint8Array(exports.memory.buffer, pointer, length);
  }
  function call(operation, input) {
    const bytes = typeof input === 'string' ? encoder.encode(input) : input;
    view(exports.repl_input_resize(bytes.length), bytes.length).set(bytes);
    const length = exports[operation]();
    const result = JSON.parse(decoder.decode(view(exports.repl_output_ptr(), length)));
    if (result.error || result.diagnostic) throw new Error(JSON.stringify(result));
    return result;
  }
  if (interpreter) call('module_load_prepared', prepared);
  const { preview: { handle } } = call('repl_evaluate', JSON.stringify({
    source: 'repl:///checker', code: 'checkerApplication()', workspace, captureContent: true,
  }));
  row.start = performance.now() - start;
  const entry = text.match(/^module (\S+)/m)[1];
  for (let check = 0; check < 8; check++) {
    start = performance.now();
    const { output } = call('content_request', JSON.stringify({
      op: 'request', handle, path: `/${entry}`, parameters: { [entry]: `${text}// ${check}\n` },
    }));
    row.times.push(performance.now() - start);
    row.output = output;
  }
  return row;
}
const worker = `${work}
onmessage = ({ data }) => work(data).then(row => postMessage({ row }), e => postMessage({ error: String(e.stack) }));`;

let runtime;
const RESPONSES = {
  '/': ['text/html', () => '<!doctype html>'],
  '/worker.js': ['text/javascript', () => worker],
  '/names': ['application/json', () => JSON.stringify(names.map((name, at) => [name, contents[at].length]))],
  '/models': ['application/octet-stream', () => Buffer.concat(contents)],
  '/runtime.wasm': ['application/wasm', () => fs.readFileSync(runtime)],
  '/modules.prepared': ['application/octet-stream', () => fs.readFileSync(path.join(directory, 'modules.prepared'))],
  '/workspace.json': ['application/json', () => fs.readFileSync(path.join(directory, 'workspace.json'))],
};
const server = http.createServer((request, response) => {
  if (!RESPONSES[request.url]) { response.writeHead(404).end(); return; }
  const [type, body] = RESPONSES[request.url];
  response.setHeader('Content-Type', type);
  response.end(body());
});

async function main() {
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const best = {};
  const outputs = {};
  for (let round = 0; round < rounds; round++) {
    for (const [variant, file] of variants.map(text => text.split('='))) {
      for (const [name, text] of Object.entries(MODULES)) {
        runtime = file;
        const browser = await chromium.launch({
          executablePath: process.env.CHROMIUM_PATH || '/usr/bin/chromium', args: ['--no-sandbox'],
        });
        const page = await browser.newPage();
        await page.goto(`http://127.0.0.1:${server.address().port}/`);
        const { row, error } = await page.evaluate(input => new Promise(resolve => {
          const worker = new Worker('/worker.js');
          worker.onmessage = event => resolve(event.data);
          worker.postMessage(input);
        }), { interpreter: variant === 'interpreter', text });
        await browser.close();
        assert.equal(error, undefined);
        outputs[name] ??= row.output;
        assert.equal(row.output, outputs[name], `${variant} ${name}`);
        const [first, second, ...next] = row.times;
        const values = {
          compile: row.compile, start: row.start, [`${name} first`]: first, [`${name} second`]: second,
          [`${name} next`]: Math.min(...next), [`${name} sum`]: row.compile + row.start + first,
        };
        best[variant] ??= {};
        for (const [key, value] of Object.entries(values)) {
          best[variant][key] = Math.min(best[variant][key] ?? value, value);
        }
      }
    }
  }
  console.table(Object.fromEntries(Object.entries(best).map(([variant, row]) =>
    [variant, Object.fromEntries(Object.entries(row).map(([key, value]) => [key, Math.round(value)]))])));
}
main().finally(() => server.close());
