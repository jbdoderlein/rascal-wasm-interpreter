#!/usr/bin/env python3
"""Compare pinned upstream workloads and labeled library supplements."""
from pathlib import Path
import argparse,hashlib,json,os,platform,statistics,subprocess

HERE=Path(__file__).resolve().parent;ROOT=HERE.parents[1]
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--output',type=Path,required=True)
p.add_argument('--repetitions',type=int,default=3)
p.add_argument('--warmups',type=int,default=3)
p.add_argument('--samples',type=int,default=5)
p.add_argument('--backends',nargs='+',choices=['native','jvm','wasm'],default=['native','jvm','wasm'])
p.add_argument('--cases',nargs='*')
a=p.parse_args();assert a.repetitions>0 and a.samples>0 and a.warmups>=0
out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
subprocess.run(['python3',str(HERE/'build.py')],cwd=ROOT,check=True)
manifest=json.loads((HERE/'build/manifest.json').read_text());manifest.update(warmups=a.warmups,samples=a.samples)
if a.cases:manifest['cases']=[c for c in manifest['cases'] if c['name'] in a.cases];assert len(manifest['cases'])==len(a.cases)
manifest_path=out/'manifest.json';manifest_path.write_text(json.dumps(manifest,indent=2)+'\n')
if 'native' in a.backends:subprocess.run(['cargo','build','--locked','--release','--features','browser-salix','--example','benchmark_probe'],cwd=ROOT,check=True)
ref=ROOT/'experiments/reference/build';cp=':'.join([str(HERE/'build/java'),str(ref),str(ROOT/'references/rascal/target/classes'),(ref/'classpath.txt').read_text().strip()])
if 'jvm' in a.backends:
 (HERE/'build/java').mkdir(exist_ok=True)
 subprocess.run(['javac','-cp',cp,'-d',str(HERE/'build/java'),str(HERE/'BenchmarkProbe.java')],check=True)
cpu=min(os.sched_getaffinity(0));commands={
 'native':[str(ROOT/'target/release/examples/benchmark_probe'),str(manifest_path)],
 'jvm':['java','-Xmx2g','-cp',cp,'BenchmarkProbe',str(ROOT),str(manifest_path)],
 'wasm':['node',str(HERE/'wasm.cjs'),str(manifest_path),str(ROOT/'web/rascal_wasm_interpreter.wasm')],
}
rows=[]
for run in range(a.repetitions):
 order=a.backends[run%len(a.backends):]+a.backends[:run%len(a.backends)]
 for backend in order:
  print(f'Run {run+1}: {backend}',flush=True)
  target=out/f'{backend}-{run+1}.jsonl';log=out/f'{backend}-{run+1}.log';command=['taskset','-c',str(cpu),*commands[backend]]
  with target.open('w') as stdout,log.open('w') as stderr:r=subprocess.run(command,cwd=ROOT,stdout=stdout,stderr=stderr,timeout=240)
  r.check_returncode();data=[json.loads(line) for line in target.read_text().splitlines()]
  assert [r['name'] for r in data]==[c['name'] for c in manifest['cases']]
  for result in data:
   if result['status']=='wrong-result' or (result['category']!='coverage-only' and result['status']!='ok'):raise AssertionError(result)
   if result['status']=='ok' and result['category']!='coverage-only':assert len(result['samplesMs'])==a.samples,result
   rows.append(dict(backend=backend,run=run+1,**result))
summary=[]
for test in manifest['cases']:
 row=dict(name=test['name'],category=test['category'],command=test['command'],batch=test['batch'],engines={})
 for backend in a.backends:
  results=[r for r in rows if r['name']==test['name'] and r['backend']==backend]
  statuses={r['status'] for r in results};assert len(statuses)==1,(test,results)
  samples=[s/test['batch'] for r in results for s in r['samplesMs']]
  row['engines'][backend]=dict(status=next(iter(statuses)),medianMs=statistics.median(samples) if samples else None,minMs=min(samples) if samples else None,maxMs=max(samples) if samples else None,diagnostic=results[0].get('diagnostic'),count=len(samples))
 summary.append(row)
report=dict(environment=dict(platform=platform.platform(),cpuModel=next((line.split(':',1)[1].strip() for line in Path('/proc/cpuinfo').read_text().splitlines() if line.startswith('model name')), 'unknown'),rustc=subprocess.check_output(['rustc','-Vv'],text=True).strip(),node=subprocess.check_output(['node','--version'],text=True).strip(),java=subprocess.run(['java','-version'],capture_output=True,text=True,check=True).stderr.strip()),cases=summary,repetitions=a.repetitions,warmups=a.warmups,samplesPerRun=a.samples,cpu=cpu,scope='Same scalar-result wrappers and input modules. Module setup and input construction excluded from measured samples. One correctness call then warmups. Times include host evaluation and parsing of one small batch command, plus result construction. Per-operation samples divide by the common batch count. Engine order rotates between process runs.',hashes={str(path.relative_to(ROOT)):hashlib.sha256(path.read_bytes()).hexdigest() for path in [ROOT/'web/rascal_wasm_interpreter.wasm',ROOT/'target/release/examples/benchmark_probe',ROOT/'src/session/library.rs',ROOT/'src/session/native_functions.rs',ROOT/'src/session/modules.rs',ROOT/'src/parser.rs']},referenceRevision=subprocess.check_output(['git','-C',str(ROOT/'references/rascal'),'rev-parse','HEAD'],text=True).strip(),commands=commands)
assert report['referenceRevision']=='92135ec11c531a9d92697ba4ea158f16a496d119'
(out/'summary.json').write_text(json.dumps(report,indent=2)+'\n')
for row in summary:print(row['name'],{engine:round(result['medianMs'],4) if result['medianMs'] is not None else result['status'] for engine,result in row['engines'].items()})
