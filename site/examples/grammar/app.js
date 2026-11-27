// Grammar playground: parse a program with a Rascal grammar and show its parse tree.
import { RascalRuntime, wasmURL } from '../../runtime/index.js';
import * as CM from './codemirror.js';
import { examples } from './examples.js';

const $ = id => document.getElementById(id);
const treeView = $('tree');
const exampleSelect = $('example'), startSelect = $('start'), status = $('status'), stop = $('stop');
const showLiterals = $('show-literals'), showLayout = $('show-layout');
const problems = {grammar: $('grammar-problem'), program: $('program-problem'), tree: $('tree-problem')};

const PLAYGROUND = 'playground:///Playground.rsc';
const TOKENS = 'playground:///PlaygroundTokens.rsc';
const RASCAL = 'playground:///PlaygroundRascal.rsc';
const PROGRAM = 'playground:///program';
const DELAY_MS = 250;
const PARSE_LIMIT_MS = 5000;
// The first grammar highlight loads the official Rascal grammar.
const HIGHLIGHT_LIMIT_MS = 20000;

let runtime = null, sources = {}, tree = null, current = null;
let timer = 0, running = false, again = false, limited = false, stopped = false, highlighted = null;

// Rascal locations count code points. CodeMirror positions count UTF-16 units.
function units(text) {
  const result = [0];
  let index = 0;
  for (const c of text) result.push(index += c.length);
  return result;
}
function length(text) { let n = 0; for (const _ of text) n++; return n; }
function range(text, offset, size) {
  const table = units(text), last = table.length - 1;
  return {from: table[Math.min(offset, last)], to: table[Math.min(offset + size, last)]};
}

// Map a category to a style class. Unknown categories keep their own lowercase name.
// The aliases follow the TreeAdapter and TextMate tables in rascal-lsp SemanticTokenizer.java.
const aliases = {
  identifier: 'variable', constant: 'string', todo: 'comment', quote: 'string', metavariable: 'variable',
  metakeyword: 'keyword', metaskipped: 'string', nonterminallabel: 'variable', result: 'string',
  stdout: 'string', stderr: 'string',
};
const prefixes = [
  ['comment', 'comment'], ['string', 'string'], ['constant.numeric', 'number'], ['constant.character.escape', 'string'],
  ['constant.language', 'keyword'], ['constant', 'number'], ['keyword.operator', 'operator'], ['keyword', 'keyword'],
  ['storage.modifier', 'modifier'], ['storage.type', 'keyword'], ['support', 'keyword'], ['entity.name.tag', 'decorator'],
  ['entity.other.attribute-name', 'decorator'], ['entity.name.section', 'type'], ['entity', 'class'],
  ['variable.parameter', 'parameter'], ['variable.function', 'function'], ['variable', 'variable'],
];
function styleClass(category) {
  const name = category.toLowerCase();
  if (aliases[name]) return aliases[name];
  const prefix = prefixes.find(([p]) => name === p || name.startsWith(p + '.'));
  return prefix ? prefix[1] : name.replace(/[^a-z0-9-]/g, '');
}
// Inner tokens take precedence over outer tokens. Return non-overlapping UTF-16 ranges.
function flatten(text, tokens) {
  const table = units(text), size = table.length - 1, paint = new Array(size).fill(null), result = [];
  for (const [offset, count, category] of tokens) {
    const cls = styleClass(category);
    for (let i = offset; i < Math.min(offset + count, size); i++) paint[i] = cls;
  }
  for (let i = 0; i < size;) {
    let j = i + 1;
    while (j < size && paint[j] === paint[i]) j++;
    if (paint[i]) result.push({from: table[i], to: table[j], cls: paint[i]});
    i = j;
  }
  return result;
}

// Decorations that move with edits until the next analysis replaces them.
class Caret extends CM.WidgetType {
  toDOM() { const span = document.createElement('span'); span.className = 'cm-error-caret'; return span; }
}
function decorations(build) {
  const effect = CM.StateEffect.define();
  const field = CM.StateField.define({
    create: () => CM.Decoration.none,
    update(value, transaction) {
      value = value.map(transaction.changes);
      for (const e of transaction.effects) if (e.is(effect)) value = build(e.value, transaction.state);
      return value;
    },
    provide: f => CM.EditorView.decorations.from(f),
  });
  return {effect, field};
}
const tokenLayer = decorations(ranges => CM.Decoration.set(
  ranges.map(r => CM.Decoration.mark({class: `tok-${r.cls}`}).range(r.from, r.to))));
// A mark on line breaks only has no visible text. Show a caret at its start instead.
const markLayer = (cls) => decorations((r, state) => {
  if (!r) return CM.Decoration.none;
  if (/^[\r\n]*$/.test(state.sliceDoc(r.from, r.to))) return CM.Decoration.set([CM.Decoration.widget({widget: new Caret(), side: 1}).range(r.from)]);
  return CM.Decoration.set([CM.Decoration.mark({class: cls}).range(r.from, r.to)]);
});
const errorLayer = markLayer('cm-error-range'), hoverLayer = markLayer('cm-hover-range');
const ambiguityLayer = decorations(ranges => CM.Decoration.set(
  ranges.map(r => CM.Decoration.mark({class: 'cm-ambiguity-range'}).range(r.from, r.to)), true));

function editor(parent, label, onChange) {
  return new CM.EditorView({
    parent,
    state: CM.EditorState.create({extensions: [
      CM.lineNumbers(), CM.highlightActiveLineGutter(), CM.highlightSpecialChars(), CM.history(), CM.drawSelection(),
      CM.bracketMatching(), CM.highlightActiveLine(), CM.highlightSelectionMatches(), CM.indentUnit.of('  '),
      CM.keymap.of([...CM.defaultKeymap, ...CM.historyKeymap, ...CM.searchKeymap, CM.indentWithTab]),
      tokenLayer.field, ambiguityLayer.field, errorLayer.field, hoverLayer.field,
      CM.EditorView.contentAttributes.of({'aria-label': label}),
      CM.EditorView.updateListener.of(update => onChange(update)),
    ]}),
  });
}
const text = view => view.state.doc.toString();
function setText(view, value) { view.dispatch({changes: {from: 0, to: view.state.doc.length, insert: value}}); }
function setLayer(view, layer, value) { view.dispatch({effects: layer.effect.of(value)}); }

const grammar = editor($('grammar'), 'Rascal grammar module', update => {
  if (!update.docChanged) return;
  highlighted = null;
  updateStarts();
  setLayer(grammar, errorLayer, null);
  schedule();
});
const program = editor($('program'), 'Program text', update => {
  if (update.docChanged) {
    treeView.classList.add('stale');
    setLayer(program, errorLayer, null);
    setLayer(program, hoverLayer, null);
    schedule();
  } else if (update.selectionSet) {
    follow();
  }
});
// The browser check reads and changes the documents through this handle.
window.playground = {grammar, program};

function rascalString(value) {
  const escapes = {'\n': '\\n', '\r': '\\r', '\t': '\\t'};
  return '"' + value.replace(/[\\"<>'\n\r\t]/g, c => escapes[c] ?? '\\' + c) + '"';
}
function moduleName(value) {
  return /^\s*module\s+([A-Za-z_]\w*(?:::[A-Za-z_]\w*)*)/.exec(value)?.[1];
}
function grammarSource(name) { return `playground:///${name.split('::').join('/')}.rsc`; }

function workspace(active, grammarText, name, start) {
  const modules = [{source: TOKENS, code: sources.tokens}, {source: RASCAL, code: sources.rascal}];
  if (name) {
    const code = sources.playground.replace('module Playground\n', `module Playground\nimport ${name};\n`) +
      `\nvoid run(str input) { show(parse(#start[${start}], input, |${PROGRAM}|, allowAmbiguity=true)); }\n`;
    modules.push({source: PLAYGROUND, code}, {source: grammarSource(name), code: grammarText});
  }
  return {active, modules};
}

function setStatus(value) { status.textContent = value; }
function problem(panel, value, warning = false) {
  problems[panel].textContent = value;
  problems[panel].classList.toggle('warning', warning);
  problems[panel].hidden = false;
}
function clearProblems() {
  for (const element of Object.values(problems)) element.hidden = true;
  setLayer(program, ambiguityLayer, []);
  setLayer(grammar, errorLayer, null);
  setLayer(program, errorLayer, null);
}

function updateStarts() {
  const names = [...new Set([...text(grammar).matchAll(/\bstart\s+syntax\s+([A-Za-z_]\w*)/g)].map(m => m[1]))];
  const previous = startSelect.value;
  startSelect.replaceChildren(...names.map(name => new Option(name, name)));
  if (names.includes(previous)) startSelect.value = previous;
}

// Literals and the alternatives of list clusters carry no source location.
// Place each child after its previous sibling. All alternatives of a cluster start at the cluster.
function place(node, start) {
  const begin = node.at ? node.at[0] : start;
  let end = begin;
  (node.children ?? []).forEach((child, index) => {
    if (node.kind === 'amb') child.alternative = index + 1;
    place(child, node.kind === 'amb' ? begin : end);
    end = Math.max(end, child.at[0] + child.at[1]);
  });
  node.at ??= [begin, node.text === undefined ? end - begin : length(node.text)];
}
function clusters(node, found = []) {
  if (node.kind === 'amb') found.push(node);
  for (const child of node.children ?? []) clusters(child, found);
  return found;
}

function visible(node) {
  if (node.kind === 'layout') return showLayout.checked;
  if (node.kind === 'literal' || node.kind === 'char') return showLiterals.checked;
  return true;
}
function label(node) {
  const row = document.createElement('span');
  row.className = `row ${node.kind}`;
  const add = (cls, value) => {
    const part = document.createElement('span');
    part.className = cls; part.textContent = value; row.append(part);
  };
  if (node.alternative) add('alternative', `alternative ${node.alternative}`);
  if (node.field) add('field', `${node.field}:`);
  if (node.sort) add('sort', node.sort);
  if (node.label) add('label', node.label);
  if (node.kind === 'amb') add('ambiguity', `ambiguous · ${node.children.length} alternatives`);
  if (node.kind === 'layout') add('sort', 'layout');
  if (node.text !== undefined) add('text', JSON.stringify(node.text));
  if (node.kind === 'list') {
    const count = node.children.filter(c => c.kind !== 'layout' && c.kind !== 'literal').length;
    add('count', count === 1 ? '1 item' : `${count} items`);
  }
  row.node = node;
  node.row = row;
  return row;
}
function render(node) {
  const children = (node.children ?? []).filter(visible);
  if (!children.length) {
    const leaf = document.createElement('div');
    leaf.className = 'leaf';
    leaf.append(label(node));
    return leaf;
  }
  const details = document.createElement('details');
  details.open = true;
  const summary = document.createElement('summary');
  summary.append(label(node));
  details.append(summary, ...children.map(render));
  return details;
}
function show() {
  current = null;
  treeView.replaceChildren(...(tree ? [render(tree)] : []));
}

function rowRange(row) {
  const [offset, size] = row.node.at;
  return range(text(program), offset, size);
}
treeView.addEventListener('mouseover', event => {
  const row = event.target.closest('.row');
  if (treeView.classList.contains('stale')) return;
  setLayer(program, hoverLayer, row ? rowRange(row) : null);
});
treeView.addEventListener('mouseleave', () => setLayer(program, hoverLayer, null));
treeView.addEventListener('click', event => {
  const row = event.target.closest('.leaf .row');
  if (!row || treeView.classList.contains('stale')) return;
  const {from, to} = rowRange(row);
  program.dispatch({selection: {anchor: from, head: to}, scrollIntoView: true});
  program.focus();
});

// Mark the deepest tree row that contains the program cursor.
function follow() {
  if (!tree || treeView.classList.contains('stale')) return;
  const head = program.state.selection.main.head;
  const offset = length(program.state.doc.sliceString(0, head));
  let best = null;
  const visit = node => {
    if (!node.row?.isConnected) return;
    const [start, size] = node.at;
    if (start <= offset && offset < start + size && node.kind !== 'layout') best = node;
    for (const child of node.children ?? []) visit(child);
  };
  visit(tree);
  current?.row.classList.remove('current');
  current = best;
  if (!best) return;
  best.row.classList.add('current');
  for (let e = best.row.parentElement; e && e !== treeView; e = e.parentElement) {
    if (e.tagName === 'DETAILS') e.open = true;
  }
  best.row.scrollIntoView({block: 'nearest'});
}

function report(diagnostic, name, grammarText, programText) {
  const location = diagnostic.location;
  const where = location ? ` (line ${location.begin.line}, column ${location.begin.column + 1})` : '';
  if (diagnostic.kind === 'Interrupted') {
    problem('tree', limited
      ? `The analysis stopped after ${PARSE_LIMIT_MS / 1000} seconds. Simplify the grammar or the program.`
      : 'The analysis was interrupted.');
  } else if (location?.source === PROGRAM) {
    const message = diagnostic.kind === 'ParseError' ? 'Parse error' : `${diagnostic.kind}: ${diagnostic.message}`;
    problem('program', message + where);
    setLayer(program, errorLayer, range(programText, location.offset, location.length));
  } else if (location?.source === grammarSource(name)) {
    problem('grammar', `${diagnostic.kind}: ${diagnostic.message}${where}`);
    setLayer(grammar, errorLayer, range(grammarText, location.offset, location.length));
  } else {
    problem('tree', `${diagnostic.kind}: ${diagnostic.message}`);
  }
}

// Run one request with a time limit. Return null when a newer edit replaced it.
async function request(active, code, workspaceValue, limitMs) {
  limited = stopped = false;
  stop.hidden = false;
  const limit = setTimeout(() => { limited = true; runtime.interrupt(); }, limitMs);
  try {
    const result = await runtime.evaluate({source: 'playground:///command', code, workspace: workspaceValue});
    return again ? null : result;
  } finally {
    clearTimeout(limit);
    stop.hidden = true;
  }
}

async function parseProgram() {
  clearProblems();
  const grammarText = text(grammar), programText = text(program);
  const name = moduleName(grammarText), start = startSelect.value;
  if (!name) return problem('grammar', 'Start the grammar with a module header, for example "module MyLanguage".');
  if (!start) return problem('grammar', 'Declare a start nonterminal, for example "start syntax Program = ...;".');
  setStatus('Parsing…');
  const began = performance.now();
  const result = await request(PLAYGROUND, `run(${rascalString(programText)});`,
    workspace(PLAYGROUND, grammarText, name, start), PARSE_LIMIT_MS);
  // A newer edit starts another analysis. Do not show results for old text.
  if (!result || text(grammar) !== grammarText || text(program) !== programText) return;
  if (result.diagnostic) {
    report(result.diagnostic, name, grammarText, programText);
    setStatus(stopped ? 'Interrupted' : 'Error');
    return;
  }
  const output = JSON.parse(result.output);
  tree = output.tree;
  place(tree, 0);
  treeView.classList.remove('stale');
  show();
  setLayer(program, tokenLayer, flatten(programText, output.tokens));
  const ambiguous = clusters(tree).filter(c => c.at[1] > 0);
  setLayer(program, ambiguityLayer, ambiguous.map(c => range(programText, c.at[0], c.at[1])));
  if (ambiguous.length) {
    problem('program', `Ambiguous: ${ambiguous.length} ${ambiguous.length === 1 ? 'cluster has' : 'clusters have'}` +
      ' more than one parse tree. The tree shows each alternative.', true);
  }
  setStatus(`Parsed in ${Math.round(performance.now() - began)} ms${ambiguous.length ? ' · ambiguous' : ''}`);
}

// Color the grammar with the official Rascal grammar. A failed parse keeps the previous colors.
async function highlightGrammar() {
  const grammarText = text(grammar);
  if (grammarText === highlighted) return;
  const result = await request(RASCAL, `highlight(${rascalString(grammarText)});`,
    workspace(RASCAL), HIGHLIGHT_LIMIT_MS);
  if (!result || text(grammar) !== grammarText || result.diagnostic) return;
  highlighted = grammarText;
  setLayer(grammar, tokenLayer, flatten(grammarText, JSON.parse(result.output)));
}

// Run one analysis at a time. A newer edit interrupts the active analysis.
async function analyse() {
  if (!runtime) return;
  if (running) { again = true; runtime.interrupt(); return; }
  running = true;
  try {
    do {
      again = false;
      await parseProgram();
      if (!again) await highlightGrammar();
    } while (again);
  } catch (error) {
    fail(error);
  } finally {
    running = false;
  }
}
function schedule() { clearTimeout(timer); timer = setTimeout(analyse, DELAY_MS); }

function fail(error) {
  runtime = null;
  setStatus('Error');
  problem('tree', `The runtime stopped: ${error.message}. Reload the page to continue.`);
}

function load(example) {
  setText(grammar, example.grammar);
  setText(program, example.program);
  updateStarts();
  clearProblems();
  schedule();
}

exampleSelect.append(...examples.map((example, index) => new Option(example.name, index)));
exampleSelect.addEventListener('change', () => load(examples[exampleSelect.value]));
startSelect.addEventListener('change', schedule);
for (const box of [showLiterals, showLayout]) box.addEventListener('change', show);
stop.addEventListener('click', () => { stopped = true; runtime?.interrupt(); });

async function fetchText(name) {
  const response = await fetch(new URL(name, import.meta.url));
  if (!response.ok) throw new Error(`${name} returned HTTP ${response.status}`);
  return (await response.text()).replace(/\r\n/g, '\n');
}
async function initialize() {
  load(examples[0]);
  try {
    await window.rascalIsolation;
    [sources.playground, sources.tokens, sources.rascal] = await Promise.all(
      ['./Playground.rsc', './PlaygroundTokens.rsc', './PlaygroundRascal.rsc'].map(fetchText));
    const instance = new RascalRuntime({wasmURL});
    instance.onFatal = fail;
    await instance.ready;
    runtime = instance;
    setStatus('Ready');
    void analyse();
  } catch (error) {
    fail(error);
  }
}
void initialize();
