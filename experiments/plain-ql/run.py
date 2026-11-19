#!/usr/bin/env python3
"""Check the plain QL closure and record the execution limits."""
from pathlib import Path
import hashlib
import json
import os
import subprocess
from html.parser import HTMLParser

class CanonicalHTML(HTMLParser):
    def __init__(self,source):
        super().__init__()
        self.tokens=[]
        self.feed(source)
    def handle_starttag(self,tag,attrs): self.tokens.append(('start',tag,sorted(attrs)))
    def handle_endtag(self,tag): self.tokens.append(('end',tag))
    def handle_data(self,text): self.tokens.append(('text',text))

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
GENERATED = ROOT / 'examples/plain-ql/generated'
BUILD = HERE / 'build'


def run(args, log=None, timeout=180):
    if log:
        with (HERE / log).open('w') as stream:
            subprocess.run(args, cwd=ROOT, stdout=stream, stderr=subprocess.STDOUT, check=True, timeout=timeout)
    else:
        subprocess.run(args, cwd=ROOT, check=True, timeout=timeout)


def read(path):
    return json.loads(path.read_text())


def main():
    BUILD.mkdir(exist_ok=True)
    run(['python3', 'examples/plain-ql/prepare.py', '--check'])
    dependencies = (ROOT / 'experiments/reference/build/classpath.txt').read_text().strip()
    classpath = os.pathsep.join([str(ROOT / 'references/rascal/target/classes'), dependencies])
    run(['javac', '--release', '11', '-cp', classpath, '-d', str(BUILD), str(HERE / 'PlainQLProbe.java')])
    run(['java', '-Xmx2g', '-cp', str(BUILD) + os.pathsep + classpath, 'PlainQLProbe', str(ROOT)], 'reference.log')
    observations = read(HERE / 'reference-results.json')
    assert len(observations) == len(read(HERE / 'cases.json'))
    assert all(r['status'] == 'success' and r.get('passed', True) for r in observations)
    report = read(GENERATED / 'dependency-report.json')
    (HERE / 'source-report.json').write_text(json.dumps(report, indent=2) + '\n')
    collected = {'plainql::App', 'plainql::Base', 'plainql::QL'} | {r['module'] for r in report['origins']}
    assert set(read(HERE / 'loaded-closure.json')) == collected
    assert (HERE / 'program.myql').read_bytes() == (ROOT.parent / 'spacetime/src/main/rascal/spacetime/demo/ql/tax.myql').read_bytes()
    initial = read(HERE / 'init-json.json')
    assert initial['commands'] == [] and initial['subs'] == []
    run(['cargo','run','--release','--quiet','--locked','--features','browser-salix','--example','plain_ql_probe'],'native-results.log')
    native={}
    for line in (HERE/'native-results.log').read_text().splitlines():
        name,body=line.split(': ',1)
        native[name]=json.loads(body)
    assert len(native)==6
    for name,result in native.items():
        assert result.get('diagnostic',result.get('result',{}).get('diagnostic')) is None,(name,result)
    (HERE/'native-results.json').write_text(json.dumps(native,indent=2)+'\n')
    comparison={'boot_html_equal_ignoring_attribute_order': CanonicalHTML((HERE/'boot-html.html').read_text()).tokens==CanonicalHTML((HERE/'native-boot.html').read_text()).tokens}
    for name in ['init','show','price','debt']:
        comparison[name+'_json_equal']=read(HERE/(name+'-json.json'))==read(HERE/('native-'+name+'.json'))
    assert all(comparison.values()),comparison
    (HERE/'native-comparison.json').write_text(json.dumps(comparison,indent=2)+'\n')
    run(['python3','scripts/build-standalone.py','--example','plain-ql'])
    run(['node','experiments/plain-ql/wasm.cjs'])
    assert CanonicalHTML((HERE/'wasm-boot.html').read_text()).tokens==CanonicalHTML((HERE/'boot-html.html').read_text()).tokens
    run(['node', 'experiments/plain-ql/browser.cjs'])
    run(['node', 'experiments/plain-ql/standalone.cjs'])
    environment = {
        'revisions': report['revisions'],
        'java': subprocess.check_output(['java', '-version'], stderr=subprocess.STDOUT, text=True).strip(),
        'evaluator_origin': 'references/rascal/target/classes (checked in PlainQLProbe)',
        'source_modules': report['source_modules'],
        'jvm_search_paths': ['examples/plain-ql/generated/modules'],
        'project_resource_resolver': False,
        'classpath_sha256': hashlib.sha256(dependencies.encode()).hexdigest(),
        'workspace_sha256': hashlib.sha256((GENERATED / 'modules.json').read_bytes()).hexdigest(),
        'inputs_sha256': {name: hashlib.sha256((HERE / name).read_bytes()).hexdigest()
                          for name in ['cases.json', 'PlainQLProbe.java']},
        'native_diagnostic': None,
    }
    (HERE / 'environment.json').write_text(json.dumps(environment, indent=2) + '\n')
    print(json.dumps({'reference_observations': len(observations), 'source_modules': len(collected),
                      'native_diagnostic': environment['native_diagnostic']}, indent=2))


if __name__ == '__main__':
    main()
