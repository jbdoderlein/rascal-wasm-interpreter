"""Execute tag cases with the compiled ReferenceProbe and the original Salix sources."""
import collections
import datetime
import hashlib
import json
from pathlib import Path
import shlex
import subprocess
import sys
ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
def run(argv):
    return subprocess.run(argv, cwd=ROOT, text=True, capture_output=True)
cp = ':'.join(['experiments/reference/build', 'references/rascal/target/classes', (HERE/'build/classpath.txt').read_text().strip()])
cmd = ['java', '-Xmx2g', '-cp', cp, 'ReferenceProbe', 'experiments/reference/tags-cases.json', 'experiments/reference/tags-modules', 'experiments/reference/tags-results.json', 'references/rascal/target/classes', 'references/salix-core/src/main/rascal']
result = run(cmd)
cases = json.loads((HERE/'tags-cases.json').read_text())
observations = json.loads((HERE/'tags-results.json').read_text())
assert len(cases) == len(observations)
record = '--record' in sys.argv
for case, observation in zip(cases, observations):
    assert case['name'] == observation['name']
    if record:
        if 'error' in observation:
            case.pop('expected', None)
            case['expectedError'] = observation['error']
            case['expectedDiagnostic'] = {'message':observation['actual'], 'location':observation.get('errorLocation')}
            case['category'] = 'observed-jvm-failure' if observation['error'] in ['ClassCastException','UnsupportedOperationException'] else 'observed-reference-error'
        elif case['expected'] == 'UNRECORDED':
            case['expected'] = observation['actual']
    elif 'expectedDiagnostic' in case:
        assert case['expectedDiagnostic'] == {'message':observation['actual'], 'location':observation.get('errorLocation')}, observation
if record:
    (HERE/'tags-cases.json').write_text(json.dumps(cases,indent=2)+'\n')
else:
    assert result.returncode == 0, result.stderr
    assert all(o['passed'] for o in observations)
build = HERE/'tags-build'
build.mkdir(exist_ok=True)
compile_cmd = ['javac', '--release', '11', '-cp', cp, '-d', 'experiments/reference/tags-build', 'experiments/reference/tags-inspect.java']
compiled = run(compile_cmd)
assert compiled.returncode == 0, compiled.stderr
inspect_cmd = ['java', '-Xmx2g', '-cp', 'experiments/reference/tags-build:'+cp, 'TagsInspect', cmd[5], cmd[6], 'experiments/reference/tags-values.json', cmd[8], cmd[9]]
inspected = run(inspect_cmd)
assert inspected.returncode == 0, inspected.stderr
values = json.loads((HERE/'tags-values.json').read_text())
assert len(values) == 1 + sum('expectedTagValues' in c for c in cases)
assert all(v['passed'] for v in values)
(build/'TagsInspect.class').unlink()
files = ['experiments/reference/ReferenceProbe.java','experiments/reference/build/ReferenceProbe.class','experiments/reference/build/classpath.txt','references/rascal/target/classes/org/rascalmpl/interpreter/Evaluator.class','references/salix-core/src/main/rascal/salix/Node.rsc']
files += [str(p.relative_to(ROOT)) for p in sorted(HERE.glob('tags-*')) if p.is_file() and p.name != 'tags-environment.json']
files += [str(p.relative_to(ROOT)) for p in sorted((HERE/'tags-modules').rglob('*.rsc'))]
env = {'date_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(), 'reference_revision':run(['git','-C','references/rascal','rev-parse','HEAD']).stdout.strip(), 'reference_changes':run(['git','-C','references/rascal','status','--porcelain']).stdout, 'salix_revision':run(['git','-C','references/salix-core','rev-parse','HEAD']).stdout.strip(), 'salix_changes':run(['git','-C','references/salix-core','status','--porcelain']).stdout, 'java':run(['java','-version']).stderr.strip(), 'reused_probe':'experiments/reference/build/ReferenceProbe.class', 'evaluator_origin':'references/rascal/target/classes', 'origin_guard':'ReferenceProbe requires the pinned evaluator class origin.', 'reference_build_performed':False, 'command':cmd, 'shell_command':shlex.join(cmd), 'exit_code':result.returncode, 'checks':len(cases), 'passed':sum(o['passed'] for o in observations), 'exact_diagnostics_checked':sum('expectedDiagnostic' in c for c in cases), 'categories':dict(collections.Counter(c['category'] for c in cases)), 'probe_output':result.stdout+result.stderr, 'sha256':{p:hashlib.sha256((ROOT/p).read_bytes()).hexdigest() for p in files}}
env.update({'tag_value_checks':len(values), 'tag_value_compile_command':compile_cmd, 'tag_value_command':inspect_cmd})
(HERE/'tags-environment.json').write_text(json.dumps(env,indent=2)+'\n')
print(f"{env['passed']}/{len(cases)} observations match")
for o in observations:
    if record or not o['passed']:
        print(o['name'], o.get('error',''), o['actual'], o.get('errorLocation',''))
