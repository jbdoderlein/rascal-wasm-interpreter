#!/usr/bin/env python3
"""Compare the DSL gallery prerequisites with the pinned JVM evaluator."""
from pathlib import Path
import json
import os
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = HERE / 'build/math'


def main():
    BUILD.mkdir(parents=True, exist_ok=True)
    classes = ROOT / 'references/rascal/target/classes'
    dependencies = ROOT / 'experiments/checker-feasibility/build/classpath.txt'
    classpath = os.pathsep.join([str(classes), dependencies.read_text().strip()])
    subprocess.run(['javac','--release','11','-cp',classpath,'-d',str(BUILD),str(ROOT/'experiments/reference/ReferenceProbe.java')],check=True,timeout=60)
    command = ['java','-Xmx2g','-cp',os.pathsep.join([str(BUILD),classpath]),'ReferenceProbe',str(HERE/'math-cases.json'),str(ROOT/'experiments/reference/modules'),str(HERE/'math-reference-results.json'),str(classes),str(ROOT/'stdlib')]
    with (BUILD/'reference.log').open('w') as log:
        result = subprocess.run(command,stdout=log,stderr=subprocess.STDOUT,timeout=120)
    rows = json.loads((HERE/'math-reference-results.json').read_text())
    for row in rows:
        if row.get('errorLocation'):
            match = re.search(r'\|\((\d+),(\d+),<(\d+),(\d+)>,<(\d+),(\d+)>\)',row['errorLocation'])
            if match:
                offset,length,begin_line,begin_column,end_line,end_column = map(int,match.groups())
                row['sourceLocation']={'source':'test:///repl/'+row['name'],'offset':offset,'length':length,'begin':{'line':begin_line,'column':begin_column},'end':{'line':end_line,'column':end_column}}
    (HERE/'math-reference-results.json').write_text(json.dumps(rows,indent=2)+'\n')
    print(json.dumps({'cases':len(rows),'passed':sum(row['passed'] for row in rows),'exitCode':result.returncode}))
    return result.returncode


if __name__ == '__main__':
    raise SystemExit(main())
