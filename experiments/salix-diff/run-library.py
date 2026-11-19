"""Record or check selected Diff dependency semantics in the pinned JVM interpreter."""
from pathlib import Path
import hashlib
import json
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[2]
here = Path(__file__).resolve().parent
classpath = ':'.join([str(root/'experiments/reference/build'), str(root/'references/rascal/target/classes'), (root/'experiments/reference/build/classpath.txt').read_text().strip()])
command = ['java', '-Xmx2g', '-cp', classpath, 'ReferenceProbe', str(here/'library-cases.json'), str(here/'library-modules'), str(here/'library-results.json'), str(root/'references/rascal/target/classes'), str(here/'library-modules')]
process = subprocess.run(command, cwd=root, capture_output=True, text=True)
observations = json.loads((here/'library-results.json').read_text())
if '--record' in sys.argv:
    cases = json.loads((here/'library-cases.json').read_text())
    for case, result in zip(cases, observations):
        case.pop('expected', None)
        case.pop('expectedError', None)
        if 'error' in result:
            case['expectedError'] = result['error']
        else:
            case['expected'] = result['actual']
    (here/'library-cases.json').write_text(json.dumps(cases, indent=2)+'\n')
else:
    assert process.returncode == 0, process.stdout + process.stderr
    assert all(case['passed'] for case in observations)
(here/'library-environment.json').write_text(json.dumps({
    'command': command,
    'checks': len(observations),
    'reference_revision': subprocess.check_output(['git','-C',str(root/'references/rascal'),'rev-parse','HEAD'],text=True).strip(),
    'case_sha256': hashlib.sha256((here/'library-cases.json').read_bytes()).hexdigest(),
    'recording': '--record' in sys.argv,
}, indent=2)+'\n')
for result in observations:
    print(result['name'], result.get('error', ''), result['actual'])

# Retain exception values and exact positions in addition to the main outcomes.
with tempfile.TemporaryDirectory(prefix='rascal-diff-dependencies-') as temporary:
    build = Path(temporary)
    setup = [dict(case, category='setup') for case in json.loads((here/'library-cases.json').read_text())]
    (build/'cases.json').write_text(json.dumps(setup))
    subprocess.run(['javac', '-cp', classpath, '-d', str(build), str(root/'experiments/reference/node-diagnostics.java')], check=True, cwd=root)
    subprocess.run(['java', '-Xmx2g', '-cp', str(build)+':'+classpath, 'NodeDiagnostics', str(build/'cases.json'), str(here/'library-modules'), str(build/'diagnostics.json'), str(root/'references/rascal/target/classes'), str(here/'library-modules')], check=True, cwd=root, capture_output=True)
    diagnostics = [{key: result[key] for key in ['name', 'class', 'message', 'exceptionValue', 'location'] if key in result} for result in json.loads((build/'diagnostics.json').read_text())]
    expected = here/'library-diagnostics.json'
    if '--record' in sys.argv:
        expected.write_text(json.dumps(diagnostics, indent=2)+'\n')
    else:
        assert diagnostics == json.loads(expected.read_text()), 'Reference diagnostics changed.'
    print('Exact diagnostic observations:', len(diagnostics))
