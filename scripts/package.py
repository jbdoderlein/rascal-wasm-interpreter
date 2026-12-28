#!/usr/bin/env python3
"""Build private runtime and optional library archives."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]


def write_json(path, data):
    path.write_text(json.dumps(data, indent=2) + '\n')


def hashes(directory):
    return {p.relative_to(directory).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in sorted(directory.rglob('*')) if p.is_file()}


def archive(directory, name, version):
    output = ROOT / 'dist/archives' / f'{name}-{version}.tar.gz'
    with tarfile.open(output, 'w:gz') as bundle:
        bundle.add(directory, arcname=directory.name)
    return {'file': output.name, 'sha256': hashlib.sha256(output.read_bytes()).hexdigest()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--library', choices=['salix', 'spacetime'], action='append', default=[],
                        help='Include an optional library archive. SpaceTime also requires Salix.')
    parser.add_argument('--checker', action='store_true', help='Include the optional browser checker.')
    args = parser.parse_args()
    selected = set(args.library)
    if 'spacetime' in selected:
        selected.add('salix')
    with tempfile.TemporaryDirectory() as directory:
        checker = Path(directory) / 'checker' if args.checker else None
        if checker is not None:
            sys.path.insert(0, str(ROOT / 'experiments/checker-feasibility'))
            from prepare import prepare_sdk_checker
            prepare_sdk_checker(checker, ROOT / 'browser/checker/BrowserChecker.rsc')
        if checker is not None:
            subprocess.run(['cargo', 'run', '--locked', '--release', '--example', 'relocate_models', '--',
                            str(checker / 'models')], cwd=ROOT, check=True)
            subprocess.run(['cargo', 'run', '--locked', '--release', '--example', 'prepare_modules', '--',
                            str(checker / 'workspace.json'), str(checker / 'modules.prepared')],
                           cwd=ROOT, check=True)
            compile_checker(checker, Path(directory) / 'sources')
        build(selected, checker)


def compile_checker(checker, sources):
    """Add `checker.wasm`, the compiled checker, to the files of the interpreted checker (D73)."""
    for module in json.loads((checker / 'workspace.json').read_text())['modules']:
        path = sources / module['source'].removeprefix('checker:///')
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(module['code'], encoding='utf-8')
    entry = sources / 'CheckerApplication.rsc'
    shutil.copyfile(ROOT / 'browser/checker/CheckerApplication.rsc', entry)
    # The checker parses the text of a module with a type model to find its name.
    models = checker / 'models'
    texts = sources / 'texts.txt'
    texts.write_text('\n'.join(path.relative_to(models).with_suffix('').as_posix().replace('/', '::')
                               for path in sorted(models.rglob('*.tpl'))))
    subprocess.run([ROOT / 'scripts/compile-standalone.sh', '--application', 'checkerApplication()', '-Os',
                    checker / 'checker.wasm', entry, sources],
                   cwd=ROOT, check=True, env=os.environ | {'RASCAL_TEXTS': str(texts)})


def build(selected, checker):
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text())['package']['version']
    subprocess.run(['cargo', 'build', '--locked', '--release', '--target',
                    'wasm32-unknown-unknown', '--lib', '--features', 'browser-content,browser-salix'],
                   cwd=ROOT, check=True)
    output = ROOT / 'dist'
    if output.exists():
        shutil.rmtree(output)
    runtime = output / 'runtime'
    runtime.mkdir(parents=True)
    (output / 'archives').mkdir()
    for source in (ROOT / 'browser').glob('*.js'):
        shutil.copyfile(source, runtime / source.name)
    for name in ['logo-loader.html', 'logo-loader.css']:
        shutil.copyfile(ROOT / 'browser' / name, runtime / name)
    shutil.copyfile(ROOT / 'target/wasm32-unknown-unknown/release/rascal_wasm_interpreter.wasm',
                    runtime / 'rascal_wasm_interpreter.wasm')
    # The standard library is embedded in Wasm. Retain its source and notices in the archive.
    shutil.copytree(ROOT / 'stdlib', runtime / 'stdlib')
    shutil.copyfile(ROOT / 'THIRD_PARTY.md', runtime / 'THIRD_PARTY.md')
    shutil.copyfile(ROOT / 'LICENSE', runtime / 'LICENSE')
    shutil.copytree(ROOT / 'licenses/vallang', runtime / 'licenses/vallang')
    shutil.copyfile(ROOT / 'src/decimal_math.rs', runtime / 'licenses/vallang/decimal_math.rs')
    metadata = json.loads(subprocess.check_output(['cargo', 'metadata', '--locked', '--format-version=1'], cwd=ROOT))
    dependencies = []
    for package in metadata['packages']:
        if package['name'] == 'rascal-wasm-interpreter':
            continue
        source_root = Path(package['manifest_path']).parent
        key = package['name'] + '-' + package['version']
        target = runtime / 'licenses' / key
        target.mkdir(parents=True)
        for source in source_root.iterdir():
            if source.is_file() and source.name.upper().startswith(('LICENSE', 'COPYING', 'NOTICE')):
                shutil.copyfile(source, target / source.name)
        dependencies.append({k: package[k] for k in ['name', 'version', 'license', 'repository']})
    write_json(runtime / 'licenses/dependencies.json', dependencies)
    manifest = {
        'name': 'rascal-wasm-runtime', 'version': version, 'private': True, 'license': 'MIT',
        'entry': 'index.js', 'wasm': 'rascal_wasm_interpreter.wasm',
        'features': ['browser-content', 'browser-salix'],
        'requiresCrossOriginIsolation': True, 'optionalLibraries': sorted(selected),
    }
    if checker is not None:
        shutil.copytree(checker, runtime / 'checker')
        manifest['checker'] = 'checker/workspace.json'
        manifest['compiledChecker'] = 'checker/checker.wasm'
    manifest['files'] = hashes(runtime)
    write_json(runtime / 'manifest.json', manifest)
    archives = [archive(runtime, 'rascal-wasm-runtime', version)]
    for name in sorted(selected):
        directory = output / 'libraries' / name
        shutil.copytree(ROOT / 'libraries' / name, directory)
        archives.append(archive(directory, name, json.loads((directory / 'library.json').read_text())['version']))
    write_json(output / 'archives/checksums.json', archives)
    print(f'Runtime: {runtime}')
    print(f'Optional libraries: {", ".join(sorted(selected)) or "none"}')
    print(f'Archives: {output / "archives"}')


if __name__ == '__main__':
    main()
