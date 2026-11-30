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


def run(checkout, program, workspace, artifact, cpu, mode):
    print(f'Running {mode}', file=sys.stderr, flush=True)
    command = [
        'taskset', '-c', str(cpu), 'prlimit', '--as=3221225472', '--stack=2097152',
        '--core=0', str(program), mode, str(workspace), str(artifact),
    ]
    started = time.monotonic()
    result = subprocess.run(command, cwd=checkout, check=True, stdout=subprocess.PIPE,
                            text=True, timeout=150)
    return {**json.loads(result.stdout), 'processWallMs': (time.monotonic() - started) * 1000}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('checkout', type=Path, help='Detached checkout with the experiment patch applied')
    parser.add_argument('output', type=Path, help='Directory for the artifact and measurements')
    parser.add_argument('--cpu', type=int, default=0, help='Logical CPU allowed by taskset')
    parser.add_argument('--pairs', type=int, default=3)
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
    recording = run(checkout, program, workspace, artifact, args.cpu, 'record')
    samples = {'source': [], 'prepared': []}
    for index in range(args.pairs):
        modes = ('source', 'prepared') if index % 2 == 0 else ('prepared', 'source')
        pair = {mode: run(checkout, program, workspace, artifact, args.cpu, mode) for mode in modes}
        for mode, measurement in pair.items():
            samples[mode].append(measurement)
        assert pair['source']['misses'] > 0
        assert pair['prepared']['hits'] == pair['source']['misses'] and pair['prepared']['misses'] == 0
        for case in ('valid', 'invalid'):
            assert pair['source']['checks'][case] == pair['prepared']['checks'][case]

    fields = ('readyMs', 'setupMs', 'loadMs', 'decodeMs', 'startupPeakRssKiB', 'processPeakRssKiB')
    medians = {}
    for mode, runs in samples.items():
        medians[mode] = {field: statistics.median(run[field] for run in runs) for field in fields}
        medians[mode]['firstCheckMs'] = statistics.median(run['checks']['firstCheckMs'] for run in runs)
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
