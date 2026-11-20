#!/usr/bin/env python3
"""Check the five application factories, boot documents, and initialization replies."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BUILD = HERE / 'build' / 'applications'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--backend', choices=['native', 'jvm'], required=True)
    args = parser.parse_args()
    BUILD.mkdir(parents=True, exist_ok=True)
    subprocess.run(['python3', str(ROOT / 'examples/spacetime-dsls/prepare.py')], check=True)
    if args.backend == 'jvm':
        classes = ROOT / 'references/rascal/target/classes'
        dependencies = ROOT / 'experiments/checker-feasibility/build/classpath.txt'
        classpath = os.pathsep.join([str(classes), dependencies.read_text().strip()])
        subprocess.run(['javac', '--release', '11', '-cp', classpath, '-d', str(BUILD), str(HERE / 'GalleryProbe.java')], check=True)
        with (BUILD / 'reference.log').open('w') as log:
            subprocess.run(['java', '-Xmx2g', '-cp', os.pathsep.join([str(BUILD), classpath]), 'GalleryProbe', str(ROOT)], stdout=log, stderr=subprocess.STDOUT, check=True, timeout=300)
        rows = json.loads((HERE / 'jvm-applications.json').read_text())
    else:
        subprocess.run(['cargo', 'build', '--locked', '--release', '--features', 'browser-salix', '--example', 'workspace_probe'], cwd=ROOT, check=True)
        rows = []
        for label in ['QL', 'Kata', 'Logo', 'SSLogo', 'MetaLogo']:
            started = time.monotonic()
            result = subprocess.run([str(ROOT / 'target/release/examples/workspace_probe'), str(ROOT / f'examples/spacetime-dsls/generated/{label}.json'), 'main();', '--content'], capture_output=True, text=True, check=True, timeout=180)
            data = json.loads(result.stdout)
            rows.append(dict(dsl=label, stage='factory', passed=data['result']['diagnostic'] is None, diagnostic=data['result']['diagnostic']))
            for request in data.get('requests', []):
                reply = request['result']
                rows.append(dict(dsl=label, stage='boot' if request['path']=='/' else 'init', passed=reply['diagnostic'] is None and reply.get('response') is not None, diagnostic=reply['diagnostic']))
            assert len(data.get('requests', [])) == 2, data['result']
            print(f'{label}: {time.monotonic()-started:.2f} s', flush=True)
        (HERE / 'native-applications.json').write_text(json.dumps(rows, indent=2)+'\n')
    assert all(row['passed'] for row in rows), rows
    print(f'{args.backend}: {len(rows)} application stages pass.')


if __name__ == '__main__':
    main()
