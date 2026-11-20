import { RascalRuntime, wasmURL, startLoader } from './runtime/index.js';

const command = document.getElementById('command');
const transcript = document.getElementById('transcript');
const status = document.getElementById('status');
const run = document.getElementById('run');
const stop = document.getElementById('stop');
const finishLoading = startLoader(document.querySelector('.logo-loader'));
const history = [];
let runtime, ready = false, pending = false, sequence = 0, historyIndex = 0, draft = '', generation = 0;

function controls(label) {
  status.textContent = label;
  command.disabled = !ready;
  command.readOnly = pending;
  run.disabled = !ready || pending || !command.value.trim();
  stop.hidden = !pending;
}
function text(parent, kind, value) {
  const node = document.createElement('pre');
  node.className = kind;
  node.textContent = value;
  parent.append(node);
}
function fail(error) {
  ready = false; pending = false; controls('Error');
  text(transcript, 'diagnostic', error.message);
  void finishLoading();
}
async function start() {
  const version = ++generation;
  const old = runtime;
  runtime = null; old?.dispose();
  ready = false; pending = false; controls('Loading…');
  try {
    await window.rascalIsolation;
    if (version !== generation) return;
    const current = runtime = new RascalRuntime({wasmURL});
    current.onFatal = error => { if (runtime === current) fail(error); };
    await current.ready;
    if (runtime !== current) return;
    ready = true; controls('Ready');
    await finishLoading();
  } catch (error) { if (version === generation) fail(error); }
}
async function submit(force = false) {
  if (!ready || pending || !command.value.trim()) return;
  const current = runtime, code = command.value;
  const entry = document.createElement('article'); entry.className = 'entry';
  text(entry, 'input', code.split('\n').map((line, i) => `${i ? '...>' : 'rascal>'} ${line}`).join('\n'));
  transcript.append(entry);
  if (history.at(-1) !== code) history.push(code);
  historyIndex = history.length; draft = '';
  pending = true; controls('Running');
  try {
    const result = await current.evaluate({source:`repl:///home/${++sequence}`,code});
    if (runtime !== current) return;
    if (!force && result.diagnostic?.kind === 'IncompleteInput') {
      entry.remove(); command.value = code + '\n';
    } else {
      if (result.output) text(entry, 'output', result.output);
      if (result.value !== null && result.value !== undefined) text(entry, 'value', result.value);
      if (result.diagnostic) {
        const error = result.diagnostic, location = error.location;
        text(entry, 'diagnostic', `${error.kind}: ${error.message}` +
          (location ? `\n${location.source}:${location.begin.line}:${location.begin.column}` : ''));
      }
      command.value = '';
    }
    pending = false; controls('Ready'); command.focus();
    transcript.scrollTop = transcript.scrollHeight;
  } catch (error) { if (runtime === current) fail(error); }
}
document.getElementById('repl-form').addEventListener('submit', event => {
  event.preventDefault(); void submit();
});
command.addEventListener('input', () => controls(ready ? 'Ready' : status.textContent));
command.addEventListener('keydown', event => {
  if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
    event.preventDefault(); void submit(event.ctrlKey || event.metaKey);
  } else if (['ArrowUp','ArrowDown'].includes(event.key) && !pending) {
    const atStart = !command.value.slice(0, command.selectionStart).includes('\n');
    const atEnd = !command.value.slice(command.selectionEnd).includes('\n');
    if (!(event.key === 'ArrowUp' ? atStart : atEnd)) return;
    event.preventDefault();
    if (historyIndex === history.length) draft = command.value;
    historyIndex = Math.max(0, Math.min(history.length, historyIndex + (event.key === 'ArrowUp' ? -1 : 1)));
    command.value = history[historyIndex] ?? draft;
    controls('Ready');
  }
});
document.addEventListener('keydown', event => {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'c' && pending) {
    event.preventDefault(); runtime?.interrupt();
  }
});
stop.addEventListener('click', () => runtime?.interrupt());
document.getElementById('reset').addEventListener('click', () => {
  transcript.replaceChildren(); history.length = 0; historyIndex = 0; draft = '';
  void start();
});
for (const button of document.querySelectorAll('[data-code]')) {
  button.addEventListener('click', () => {
    if (!ready || pending) return;
    command.value = button.dataset.code; controls('Ready'); command.focus();
  });
}
void start();
