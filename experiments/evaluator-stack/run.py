#!/usr/bin/env python3
"""Check call depth, stack guards, interruption, and session recovery."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
MODULE = HERE / 'fixtures/EvaluatorStack.rsc'
SOURCE = 'test:///EvaluatorStack.rsc'
PIN = '92135ec11c531a9d92697ba4ea158f16a496d119'
FAMILIES = ['ordinary','nested-collection','loop-block','closure','keyword',
            'called-default','keyword-explicit','generic-int','generic-str','pattern',
            'constructor-default','limit','error','cancel']


def write(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2) + '\n')


def suite(depths, limit):
    rows = []

    def add(name, code, expected=None, error=None, fresh=False, cancel=False):
        if fresh:
            rows.append(dict(name=name+'-load', command='0;', source='test:///repl/'+name+'-load',
                             expected='0', error=None, freshSession=True, cancel=False))
        rows.append(dict(name=name, command=code, source='test:///repl/'+name,
                         expected=expected, error=error, freshSession=False, cancel=cancel))

    for depth in depths:
        for kind, command, expected, calls in [
            ('ordinary', f'ordinary({depth-1});', str(depth-1), depth),
            ('nested-collection', f'nestedCollection({depth-1});', '['*(depth-1)+'[]'+']'*(depth-1), depth),
            ('loop-block', f'loopBlock({depth-1});', str(depth-1), depth),
            ('closure', f'recursiveClosure({depth-1});', str(depth-1), depth),
            ('keyword', f'withDefault({depth-1});', str(depth*(depth+1)//2), depth),
            ('called-default', f'calledDefault({depth-1});', str(depth*(depth+1)//2), depth+1),
            ('keyword-explicit', f'keywordExplicit({depth-1},step=2);', str(2*depth), depth),
            ('generic-int', f'generic({depth-1},42);', '42', depth),
            ('generic-str', f'generic({depth-1},"kept");', '"kept"', depth),
            ('pattern', 'pattern(['+','.join(['1']*(depth-1))+']);', str(depth-1), depth),
            ('constructor-default', f'constructorDefault({depth-1});', str(depth), depth+1),
        ]:
            name=f'{kind}-{depth}'
            add(name,command,expected if calls<=limit else None,
                'ResourceLimit' if calls>limit else None, fresh=True)
            add(name+'-recover','ordinary(3);','3')
            add(name+'-global','n;','777')
    add('limit-retain','retainAndDescend(0);',error='ResourceLimit',fresh=True)
    add('limit-capture','read()>0;','true')
    add('limit-local','captured;',error='UndeclaredVariable')
    add('limit-global','n;','777')
    add('limit-recover','ordinary(3);','3')
    add('error-pair','list[int()] pair=makePair();',fresh=True)
    add('error-update','pair[1]();',error='ArithmeticException')
    add('error-captured','pair[0]();','1')
    add('error-recover','pair[1]();','1')
    add('error-retained','pair[0]();','2')
    for attempt in range(2):
        # Enter the spin loop at the selected call depth.
        add(f'cancel-{attempt}',f'retainAndSpin({min(limit, max(depths))-1});',
            error='Interrupted',fresh=True,cancel=True)
        add(f'cancel-{attempt}-capture','read()>1;','true')
        add(f'cancel-{attempt}-local','captured;',error='UndeclaredVariable')
        add(f'cancel-{attempt}-global','n;','777')
        add(f'cancel-{attempt}-recover','ordinary(3);','3')
        add(f'cancel-{attempt}-collect','int unrelated=9;','9')
        add(f'cancel-{attempt}-retained','read()>1;','true')
        add(f'cancel-{attempt}-source','1/0;',error='ArithmeticException')
    return dict(active=SOURCE, modules=[dict(source=SOURCE,code=MODULE.read_text())],cases=rows)


def validate(request, rows):
    assert len(rows)==len(request['cases']), (len(rows),len(request['cases']))
    sources={SOURCE:MODULE.read_text()}
    sources.update({c['source']:c['command'] for c in request['cases']})
    for case,row in zip(request['cases'],rows):
        assert row['name']==case['name'],row
        result=row['result']
        diagnostic=result.get('diagnostic')
        assert (diagnostic or {}).get('kind')==case['error'], (case,row)
        if diagnostic:
            loc=diagnostic['location']
            code=sources[loc['source']]
            start,end=loc['offset'],loc['offset']+loc['length']
            assert 0<=start<end<=len(code),row
            if case['error']=='UndeclaredVariable':
                assert (start,end)==(0,len('captured')),row
            if case['name'].endswith('-source'):
                assert (start,end)==(2,3),row
            for key,offset in [('begin',start),('end',end)]:
                prefix=code[:offset]
                assert loc[key]==dict(line=prefix.count('\n')+1,column=len(prefix.rsplit('\n',1)[-1])),row
            expected_source=SOURCE if case['error'] in ['ResourceLimit','Interrupted'] or case['name']=='error-update' else case['source']
            assert loc['source']==expected_source,row
        elif case['expected'] is not None:
            assert result['value']==case['expected'], (case,row)
        assert result['output']=='',row
        row['status']='matched'


def reference(depths, output):
    assert subprocess.check_output(['git','-C',str(ROOT/'references/rascal'),'rev-parse','HEAD'],text=True).strip()==PIN
    reference_status=subprocess.check_output(['git','-C',str(ROOT/'references/rascal'),'status','--porcelain'],text=True)
    assert not reference_status, 'The pinned reference checkout has changes.'
    build=ROOT/'experiments/reference/build'
    target=ROOT/'references/rascal/target/classes'
    # JVM has no project call-depth policy. Check finite semantics only.
    request=suite(depths,10**9)
    cases=[]
    for case in request['cases']:
        if case['name']=='limit-retain-load': break
        if case['freshSession']:
            cases.append(dict(name=case['name']+'-import',command='import EvaluatorStack;',expected='void',freshSession=True))
        cases.append(dict(name=case['name'],command=case['command'],expected=case['expected']))
    cases.extend([
        dict(name='pair-setup',command='list[int()] pair=makePair();'),
        dict(name='pair-error',command='pair[1]();',expectedError='Throw'),
        dict(name='pair-captured',command='pair[0]();',expected='1'),
        dict(name='pair-recover',command='pair[1]();',expected='1'),
        dict(name='pair-retained',command='pair[0]();',expected='2'),
        dict(name='missing',command='captured;',expectedError='UndeclaredVariable'),
    ])
    path=output/'reference-commands.json'; write(path,cases)
    cp=os.pathsep.join([str(build),str(target),(build/'classpath.txt').read_text().strip()])
    command=['java','-Xmx2g','-cp',cp,'ReferenceProbe',str(path),str(MODULE.parent),str(output/'reference-results.json'),str(target),str(MODULE.parent)]
    run=subprocess.run(command,capture_output=True,text=True,timeout=180)
    (output/'reference.log').write_text(run.stdout+run.stderr)
    rows=json.loads((output/'reference-results.json').read_text())
    assert len(rows)==len(cases)
    for case,row in zip(cases,rows):
        assert row['name']==case['name']
        if case['name']=='pair-setup': assert 'error' not in row,row
        else: assert row['passed'],row
        if case['name']=='pair-error': assert 'ArithmeticException' in row['actual'],row
        if case['name']=='missing': assert row['errorLocation']=='|test:///repl/missing|(0,8,<1,0>,<1,8>)',row
    write(output/'reference-environment.json',dict(revision=PIN,depths=depths,command=command,
        moduleSha256=hashlib.sha256(MODULE.read_bytes()).hexdigest(),
        referenceStatus=reference_status,
        probeSha256=hashlib.sha256((build/'ReferenceProbe.class').read_bytes()).hexdigest(),
        classpathSha256=hashlib.sha256((build/'classpath.txt').read_bytes()).hexdigest(),
        java=subprocess.check_output(['java','-version'],stderr=subprocess.STDOUT,text=True),
        scope='Finite semantics and error recovery. Cancellation is a project-specific check.'))
    print(f'JVM: {len(rows)} observations checked.')


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--backend',choices=['generate','native','wasm','jvm'],required=True)
    parser.add_argument('--depths',type=int,nargs='+',default=[32,48,64,128,256])
    parser.add_argument('--expected-limit',type=int,default=64)
    parser.add_argument('--family',nargs='+',choices=FAMILIES)
    parser.add_argument('--stack-bytes',type=int,default=2097152)
    parser.add_argument('--profile',choices=['debug','release'],default='debug')
    parser.add_argument('--wasm',type=Path,default=ROOT/'web/rascal_wasm_interpreter.wasm')
    parser.add_argument('--output',type=Path,default=HERE/'build')
    args=parser.parse_args()
    assert args.stack_bytes>0, 'Use a positive stack size.'
    assert min(args.depths)>=4 and args.expected_limit>=4, 'Use depths and limits of at least 4.'
    output=args.output.resolve()
    assert output.is_relative_to(HERE), 'Keep generated files in the permitted experiment directory.'
    output.mkdir(parents=True,exist_ok=True)
    if args.backend=='jvm': reference(args.depths,output); return
    request=suite(args.depths,args.expected_limit)
    if args.family:
        request['cases']=[case for case in request['cases'] if next(
            family for family in sorted(FAMILIES,key=len,reverse=True)
            if case['name'].startswith(family+'-')) in args.family]
    write(output/'commands.json',request)
    if args.backend=='generate': return
    if args.backend=='native':
        project=HERE/'build/native'; project.mkdir(parents=True,exist_ok=True)
        (project/'Cargo.toml').write_text('[package]\nname="evaluator-stack-probe"\nversion="0.0.0"\nedition="2021"\n[workspace]\n[[bin]]\nname="evaluator-stack-probe"\npath="../../probe.rs"\n[dependencies]\nrascal-wasm-interpreter={path="../../../.."}\nserde_json="1"\n')
        command=['cargo','build','--manifest-path',str(project/'Cargo.toml')]
        if args.profile=='release': command.append('--release')
        # Use the repository dependency versions in the isolated project.
        (project/'Cargo.lock').write_bytes((ROOT/'Cargo.lock').read_bytes())
        subprocess.run(command,check=True,cwd=ROOT)
        command=[str(project/'target'/args.profile/'evaluator-stack-probe'),str(args.stack_bytes)]
    else: command=['node',str(HERE/'wasm.cjs'),str(args.wasm.resolve())]
    # Keep each fresh session in one child process. An abort must not hide other groups.
    groups=[]
    for case in request['cases']:
        if case['freshSession'] or not groups: groups.append([])
        groups[-1].append(case)
    runtime_sources={name:hashlib.sha256((ROOT/name).read_bytes()).hexdigest() for name in [
        'src/session.rs','src/session/functions.rs','src/session/declarations.rs','src/session/accumulation.rs']}
    started=time.time()
    rows=[]; failures=[]; stdout=[]; stderr=[]
    for group in groups:
        run=subprocess.run(command,input=json.dumps({**request,'cases':group}),
                           capture_output=True,text=True,timeout=180)
        stdout.append(run.stdout); stderr.append(run.stderr)
        completed=[json.loads(line) for line in run.stdout.splitlines()]
        validate({**request,'cases':group[:len(completed)]},completed)
        rows.extend(completed)
        if run.returncode or len(completed)!=len(group):
            first=group[len(completed)]['name'] if len(completed)<len(group) else None
            failure=dict(exitCode=run.returncode,firstIncomplete=first,stderr=run.stderr,
                         skipped=[case['name'] for case in group[len(completed):]])
            failures.append(failure)
            print(f"FAIL {first}: child exit {run.returncode}",flush=True)
            rows.extend(dict(name=case['name'],status='process-failed' if i==0 else 'not-run')
                        for i,case in enumerate(group[len(completed):]))
    (output/f'{args.backend}-{args.profile}.stderr').write_text(''.join(stderr))
    (output/f'{args.backend}-{args.profile}.jsonl').write_text(''.join(stdout))
    assert runtime_sources == {name:hashlib.sha256((ROOT/name).read_bytes()).hexdigest() for name in runtime_sources}, 'Runtime sources changed during the check.'
    report=dict(runtimeSources=runtime_sources,backend=args.backend,profile=args.profile if args.backend=='native' else 'supplied-artifact',
        stackBytes=args.stack_bytes if args.backend=='native' else None,
        expectedLimit=args.expected_limit,depths=args.depths,wallSeconds=time.time()-started,
        moduleSha256=hashlib.sha256(MODULE.read_bytes()).hexdigest(),observations=rows,
        processFailures=failures,command=command,
        rustc=subprocess.check_output(['rustc','-Vv'],text=True),
        node=subprocess.check_output(['node','--version'],text=True).strip(),
        measuredUtc=time.strftime('%Y-%m-%dT%H:%M:%SZ',time.gmtime()))
    if args.backend=='wasm': report['wasmSha256']=hashlib.sha256(args.wasm.read_bytes()).hexdigest()
    write(output/f'{args.backend}-{args.profile}.json',report)
    assert not failures, f"{len(failures)} child processes failed. See the report."
    assert len(rows)==len(request['cases'])
    print(f'{args.backend}: {len(rows)} observations checked.')


if __name__=='__main__': main()
