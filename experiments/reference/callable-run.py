#!/usr/bin/env python3
"""Execute the callable probes with the existing compiled reference harness."""
import collections
import datetime
import hashlib
import json
from pathlib import Path
import shlex
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def run(argv):
    return subprocess.run(argv, cwd=ROOT, text=True, capture_output=True)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    classpath = ':'.join(['experiments/reference/build', 'references/rascal/target/classes',
                          (HERE / 'build/classpath.txt').read_text().strip()])
    environment = {
        'date_utc': datetime.datetime.now(datetime.timezone.utc).isoformat(),
        'reference_revision': run(['git', '-C', 'references/rascal', 'rev-parse', 'HEAD']).stdout.strip(),
        'reference_changes': run(['git', '-C', 'references/rascal', 'status', '--porcelain']).stdout,
        'salix_revision': run(['git', '-C', 'references/salix-core', 'rev-parse', 'HEAD']).stdout.strip(),
        'java': run(['java', '-version']).stderr.strip(),
        'reused_probe': 'experiments/reference/build/ReferenceProbe.class',
        'evaluator_origin': 'references/rascal/target/classes',
        'origin_guard': 'Both probes require the pinned evaluator class origin.',
        'reference_build_performed': False,
        'runs': [],
    }
    # Check the adapter extraction in memory. Do not execute prepare.py.
    core = ROOT / 'references/salix-core/src/main/rascal/salix/Core.rsc'
    source = core.read_text()
    fragments = []
    for prefix in ['alias Encoding =', 'Encoding state =', 'map[str, Encoding] apps =']:
        start = source.index(prefix)
        fragments.append(source[start:source.index(';', start) + 1])
    for start_marker, end_marker in [
        ('void switchTo(', '//private void initViewContext'),
        ('private int _encode(', '// retrieve the actual function'),
    ]:
        start = source.index(start_marker)
        fragments.append(source[start:source.index(end_marker, start)].rstrip())
    adapter = ROOT / 'experiments/salix-encoding/SalixEncoding.rsc'
    assert adapter.read_text() == 'module SalixEncoding\n\n' + '\n\n'.join(fragments) + '\n'
    environment['adapter_matches_pinned_extraction'] = True
    passed = True
    for stem in ['callable', 'callable-cache']:
        cases_path = HERE / (stem + '-cases.json')
        results_path = HERE / (stem + '-results.json')
        cases = json.loads(cases_path.read_text())
        assert all(c.get('expected') != 'UNRECORDED' for c in cases)
        command = ['java', '-Xmx2g', '-cp', classpath, 'ReferenceProbe',
                   str(cases_path.relative_to(ROOT)), 'experiments/reference/callable-modules',
                   str(results_path.relative_to(ROOT)), 'references/rascal/target/classes',
                   'experiments/salix-encoding']
        result = run(command)
        observations = json.loads(results_path.read_text())
        assert len(cases) == len(observations)
        diagnostics = 0
        for case, observation in zip(cases, observations):
            assert case['name'] == observation['name']
            if 'expectedDiagnostic' in case:
                expected = case['expectedDiagnostic']
                assert observation['actual'] == expected['message']
                assert observation.get('errorLocation') == expected['location']
                diagnostics += 1
        count = sum(r['passed'] for r in observations)
        passed &= result.returncode == 0 and count == len(cases)
        environment['runs'].append({
            'command': command, 'shell_command': shlex.join(command),
            'exit_code': result.returncode, 'checks': len(cases), 'passed': count,
            'exact_diagnostics_checked': diagnostics,
            'categories': dict(collections.Counter(c['category'] for c in cases)),
            'probe_output': result.stdout + result.stderr,
        })
        print(f'{stem}: {count}/{len(cases)} observations match')
    # Compile only the supplementary probe inside its permitted output directory.
    build = HERE / 'callable-build'
    build.mkdir(exist_ok=True)
    command = ['javac', '--release', '11', '-cp', classpath, '-d',
               'experiments/reference/callable-build', 'experiments/reference/callable-hash-probe.java']
    result = run(command)
    assert result.returncode == 0, result.stderr
    environment['hash_probe_compile_command'] = command
    command = ['java', '-Xmx2g', '-cp', 'experiments/reference/callable-build:' + classpath,
               'CallableHashProbe', 'unused', 'experiments/reference/callable-modules',
               'unused', 'references/rascal/target/classes', 'experiments/salix-encoding']
    result = run(command)
    assert result.returncode == 0, result.stderr
    hashes = json.loads(result.stdout)
    expected = {
        'class': 'org.rascalmpl.interpreter.result.OverloadedFunction',
        'hashDeclaringClass': 'java.lang.Object',
        'reversedJavaEquals': True, 'sameOrderJavaEquals': True,
        'reversedHashEqual': False, 'sameOrderHashEqual': False,
        'hashMatchesObjectIdentity': True, 'reversedListContains': True,
        'reversedListEquals': False, 'sameOrderListEquals': False,
        'aliasListEquals': True, 'reversedSetContains': False,
        'reversedMapContainsKey': False, 'aliasMapContainsKey': True,
    }
    assert all(hashes[k] == v for k, v in expected.items()), hashes
    (HERE / 'callable-hash-results.json').write_text(json.dumps(hashes, indent=2) + '\n')
    (build / 'CallableHashProbe.class').unlink()
    environment['hash_probe_command'] = command
    environment['hash_probe_checks'] = len(expected)
    environment['hash_probe_limit'] = 'Object identity hashes can collide. These observations apply to this bounded run.'
    print(f'callable-hash: {len(expected)} checks match')
    files = [HERE / 'ReferenceProbe.java', HERE / 'build/ReferenceProbe.class',
             HERE / 'build/classpath.txt', ROOT / 'references/rascal/target/classes/org/rascalmpl/interpreter/Evaluator.class',
             adapter, core, ROOT / 'tests/callable_equality.rs']
    files += sorted(HERE.glob('callable-*.json'))
    files += [HERE / 'callable-run.py', HERE / 'callable-hash-probe.java']
    files += sorted((HERE / 'callable-modules').rglob('*.rsc'))
    environment['sha256'] = {str(p.relative_to(ROOT)): digest(p) for p in files
                             if p.name != 'callable-environment.json'}
    environment['passed'] = bool(passed)
    (HERE / 'callable-environment.json').write_text(json.dumps(environment, indent=2) + '\n')
    assert passed


if __name__ == '__main__':
    main()
