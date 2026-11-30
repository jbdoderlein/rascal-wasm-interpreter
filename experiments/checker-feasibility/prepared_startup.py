#!/usr/bin/env python3
"""Compare fresh native source and prepared checker startup processes."""
import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(checkout, program, workspace, artifact, cpu, mode, grammar_mode=None):
    label = f'{mode} ({grammar_mode})' if grammar_mode else mode
    print(f'Running {label}', file=sys.stderr, flush=True)
    command = [
        'taskset', '-c', str(cpu), 'prlimit', '--as=3221225472', '--stack=2097152',
        '--core=0', str(program), mode, str(workspace), str(artifact),
    ]
    started = time.monotonic()
    env = os.environ.copy()
    env.pop('RASCAL_GRAMMAR_STUDY', None)
    if grammar_mode:
        env['RASCAL_GRAMMAR_STUDY'] = grammar_mode
    result = subprocess.run(command, cwd=checkout, env=env, capture_output=True,
                            text=True, timeout=150)
    if result.returncode:
        print(result.stderr, file=sys.stderr)
        result.check_returncode()
    measurement = {**json.loads(result.stdout), 'processWallMs': (time.monotonic() - started) * 1000}
    if grammar_mode:
        trace = [line.removeprefix('CHECKER_GRAMMAR ') for line in result.stderr.splitlines()
                 if line.startswith('CHECKER_GRAMMAR ')]
        assert len(trace) == 1, result.stderr
        measurement['grammar'] = json.loads(trace[0])
    return measurement


def verify_pair(source, prepared):
    assert source['misses'] > 0
    assert prepared['hits'] == source['misses'] and prepared['misses'] == 0
    for case in ('valid', 'invalid'):
        assert source['checks'][case] == prepared['checks'][case]


def verify_reuse(control, reused):
    fields = ('users', 'declarations', 'sourceBytes', 'definingModules')
    assert len(control['grammar']) == len(reused['grammar'])
    for original, candidate in zip(control['grammar'], reused['grammar']):
        assert all(original[field] == candidate[field] for field in fields)
        assert original['builds'] == len(original['users'])
        assert candidate['builds'] == 1
    for case in ('valid', 'invalid'):
        assert control['checks'][case] == reused['checks'][case]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('checkout', type=Path, help='Detached checkout with the experiment patch applied')
    parser.add_argument('output', type=Path, help='Directory for the artifact and measurements')
    parser.add_argument('--cpu', type=int, default=0, help='Logical CPU allowed by taskset')
    parser.add_argument('--pairs', type=int, default=3)
    parser.add_argument('--grammar-reuse', action='store_true', help='Compare per-load grammar reuse')
    args = parser.parse_args()
    if args.pairs < 1 or args.cpu not in os.sched_getaffinity(0):
        parser.error('Use a positive pair count and an allowed CPU.')
    checkout = args.checkout.resolve()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    sdk = output / 'checker'
    sdk.mkdir(exist_ok=True)
    env = dict(os.environ, PYTHONPATH=str(checkout / 'experiments/checker-feasibility'))
    subprocess.run([
        sys.executable, '-c',
        'from pathlib import Path; from prepare import prepare_sdk_checker; import sys; '
        'prepare_sdk_checker(Path(sys.argv[1]), Path("browser/checker/BrowserChecker.rsc"))',
        str(sdk),
    ], cwd=checkout, env=env, check=True)
    workspace = sdk / 'workspace.json'
    artifact = output / 'prepared.json.gz'
    program = checkout / 'target/release/examples/checker_prepared_startup'
    recording = run(checkout, program, workspace, artifact, args.cpu, 'record',
                    'reuse' if args.grammar_reuse else None)
    modes = [('source', None), ('prepared', None)]
    if args.grammar_reuse:
        modes = [('source', 'observe'), ('source', 'reuse'),
                 ('prepared', 'observe'), ('prepared', 'reuse')]
    samples = {mode + ('Reuse' if grammar_mode == 'reuse' else ''): []
               for mode, grammar_mode in modes}
    for index in range(args.pairs):
        order = modes if index % 2 == 0 else reversed(modes)
        group = {}
        for mode, grammar_mode in order:
            label = mode + ('Reuse' if grammar_mode == 'reuse' else '')
            group[label] = run(checkout, program, workspace, artifact, args.cpu, mode, grammar_mode)
            samples[label].append(group[label])
        verify_pair(group['source'], group['prepared'])
        if args.grammar_reuse:
            verify_pair(group['sourceReuse'], group['preparedReuse'])
            verify_reuse(group['source'], group['sourceReuse'])
            verify_reuse(group['prepared'], group['preparedReuse'])

    fields = ('readyMs', 'setupMs', 'loadMs', 'decodeMs', 'startupPeakRssKiB', 'processPeakRssKiB')
    medians = {}
    for mode, runs in samples.items():
        medians[mode] = {field: statistics.median(run[field] for run in runs) for field in fields}
        medians[mode]['firstCheckMs'] = statistics.median(run['checks']['firstCheckMs'] for run in runs)
        if args.grammar_reuse:
            medians[mode]['grammarBuildMs'] = statistics.median(
                sum(row['buildMicros'] for row in run['grammar']) / 1000 for run in runs)
    data = {
        'runtimeRevision': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=checkout, text=True).strip(),
        'probeSha256': sha256(program),
        'cpu': args.cpu,
        'workspace': {
            'sha256': sha256(workspace),
            'bytes': workspace.stat().st_size,
            'gzipBytes': len(gzip.compress(workspace.read_bytes(), mtime=0)),
        },
        'artifact': {
            'sha256': sha256(artifact),
            'bytes': artifact.stat().st_size,
            'decodedBytes': len(gzip.decompress(artifact.read_bytes())),
        },
        'recording': recording,
        'samples': samples,
        'medians': medians,
    }
    path = output / 'results.json'
    path.write_text(json.dumps(data, indent=2) + '\n')
    print(path)


if __name__ == '__main__':
    main()
