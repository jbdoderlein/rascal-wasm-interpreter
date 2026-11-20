import { launchSalix } from './runtime/content-host.js';

const tabs = [...document.querySelectorAll('[role=tab]')];
const started = new Set();
globalThis.applications = new Map();

async function start(tab, panel) {
  const label = tab.textContent;
  try {
    const application = await launchSalix({
      target: panel,
      wasmURL: new URL('./rascal_wasm_interpreter.wasm', import.meta.url),
      entryModule: `browser::Spacetime${tab.dataset.dsl}`,
      moduleRoots: ['./src/', './lib/'],
      projectRoots: { spacetime: './project/' },
      assetRoots: {
        '/salix/': './assets/salix/',
        '/spacetime/': './assets/spacetime/',
        'https://cdn.jsdelivr.net/npm/cytoscape@3.23.0/dist/': './assets/cytoscape/',
      },
      expression: 'main();',
    });
    panel.querySelector('iframe').title = `SpaceTime ${label}`;
    applications.set(tab.dataset.dsl, application);
  } catch (error) {
    const message = document.createElement('pre');
    message.setAttribute('role', 'alert');
    const diagnostic = error.diagnostic;
    message.textContent = `Cannot start ${label}: ${error.message}`;
    if (diagnostic) message.textContent += `\n${diagnostic.kind}\n${diagnostic.location.source}:${diagnostic.location.begin.line}`;
    panel.append(message);
  }
}

function select(tab) {
  for (const item of tabs) {
    const selected = item === tab;
    item.setAttribute('aria-selected', String(selected));
    item.tabIndex = selected ? 0 : -1;
    document.getElementById(item.getAttribute('aria-controls')).hidden = !selected;
  }
  const panel = document.getElementById(tab.getAttribute('aria-controls'));
  if (!started.has(tab)) {
    started.add(tab);
    start(tab, panel);
  }
}

for (const tab of tabs) {
  tab.addEventListener('click', () => { location.hash = tab.id.slice(4); });
  tab.addEventListener('keydown', event => {
    const offset = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    const target = event.key === 'Home' ? tabs[0] : event.key === 'End' ? tabs.at(-1)
      : offset ? tabs[(tabs.indexOf(tab) + offset + tabs.length) % tabs.length] : null;
    if (!target) return;
    event.preventDefault();
    target.focus();
    location.hash = target.id.slice(4);
  });
}
function selectHash() {
  select(tabs.find(tab => `#${tab.id.slice(4)}` === location.hash) || tabs[0]);
}
window.addEventListener('hashchange', selectHash);
selectHash();
