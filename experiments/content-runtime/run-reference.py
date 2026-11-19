"""Record or verify Content values with the pinned JVM interpreter."""
from pathlib import Path
import hashlib
import json
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[2]
here = Path(__file__).resolve().parent
record = '--record' in sys.argv
cases = json.loads((here/'cases.json').read_text())
classpath = ':'.join([str(root/'references/rascal/target/classes'), (root/'experiments/reference/build/classpath.txt').read_text().strip()])

# Compile the current probe. The shared build can contain an older probe.
# Both probes must reset the evaluator before each freshSession case.
with tempfile.TemporaryDirectory(prefix='rascal-content-runtime-', dir=here) as temporary:
    build = Path(temporary)
    source = root/'experiments/reference/ReferenceProbe.java'
    diagnostics_source = (root/'experiments/reference/node-diagnostics.java').read_text()
    marker = 'for (Case test : cases) {'
    assert diagnostics_source.count(marker) == 1
    diagnostics_source = diagnostics_source.replace(marker, marker + ' if (test.freshSession) evaluator = evaluator(args, monitor);')
    (build/'NodeDiagnostics.java').write_text(diagnostics_source)
    subprocess.run(['javac', '-cp', classpath, '-d', str(build), str(source), str(build/'NodeDiagnostics.java')], check=True, cwd=root)
    command = ['java', '-Xmx2g', '-cp', str(build)+':'+classpath, 'ReferenceProbe', str(here/'cases.json'), str(here/'modules'), str(here/'reference-results.json'), str(root/'references/rascal/target/classes'), str(here/'modules')]
    (here/'reference-results.json').unlink(missing_ok=True)
    process = subprocess.run(command, cwd=root, capture_output=True, text=True)
    (here/('record-probe.log' if record else 'verify-probe.log')).write_text(process.stdout + process.stderr)
    assert process.returncode in (0, 1), process.stdout + process.stderr
    assert '[ERROR]' not in process.stderr, process.stderr
    assert (here/'reference-results.json').exists(), process.stdout + process.stderr
    observations = json.loads((here/'reference-results.json').read_text())
    assert [c['name'] for c in cases] == [r['name'] for r in observations]
    if record:
        for case, result in zip(cases, observations):
            case.pop('expected', None)
            case.pop('expectedError', None)
            case['expectedError' if 'error' in result else 'expected'] = result['error'] if 'error' in result else result['actual']
        (here/'cases.json').write_text(json.dumps(cases, indent=2)+'\n')
    else:
        assert process.returncode == 0, process.stdout + process.stderr
        assert all(r['passed'] for r in observations)
    for result in observations:
        print(result['name'], result.get('error', ''), result['actual'])

    # Execute all commands in order, including state changes and fresh sessions.
    (build/'cases.json').write_text(json.dumps([dict(c, category='setup') for c in cases]))
    diagnostic_command = command.copy()
    diagnostic_command[4] = 'NodeDiagnostics'
    diagnostic_command[5] = str(build/'cases.json')
    diagnostic_command[7] = str(build/'diagnostics.json')
    diagnostic_process = subprocess.run(diagnostic_command, cwd=root, capture_output=True, text=True)
    assert diagnostic_process.returncode == 0, diagnostic_process.stdout + diagnostic_process.stderr
    diagnostics = [{key: result[key] for key in ['name', 'class', 'message', 'exceptionValue', 'location'] if key in result} for result in json.loads((build/'diagnostics.json').read_text())]
    expected = here/'reference-diagnostics.json'
    if record:
        expected.write_text(json.dumps(diagnostics, indent=2)+'\n')
    else:
        assert diagnostics == json.loads(expected.read_text()), 'Reference diagnostics changed.'
    print('Exact diagnostic observations:', len(diagnostics))

(here/'reference-environment.json').write_text(json.dumps({
    'command': [arg.replace(str(build), '<temporary-build>') for arg in command],
    'checks': len(observations),
    'diagnostic_checks': len(diagnostics),
    'reference_revision': subprocess.check_output(['git','-C',str(root/'references/rascal'),'rev-parse','HEAD'],text=True).strip(),
    'reference_changes': subprocess.check_output(['git','-C',str(root/'references/rascal'),'status','--short'],text=True).strip(),
    'reference_source_sha256': {name: hashlib.sha256((root/'references/rascal/src/org/rascalmpl/library'/name).read_bytes()).hexdigest() for name in ['Content.rsc', 'util/Webserver.rsc']},
    'case_sha256': hashlib.sha256((here/'cases.json').read_bytes()).hexdigest(),
    'fixture_sha256': {str(p.relative_to(here)): hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted((here/'modules').glob('*.rsc'))},
    'probe_sha256': hashlib.sha256(source.read_bytes()).hexdigest(),
    'diagnostics_source_sha256': hashlib.sha256(diagnostics_source.encode()).hexdigest(),
    'java_version': subprocess.run(['java','-version'],capture_output=True,text=True,check=True).stderr.strip(),
    'recording': record,
    'freshSession': 'Both probes reset before each marked case.',
}, indent=2)+'\n')

if record:
    (here/'reference-record-environment.json').write_bytes((here/'reference-environment.json').read_bytes())
