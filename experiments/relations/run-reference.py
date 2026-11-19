"""Compare selected relation operations with the pinned JVM interpreter."""
from pathlib import Path
import hashlib
import json
import subprocess

root = Path(__file__).resolve().parents[2]
here = Path(__file__).resolve().parent
classpath = ':'.join([str(root/'experiments/reference/build'), str(root/'references/rascal/target/classes'), (root/'experiments/reference/build/classpath.txt').read_text().strip()])
command = ['java', '-Xmx2g', '-cp', classpath, 'ReferenceProbe', str(here/'cases.json'), str(here/'modules'), str(here/'reference-results.json'), str(root/'references/rascal/target/classes'), str(here/'modules')]
result = subprocess.run(command, cwd=root, capture_output=True, text=True)
print(result.stderr)
observations = json.loads((here/'reference-results.json').read_text())
assert result.returncode == 0, result.stdout + result.stderr
assert all(case['passed'] for case in observations)
(here/'reference-environment.json').write_text(json.dumps({
    'command': command,
    'checks': len(observations),
    'reference_revision': subprocess.check_output(['git','-C',str(root/'references/rascal'),'rev-parse','HEAD'],text=True).strip(),
    'case_sha256': hashlib.sha256((here/'cases.json').read_bytes()).hexdigest()
}, indent=2)+'\n')
print(f'{len(observations)} reference checks pass.')
