#!/usr/bin/env python3
"""Record a symbolized native profile without changing production artifacts."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[2]
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--tool',choices=['samply','callgrind','massif'],required=True)
parser.add_argument('--output',type=Path,default=HERE)
args=parser.parse_args()
output=args.output.resolve();output.mkdir(parents=True,exist_ok=True)
manifest=HERE/'native/Cargo.toml'
environment={**os.environ,'RUSTFLAGS':'-C force-frame-pointers=yes'}
subprocess.run(['cargo','build','--locked','--offline','--release','--manifest-path',str(manifest)],cwd=ROOT,env=environment,check=True)
binary=HERE/'native/target/release/rascal-runtime-profile'
workspace=ROOT/'examples/spacetime-ql/generated/native-workspace.json'
requests=ROOT/'experiments/spacetime-ql/events/requests.json'
if args.tool=='samply':
    cpu=min(os.sched_getaffinity(0))
    command=['taskset','-c',str(cpu),'samply','record','--save-only','--unstable-presymbolicate','--rate','2000','-o',str(output/'native-phases.json.gz'),str(binary),'answer',str(workspace),str(requests)]
    result_name='samply-phases-results';tool_version=subprocess.check_output(['samply','--version'],text=True).strip()
elif args.tool=='callgrind':
    command=['valgrind','--tool=callgrind','--instr-atstart=no','--num-callers=40','--callgrind-out-file='+str(output/'callgrind-answer.out'),str(binary),'answer',str(workspace),str(requests)]
    result_name='callgrind-answer-results';tool_version=subprocess.check_output(['valgrind','--version'],text=True).strip()
else:
    command=['valgrind','--tool=massif','--time-unit=B','--max-snapshots=60','--detailed-freq=5','--threshold=1.0','--massif-out-file='+str(output/'massif.out'),str(binary),'startup',str(workspace),str(requests)]
    result_name='massif-results';tool_version=subprocess.check_output(['valgrind','--version'],text=True).strip()
with (output/(result_name+'.json')).open('w') as stdout, (output/(args.tool+'.log')).open('w') as log:
    result=subprocess.run(command,cwd=ROOT,stdout=stdout,stderr=log)
result.check_returncode()
data=json.loads((output/(result_name+'.json')).read_text());assert data['factory']['diagnostic'] is None
assert len(data['requests'])==7 and all(row['result']['diagnostic'] is None for row in data['requests'])
metadata=dict(tool=args.tool,version=tool_version,command=command,binarySha256=hashlib.sha256(binary.read_bytes()).hexdigest(),rustc=subprocess.check_output(['rustc','-Vv'],text=True),kernelPerfEventParanoid=Path('/proc/sys/kernel/perf_event_paranoid').read_text().strip(),scope='Optimized native code with line information and frame pointers. Profiling overhead excludes timing comparisons.',sourceHashes={name:hashlib.sha256((ROOT/name).read_bytes()).hexdigest() for name in ['src/parser.rs','src/session/modules.rs','src/session/functions.rs','src/value.rs','experiments/runtime-performance/tools/native/src/main.rs','experiments/runtime-performance/tools/native/requests.c']})
(output/(args.tool+'-environment.json')).write_text(json.dumps(metadata,indent=2)+'\n')
print(args.tool+': all seven callbacks completed without diagnostics.')
