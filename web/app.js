const command = document.getElementById('command');
const run = document.getElementById('run');
const interrupt = document.getElementById('interrupt');
const reset = document.getElementById('reset');
const status = document.getElementById('status');
const transcript = document.getElementById('transcript');
const prompt = document.getElementById('prompt');
const inputState = document.getElementById('input-state');
const terminalBody = document.querySelector('.terminal-body');
const history = [];
let historyIndex = 0;
let draft = '';

function refreshInput() {
  const lines = command.value.split('\n').length;
  prompt.textContent = ['rascal>', ...Array(lines - 1).fill('...>')].join('\n');
  command.style.height = 'auto';
  command.style.height = `${command.scrollHeight}px`;
}

function revealPrompt() {
  terminalBody.scrollTop = terminalBody.scrollHeight;
}

function setInput(code) {
  command.value = code;
  command.setSelectionRange(code.length, code.length);
  refreshInput();
  revealPrompt();
}

function requestInterrupt() {
  if (!pending || interrupting) return;
  Atomics.store(interruptFlag, 0, 1);
  interrupting = true;
  updateControls('Interrupting…');
}

function recall(direction) {
  if (!history.length) return;
  if (historyIndex === history.length) draft = command.value;
  historyIndex = Math.max(0, Math.min(history.length, historyIndex + direction));
  setInput(historyIndex === history.length ? draft : history[historyIndex]);
  updateControls(status.textContent);
}

let worker = null;
let ready = false;
let nextId = 0;
let pending = null;
let interruptFlag = null;
let interrupting = false;

function updateControls(label) {
  status.textContent = label;
  run.disabled = !ready || pending !== null || command.value.trim() === '';
  interrupt.disabled = pending === null || interrupting;
  command.setAttribute('aria-busy', String(pending !== null));
  command.readOnly = !ready || pending !== null;
}

function appendText(parent, className, text) {
  const element = document.createElement('pre');
  element.className = className;
  element.textContent = text;
  parent.append(element);
  return element;
}

function fail(message) {
  if (worker) worker.terminate();
  worker = null;
  interruptFlag = null;
  interrupting = false;
  ready = false;
  appendText(pending ? pending.entry : transcript, 'diagnostic',
    `Runtime error: ${message}\nAll bindings are lost. Select Reset to start a new session.`);
  pending = null;
  updateControls('Error');
}

function showResult(entry, result) {
  if (result.output !== '') appendText(entry, 'output', result.output);
  if (result.value !== null) appendText(entry, 'value', result.value);
  if (result.display) {
    const display = result.display;
    if (display.mimeType === 'text/html') {
      const frame = document.createElement('iframe');
      frame.className = 'content-display';
      frame.title = 'Static HTML content';
      frame.setAttribute('sandbox', '');
      frame.referrerPolicy = 'no-referrer';
      const policy = "default-src 'none'; script-src 'none'; style-src 'unsafe-inline'; img-src 'none'; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'";
      frame.srcdoc = `<!doctype html><html><head><meta http-equiv="Content-Security-Policy" content="${policy}"></head><body>${display.content}</body></html>`;
      entry.append(frame);
    } else if (display.mimeType === 'text/plain') {
      appendText(entry, 'content-text', display.content);
    }
  }
  if (result.diagnostic !== null) {
    const diagnostic = result.diagnostic;
    let text = `${diagnostic.kind}: ${diagnostic.message}`;
    if (diagnostic.kind === 'Interrupted') {
      text += '\nSession bindings are preserved.';
    }
    if (diagnostic.location) {
      const location = diagnostic.location;
      text += `\n${location.source}:${location.begin.line}:${location.begin.column}`;
      text += `–${location.end.line}:${location.end.column}`;
      text += ` (offset ${location.offset}, length ${location.length})`;
    }
    appendText(entry, 'diagnostic', text);
  }
  if (result.output === '' && result.value === null && result.diagnostic === null) {
    appendText(entry, 'complete', 'Command completed.');
  }
}

function startWorker() {
  if (worker) worker.terminate();
  worker = null;
  ready = false;
  pending = null;
  interruptFlag = null;
  interrupting = false;
  updateControls('Loading…');
  if (!globalThis.crossOriginIsolated || typeof SharedArrayBuffer === 'undefined') {
    appendText(transcript, 'diagnostic',
      'This REPL requires cross-origin isolation and SharedArrayBuffer. Serve it with Cross-Origin-Opener-Policy: same-origin and Cross-Origin-Embedder-Policy: require-corp.');
    updateControls('Error');
    return;
  }
  try {
    const interruptBuffer = new SharedArrayBuffer(4);
    interruptFlag = new Int32Array(interruptBuffer);
    const current = new Worker(new URL('./worker.js', import.meta.url));
    worker = current;
    current.onmessage = ({ data }) => {
      if (worker !== current) return;
      if (data.type === 'ready') {
        ready = true;
        updateControls('Ready');
        refreshInput();
        command.focus();
      } else if (data.type === 'fatal') {
        fail(data.message);
      } else if (data.type === 'result' && pending && data.id === pending.id) {
        const completed = pending;
        pending = null;
        interrupting = false;
        if (!completed.force && data.result.diagnostic?.kind === 'IncompleteInput') {
          completed.entry.remove();
          setInput(`${completed.code}\n`);
          inputState.textContent = 'Incomplete input. Continue the command, or press Ctrl+C to discard it.';
        } else {
          showResult(completed.entry, data.result);
          if (history.at(-1) !== completed.code) history.push(completed.code);
          historyIndex = history.length;
          draft = '';
          setInput('');
          inputState.textContent = '';
        }
        updateControls('Ready');
        command.focus();
        revealPrompt();
      }
    };
    current.onerror = (event) => {
      if (worker !== current) return;
      event.preventDefault();
      fail(event.message || 'The worker failed.');
    };
    current.onmessageerror = () => {
      if (worker === current) fail('The worker response could not be read.');
    };
    current.postMessage({ type: 'initialize', interruptBuffer });
  } catch (error) {
    fail(error.message);
  }
}

function submit(force = false) {
  if (!ready || pending || command.value.trim() === '') return;
  const id = ++nextId;
  const source = `repl:///command/${id}`;
  const entry = document.createElement('article');
  entry.className = 'entry';
  const code = command.value;
  appendText(entry, 'input', code.split('\n').map((line, index) => `${index === 0 ? 'rascal>' : '...>'} ${line}`).join('\n'));
  transcript.append(entry);
  pending = { id, entry, code, force };
  inputState.textContent = '';
  setInput('');
  updateControls('Running');
  try {
    Atomics.store(interruptFlag, 0, 0);
    worker.postMessage({ id, type: 'evaluate', source, code });
  } catch (error) {
    fail(error.message);
  }
}

run.addEventListener('click', () => submit(true));
command.addEventListener('input', () => {
  refreshInput();
  updateControls(status.textContent);
});
command.addEventListener('keydown', (event) => {
  if (event.isComposing || pending || !ready) return;
  if (event.key === 'Enter' && !event.altKey) {
    if (event.ctrlKey || event.metaKey) {
      event.preventDefault();
      submit(true);
    } else if (!event.shiftKey && command.selectionStart === command.value.length && command.selectionEnd === command.value.length) {
      event.preventDefault();
      submit();
    }
  } else if (!event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey && command.selectionStart === command.selectionEnd) {
    const before = command.value.slice(0, command.selectionStart);
    const after = command.value.slice(command.selectionEnd);
    if (event.key === 'ArrowUp' && !before.includes('\n')) {
      event.preventDefault();
      recall(-1);
    } else if (event.key === 'ArrowDown' && !after.includes('\n')) {
      event.preventDefault();
      recall(1);
    }
  }
});
document.addEventListener('keydown', (event) => {
  if (event.isComposing || !event.ctrlKey || event.altKey || event.metaKey) return;
  if (event.key.toLowerCase() === 'c') {
    const selectedInput = document.activeElement === command && command.selectionStart !== command.selectionEnd;
    if (selectedInput || window.getSelection()?.toString()) return;
    if (pending) {
      event.preventDefault();
      requestInterrupt();
    } else if (ready && document.activeElement === command) {
      event.preventDefault();
      if (command.value) appendText(transcript, 'notice', `${command.value.split('\n').map((line, index) => `${index === 0 ? 'rascal>' : '...>'} ${line}`).join('\n')} ^C`);
      setInput('');
      inputState.textContent = '';
      historyIndex = history.length;
      draft = '';
      updateControls('Ready');
    }
  } else if (event.key.toLowerCase() === 'l' && document.activeElement === command) {
    event.preventDefault();
    if (pending) transcript.replaceChildren(pending.entry);
    else transcript.replaceChildren();
    revealPrompt();
  }
});
interrupt.addEventListener('click', requestInterrupt);
reset.addEventListener('click', () => {
  transcript.replaceChildren();
  history.length = 0;
  historyIndex = 0;
  draft = '';
  setInput('');
  inputState.textContent = '';
  startWorker();
});
document.querySelectorAll('[data-example]').forEach((button) => {
  button.addEventListener('click', () => {
    if (pending || !ready) return;
    historyIndex = history.length;
    draft = '';
    inputState.textContent = '';
    setInput(button.dataset.example);
    updateControls(status.textContent);
    command.focus();
  });
});

window.addEventListener('resize', () => {
  refreshInput();
  revealPrompt();
});

startWorker();
