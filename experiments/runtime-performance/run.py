#!/usr/bin/env python3
"""Measure native Rust and pinned JVM SpaceTime startup and callbacks."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import subprocess

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--backend',choices=['native','jvm','all'],default='all')
parser.add_argument('--output',type=Path,default=HERE)
args=parser.parse_args()
OUT=args.output.resolve();OUT.mkdir(parents=True,exist_ok=True)
commands=[]
if args.backend in ['native','all']:
    command=['cargo','run','--release','--quiet','--locked','--features','browser-salix','--example','performance_probe','--',str(ROOT/'examples/spacetime-ql/generated/native-workspace.json'),'main();','--requests',str(ROOT/'experiments/spacetime-ql/events/requests.json')]
    commands.append(command)
    result=subprocess.run(command,cwd=ROOT,capture_output=True,text=True,timeout=240)
    (OUT/'native.log').write_text(result.stderr);result.check_returncode()
    data=json.loads(result.stdout)
    assert data['result']['diagnostic'] is None,data
    assert len(data['requests'])==7
    assert all(row['result']['diagnostic'] is None for row in data['requests'])
    (OUT/'native-results.json').write_text(json.dumps(data,indent=2)+'\n')
    print('Native factory: %.1f ms'%data['evaluateMs'])
if args.backend in ['jvm','all']:
    build=ROOT/'experiments/reference/build'
    pin='92135ec11c531a9d92697ba4ea158f16a496d119'
    assert subprocess.check_output(['git','-C',str(ROOT/'references/rascal'),'rev-parse','HEAD'],text=True).strip()==pin
    cp=':'.join([str(build),str(ROOT/'references/rascal/target/classes'),(build/'classpath.txt').read_text().strip()])
    (HERE/'build').mkdir(exist_ok=True)
    subprocess.run(['javac','-cp',cp,'-d',str(HERE/'build'),str(HERE/'PerformanceProbe.java')],check=True)
    command=['java','-Xmx2g','-cp',str(HERE/'build')+':'+cp,'PerformanceProbe',str(ROOT),str(OUT)]
    commands.append(command)
    result=subprocess.run(command,cwd=ROOT,capture_output=True,text=True,timeout=180)
    (OUT/'jvm.log').write_text(result.stdout+result.stderr);result.check_returncode()
    data=json.loads((OUT/'jvm-results.json').read_text());assert len(data['requests'])==7
    print('JVM session, imports, and factory: %.1f ms'%(data['sessionMs']+sum(row['ms'] for row in data['setup'])))
(OUT/'environment.json').write_text(json.dumps(dict(platform=platform.platform(),commands=commands,
    revisions={name:subprocess.check_output(['git','-C',str(ROOT/'references'/name),'rev-parse','HEAD'],text=True).strip() for name in ['rascal','salix-core']},
    hashes={name:hashlib.sha256((ROOT/name).read_bytes()).hexdigest() for name in ['web/rascal_wasm_interpreter.wasm','src/value.rs','src/session/modules.rs','src/parser.rs','src/command.rs','examples/performance_probe.rs','experiments/spacetime-ql/events/requests.json']},
    rustc=subprocess.check_output(['rustc','-Vv'],text=True),java=subprocess.check_output(['java','-version'],stderr=subprocess.STDOUT,text=True)),indent=2)+'\n')
