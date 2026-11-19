"""Execute node cases with the existing compiled ReferenceProbe."""
import collections
import datetime
import hashlib
import json
from pathlib import Path
import shlex
import subprocess
import sys
ROOT=Path(__file__).resolve().parents[2]
HERE=Path(__file__).resolve().parent
def run(argv): return subprocess.run(argv,cwd=ROOT,text=True,capture_output=True)
def digest(path): return hashlib.sha256(path.read_bytes()).hexdigest()
cp=':'.join(['experiments/reference/build','references/rascal/target/classes',(HERE/'build/classpath.txt').read_text().strip()])
cmd=['java','-Xmx2g','-cp',cp,'ReferenceProbe','experiments/reference/node-cases.json','experiments/reference/callable-modules','experiments/reference/node-results.json','references/rascal/target/classes','experiments/salix-encoding']
result=run(cmd)
cases=json.loads((HERE/'node-cases.json').read_text())
observations=json.loads((HERE/'node-results.json').read_text())
assert len(cases)==len(observations)
if '--record' in sys.argv:
    for c,o in zip(cases,observations):
        if 'error' in o:
            c.pop('expected',None)
            c['expectedError']=o['error']
            c['expectedDiagnostic']={'message':o['actual'],'location':o.get('errorLocation')}
            c['category']='observed-jvm-failure' if o['error']=='ClassCastException' else 'observed-reference-error'
        else: c['expected']=o['actual']
    (HERE/'node-cases.json').write_text(json.dumps(cases,indent=2)+'\n')
    print('Recorded observations. Run again without --record to check them.')
else:
    for c,o in zip(cases,observations):
        if 'expectedDiagnostic' in c:
            assert c['expectedDiagnostic']=={'message':o['actual'],'location':o.get('errorLocation')},o
    assert result.returncode==0,result.stderr
    assert all(o['passed'] for o in observations)
build=HERE/'node-build'
build.mkdir(exist_ok=True)
compile_cmd=['javac','--release','11','-cp',cp,'-d','experiments/reference/node-build','experiments/reference/node-diagnostics.java']
compiled=run(compile_cmd)
assert compiled.returncode==0,compiled.stderr
diag_cmd=['java','-Xmx2g','-cp','experiments/reference/node-build:'+cp,'NodeDiagnostics',cmd[5],cmd[6],'experiments/reference/node-diagnostics-actual.json',cmd[8],cmd[9]]
diag_result=run(diag_cmd)
assert diag_result.returncode==0,diag_result.stderr
diag_path=HERE/'node-diagnostics.json'
diag_actual=HERE/'node-diagnostics-actual.json'
if '--record' in sys.argv:
    diag_path.write_text(diag_actual.read_text())
else:
    assert json.loads(diag_path.read_text())==json.loads(diag_actual.read_text())
diag_actual.unlink()
(build/'NodeDiagnostics.class').unlink()
files=['experiments/reference/ReferenceProbe.java','experiments/reference/build/ReferenceProbe.class','experiments/reference/build/classpath.txt','references/rascal/target/classes/org/rascalmpl/interpreter/Evaluator.class','references/salix-core/src/main/rascal/salix/Core.rsc']
env={'date_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'reference_revision':run(['git','-C','references/rascal','rev-parse','HEAD']).stdout.strip(),'reference_changes':run(['git','-C','references/rascal','status','--porcelain']).stdout,'salix_revision':run(['git','-C','references/salix-core','rev-parse','HEAD']).stdout.strip(),'java':run(['java','-version']).stderr.strip(),'reused_probe':'experiments/reference/build/ReferenceProbe.class','evaluator_origin':'references/rascal/target/classes','origin_guard':'ReferenceProbe checks Evaluator.class code source against references/rascal/target/classes.','reference_build_performed':False,'diagnostics_compile_command':compile_cmd,'diagnostics_command':diag_cmd,'exact_diagnostics_checked':len(json.loads(diag_path.read_text())),'command':cmd,'shell_command':shlex.join(cmd),'exit_code':result.returncode,'checks':len(cases),'passed':sum(o['passed'] for o in observations),'categories':dict(collections.Counter(c['category'] for c in cases)),'probe_output':result.stdout+result.stderr,'sha256':{p:digest(ROOT/p) for p in files}}
files += [str(p.relative_to(ROOT)) for p in sorted(HERE.glob('node-*')) if p.is_file() and p.name != 'node-environment.json']
env['sha256']={p:digest(ROOT/p) for p in files}
(HERE/'node-environment.json').write_text(json.dumps(env,indent=2)+'\n')
print(f"{len(observations)} cases, {env['passed']} match, {env['exact_diagnostics_checked']} exact diagnostics")
if '--record' in sys.argv:
    for o in observations:
        print(o['name'],o.get('error',''),o['actual'],o.get('errorLocation',''))
