#!/usr/bin/env python3
"""Replay a QL source edit and draft commit in the pinned JVM."""
from pathlib import Path
import json
import os
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BUILD = HERE / 'build/ql-branch'
BUILD.mkdir(parents=True, exist_ok=True)
subprocess.run(['python3', str(ROOT / 'examples/spacetime-dsls/prepare.py')], check=True)
classpath = os.pathsep.join([
    str(ROOT / 'references/rascal/target/classes'),
    (ROOT / 'experiments/checker-feasibility/build/classpath.txt').read_text().strip(),
])
subprocess.run(['javac', '--release', '11', '-cp', classpath, '-d', str(BUILD),
                str(HERE / 'QLBranchProbe.java')], check=True)
with (BUILD / 'reference.log').open('w') as log:
    subprocess.run(['java', '-Xmx2g', '-cp', os.pathsep.join([str(BUILD), classpath]),
                    'QLBranchProbe', str(ROOT)], stdout=log, stderr=subprocess.STDOUT,
                   check=True, timeout=180)
rows = json.loads((HERE / 'ql-branch-reference-results.json').read_text())
assert len(rows) == 11 and all(row['passed'] for row in rows), rows
print('QL: factory, boot, init, answer, past selection, source edit, and commit pass in the pinned JVM.')
