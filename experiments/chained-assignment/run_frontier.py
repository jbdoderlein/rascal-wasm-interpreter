#!/usr/bin/env python3
"""Repeat the unchanged checker probes without replacing the initial study results."""
from pathlib import Path
import hashlib
import importlib.util
import json

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    spec = importlib.util.spec_from_file_location('study', ROOT / 'experiments/checker-feasibility/run.py')
    study = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(study)
    workspace = ROOT / 'experiments/checker-feasibility/build/checker-workspace.json'
    sources = json.loads(workspace.read_text())['modules']
    rows = []
    for mode in ['prepare', 'load']:
        row = {'mode': mode, **study.run_probe(ROOT / 'target/release/examples/checker_probe', mode, workspace, 100_000_000, 30)}
        diagnostic = row.get('observation', {}).get('result', {}).get('diagnostic')
        if diagnostic:
            code = next(source['code'] for source in sources if source['source'] == diagnostic['location']['source'])
            offset = diagnostic['location']['offset']
            row['context'] = code[max(0, offset - 160):offset + 240]
        rows.append(row)
    result = {'pollLimit': 100_000_000, 'timeoutSeconds': 30, 'addressSpaceBytes': 2 * 1024**3,
              'workspaceSha256': hashlib.sha256(workspace.read_bytes()).hexdigest(), 'probes': rows}
    (HERE / 'checker-frontier.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
