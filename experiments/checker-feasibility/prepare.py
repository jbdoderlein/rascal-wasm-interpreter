#!/usr/bin/env python3
"""Prepare pinned checker inputs without changing the reference source."""
from pathlib import Path, PurePosixPath
import argparse
import hashlib
import json
import re
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
REVISION = '92135ec11c531a9d92697ba4ea158f16a496d119'
TYPEPAL_VERSION = '0.17.3'
TYPEPAL_SHA256 = 'c822c59ba070aca8b5421bad9d1b28e231f1589c6a067ce1068b311d4c6460e4'
DEFAULT_TYPEPAL_JAR = Path.home() / '.m2/repository/org/rascalmpl/typepal' / TYPEPAL_VERSION / f'typepal-{TYPEPAL_VERSION}.jar'
CHECKER = 'lang::rascalcore::check::Checker'
MODEL_RELEASE = '0.43.0-RC21'
MODEL_ARCHIVE = Path.home() / '.m2/repository/org/rascalmpl/rascal' / MODEL_RELEASE / f'rascal-{MODEL_RELEASE}.jar'
MODEL_SHA256 = '153b348f273bd71cc80c6c8c7089a4eb6aca9fda7b27d5813838ee4f6f0f1bdb'
NAME = r'\\?[A-Za-z_][A-Za-z0-9_]*(?:::\\?[A-Za-z_][A-Za-z0-9_]*)*'
IMPORT = re.compile(r'^\s*(import|extend)\s+(' + NAME + r')\s*;', re.M)


def save(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + '\n')


def browser_checker_sources(sources):
    """Prepare the pinned checker sources for browser execution."""
    checker = 'checker:///lang/rascalcore/check/'
    atype = 'lang::rascalcore::check::AType'
    utils = 'lang::rascalcore::check::ATypeUtils'
    edits = {
        checker + 'Checker.rsc': [
            ('start_check = cpuTime();', 'start_check = getNanoTime();'),
            ('(cpuTime() - start_check)', '(getNanoTime() - start_check)'),
            ('in <check_time> ms', 'in <check_time> elapsed ms'),
        ],
        checker + 'Import.rsc': [
            ('        start_save = cpuTime();\n', ''),
        ],
        # These helpers have a single declaring module in the checker.
        # Call it directly when imports also expose copies of its clauses.
        checker + 'ATypeInstantiation.rsc': [
            (f'extend {utils};', f'extend {utils};\nimport {utils};'),
            ('isListRelAType(r)', f'{utils}::isListRelAType(r)'),
        ],
        checker + 'ATypeUtils.rsc': [
            (f'extend {atype};', f'extend {atype};\nimport {atype};'),
        ],
        checker + 'AType.rsc': [
            ('return s == t || asubtype(s,t) || asubtype(t,s);',
             f'return s == t || {atype}::asubtype(s,t) || {atype}::asubtype(t,s);'),
        ],
    }
    result = []
    for source in sources:
        code = source['code']
        for old, new in edits.pop(source['source'], []):
            if code.count(old) != 1:
                raise ValueError(f"The pinned checker source differs: {source['source']}")
            code = code.replace(old, new)
        result.append({**source, 'code': code})
    if edits:
        raise ValueError(f'The pinned checker modules are absent: {sorted(edits)}')
    return result


def masked(code):
    """Mask comments, strings, concrete text, and documentation tag bodies."""
    chars = list(code)
    pattern = re.compile(r'//[^\n]*|/\*[\s\S]*?\*/|"(?:\\[\s\S]|[^"\\])*"|`(?:\\[\s\S]|[^`\\])*`')
    for match in pattern.finditer(code):
        for index in range(match.start(), match.end()):
            if chars[index] != '\n': chars[index] = ' '
    # Tag text can contain source specimens. Preserve its newlines, but not imports.
    text = ''.join(chars)
    for match in re.finditer(r'@' + NAME + r'\s*\{', text):
        depth = 1
        index = match.end()
        while index < len(text) and depth:
            if text[index] == '\\': index += 2; continue
            if text[index] == '{': depth += 1
            elif text[index] == '}': depth -= 1
            index += 1
        for position in range(match.start(), min(index, len(chars))):
            if chars[position] != '\n': chars[position] = ' '
    return ''.join(chars)


def load_checker_sources(typepal_jar, initial):
    reference = ROOT / 'references/rascal'
    actual = subprocess.check_output(['git', '-C', str(reference), 'rev-parse', 'HEAD'], text=True).strip()
    if actual != REVISION: raise ValueError(f'The Rascal revision differs: {actual}')
    subprocess.run(['git', '-C', str(reference), 'diff', '--quiet', REVISION, '--', 'src/org/rascalmpl/compiler'], check=True)
    jar_hash = hashlib.sha256(typepal_jar.read_bytes()).hexdigest()
    if jar_hash != TYPEPAL_SHA256: raise ValueError('The TypePal archive hash differs.')
    extracted = HERE / 'build/typepal'
    with zipfile.ZipFile(typepal_jar) as archive:
        for name in archive.namelist():
            if name.startswith('analysis/typepal/') and name.endswith('.rsc'):
                path = extracted / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(archive.read(name))
    native_source = (ROOT / 'src/session/modules.rs').read_text().split('pub(super) fn native_module(name: &str) -> bool {', 1)[1].split('.contains(&name)', 1)[0]
    native = set(re.findall(r'"([A-Za-z][A-Za-z0-9_:]*)"', native_source))
    roots = [('checker', reference / 'src/org/rascalmpl/compiler'), ('typepal', extracted), ('stdlib', ROOT / 'stdlib')]
    queue = list(initial)
    modules = {}
    edges = []
    missing = set()
    while queue:
        name = queue.pop(0)
        if name in modules or name in native: continue
        relative = Path(*name.split('::')).with_suffix('.rsc')
        found = next(((label, base / relative) for label, base in roots if (base / relative).is_file()), None)
        if found is None: missing.add(name); continue
        origin, path = found
        code = path.read_bytes().decode('utf-8')
        header = re.search(r'^\s*module\s+(' + NAME + r')', masked(code), re.M)
        if header is None or header[1].replace('\\', '') != name:
            raise ValueError(f'The source module name differs: {path}')
        record = {'name':name, 'origin':origin, 'path':path.relative_to(ROOT).as_posix(), 'sha256':hashlib.sha256(path.read_bytes()).hexdigest(), 'characters':len(code)}
        modules[name] = {**record, 'source':'checker:///' + relative.as_posix(), 'code':code}
        for kind, dependency in IMPORT.findall(masked(code)):
            dependency = dependency.replace('\\', '')
            edges.append({'from':name, 'kind':kind, 'to':dependency, 'native':dependency in native})
            if dependency not in native and dependency not in modules: queue.append(dependency)
    records = [{key:value for key,value in modules[name].items() if key not in ['code','source']} for name in sorted(modules)]
    report = {'rascalRevision':REVISION, 'typepalVersion':TYPEPAL_VERSION, 'typepalArchiveSha256':jar_hash, 'roots':initial, 'sourceModules':len(modules), 'sourceCharacters':sum(len(m['code']) for m in modules.values()), 'nativeModules':sorted({e['to'] for e in edges if e['native']}), 'missingModules':sorted(missing), 'modules':records, 'edges':edges, 'scanner':'Static import/extend declarations ending in a semicolon. Comments, double-quoted strings, concrete text, and tag bodies are masked. Dynamic imports are outside this graph. Production preparation validates source inputs.'}
    sources = [{'source':module['source'], 'code':module['code']} for _,module in sorted(modules.items())]
    return modules, sources, report


def prepare_sdk_checker(directory, adapter, typepal_jar=DEFAULT_TYPEPAL_JAR):
    _, sources, report = load_checker_sources(typepal_jar, [CHECKER])
    if report['missingModules']:
        raise ValueError(f"Missing checker source modules: {report['missingModules']}")
    entry = {'source': 'checker:///BrowserChecker.rsc', 'code': adapter.read_text(encoding='utf-8')}
    save(directory / 'workspace.json', {
        'active': entry['source'],
        'modules': [*browser_checker_sources(sources), entry],
    })
    save(directory / 'sources.json', report)
    (directory / 'LICENSE.rascal').write_bytes((ROOT / 'references/rascal/LICENSE').read_bytes())
    with zipfile.ZipFile(typepal_jar) as archive:
        (directory / 'LICENSE.typepal.md').write_bytes(archive.read('docs/Packages/org.rascalmpl.typepal/License.md'))
    package_library_models(directory)


def package_library_models(directory):
    if hashlib.sha256(MODEL_ARCHIVE.read_bytes()).hexdigest() != MODEL_SHA256:
        raise ValueError('The Rascal model archive hash differs.')
    with zipfile.ZipFile(MODEL_ARCHIVE) as archive:
        files = set(archive.namelist())
        for name in sorted(files):
            relative = PurePosixPath(name)
            if relative.parts[0] != 'rascal' or relative.suffix != '.tpl' or not relative.name.startswith('$'):
                continue
            model = relative.relative_to('rascal').with_name(relative.name[1:])
            source = model.with_suffix('.rsc')
            owned = ROOT / 'stdlib' / source
            original = f'org/rascalmpl/library/{source}'
            if original not in files or not owned.is_file() or owned.read_bytes() != archive.read(original):
                continue
            target = directory / 'models' / model
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(archive.read(name))
    save(directory / 'models-source.json', {'artifact': f'org.rascalmpl:rascal:{MODEL_RELEASE}', 'sha256': MODEL_SHA256})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--typepal-jar', type=Path, default=DEFAULT_TYPEPAL_JAR)
    args = parser.parse_args()
    initial = [CHECKER, 'lang::rascalcore::check::Summary']
    modules, sources, report = load_checker_sources(args.typepal_jar, initial)
    records = report['modules']
    save(HERE / 'dependencies.json', report)
    for entry in initial:
        save(HERE / 'build' / (entry.split('::')[-1].lower() + '-workspace.json'), {'active':modules[entry]['source'], 'modules':sources})
    browser_sources = browser_checker_sources(sources)
    save(HERE / 'build/checker-browser-workspace.json', {
        'active': modules[initial[0]]['source'],
        'modules': browser_sources,
    })
    frontier = json.loads((HERE / 'checker-execution-frontier.json').read_text())
    component = json.loads((HERE / 'checker-component-probe.json').read_text())
    probes = {
        'memory': frontier['memoryFiles']['activeModule'],
        'solver': component['memoryBackedSolverTrial']['activeModule'],
    }
    for name, probe in probes.items():
        for target, probe_sources in [('native', sources), ('browser', browser_sources)]:
            save(HERE / 'build' / f'checker-{name}-{target}-workspace.json', {
                'active': probe['source'],
                'modules': [*probe_sources, probe],
            })
    for index, name in enumerate(sorted(modules)):
        module = modules[name]
        save(HERE / 'build/individual' / f'{index:03}.json', {'active':module['source'], 'modules':[{'source':module['source'], 'code':module['code']}]})
    save(HERE / 'build/probe-index.json', [{'name':m['name'], 'origin':m['origin'], 'source':'checker:///' + m['name'].replace('::','/') + '.rsc', 'input':f'build/individual/{i:03}.json'} for i,m in enumerate(records)])
    print(json.dumps({key:report[key] for key in ['sourceModules','sourceCharacters','nativeModules','missingModules']}, indent=2))


if __name__ == '__main__':
    main()
