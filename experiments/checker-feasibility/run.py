#!/usr/bin/env python3
"""Run bounded source preparation and checker load probes on Linux."""
from pathlib import Path
import argparse
import collections
import hashlib
import json
import resource
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def memory_limit():
    resource.setrlimit(resource.RLIMIT_AS, (2 * 1024**3, 2 * 1024**3))


def run_probe(binary, mode, workspace, polls, seconds):
    started = time.monotonic()
    command = [str(binary), mode, str(workspace), '', str(polls)]
    try:
        result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=seconds, preexec_fn=memory_limit)
    except subprocess.TimeoutExpired:
        return {'status':'timeout', 'seconds':seconds, 'wallMs':(time.monotonic()-started)*1000}
    record = {'status':'completed' if result.returncode == 0 else 'process-failure', 'exitCode':result.returncode, 'wallMs':(time.monotonic()-started)*1000}
    if result.returncode == 0:
        record['observation'] = json.loads(result.stdout)
    else:
        record['stderr'] = result.stderr[-3000:]
    return record


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=ROOT / 'target/release/examples/checker_probe')
    parser.add_argument('--only', choices=['all','individual','group','controls'], default='all')
    args = parser.parse_args()
    rows = []
    if args.only in ['all','individual']:
        for item in json.loads((HERE / 'build/probe-index.json').read_text()):
            record = run_probe(args.binary, 'prepare', HERE / item['input'], 15_000_000, 15)
            row = {**item, **record}
            observation = row.get('observation', {}).get('result', {})
            diagnostic = observation.get('diagnostic')
            if row['status'] != 'completed':
                row['classification'] = 'bounded-process-failure'
            elif diagnostic and diagnostic['kind'] == 'Interrupted':
                row['classification'] = 'budget-exhausted'
            elif diagnostic and diagnostic['location']['source'] == item['source']:
                row['classification'] = 'own-source-preparation-blocked'
            else:
                row['classification'] = 'own-source-syntax-accepted'
            if diagnostic and diagnostic['location']['source'] == item['source']:
                source = json.loads((HERE / item['input']).read_text())['modules'][0]['code']
                offset = diagnostic['location']['offset']
                row['context'] = source[max(0,offset-100):offset+160]
            rows.append(row)
            print(item['name'], row['classification'], flush=True)
        output = {'scope':'Each source supplied alone to production non-executing workspace preparation. A missing dependency or an error in another source establishes only that this source passed its own syntax conversion. It does not establish executable support.', 'pollLimit':15_000_000, 'timeoutSeconds':15, 'addressSpaceBytes':2*1024**3, 'summary':dict(collections.Counter(r['classification'] for r in rows)), 'modules':rows}
        (HERE / 'preparation-results.json').write_text(json.dumps(output, indent=2)+'\n')
    if args.only in ['all','group']:
        groups = []
        for entry in ['checker','summary']:
            for mode in ['prepare','load']:
                record = run_probe(args.binary, mode, HERE / f'build/{entry}-workspace.json', 100_000_000, 30)
                groups.append({'entry':entry, 'mode':mode, **record})
                print(entry, mode, record, flush=True)
        (HERE / 'group-results.json').write_text(json.dumps({'pollLimit':100_000_000,'timeoutSeconds':30,'addressSpaceBytes':2*1024**3,'probes':groups},indent=2)+'\n')
    if args.only in ['all','controls']:
        controls = []
        index = {row['name']:row for row in json.loads((HERE/'build/probe-index.json').read_text())}
        for name in ['analysis::graphs::Graph','lang::html::AST','util::Memo']:
            row = index[name]
            controls.append({'name':name, **run_probe(args.binary,'load',HERE/row['input'],15_000_000,15)})
        (HERE/'load-controls.json').write_text(json.dumps(controls,indent=2)+'\n')
    environment = {'runtimeCommit':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(), 'rustVersion':subprocess.check_output(['rustc','--version'],text=True).strip(), 'probeSha256':hashlib.sha256((ROOT/'examples/checker_probe.rs').read_bytes()).hexdigest(), 'dependencyReportSha256':hashlib.sha256((HERE/'dependencies.json').read_bytes()).hexdigest(), 'platform':'Linux; RLIMIT_AS and subprocess wall-clock bounds.'}
    (HERE / 'environment.json').write_text(json.dumps(environment,indent=2)+'\n')


if __name__ == '__main__':
    main()
