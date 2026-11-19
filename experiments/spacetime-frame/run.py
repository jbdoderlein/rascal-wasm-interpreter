#!/usr/bin/env python3
"""Check proposed source specimens and the isolated SpaceTime frame."""
from pathlib import Path
import hashlib
import json
import runpy
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = HERE/'build'
BUILD.mkdir(exist_ok=True)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def checked(command, log):
    with log.open('w') as stream:
        subprocess.run(command, cwd=ROOT, stdout=stream, stderr=subprocess.STDOUT, check=True)


def clean_reference():
    for path in [ROOT/'references/rascal', ROOT/'references/salix-core', ROOT.parent/'spacetime']:
        assert not subprocess.check_output(['git','-C',str(path),'status','--porcelain'],text=True), path
    assert subprocess.check_output(['git','-C',str(ROOT/'references/rascal'),'rev-parse','HEAD'],text=True).strip() == '92135ec11c531a9d92697ba4ea158f16a496d119'


clean_reference()
for row in json.loads((HERE/'assets/provenance.json').read_text()):
    assert sha(HERE/'assets'/row['file']) == row['sha256']
checked(['python3','examples/spacetime-ql/prepare.py'], BUILD/'prepare.log')
for row in json.loads((HERE/'source-adaptation.json').read_text()):
    assert sha(ROOT/row['source']) == row['originalSha256']
    assert sha(HERE/row['prepared']) == row['preparedSha256']
workspace=json.loads((ROOT/'examples/spacetime-ql/generated/native-workspace.json').read_text())
workspace['projectRoots']['spacetime']=str(ROOT/'examples/spacetime-ql/generated/project')
for module in workspace['modules']:
    for name in ['Cyto','View']:
        if module['source'].endswith(f'/spacetime/view/{name}.rsc'):
            module['code']=(HERE/f'modules/spacetime/view/{name}.rsc').read_text()
(BUILD/'workspace.json').write_text(json.dumps(workspace,indent=2)+'\n')
cp=str(ROOT/'references/rascal/target/classes')+':'+(ROOT/'experiments/reference/build/classpath.txt').read_text().strip()
checked(['javac','-cp',cp,'-d',str(BUILD),str(HERE/'FrameSourceProbe.java')],BUILD/'javac.log')
checked(['java','-Xmx2g','-cp',str(BUILD)+':'+cp,'FrameSourceProbe',str(ROOT)],HERE/'reference.log')
checked(['cargo','run','--release','--quiet','--locked','--features','browser-salix','--example','workspace_probe','--',str(BUILD/'workspace.json'),'main();','--content'],HERE/'native-results.json')
native=json.loads((HERE/'native-results.json').read_text())
assert native['result']['diagnostic'] is None, native
assert native['result']['preview']['applicationId'] == 'QL'
assert [request['path'] for request in native['requests']] == ['/','/QL/init']
comparison=runpy.run_path(str(ROOT/'experiments/spacetime-ql/compare-content.py'))
for request, file, mime in zip(native['requests'],['reference-boot-html.html','reference-init-json.json'],['text/html','application/json']):
    result=request['result']
    assert result['diagnostic'] is None and result['output']=='', result
    response=result['response']
    assert response['status']=='ok' and response['mimeType']==mime
    reference=(HERE/file).read_text()
    if mime=='text/html':
        assert comparison['Markup'](response['body']).events == comparison['Markup'](reference).events
        assert 'data-rascal-layout="spacetime"' in reference
        assert 'data-rascal-widget="spacetime-cyto"' in reference
        assert 'onclick=' not in reference and 'cdn.jsdelivr.net' not in reference and '$cytorender_' not in reference
    else:
        normalize=comparison['patch']
        assert normalize(json.loads(response['body'])) == normalize(json.loads(reference))
        assert normalize(json.loads(reference)) == normalize(json.loads((ROOT/'experiments/spacetime-ql/init-json.json').read_text()))
checked(['node','experiments/spacetime-frame/browser.cjs'],BUILD/'browser.log')
clean_reference()
report={'scope':'Proposed source specimens and isolated browser capability. No production adapter integration or Wasm UI execution.',
        'jvmObservations':len(json.loads((HERE/'reference-results.json').read_text())),
        'nativeBootAndInitMatch':True,'initialPatchPreservesOriginalData':True,
        'browserChecks':len(json.loads((HERE/'results.json').read_text())['checks']),
        'evaluatorClassSha256':sha(ROOT/'references/rascal/target/classes/org/rascalmpl/interpreter/Evaluator.class'),
        'probeSourceSha256':sha(HERE/'FrameSourceProbe.java'),
        'java':subprocess.check_output(['java','-version'],text=True,stderr=subprocess.STDOUT),
        'passed':True}
(HERE/'comparison.json').write_text(json.dumps(report,indent=2)+'\n')
print('Six JVM observations, native boot/init comparisons, and 12 isolated browser checks pass.')
