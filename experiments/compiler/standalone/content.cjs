// Compare compiled Salix applications with the interpreter. See README.md.
//
// Usage: node content.cjs build LEVEL DIRECTORY [CASE]...
//        node content.cjs compare INTERPRETER.wasm DIRECTORY [CASE]...
//        node content.cjs measure INTERPRETER.wasm DIRECTORY... [-- CASE...]
//        node content.cjs record DIRECTORY OUTPUT CASE...
// build: LEVEL is -Os or -O3. Write DIRECTORY/CASE.wasm.
// compare: each request goes to the two programs, and the JSON answers must be equal.
// measure: each directory contains one variant. Print the best of 5 processes for each number.
// `event` is the median and `max` the maximum of 200 events. The variants run in turn.
// record: write the requests of `measure` and their answers to OUTPUT/CASE.json. See ../speed.
// INTERPRETER.wasm is the runtime with the feature `browser-salix`.
'use strict';
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const { gzipSync } = require('node:zlib');

const root = path.resolve(__dirname, '../../..');
const salix = path.join(root, 'libraries/salix/src');
const demo = (module, expression) => ({
  module: `${salix}/salix/demo/${module}.rsc`, expression, roots: [salix], projects: {},
});
const own = path.join(__dirname, 'inputs/application');
const notes = (expression, compared = 'all') => ({
  module: `${own}/Notes.rsc`, expression, roots: [salix], projects: { notes: own }, compared,
  measured: 'targetChecked',
});
const ql = path.join(root, 'examples/plain-ql/modules');
const CASES = {
  counter: demo('basic/Counter', 'counterWebApp()'),
  ql: { module: `${ql}/plainql/App.rsc`, expression: 'main()', roots: [ql, salix], projects: {} },
  notes: notes('notesWebApp()'),
  hidden: notes('hiddenWebApp()'),
  // These applications stop at the start.
  argument: notes('notesWebApp(1)', 'start'),
  missing: notes('missingWebApp()', 'start'),
  endless: notes('loopWebApp()', 'start'),
  clock: demo('basic/Clock', 'clockWebApp()'),
  files: demo('basic/Files', 'filesWebApp()'),
  random: demo('basic/Random', 'randomWebApp()'),
  twice: demo('basic/Random', 'twiceWebApp()'),
  resize: demo('basic/Resize', 'resizeWebApp()'),
  loop: demo('basic/Loop', 'loopWebApp()'),
  dragdrop: demo('basic/DragDrop', 'dragDropWebApp()'),
  celsius: demo('basic/Celsius', 'celsiusWebApp()'),
  all: demo('basic/All', 'allDemosWebApp()'),
  saveload: demo('basic/SaveLoadCounter', 'saveLoadCounterWebApp()'),
  trees: demo('basic/Trees', 'treesWebApp()'),
  shop: demo('shop/Shop', 'shopWebApp()'),
  todomvc: demo('todomvc/TodoMVC', 'todoMVCWebApp()'),
};
// STUDIO=DIRECTORY adds the application of a checkout of state-studio.
if (process.env.STUDIO) {
  const source = path.join(process.env.STUDIO, 'src/main/rascal');
  CASES.studio = {
    module: `${source}/statestudio/App.rsc`, expression: 'studioWebApp()',
    roots: [source, salix], projects: { 'state-studio': process.env.STUDIO },
    measured: 'succeed',
  };
}

function modules({ module, roots }) {
  const found = new Set([module]);
  for (const directory of roots) {
    for (const file of fs.readdirSync(directory, { recursive: true })) {
      if (file.endsWith('.rsc')) found.add(path.join(directory, file));
    }
  }
  const source = file => pathToFileURL(file).href;
  return {
    active: source(module),
    modules: [...found].map(file => ({ source: source(file), code: fs.readFileSync(file, 'utf8') })),
  };
}

const encoder = new TextEncoder();
const decoder = new TextDecoder();
/** One instance with the interface of browser/runtime-worker.js. The clock and the random numbers are fixed. */
class Runtime {
  constructor(module, projects) {
    this.interrupted = () => false;
    this.reads = [];
    let random = 1n;
    const host = {
      wall_time_ms: () => 1.7e12,
      monotonic_time_ms: () => performance.now(),
      random_bytes: () => (random = (random * 6364136223846793005n + 1n) & 0xffffffffffffffffn),
      interrupt_requested: () => Number(this.interrupted()),
      read_resource: (pointer, length) => this.read(projects, pointer, length),
    };
    this.exports = new WebAssembly.Instance(module, { host }).exports;
  }
  read(projects, pointer, length) {
    const uri = decoder.decode(new Uint8Array(this.exports.memory.buffer, pointer, length).slice());
    this.reads.push(uri);
    const { host, pathname } = new URL(uri);
    const file = projects[host] && path.join(projects[host], pathname);
    if (!file || !fs.existsSync(file)) return 1;
    const bytes = fs.readFileSync(file);
    const target = this.exports.resource_result_resize(bytes.length);
    new Uint8Array(this.exports.memory.buffer, target, bytes.length).set(bytes);
    return 0;
  }
  text(operation, text) {
    const { memory, repl_input_resize, repl_output_ptr } = this.exports;
    const input = encoder.encode(text);
    const pointer = repl_input_resize(input.length);
    new Uint8Array(memory.buffer, pointer, input.length).set(input);
    const length = this.exports[operation]();
    return JSON.parse(decoder.decode(new Uint8Array(memory.buffer, repl_output_ptr(), length).slice()));
  }
  content(request) {
    return this.text('content_request', JSON.stringify(request));
  }
}

/** The payload that salix.js makes for a handler. */
function payload({ name, handle, args = {} }, at) {
  const texts = ['12', 'true', 'a "quoted" text', '32.5'];
  const values = {
    targetValue: { type: 'string', value: texts[at % 4] },
    targetInt: { type: 'integer', value: at % 50 },
    targetReal: { type: 'real', value: at / 4 },
    targetChecked: { type: 'boolean', value: at % 2 === 0 },
    keyCode: { type: 'integer', value: 13 },
    transferredData: { type: 'string', value: 'item' },
    transferredDataXY: { type: 'dropXY', value: 'item', clientX: 1, clientY: 2 },
    random: { type: 'integer', value: 1 + (at % 6) },
    timeEvery: { type: 'integer', value: at },
    observeResize: { type: 'resize', inline: 10, block: 20 },
    formData: { type: 'formData', payload: '{"path":"a"}' },
    pickFile: { type: 'fshandle', kind: 'file', name: 'a.txt' },
    uploadTextFile: { type: 'values', value1: '7', value2: '' },
  };
  const result = { ...(values[name] ?? { type: args.type ?? 'nothing' }), id: handle.id };
  if (handle.maps) result.maps = handle.maps.join(';');
  return JSON.stringify(result);
}
/** Each object with a handle in an answer. */
function handlers(value, found = []) {
  if (value && typeof value === 'object') {
    if (value.handle?.id !== undefined) found.push(value);
    Object.values(value).forEach(child => handlers(child, found));
  }
  return found;
}

const source = 'repl:///standalone';
function open(name, files, interpreter) {
  const entry = CASES[name];
  const runtime = new Runtime(files[interpreter ? 'interpreter' : name], entry.projects);
  const workspace = interpreter ? modules(entry) : undefined;
  runtime.start = (code = entry.expression) =>
    runtime.text('repl_evaluate', JSON.stringify({ source, code, workspace, captureContent: true }));
  return runtime;
}

function compare(name, files) {
  const entry = CASES[name];
  const runtimes = [open(name, files, true), open(name, files, false)];
  const differences = [];
  let requests = 0;
  const errors = [];
  const both = (what, call) => {
    requests++;
    const [expected, actual] = runtimes.map(call);
    // Only the interpreter loads a module.
    if (expected.module) expected.module = null;
    // The place of an interrupt depends on the time. The interpreter also stops in its parser.
    if (expected.diagnostic?.kind === 'Interrupted' && actual.diagnostic) {
      Object.assign(actual.diagnostic, { message: expected.diagnostic.message, location: expected.diagnostic.location });
    }
    try {
      assert.deepEqual(actual, expected);
      assert.deepEqual(runtimes[1].reads, runtimes[0].reads, 'project files');
    } catch {
      differences.push({ what, expected, actual });
    }
    if (expected.diagnostic && what.startsWith('event')) errors.push(expected.diagnostic.message);
    return expected;
  };
  const interrupted = (after, call) => runtime => {
    const end = performance.now() + after;
    runtime.interrupted = () => performance.now() >= end;
    const result = call(runtime);
    runtime.interrupted = () => false;
    return result;
  };
  const start = runtime => runtime.start();
  both('capabilities', runtime => runtime.content({ op: 'capabilities' }));
  both('interrupted start', interrupted(0, start));
  if (entry.compared === 'start') {
    both('start', interrupted(1000, start));
    both('second start', interrupted(1000, start));
    return { requests, errors, differences };
  }
  let handle;
  let id;
  const request = (url, parameters = {}, target = handle) => runtime =>
    runtime.content({ op: 'request', handle: target, path: url, parameters });
  const known = new Map();
  const learn = result => {
    if (!result.response) return;
    if (result.response.body.startsWith('{')) {
      handlers(JSON.parse(result.response.body)).forEach(h => known.set(JSON.stringify(h.handle), h));
    }
  };
  const launch = what => {
    ({ handle, applicationId: id } = both(what, start).preview);
    known.clear();
    both('document', request('/'));
    learn(both('init', request(`/${id}/init`)));
  };
  launch('start');
  both('unknown path', request('/unknown'));
  // The host does not support a file response, so this request ends the application.
  both('file', request('/missing.txt'));
  launch('start');
  for (let at = 0; at < 60 && known.size; at++) {
    const all = [...known.values()];
    const data = payload(all[(at * 7) % all.length], at);
    const send = request(`/${id}/msg`, { payload: data });
    // An event of the case `notes` has no end.
    const result = both(`event ${at} ${data}`, interrupted(1000, send));
    if (result.diagnostic) {
      both('request after an error', request('/'));
      launch(`start after event ${at}`);
    } else learn(result);
  }
  const [first] = known.values();
  if (first) {
    const data = payload(first, 1);
    both('part 1', request(`/${id}/msg`, { payload: data.slice(0, 5), part: '0', of: '2' }));
    both('part 2', request(`/${id}/msg`, { payload: data.slice(5), part: '1', of: '2' }));
  }
  both('invalid payload', request(`/${id}/msg`, { payload: '{' }));
  launch('start');
  both('interrupted request', interrupted(0, request('/')));
  both('request after an interrupt', request('/'));
  launch('start');
  const old = handle;
  launch('second start');
  both('request to the first application', request('/', {}, old));
  both('dispose the first application', runtime => runtime.content({ op: 'dispose', handle: old }));
  both('request', request('/'));
  both('dispose', runtime => runtime.content({ op: 'dispose', handle }));
  both('request after dispose', request('/'));
  both('invalid request', runtime => runtime.text('content_request', '{"op":"unknown"}'));
  both('invalid evaluation', runtime => runtime.text('repl_evaluate', '{'));
  ({ handle } = both('expression with a semicolon', runtime => runtime.start(`${entry.expression};`)).preview);
  // The interpreter accepts each expression.
  const { diagnostic } = runtimes[1].start('1 + 1');
  assert.equal(diagnostic.kind, 'UnsupportedOperation');
  assert.ok(diagnostic.message.includes(entry.expression));
  // The application continues after that error.
  both('last request', request('/'));
  return { requests, errors, differences };
}

const median = values => values.toSorted((a, b) => a - b)[values.length >> 1];
/** The times of one new instance in this process, in milliseconds. */
function measureOnce(file, name, interpreter, requests = []) {
  const row = { event: [] };
  const timed = (what, call) => {
    const start = performance.now();
    const result = call();
    const time = performance.now() - start;
    if (what === 'event') row.event.push(time);
    else row[what] = time;
    assert.equal(result.diagnostic ?? null, null, JSON.stringify(result.diagnostic));
    return result;
  };
  const bytes = fs.readFileSync(file);
  // The processor needs two seconds to reach its clock rate.
  for (const end = performance.now() + 3000; performance.now() < end;);
  const module = timed('compile', () => new WebAssembly.Module(bytes));
  const runtime = open(name, { [interpreter ? 'interpreter' : name]: module }, interpreter);
  const { handle, applicationId: id } = timed('start', () => runtime.start()).preview;
  const send = (what, url, parameters = {}) => {
    const answer = timed(what, () => runtime.content({ op: 'request', handle, path: url, parameters }));
    requests.push({ handle, path: url, parameters, answer });
    return answer;
  };
  send('document', '/');
  // `measured`: the decoder of the events that never give an error.
  const known = handlers(JSON.parse(send('init', `/${id}/init`).response.body))
    .filter(h => !CASES[name].measured || h.name === CASES[name].measured);
  for (let at = 0; at < 200; at++) {
    const data = payload(known[at % known.length], at);
    send('event', `/${id}/msg`, { payload: data });
  }
  return row;
}
/** Each series uses a new process, because V8 keeps the optimized code of a file. */
function measure(names, variants) {
  const columns = ['MB', 'gzip', 'compile', 'start', 'document', 'init', 'first', 'event', 'max'];
  console.log('case variant'.padEnd(24), columns.map(s => s.padStart(8)).join(' '));
  for (const name of names) {
    const rows = variants.map(() => []);
    for (let round = 0; round < 5; round++) {
      variants.forEach(([, file, interpreter], at) => {
        const child = [__filename, 'once', file(name), name, ...(interpreter ? ['interpreter'] : [])];
        rows[at].push(JSON.parse(execFileSync(process.execPath, child)));
      });
    }
    variants.forEach(([variant, file], at) => {
      const bytes = fs.readFileSync(file(name));
      const times = ['compile', 'start', 'document', 'init'].map(what => Math.min(...rows[at].map(row => row[what])));
      const events = rows[at].map(row => row.event);
      const values = [bytes.length / 1e6, gzipSync(bytes, { level: 9 }).length / 1e6, ...times,
        ...[e => e[0], median, e => Math.max(...e)].map(value => Math.min(...events.map(value)))];
      const text = values.map(value => value.toFixed(value < 10 ? 2 : 1).padStart(8)).join(' ');
      console.log(`${name} ${variant}`.padEnd(24), text);
    });
  }
}

const [mode, ...args] = process.argv.slice(2);
if (mode === 'build') {
  const [level, directory, ...names] = args;
  fs.mkdirSync(directory, { recursive: true });
  for (const name of names.length ? names : Object.keys(CASES)) {
    const { module, expression, roots } = CASES[name];
    const output = path.join(directory, `${name}.wasm`);
    execFileSync(path.join(root, 'scripts/compile-standalone.sh'),
      ['--application', expression, level, output, module, ...roots], { stdio: 'inherit' });
  }
} else if (mode === 'compare') {
  const [interpreter, directory, ...names] = args;
  const load = file => new WebAssembly.Module(fs.readFileSync(file));
  const files = { interpreter: load(interpreter) };
  let failed = 0;
  for (const name of names.length ? names : Object.keys(CASES)) {
    files[name] = load(path.join(directory, `${name}.wasm`));
    const { requests, errors, differences } = compare(name, files);
    failed += differences.length;
    console.log(differences.length ? 'FAIL' : 'pass', name, `${requests} requests, ${differences.length} different, ${errors.length} events with an error`);
    if (process.env.SHOW) for (const message of new Set(errors)) console.log(`  ${message}`);
    for (const { what, expected, actual } of differences.slice(0, Number(process.env.SHOW ?? 3))) {
      const text = value => JSON.stringify(value).slice(0, 700);
      console.log(`  ${what}\n    expected ${text(expected)}\n    actual   ${text(actual)}`);
    }
  }
  process.exitCode = failed ? 1 : 0;
} else if (mode === 'measure') {
  const end = args.includes('--') ? args.indexOf('--') : args.length;
  const [interpreter, ...directories] = args.slice(0, end);
  const names = args.slice(end + 1);
  measure(names.length ? names : ['counter', 'ql', 'notes'], [
    ['interpreter', () => interpreter, true],
    ...directories.map(directory => [path.basename(directory), name => path.join(directory, `${name}.wasm`)]),
  ]);
} else if (mode === 'record') {
  const [directory, output, ...names] = args;
  fs.mkdirSync(output, { recursive: true });
  for (const name of names) {
    const { expression, projects } = CASES[name];
    const requests = [];
    measureOnce(path.join(directory, `${name}.wasm`), name, false, requests);
    fs.writeFileSync(path.join(output, `${name}.json`),
      JSON.stringify({ source, expression, ...modules(CASES[name]), projects, requests }));
  }
} else if (mode === 'once') {
  const [file, name, interpreter] = args;
  console.log(JSON.stringify(measureOnce(file, name, Boolean(interpreter))));
} else {
  throw new Error('Expected build, compare, measure, or record.');
}
