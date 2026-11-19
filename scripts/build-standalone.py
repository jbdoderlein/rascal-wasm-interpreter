#!/usr/bin/env python3
"""Build a standalone Salix example from owned sources and assets."""
from pathlib import Path
import argparse
import hashlib
import json
import shutil
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root / 'examples'))
from prepare_sources import module_path, validate

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--example', choices=['counter', 'plain-ql', 'spacetime-ql'], default='counter')
args = parser.parse_args()
example = args.example
here = root / 'examples' / ('standalone' if example == 'counter' else example)
output = here / 'dist'
fixture = validate(here)
entry = {
    'counter': Path('salix/demo/basic/Counter.rsc'),
    'plain-ql': Path('plainql/App.rsc'),
    'spacetime-ql': Path('browser/SpacetimeQL.rsc'),
}[example]
modules = []
for module in fixture['modules']:
    if example == 'counter' and module['source'] == fixture['active']:
        continue
    name = module_path(module)
    if (root / 'stdlib' / name).is_file():
        continue
    project_source = (name == entry or
                      example == 'plain-ql' and name.parts[0] == 'plainql' or
                      example == 'spacetime-ql' and name.parts[0] == 'spacetime')
    modules.append((Path('src' if project_source else 'lib') / name, module['code']))
if not any(path == Path('src') / entry for path, _ in modules):
    raise ValueError(f'The entry module is absent: {entry}')

licenses = [(root / 'stdlib/licenses/LICENSE.rascal', 'LICENSE.rascal'),
            (root / 'libraries/salix/licenses/LICENSE.salix', 'LICENSE.salix')]
assets = [(root / 'libraries/salix/assets/salix/salix.js', 'salix/salix.js')]
if example == 'spacetime-ql':
    pack = root / 'libraries/spacetime'
    assets += [(pack / 'assets' / name, name) for name in [
        'spacetime/layout.js', 'spacetime/spacetime.css',
        'cytoscape/cytoscape.umd.js', 'cytoscape/LICENSE']]
    licenses.append((pack / 'NOTICE.md', 'NOTICE.spacetime.md'))
    licenses += [(p, 'licenses/spacetime/' + p.relative_to(pack / 'licenses').as_posix())
                 for p in sorted((pack / 'licenses').rglob('*')) if p.is_file()]
for source, _ in assets + licenses:
    if not source.is_file():
        raise FileNotFoundError(source)

subprocess.run(['cargo', 'build', '--locked', '--release', '--target', 'wasm32-unknown-unknown',
                '--lib', '--features', 'browser-salix'], cwd=root, check=True)
if output.exists():
    shutil.rmtree(output)
(output / 'runtime').mkdir(parents=True)
for name in ['runtime-client.js', 'runtime-worker.js', 'content-host.js', 'frame-bootstrap.js',
             'document-source.js', 'module-loader.js', 'resource-host.js', 'resource-io.js',
             'resource-protocol.js']:
    shutil.copyfile(root / 'browser' / name, output / 'runtime' / name)
shutil.copyfile(here / 'index.html', output / 'index.html')
shutil.copyfile(root / 'target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm',
                output / 'rascal_wasm_interpreter.wasm')
for relative, code in modules:
    target = output / relative
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(code)
subprocess.run([sys.executable, str(root / 'scripts/build-browser-assets.py'),
                '--output', str(output / 'assets')], cwd=root, check=True)
report = []
for source, name in assets:
    target = output / 'assets' / name
    target.parent.mkdir(parents=True, exist_ok=True)
    if name != 'salix/salix.js':
        shutil.copyfile(source, target)
    report.append({'file': name, 'sha256': hashlib.sha256(source.read_bytes()).hexdigest()})
(output / 'assets/provenance.json').write_text(json.dumps(report, indent=2) + '\n')
for source, name in licenses:
    target = output / name
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, target)
if example == 'spacetime-ql':
    shutil.copytree(here / 'sources/project', output / 'project')
print(f'Standalone {example}: {output}')
