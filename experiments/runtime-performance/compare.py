#!/usr/bin/env python3
"""Compare first-answer latency in fresh native and JVM processes."""
import argparse
import json
from pathlib import Path
import statistics
import subprocess

HERE=Path(__file__).resolve().parent
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--output',type=Path,required=True)
parser.add_argument('--repetitions',type=int,default=3)
args=parser.parse_args()
assert args.repetitions>0
output=args.output.resolve();output.mkdir(parents=True,exist_ok=True)
rows=[]
for run in range(args.repetitions):
    destination=output/f'run-{run+1}'
    print(f'Comparison run {run+1}',flush=True)
    subprocess.run(['python3',str(HERE/'run.py'),'--output',str(destination)],check=True)
    native=json.loads((destination/'native-results.json').read_text())
    jvm=json.loads((destination/'jvm-results.json').read_text())
    rows.append(dict(run=run+1,nativeFactoryMs=native['evaluateMs'],nativeFirstAnswerMs=native['requests'][2]['ms'],jvmFirstAnswerMs=jvm['requests'][2]['ms'],nativeRequestsMs=[r['ms'] for r in native['requests']],jvmRequestsMs=[r['ms'] for r in jvm['requests']]))
result=dict(runs=rows,nativeMedianMs=statistics.median(r['nativeFirstAnswerMs'] for r in rows),jvmMedianMs=statistics.median(r['jvmFirstAnswerMs'] for r in rows),scope='Fresh native release and JVM processes. Same first answer, boot, and initialization. JSON serialization included. Native then JVM per batch. No concurrent project benchmark.')
(output/'native-jvm-comparison.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps(result,indent=2))
