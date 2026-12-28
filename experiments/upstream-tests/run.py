#!/usr/bin/env python3
"""Compare selected pinned JVM test modules with native Rust."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SUITE = Path('lang/rascal/tests')
LIBRARY = Path('src/org/rascalmpl/library')
PILOT = [
    'basic/Integers', 'basic/Lists', 'basic/Maps', 'basic/Functions', 'basic/Sets',
    'functionality/Comprehension', 'functionality/PatternList1',
    'functionality/KeywordParameter', 'functionality/Visit1',
    'concrete/AtColumnRequirement', 'concrete/CaseInsensitiveMatching', 'imports/Imports1',
]


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def source_paths(selectors):
    root = ROOT / 'stdlib' / SUITE
    selected = set()
    for selector in selectors:
        part = Path(selector)
        if part.is_absolute() or '..' in part.parts:
            raise ValueError(f'Use a path relative to {SUITE}: {selector}')
        path = root / part
        paths = sorted(path.rglob('*.rsc')) if path.is_dir() else [path.with_suffix('.rsc')]
        if not paths or not all(p.is_file() for p in paths):
            raise ValueError(f'No snapshot test modules match {selector}.')
        selected.update(p.relative_to(ROOT / 'stdlib').as_posix() for p in paths)
    return sorted(selected)


def capture_reference(checkout, classpath_file, revision, paths, output):
    actual = subprocess.check_output(['git', '-C', checkout, 'rev-parse', 'HEAD'], text=True).strip()
    if actual != revision:
        raise ValueError(f'Reference revision is {actual}. The runtime pins {revision}.')
    subprocess.run(['git', '-C', checkout, 'diff', '--quiet', revision, '--', str(LIBRARY)], check=True)
    classes, library = checkout / 'target/classes', checkout / LIBRARY
    if not classes.is_dir():
        raise ValueError(f'Build the pinned JVM classes first: {classes}')
    for path in paths:
        source_hash = sha256(library / path)
        if sha256(ROOT / 'stdlib' / path) != source_hash:
            raise ValueError(f'The runtime snapshot differs from the reference: {path}')
        bundled = classes / 'org/rascalmpl/library' / path
        if bundled.is_file() and sha256(bundled) != source_hash:
            raise ValueError(f'The JVM build contains a different test source: {path}')
    classpath = os.pathsep.join([str(classes), classpath_file.read_text().strip()])
    with tempfile.TemporaryDirectory(prefix='rascal-upstream-tests-') as name:
        work = Path(name)
        subprocess.run(
            ['javac', '--release', '11', '-cp', classpath, '-d', work, HERE / 'UpstreamProbe.java'],
            check=True,
        )
        observations = work / 'observations.json'
        subprocess.run([
            'java', '-Xmx2g', '-cp', os.pathsep.join([name, classpath]), 'UpstreamProbe',
            classes, library, observations, *paths,
        ], check=True, timeout=3600)
        write(output, {'revision': revision, 'modules': json.loads(observations.read_text())})


def write(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + '\n')


def native_executable():
    build = subprocess.run(
        ['cargo', 'build', '--locked', '--release', '--example', 'upstream_tests',
         '--message-format=json-render-diagnostics'],
        cwd=ROOT, check=True, text=True, stdout=subprocess.PIPE, timeout=3600,
    )
    for line in build.stdout.splitlines():
        event = json.loads(line)
        if (event['reason'] == 'compiler-artifact'
                and event['target']['name'] == 'upstream_tests' and event['executable']):
            return event['executable']
    raise ValueError('Cargo did not report the upstream_tests executable.')


def run_native(modules, module_budget, call_budget, timeout):
    executable = native_executable()
    with tempfile.TemporaryDirectory(prefix='rascal-upstream-native-') as name:
        plan = Path(name) / 'plan.json'
        for module in modules:
            write(plan, {'module_budget': module_budget, 'call_budget': call_budget, 'module': module})
            failure = None
            try:
                result = subprocess.run(
                    [executable, plan], cwd=ROOT, check=True, text=True,
                    stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout,
                )
                stdout = result.stdout
            except subprocess.TimeoutExpired as error:
                stdout = (error.stdout or b'').decode('utf-8', errors='replace')
                failure = {'status': 'module_timeout', 'message': f'Native module exceeded {timeout} seconds.'}
            except subprocess.CalledProcessError as error:
                stdout = error.stdout
                message = error.stderr.strip() or f'Native process exited with status {error.returncode}.'
                failure = {'status': 'process_error', 'message': message}

            records = [json.loads(line) for line in stdout.split('\n')[:-1]]
            load = records[0] if records else {'status': 'unavailable'}
            tests = records[1:]
            report = {'path': module['path'], 'module': module['module'], 'load': load, 'tests': tests}
            if failure:
                remaining = module['tests'][len(tests):]
                if remaining and records:
                    failure['next_test'] = remaining[0]['name']
                report['execution'] = failure
                for test in remaining:
                    outcome = {'name': test['name'], 'line': test['line'], 'reference': test['status']}
                    outcome['status'] = {
                        'passed': 'module_result_unavailable', 'skipped': 'skipped',
                        'flaky': 'reference_flaky',
                    }.get(test['status'], 'reference_failure')
                    if test['status'] == 'skipped':
                        outcome['reason'] = test['reason']
                    tests.append(outcome)
            elif len(records) != len(module['tests']) + 1:
                raise ValueError(f"Incomplete result for {module['path']}.")
            yield report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--module', action='append', help='Module path or group under lang/rascal/tests. Repeat to add more.')
    parser.add_argument('--reference', type=Path, help='Refresh observations from this pinned Rascal checkout.')
    parser.add_argument('--classpath-file', type=Path, help='Maven dependency classpath for the JVM build.')
    parser.add_argument('--baseline', type=Path, help='Read or refresh this reference result file.')
    parser.add_argument('--module-budget', type=int, default=15_000_000,
                        help='Native work checkpoints per module load (default 15000000).')
    parser.add_argument('--call-budget', type=int, default=1_000_000,
                        help='Native work checkpoints per test call (default 1000000).')
    parser.add_argument('--module-timeout', type=int, default=60,
                        help='Wall time per native module, in seconds (default 60).')
    parser.add_argument('--output', type=Path, help='Write the native results to this path.')
    args = parser.parse_args()
    if args.reference and not args.classpath_file:
        parser.error('--reference needs --classpath-file')
    if args.reference and args.module and not args.baseline:
        parser.error('Use --baseline to record a custom set of modules.')
    if args.module_budget < 1:
        parser.error('--module-budget must be positive')
    if args.call_budget < 1:
        parser.error('--call-budget must be positive')
    if args.module_timeout < 1:
        parser.error('--module-timeout must be positive')

    revision = json.loads((ROOT / 'stdlib/provenance.json').read_text())['revision']
    baseline_file = args.baseline or HERE / f'reference-{revision[:10]}.json'
    try:
        if args.reference:
            paths = source_paths(args.module or PILOT)
            capture_reference(args.reference.resolve(), args.classpath_file, revision, paths, baseline_file)
        baseline = json.loads(baseline_file.read_text())
        if baseline['revision'] != revision:
            raise ValueError(f'The JVM observations differ from the pinned revision {revision}.')
        modules = {m['path']: m for m in baseline['modules']}
        paths = source_paths(args.module) if args.module else list(modules)
        selected = []
        for path in paths:
            if path not in modules:
                raise ValueError(f'No reference observation for {path}. Run with --reference.')
            module = modules[path]
            if sha256(ROOT / 'stdlib' / path) != module['sha256']:
                raise ValueError(f'The test source changed: {path}')
            selected.append(module)
        print(f'JVM reference {revision}', flush=True)
        results, totals = [], Counter()
        for module in run_native(selected, args.module_budget, args.call_budget, args.module_timeout):
            results.append(module)
            counts = Counter(t['status'] for t in module['tests'])
            totals.update(counts)
            print(f"{module['path']} ({module['load']['status']}): {dict(sorted(counts.items()))}", flush=True)
            diagnostic = module['load'].get('diagnostic')
            if diagnostic:
                loc = diagnostic['location']
                print(f"  {loc['source']}:{loc['begin']['line']} {diagnostic['message']}")
            failure = module.get('execution')
            if failure:
                next_test = f" Next test: {failure['next_test']}." if 'next_test' in failure else ''
                print(f"  {failure['message']}{next_test}", flush=True)
            for test in module['tests']:
                if test['status'] in {'failed', 'error', 'unsupported', 'resource_limit'}:
                    diagnostic = test.get('diagnostic')
                    detail = diagnostic['message'] if diagnostic else repr(test['value'])
                    print(f"  line {test['line']} {test['name']} ({test['status']}): {detail}")
        counts = dict(sorted(totals.items()))
        if args.output:
            write(args.output, {'revision': revision, 'module_budget': args.module_budget,
                                'call_budget': args.call_budget, 'module_timeout': args.module_timeout,
                                'counts': counts, 'modules': results})
        print(json.dumps(counts, indent=2))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f'{error}\n')


if __name__ == '__main__':
    main()
