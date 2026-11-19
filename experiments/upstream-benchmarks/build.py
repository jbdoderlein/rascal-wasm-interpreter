#!/usr/bin/env python3
"""Build identical benchmark modules and scalar-result wrappers for each engine."""
from pathlib import Path
import hashlib,json,subprocess

HERE=Path(__file__).resolve().parent
subprocess.run(['python3',str(HERE/'prepare.py'),'--check'],check=True)
prepared=json.loads((HERE/'generated/modules.json').read_text())
build=HERE/'build';(build/'modules').mkdir(parents=True,exist_ok=True)
modules=[];provenance=[]
for source in prepared['modules']:
    name=source['source'].removeprefix('benchmark:///').removesuffix('.rsc').replace('/','::')
    adapter=HERE/'adapters'/('.'.join(name.split('::'))+'.rsc')
    code=source['code']
    if adapter.exists():code+='\n// Deterministic input and host-timed repetition wrapper.\n'+adapter.read_text()
    modules.append(dict(source=source['source'],code=code))
    provenance.append(dict(module=name,preparedSha256=hashlib.sha256(source['code'].encode()).hexdigest(),adapter=adapter.name if adapter.exists() else None,executedSha256=hashlib.sha256(code.encode()).hexdigest()))
primitive=(HERE/'adapters/Primitives.rsc').read_text();modules.append(dict(source='benchmark:///benchmarks/Primitives.rsc',code=primitive))
for source in modules:
    path=build/'modules'/source['source'].removeprefix('benchmark:///');path.parent.mkdir(parents=True,exist_ok=True);path.write_text(source['code'])
cases=[]
def case(name,module,function,batch,category,**extra):
    cases.append(dict(name=name,module=module,active='benchmark:///'+module.replace('::','/')+'.rsc',command=f'{function}({batch});',batch=batch,category=category,expected='true',**extra))
case('factorial-20','Factorial::Core','benchmark20',1000,'upstream-kernel')
case('fibonacci-15','Fibonacci::Fibonacci','benchmark15',5,'upstream-kernel')
case('fibonacci-20','Fibonacci::Fibonacci','benchmark20',1,'upstream-kernel')
case('reverse-32','Reverse::Reverse','benchmark32',100,'upstream-kernel')
case('reverse-48','Reverse::Reverse','benchmark48',100,'upstream-kernel')
case('visit-count-127-nodes','Visiting::visiting','benchmarkCount6',10,'upstream-kernel')
case('visit-rewrite-and-count-511-nodes','Visiting::visiting','benchmarkBlack8',2,'upstream-combination')
case('visit-two-swaps-511-nodes','Visiting::visiting','benchmarkSwap8',2,'upstream-combination')
for name,function in [('sort-descending-1000','benchmarkSort1000'),('sort-descending-4000','benchmarkSort4000'),('sort-ordered-4000','benchmarkSortOrdered4000'),('sort-duplicates-4000','benchmarkSortDuplicate4000'),('shortest-chain-100','benchmarkGraph100'),('shortest-chain-500','benchmarkGraph500'),('shortest-chain-2000','benchmarkGraph2000')]:
    case(name,'benchmarks::Primitives',function,1,'stdlib-supplement')
cases.append(dict(name='factorial-original-overloads',module='Factorial::Factorial',active='benchmark:///Factorial/Factorial.rsc',command='fac(20)==2432902008176640000;',batch=1,category='coverage-only',expected='true'))
cases.append(dict(name='reverse-original-size-100',module='Reverse::Reverse',active='benchmark:///Reverse/Reverse.rsc',command='rev([0..100])==[99..-1];',batch=1,category='coverage-only',expected='true'))
manifest=dict(modules=modules,cases=cases,warmups=3,samples=5,provenance=provenance)
(build/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
print(f'{len(modules)} modules, {len(cases)} cases prepared.')
