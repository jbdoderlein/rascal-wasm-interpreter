#!/usr/bin/env python3
"""Probe the grammar API contract and the official Rascal grammar rules."""
from pathlib import Path
import json
import subprocess
from run import memory_limit

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    source = ROOT / 'stdlib/lang/rascal/syntax/Rascal.rsc'
    text = source.read_bytes().decode('utf-8')
    specimens = [('original', source, 'No source change.')]
    variants = [
        ('without-bootstrap-annotation', text.replace('@bootstrapParser','',1), 'Remove only the bootstrap annotation. The annotated module header remains outside the grammar-only API contract.'),
        ('grammar-rules-only', 'module CheckerGrammarProbe\n' + text.split('module lang::rascal::\\syntax::Rascal',1)[1], 'Replace only the annotated, escaped module header. Keep every following grammar rule unchanged.'),
        ('escaped-label', 'module Probe\nsyntax Module = \\real: "module Tiny";','Reduced escaped production label specimen.'),
        ('ordinary-label-control', 'module Probe\nsyntax Module = integer: "module Tiny";','Ordinary production label control.'),
    ]
    for name, code, note in variants:
        path = HERE / 'build' / (name + '.rsc')
        path.write_text(code)
        specimens.append((name,path,note))
    rows = []
    for name, path, note in specimens:
        result = subprocess.run([str(ROOT/'target/release/examples/checker_probe'),'grammar',str(path),'module Tiny','60000000'],capture_output=True,text=True,timeout=30,preexec_fn=memory_limit)
        rows.append({'name':name,'adaptation':note,'status':'completed' if result.returncode==0 else 'process-failure','exitCode':result.returncode,'observation':json.loads(result.stdout) if result.returncode==0 else None,'stderr':result.stderr[-1000:]})
    (HERE/'grammar-results.json').write_text(json.dumps({'scope':'Grammar API probes. Full annotated module text is outside this API contract. Adapted specimens diagnose that contract and the grammar rules. No upstream source is changed and no interpreter-visible official Tree value is produced.','probes':rows},indent=2)+'\n')
    print(json.dumps(rows,indent=2))


if __name__ == '__main__':
    main()
