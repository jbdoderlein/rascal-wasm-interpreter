#!/usr/bin/env python3
"""Compare source native graph bindings with the pinned JVM."""
from pathlib import Path
import json
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = ROOT / 'experiments/reference/build'
classpath = ':'.join([str(BUILD), str(ROOT / 'references/rascal/target/classes'),
                      (BUILD / 'classpath.txt').read_text().strip()])
subprocess.run([
    'java', '-Xmx2g', '-cp', classpath, 'ReferenceProbe',
    str(HERE / 'cases.json'), str(HERE / 'modules'), str(HERE / 'results.json'),
    str(ROOT / 'references/rascal/target/classes'), str(ROOT / 'examples'),
], cwd=ROOT, check=True, timeout=120)
results = json.loads((HERE / 'results.json').read_text())
assert all(row['passed'] for row in results)
print(f'{len(results)} JVM checks passed.')
