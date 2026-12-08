#!/usr/bin/env python3
"""Compare map ordering with the pinned Rascal interpreter."""
from pathlib import Path
import hashlib
import json
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = ROOT / 'experiments/reference/build'
PIN = '01991b1c25ea380044ce082eac799ac8ab44cccc'
assert subprocess.check_output(['git','-C',str(ROOT/'references/rascal'),'rev-parse','HEAD'],text=True).strip() == PIN
cp = ':'.join([str(BUILD),str(ROOT/'references/rascal/target/classes'),(BUILD/'classpath.txt').read_text().strip()])
for directory in [HERE, ROOT/'experiments/open-function-results']:
    fixtures = directory/'fixtures' if directory.name=='open-function-results' else directory
    command = ['java','-Xmx2g','-cp',cp,'ReferenceProbe',str(directory/'cases.json'),str(fixtures),str(directory/'reference-results.json'),str(ROOT/'references/rascal/target/classes'),str(fixtures)]
    run = subprocess.run(command,capture_output=True,text=True,timeout=120)
    (directory/'reference.log').write_text(run.stdout+run.stderr)
    run.check_returncode()
    rows = json.loads((directory/'reference-results.json').read_text())
    assert all(row['passed'] for row in rows),rows
    (directory/'reference-environment.json').write_text(json.dumps(dict(revision=PIN,command=command,casesSha256=hashlib.sha256((directory/'cases.json').read_bytes()).hexdigest()),indent=2)+'\n')
    print(f'{directory.name}: {len(rows)} JVM observations checked.')
