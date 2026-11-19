#!/usr/bin/env python3
"""Resolve initial budget cases and isolate Summary's first annotation frontier."""
from pathlib import Path
import hashlib
import json
from run import run_probe

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BINARY = ROOT / 'target/release/examples/checker_probe'


def main():
    rows = []
    scan = json.loads((HERE/'preparation-results.json').read_text())
    for item in scan['modules']:
        if item['classification'] == 'budget-exhausted':
            rows.append({'name':item['name'],'source':item['source'],**run_probe(BINARY,'prepare',HERE/item['input'],60_000_000,30)})
    (HERE/'higher-budget-results.json').write_text(json.dumps({'pollLimit':60_000_000,'timeoutSeconds':30,'addressSpaceBytes':2*1024**3,'probes':rows},indent=2)+'\n')
    path = ROOT/'references/rascal/src/org/rascalmpl/compiler/lang/rascalcore/check/Summary.rsc'
    original = path.read_bytes().decode('utf-8')
    if original.count('@memo ') != 1: raise ValueError('The Summary reduction no longer matches the pinned source.')
    rows = []
    for name,code in [('original-summary',original),('summary-without-local-memo',original.replace('@memo ','      ',1))]:
        uri = 'checker:///lang/rascalcore/check/Summary.rsc'
        workspace = HERE/'build/summary-frontier.json'
        workspace.write_text(json.dumps({'active':uri,'modules':[{'source':uri,'code':code}]}))
        observation = run_probe(BINARY,'prepare',workspace,15_000_000,15)
        rows.append({'name':name,'adaptation':'No change.' if name.startswith('original') else 'Replace only the local @memo token with spaces. Preparation only; no function or checker execution.','submittedSha256':hashlib.sha256(code.encode()).hexdigest(),**observation})
    (HERE/'summary-frontier.json').write_text(json.dumps(rows,indent=2)+'\n')
    print('Recorded higher-budget results and the Summary annotation frontier.')


if __name__ == '__main__':
    main()
