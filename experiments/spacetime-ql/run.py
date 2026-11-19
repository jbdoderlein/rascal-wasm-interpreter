#!/usr/bin/env python3
"""Check the QL source closure and record the current execution limits."""
from pathlib import Path
import json
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
GENERATED = ROOT / 'examples/spacetime-ql/generated'
BUILD = HERE / 'build'
BUILD.mkdir(exist_ok=True)


def run(args, log=None):
    if log is None:
        subprocess.run(args, cwd=ROOT, check=True)
    else:
        with (HERE / log).open('w') as stream:
            subprocess.run(args, cwd=ROOT, stdout=stream,
                           stderr=subprocess.STDOUT, check=True)


def read(path):
    return json.loads(path.read_text())


run(['python3', 'examples/spacetime-ql/prepare.py'])
dependencies = (ROOT / 'experiments/reference/build/classpath.txt').read_text().strip()
classpath = str(ROOT / 'references/rascal/target/classes') + ':' + dependencies
run(['javac', '-cp', classpath, '-d', str(BUILD), str(HERE / 'SpacetimeProbe.java')])
for mode in ['', 'original']:
    run(['java', '-Xmx2g', '-cp', str(BUILD) + ':' + classpath,
         'SpacetimeProbe', str(ROOT)] + ([mode] if mode else []),
        (mode + '-' if mode else '') + 'reference.log')
    prefix = mode + '-' if mode else ''
    observations = read(HERE / (prefix + 'reference-results.json'))
    assert len(observations) == 7 and all(r['status'] == 'success' for r in observations)

report = read(GENERATED / 'dependency-report.json')
workspace = read(GENERATED / 'modules.json')
assert {row['module'] for row in report['source_adaptations']} == {
    'spacetime::VM', 'spacetime::App', 'spacetime::view::View', 'spacetime::view::Layout',
}
assert not any(token in module['code'] for module in workspace['modules'] for token in [
    'imageDir', 'imageName', 'imageToLoad', 'saveImage', 'loadImage', 'setImageName',
    'selectImage', 'savedImages', 'data Image', 'st-image', 'readBinaryValueFile',
    'writeBinaryValueFile', 'listEntries', 'getFileLength',
])
assert any('readTextValueString' in module['code'] for module in workspace['modules'])
collected = {r['module'] for r in report['origins']} | {'browser::SpacetimeQL'}
loaded = set(read(HERE / 'loaded-closure.json'))
assert loaded == collected, {'not_collected': sorted(loaded-collected),
                             'not_loaded': sorted(collected-loaded)}
original = set(read(HERE / 'original-loaded-closure.json'))
assert original - loaded == {'spacetime::demo::ql::Env', 'spacetime::meta::ControlMeta',
                             'spacetime::meta::Meta'}
assert loaded - original == {'browser::SpacetimeQL'}
comparison = {
    'boot_html_equal': (HERE / 'boot-html.html').read_bytes() == (HERE / 'original-boot-html.html').read_bytes(),
    'initial_json_equal': read(HERE / 'init-json.json') == read(HERE / 'original-init-json.json'),
    'saved_images_removed': not any(token in ((HERE / 'init-json.json').read_text() + (HERE / 'boot-html.html').read_text())
                                    for token in ['Save image', 'Load image', 'saved images', 'st-image', 'session.img']),
    'project_input_files': sorted(str(p.relative_to(GENERATED / 'project'))
                                  for p in (GENERATED / 'project').rglob('*') if p.is_file()),
    'collected_closure_equal': loaded == collected,
    'source_modules': len(loaded),
    'scope': 'Boot and initialization only. No browser event or QL edit executed.',
}
assert not comparison['boot_html_equal'], 'Saved-image controls must be removed from the adapted boot page.'
assert not comparison['initial_json_equal'], 'Saved-image controls must be removed from the adapted view.'
assert comparison['saved_images_removed']
assert comparison['project_input_files'] == ['src/main/rascal/spacetime/demo/ql/tax.myql']
(HERE / 'reference-comparison.json').write_text(json.dumps(comparison, indent=2) + '\n')

run(['cargo', 'run', '--release', '--quiet', '--locked', '--example', 'workspace_probe', '--',
     str(GENERATED / 'native-workspace.json'), 'main();'], 'native-results.json')
run(['node', 'experiments/spacetime-ql/wasm.cjs'])
run(['node', 'experiments/spacetime-ql/private-types/wasm.cjs'])
run(['python3', 'experiments/spacetime-ql/private-types/run-layout-runtime.py'])
native = read(HERE / 'native-results.json')
wasm = read(HERE / 'wasm-results.json')
assert native['result'] == wasm['result'], 'Native and Wasm observations differ.'
assert native['result']['diagnostic'] is None
assert native['result']['value'].startswith('content("QL",')
assert native['result']['module'] == {'name': 'browser::SpacetimeQL', 'reloaded': True}
run(['cargo', 'run', '--release', '--quiet', '--locked', '--features', 'browser-salix', '--example', 'workspace_probe', '--',
     str(GENERATED / 'native-workspace.json'), 'main();', '--content'], 'content-native-results.json')
run(['node', 'experiments/spacetime-ql/wasm.cjs', '--content'])
native_content = read(HERE / 'content-native-results.json')
wasm_content = read(HERE / 'content-wasm-results.json')
assert native_content['result'] == wasm_content['result']
assert native_content['requests'] == wasm_content['requests']
assert native_content['result']['preview']['applicationId'] == 'QL'
run(['python3', 'experiments/spacetime-ql/compare-content.py',
     str(HERE / 'content-native-results.json'), str(HERE / 'content-wasm-results.json')])
run(['node', 'experiments/spacetime-ql/browser.cjs'])
run(['node', 'experiments/spacetime-ql/qualified/wasm.cjs'])
run(['python3', 'experiments/spacetime-ql/composition/run.py'])
run(['node', 'experiments/spacetime-ql/composition/wasm.cjs'])
run(['node', 'experiments/value-io/wasm.cjs'])
run(['node', 'experiments/relation-library/wasm.cjs'])
run(['node', 'experiments/relation-closure/wasm.cjs'])
run(['node', 'experiments/source-native/wasm.cjs'])
print(json.dumps({'reference': comparison, 'runtime': 'factory, boot, and initialization match the selected JVM replies',
                  'browser': 'unsupported: data-st-toggle'}, indent=2))
