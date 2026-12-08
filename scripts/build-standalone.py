#!/usr/bin/env python3
"""Build a standalone Salix example from owned sources and assets."""
from pathlib import Path
import argparse
import hashlib
import json
import runpy
import shutil
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root / 'examples'))
from prepare_sources import module_path, validate

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--example', choices=['counter', 'plain-ql', 'spacetime-ql', 'spacetime-dsls', 'drambiguity'],
                    default='counter')
args = parser.parse_args()
example = args.example
here = root / 'examples' / ('standalone' if example == 'counter' else example)
output = here / 'dist'


def library_workspace():
    """The example entry module, the Dr Ambiguity library, and the Salix library without demos."""
    paths = sorted((here / 'src').rglob('*.rsc')) + sorted((root / 'libraries/drambiguity/src').rglob('*.rsc'))
    paths += [p for p in sorted((root / 'libraries/salix/src').rglob('*.rsc')) if 'demo' not in p.parts]
    return {'modules': [{'source': p.as_uri(), 'code': p.read_text()} for p in paths]}


if example == 'spacetime-dsls':
    fixture = runpy.run_path(str(here / 'prepare.py'))['workspace']()
elif example == 'drambiguity':
    fixture = library_workspace()
else:
    fixture = validate(here)
entry = {
    'counter': Path('salix/demo/basic/Counter.rsc'),
    'plain-ql': Path('plainql/App.rsc'),
    'spacetime-ql': Path('browser/SpacetimeQL.rsc'),
    'spacetime-dsls': Path('browser/SpacetimeQL.rsc'),
    'drambiguity': Path('demo/DrAmbiguity.rsc'),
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
                      example in ['spacetime-ql', 'spacetime-dsls'] and name.parts[0] in ['spacetime', 'browser'])
    modules.append((Path('src' if project_source else 'lib') / name, module['code']))
if not any(path == Path('src') / entry for path, _ in modules):
    raise ValueError(f'The entry module is absent: {entry}')

licenses = [(root / 'stdlib/licenses/LICENSE.rascal', 'LICENSE.rascal'),
            (root / 'libraries/salix/licenses/LICENSE.salix', 'LICENSE.salix'),
            (root / 'licenses/vallang/LICENSE.vallang', 'licenses/vallang/LICENSE.vallang'),
            (root / 'licenses/vallang/LICENSE.EPL-1.0.txt', 'licenses/vallang/LICENSE.EPL-1.0.txt'),
            (root / 'licenses/vallang/NOTICE.md', 'licenses/vallang/NOTICE.md'),
            (root / 'src/decimal_math.rs', 'licenses/vallang/decimal_math.rs')]
assets = [(root / 'libraries/salix/assets/salix/salix.js', 'salix/salix.js')]
if example in ['spacetime-ql', 'spacetime-dsls']:
    pack = root / 'libraries/spacetime'
    assets += [(pack / 'assets' / name, name) for name in [
        'spacetime/layout.js', 'spacetime/spacetime.css',
        'cytoscape/cytoscape.umd.js', 'cytoscape/LICENSE']]
    licenses.append((pack / 'NOTICE.md', 'NOTICE.spacetime.md'))
    licenses += [(p, 'licenses/spacetime/' + p.relative_to(pack / 'licenses').as_posix())
                 for p in sorted((pack / 'licenses').rglob('*')) if p.is_file()]
if example == 'drambiguity':
    pack = root / 'libraries/drambiguity'
    # Bootstrap, jQuery, and Popper keep their license files next to the assets.
    assets += [(p, p.relative_to(pack / 'assets').as_posix())
               for p in sorted((pack / 'assets').rglob('*')) if p.is_file()]
    licenses.append((pack / 'licenses/LICENSE.drambiguity', 'LICENSE.drambiguity'))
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
             'resource-protocol.js', 'logo-loader.js', 'logo-loader.css', 'logo-loader.html']:
    shutil.copyfile(root / 'browser' / name, output / 'runtime' / name)
html = (here / 'index.html').read_text()
loader = (root / 'browser/logo-loader.html').read_text()
html = html.replace('</title>', '</title>\n<link rel="stylesheet" href="./runtime/logo-loader.css">', 1)
if example in ['spacetime-dsls', 'drambiguity']:
    html = html.replace('<!-- APP_LOADER -->', loader)
else:
    html = html.replace('<body>', '<body>\n' + loader, 1)
(output / 'index.html').write_text(html)
if example == 'spacetime-dsls':
    shutil.copyfile(here / 'gallery.js', output / 'gallery.js')
    shutil.copyfile(here / 'gallery.css', output / 'gallery.css')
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
elif example == 'spacetime-dsls':
    shutil.copytree(root / 'examples/spacetime-ql/sources/project', output / 'project')
    shutil.copytree(here / 'project', output / 'project', dirs_exist_ok=True)
    shutil.copytree(here / 'assets', output / 'assets', dirs_exist_ok=True)
    shutil.copyfile(here / 'provenance.json', output / 'example-provenance.json')
print(f'Standalone {example}: {output}')
