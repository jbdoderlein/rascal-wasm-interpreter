#!/usr/bin/env python3
"""Compare the prepared Layout source with the saved JVM checks."""
from pathlib import Path
import json
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
GENERATED = ROOT / 'examples/spacetime-ql/generated'
group = json.loads((GENERATED / 'modules.json').read_text())
workspace = {
    'active': 'example:///spacetime/view/Layout.rsc',
    'modules': [m for m in group['modules'] if m['source'] in {
        'example:///spacetime/view/Layout.rsc', 'example:///util/Memo.rsc'}],
}
assert len(workspace['modules']) == 2
cases = json.loads((HERE / 'layout-cases.json').read_text())[1:]
observed = json.loads((HERE / 'layout-results.json').read_text())[1:]
assert all(r['passed'] and r['actual'] == 'true' for r in observed)
command = '[' + ','.join('(' + c['command'].rstrip(';') + ')' for c in cases) + '];'
path = GENERATED / 'layout-workspace.json'
path.write_text(json.dumps(workspace) + '\n')
native = subprocess.check_output([
    'cargo', 'run', '--release', '--quiet', '--locked', '--example', 'workspace_probe',
    '--', str(path), command,
], cwd=ROOT, text=True, timeout=120)
(HERE / 'layout-native-results.json').write_text(native)
subprocess.run(['node', str(HERE / 'layout-wasm.cjs'), str(path), command],
               cwd=ROOT, check=True, timeout=120)
native = json.loads(native)['result']
wasm = json.loads((HERE / 'layout-wasm-results.json').read_text())
assert native == wasm
assert native['diagnostic'] is None, native
assert native['value'] == '[true,true,true]', native
print('All three Layout comparisons pass in native Rust and Wasm.')
