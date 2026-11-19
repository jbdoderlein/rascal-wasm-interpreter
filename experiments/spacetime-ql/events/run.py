#!/usr/bin/env python3
"""Compare the selected SpaceTime event sequence in the JVM, Rust, and browser."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--backend', choices=['jvm','native','compare','all'], default='all')
args = parser.parse_args()
requests = json.loads((HERE/'requests.json').read_text())
if args.backend in ['jvm','all']:
    build = ROOT/'experiments/reference/build'
    pin = '92135ec11c531a9d92697ba4ea158f16a496d119'
    assert subprocess.check_output(['git','-C',str(ROOT/'references/rascal'),'rev-parse','HEAD'],text=True).strip() == pin
    cp = ':'.join([str(build),str(ROOT/'references/rascal/target/classes'),(build/'classpath.txt').read_text().strip()])
    (HERE/'build').mkdir(exist_ok=True)
    subprocess.run(['javac','-cp',cp,'-d',str(HERE/'build'),str(HERE/'EventProbe.java')],check=True)
    result = subprocess.run(['java','-Xmx2g','-cp',str(HERE/'build')+':'+cp,'EventProbe',str(ROOT)],capture_output=True,text=True,timeout=180)
    (HERE/'reference.log').write_text(result.stdout+result.stderr)
    result.check_returncode()
    print(f'JVM: {len(requests)} requests completed.')
if args.backend in ['native','all']:
    result = subprocess.run(['cargo','run','--release','--quiet','--locked','--features','browser-salix','--example','workspace_probe','--',str(ROOT/'examples/spacetime-ql/generated/native-workspace.json'),'main();','--requests',str(HERE/'requests.json')],cwd=ROOT,capture_output=True,text=True,timeout=240)
    (HERE/'native.log').write_text(result.stderr)
    result.check_returncode()
    (HERE/'native-results.json').write_text(result.stdout)
if args.backend in ['compare','all']:
    spec = importlib.util.spec_from_file_location('content_comparison',HERE.parent/'compare-content.py')
    comparison = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(comparison)
    native = json.loads((HERE/'native-results.json').read_text())
    browser = json.loads((HERE.parent/'standalone-results.json').read_text())
    assert browser['passed'],browser
    assert len(native['requests']) == len(requests)
    assert len(browser['callbacks']) == len(requests)-2
    observations=[]
    for i, (request, row) in enumerate(zip(requests,native['requests'])):
        assert row['path'] == request['path']
        response = row['result']
        assert response['diagnostic'] is None,response
        assert response['output'] == ''
        assert response['response']['status'] == 'ok'
        body = response['response']['body']
        reference = (HERE/f'reference-{i}{".html" if i==0 else ".json"}').read_text()
        if i==0:
            assert comparison.Markup(body).events == comparison.Markup(reference).events,'Boot HTML differs'
        else:
            assert comparison.patch(json.loads(body)) == comparison.patch(json.loads(reference)),f'Native reply {i} differs'
        if i>=2:
            event = browser['callbacks'][i-2]
            assert {key:event['request'][key] for key in ['path','parameters']} == request
            assert not event['result'].get('diagnostic'),event
            actual = event['result']['response']
            assert actual['status'] == 'ok'
            assert comparison.patch(json.loads(actual['body'])) == comparison.patch(json.loads(reference)),f'Browser reply {i} differs'
        observations.append(dict(index=i,path=request['path'],nativeMatches=True,browserMatches=True if i>=2 else None))
    report = dict(rascalRevision=subprocess.check_output(['git','-C',str(ROOT/'references/rascal'),'rev-parse','HEAD'],text=True).strip(),salixRevision=subprocess.check_output(['git','-C',str(ROOT/'references/salix-core'),'rev-parse','HEAD'],text=True).strip(),runtimeSources={name:hashlib.sha256((ROOT/name).read_bytes()).hexdigest() for name in ['src/session/functions.rs','src/session/declarations.rs','src/collections.rs','browser/content-host.js','browser/frame-bootstrap.js','browser/document-source.js']},scope='Boot, initialization, answer, trace selection, go live, pause, and run. Browser rows cover events after initialization.',observations=observations,requestsSha256=hashlib.sha256((HERE/'requests.json').read_bytes()).hexdigest(),wasmSha256=hashlib.sha256((ROOT/'examples/spacetime-ql/dist/rascal_wasm_interpreter.wasm').read_bytes()).hexdigest(),passed=True)
    (HERE/'comparison.json').write_text(json.dumps(report,indent=2)+'\n')
    print(f'{len(requests)} native and {len(requests)-2} actual browser replies match the JVM.')
