#!/usr/bin/env python3
"""Run the valid call cases and separate bottom-signature observation on the pinned JVM."""
from pathlib import Path
import hashlib,json,subprocess

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[3]
assert subprocess.check_output(['git','-C',str(ROOT/'references/rascal'),'rev-parse','HEAD'],text=True).strip()=='01991b1c25ea380044ce082eac799ac8ab44cccc'
build=ROOT/'experiments/reference/build'
classpath=':'.join([str(build),str(ROOT/'references/rascal/target/classes'),(build/'classpath.txt').read_text().strip()])
commands=[]
for cases,output in [('cases.json','results.json'),('bottom-signature-cases.json','bottom-signature-results.json')]:
    command=['java','-Xmx2g','-cp',classpath,'ReferenceProbe',str(HERE/cases),str(ROOT/'references/rascal/src/org/rascalmpl/library'),str(HERE/output),str(ROOT/'references/rascal/target/classes'),str(ROOT/'experiments/reference/modules')]
    with (HERE/(output+'.log')).open('w') as log:
        subprocess.run(command,cwd=ROOT,stdout=log,stderr=log,check=True)
    rows=json.loads((HERE/output).read_text());assert all(row['passed'] for row in rows)
    commands.append(command)
(HERE/'verification.json').write_text(json.dumps(dict(commands=commands,validCases=4,observationCases=2,pinnedEvaluatorOriginChecked=True,probeSha256=hashlib.sha256((build/'ReferenceProbe.class').read_bytes()).hexdigest()),indent=2)+'\n')
