"""Check the original Counter request cycle through unchanged Salix sources."""
from pathlib import Path
import json,subprocess
root=Path(__file__).resolve().parents[2]
here=Path(__file__).resolve().parent
suite=json.loads((here/'counter-source.json').read_text())
for module in suite['modules']:
    relative=module['source'].removeprefix('test:///')
    expected=here/'modules/CounterChecks.rsc' if relative=='CounterChecks.rsc' else root/relative
    assert module['code']==expected.read_text(), f'Source fixture differs: {relative}'
classpath=':'.join([str(root/'experiments/reference/build'),str(root/'references/rascal/target/classes'),(root/'experiments/reference/build/classpath.txt').read_text().strip()])
command=['java','-Xmx2g','-cp',classpath,'ReferenceProbe',str(here/'counter-cases.json'),str(here/'modules'),str(here/'counter-results.json'),str(root/'references/rascal/target/classes'),str(root/'references/salix-core/src/main/rascal')]
result=subprocess.run(command,cwd=root,capture_output=True,text=True)
print(result.stdout);print(result.stderr)
assert result.returncode==0
observations=json.loads((here/'counter-results.json').read_text())
assert all(r['passed'] for r in observations)
(here/'counter-environment.json').write_text(json.dumps({'command':command,'reference':subprocess.check_output(['git','-C',str(root/'references/rascal'),'rev-parse','HEAD'],text=True).strip(),'salix':subprocess.check_output(['git','-C',str(root/'references/salix-core'),'rev-parse','HEAD'],text=True).strip()},indent=2)+'\n')
