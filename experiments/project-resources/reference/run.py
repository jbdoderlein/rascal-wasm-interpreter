#!/usr/bin/env python3
"""Run the resource cases against the existing pinned JVM build."""
import datetime
import hashlib
import json
import os
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BUILD = HERE / 'build'
BUILD.mkdir(exist_ok=True)
FIXTURES = HERE / 'fixtures'
fixtures = {
    'empty.txt': b'',
    'unicode.txt': 'a😀\r\nb\rc\n'.encode(),
    'bom.txt': b'\xef\xbb\xbf' + 'a😀\r\nb\rc\n'.encode(),
    'invalid.txt': b'a\xc3(btail',
    'invalid-late.txt': b'a' * 40 + b'\xffz',
    'surrogate.txt': bytes.fromhex('ed a0 80'),
    'surrogate-truncated.txt': bytes.fromhex('ed a0'),
    'surrogate-ascii.txt': bytes.fromhex('ed a0 41'),
    'utf16.txt': b'\xff\xfe' + 'ab'.encode('utf-16le'),
    'ascii.txt': b'ab',
    'region.txt': 'xxa😀bzz'.encode(),
    'region-error.txt': 'xxa😀?zz'.encode(),
    'error.txt': 'a😀\n?'.encode(),
}
for name, data in fixtures.items():
    (FIXTURES / name).write_bytes(data)
classpath = os.pathsep.join([str(ROOT / 'references/rascal/target/classes'),
    (ROOT / 'experiments/reference/build/classpath.txt').read_text().strip()])
compile_command = ['javac', '--release', '11', '-cp', classpath, '-d', str(BUILD), str(HERE / 'ResourceReadProbe.java')]
run_command = ['java', '-Xmx2g', '-cp', os.pathsep.join([str(BUILD), classpath]),
    'ResourceReadProbe', str(HERE), str(ROOT / 'references/rascal/target/classes')]
def output(command):
    return subprocess.check_output(command, cwd=ROOT, text=True, stderr=subprocess.STDOUT).strip()
environment = {
    'date_utc': datetime.datetime.now(datetime.timezone.utc).isoformat(),
    'revision': output(['git', '-C', 'references/rascal', 'rev-parse', 'HEAD']),
    'reference_status_before': output(['git', '-C', 'references/rascal', 'status', '--short']),
    'java': output(['java', '-version']),
    'compile_command': compile_command, 'run_command': run_command,
    'fixtures': {name: {'hex': data.hex(), 'sha256': hashlib.sha256(data).hexdigest()} for name, data in fixtures.items()},
    'setup': ['import IO;', 'import ParseTree;', 'import ResourceGrammar;'],
    'input_sha256': {str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest() for path in [
        HERE / 'ResourceReadProbe.java', HERE / 'cases.json', HERE / 'fixtures/ResourceGrammar.rsc',
        ROOT / 'references/rascal/target/classes/org/rascalmpl/interpreter/Evaluator.class',
        ROOT / 'experiments/reference/build/classpath.txt']},
}
subprocess.run(compile_command, cwd=ROOT, check=True, timeout=60)
with (BUILD / 'probe.log').open('w') as log:
    run = subprocess.run(run_command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT, timeout=180)
environment['reference_status_after'] = output(['git', '-C', 'references/rascal', 'status', '--short'])
(HERE / 'environment.json').write_text(json.dumps(environment, indent=2) + '\n')
print((BUILD / 'probe.log').read_text())
results = json.loads((HERE / 'results.json').read_text())
print(f"{sum(case['passed'] for case in results)}/{len(results)} cases passed.")
raise SystemExit(run.returncode)
