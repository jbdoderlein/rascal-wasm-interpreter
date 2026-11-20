#!/usr/bin/env python3
"""Prepare the five SpaceTime applications from owned source snapshots."""
from pathlib import Path
import hashlib
import json
import re
import shutil
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
ENTRIES = ['QL', 'Kata', 'Logo', 'SSLogo', 'MetaLogo']


def workspace():
    sys.path.insert(0, str(ROOT / 'examples'))
    from prepare_sources import module_path, validate
    prepared = validate(ROOT / 'examples/spacetime-ql')
    provenance = json.loads((HERE / 'provenance.json').read_text())
    for item in provenance['files']:
        if hashlib.sha256((HERE / item['file']).read_bytes()).hexdigest() != item['sha256']:
            raise ValueError(f"The example resource hash differs: {item['file']}")
    pack = ROOT / 'libraries/spacetime'
    manifest = json.loads((pack / 'provenance.json').read_text())
    if manifest['revision'] != provenance['revision']:
        raise ValueError('The SpaceTime revisions differ.')
    available = {}
    for directory in [ROOT / 'stdlib', ROOT / 'libraries/salix/src', pack / 'src']:
        for path in directory.rglob('*.rsc'):
            if directory == pack / 'src':
                expected = manifest['files'][path.relative_to(pack).as_posix()]
                if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
                    raise ValueError(f'The source hash differs: {path}')
            available[path.relative_to(directory).with_suffix('').as_posix().replace('/', '::')] = path.read_text()
    # Reuse the tested persistence-free VM, App, View, and layout from the QL example.
    for module in prepared['modules']:
        available[module_path(module).with_suffix('').as_posix().replace('/', '::')] = module['code']
    for path in (HERE / 'src').rglob('*.rsc'):
        available[path.relative_to(HERE / 'src').with_suffix('').as_posix().replace('/', '::')] = path.read_text()
    # These entry functions use the same persistence-free App as the existing QL example.
    for name in ['spacetime::demo::kata::Env', 'spacetime::demo::logo::Env', 'spacetime::demo::logo::SSEnv']:
        available[name] = re.sub(r',\s*imageDir\s*=\s*demos\s*\+\s*"[^"\n]*"', '', available[name])
    # Approved demo adaptation: these HTML and SVG helpers have identical bodies.
    for name in ['spacetime::demo::logo::App', 'spacetime::demo::logo::Env',
                 'spacetime::demo::logo::SSApp', 'spacetime::demo::logo::SSEnv']:
        available[name] = re.sub(r'(?<![\w:.])(?P<name>class|min|max)\(',
                                 r'salix::HTML::\g<name>(', available[name])
    native = set(json.loads((ROOT / 'examples/spacetime-ql/sources/dependency-report.json').read_text())['native_modules'])
    modules = {}

    def collect(name):
        if name in native or name in modules:
            return
        code = available[name]
        modules[name] = {'source': f'example:///{name.replace("::", "/")}.rsc', 'code': code}
        for dependency in re.findall(r'^\s*(?:import|extend)\s+([\w:]+)\s*;', code, re.M):
            collect(dependency)

    for label in ENTRIES:
        collect('browser::Spacetime' + label)
    return {'active': modules['browser::SpacetimeQL']['source'], 'modules': list(modules.values())}


if __name__ == '__main__':
    result = workspace()
    output = HERE / 'generated'
    output.mkdir(exist_ok=True)
    shutil.copytree(ROOT / 'examples/spacetime-ql/sources/project', output / 'project', dirs_exist_ok=True)
    shutil.copytree(HERE / 'project', output / 'project', dirs_exist_ok=True)
    for module in result['modules']:
        path = module['source'].removeprefix('example:///')
        target = output / 'modules' / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(module['code'])
    for label in ENTRIES:
        entry = f'example:///browser/Spacetime{label}.rsc'
        (output / f'{label}.json').write_text(json.dumps({**result, 'active': entry, 'projectRoots': {'spacetime': 'project'}}, indent=2) + '\n')
    print(f"Prepared {len(result['modules'])} modules for five applications.")
