"""Check owned example snapshots and create local probe inputs."""
from pathlib import Path
import hashlib
import json
import re
import shutil


def module_path(module):
    """Return the relative path for the declared module."""
    match = re.search(r'^\s*module\s+([A-Za-z_][A-Za-z0-9_:]*)\b', module['code'], re.M)
    if match is None:
        raise ValueError(f"The source has no module declaration: {module['source']}")
    return Path(*match[1].split('::')).with_suffix('.rsc')


def validate(here):
    """Check snapshot hashes, module names, and the active source."""
    sources = here / 'sources'
    provenance = json.loads((here / 'provenance.json').read_text())
    expected = {record['file'] for record in provenance['files']}
    actual = {p.relative_to(sources).as_posix() for p in sources.rglob('*') if p.is_file()}
    if actual != expected:
        raise ValueError(f'The snapshot file list differs: {here}')
    for record in provenance['files']:
        path = sources / record['file']
        if not path.resolve().is_relative_to(sources.resolve()):
            raise ValueError(f'The snapshot path leaves its directory: {path}')
        if hashlib.sha256(path.read_bytes()).hexdigest() != record['sha256']:
            raise ValueError(f'The snapshot hash differs: {path}')
    workspace = json.loads((sources / 'modules.json').read_text())
    uris = set()
    paths = set()
    for module in workspace['modules']:
        path = module_path(module)
        if path in paths or module['source'] in uris:
            raise ValueError(f'The snapshot contains a duplicate module: {path}')
        paths.add(path)
        uris.add(module['source'])
    if workspace['active'] not in uris:
        raise ValueError(f'The active source is absent: {here}')
    native = sources / 'native-workspace.json'
    if native.exists():
        prepared = json.loads(native.read_text())
        if any(prepared[key] != workspace[key] for key in ['active', 'modules']):
            raise ValueError(f'The native workspace differs: {native}')
        if prepared['projectRoots'] != {'spacetime': 'project'}:
            raise ValueError(f'The native project root differs: {native}')
        if not (sources / 'project').is_dir():
            raise ValueError(f'The project files are absent: {here}')
    return workspace


def prepare(here, check=False):
    """Validate snapshots. Generate probe files unless check is true."""
    workspace = validate(here)
    if not check:
        output = here / 'generated'
        output.mkdir(exist_ok=True)
        for name in ['modules', 'project']:
            target = output / name
            if target.exists():
                shutil.rmtree(target)
        shutil.copytree(here / 'sources', output, dirs_exist_ok=True)
        for module in workspace['modules']:
            target = output / 'modules' / module_path(module)
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(module['code'])
    print(f"Checked {len(workspace['modules'])} source modules: {here.name}")
