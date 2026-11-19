"""Execute selected real-number cases against the pinned reference."""
from pathlib import Path
import json,subprocess,sys,hashlib,tempfile
root=Path(__file__).resolve().parents[2];here=Path(__file__).resolve().parent
cp=':'.join([str(root/'experiments/reference/build'),str(root/'references/rascal/target/classes'),(root/'experiments/reference/build/classpath.txt').read_text().strip()])
cmd=['java','-Xmx2g','-cp',cp,'ReferenceProbe',str(here/'cases.json'),str(here/'modules'),str(here/'reference-results.json'),str(root/'references/rascal/target/classes'),str(here/'modules')]
p=subprocess.run(cmd,cwd=root,text=True,capture_output=True)
cases=json.loads((here/'cases.json').read_text());results=json.loads((here/'reference-results.json').read_text())
if '--record' in sys.argv:
 for case,result in zip(cases,results):
  if 'error' in result:case.pop('expected',None);case['expectedError']=result['error']
  else:
   case.pop('expectedError',None);case['expected']=result['actual']
 (here/'cases.json').write_text(json.dumps(cases,indent=2)+'\n')
else:
 assert p.returncode==0,p.stdout+p.stderr
 assert all(r['passed'] for r in results)
env={'reference_revision':subprocess.check_output(['git','-C','references/rascal','rev-parse','HEAD'],cwd=root,text=True).strip(),'command':cmd,'evaluator_origin':str(root/'references/rascal/target/classes'),'checks':len(results),'passed':sum(r['passed'] for r in results),'recording':'--record' in sys.argv,'case_sha256':hashlib.sha256((here/'cases.json').read_bytes()).hexdigest()}
(here/'reference-environment.json').write_text(json.dumps(env,indent=2)+'\n')
for r in results: print(r['name'],r.get('error',''),r['actual'])

# Reuse the diagnostic probe without changing its source or the shared harness.
with tempfile.TemporaryDirectory(prefix='rascal-real-library-') as temporary:
 build=Path(temporary)
 setup=[dict(c,category='setup') for c in cases if c.get('expectedError')!='Ambiguous']
 (build/'cases.json').write_text(json.dumps(setup))
 subprocess.run(['javac','-cp',cp,'-d',str(build),str(root/'experiments/reference/node-diagnostics.java')],check=True,cwd=root)
 subprocess.run(['java','-Xmx2g','-cp',str(build)+':'+cp,'NodeDiagnostics',str(build/'cases.json'),str(here/'modules'),str(build/'diagnostics.json'),str(root/'references/rascal/target/classes'),str(here/'modules')],check=True,cwd=root,capture_output=True)
 observed=json.loads((build/'diagnostics.json').read_text())
 observed=[{k:r[k] for k in ['name','class','message','exceptionValue','location'] if k in r} for r in observed]
 expected=here/'reference-diagnostics.json'
 if '--record' in sys.argv:
  expected.write_text(json.dumps(observed,indent=2)+'\n')
 else:
  assert observed==json.loads(expected.read_text()),'Reference diagnostics changed.'
 print('Exact diagnostic observations:',len(observed))
