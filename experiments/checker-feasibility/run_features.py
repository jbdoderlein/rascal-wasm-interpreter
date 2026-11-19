#!/usr/bin/env python3
"""Run reduced checker syntax cases through the production interpreter."""
from pathlib import Path
import json
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BINARY = ROOT / 'target/release/examples/checker_probe'
WORKSPACE = HERE / 'build/probe-workspace.json'


def probe(mode, code, module='module Probe'):
    WORKSPACE.write_text(json.dumps({'active':'checker:///Probe.rsc','modules':[{'source':'checker:///Probe.rsc','code':module}]}))
    result = subprocess.run([str(BINARY),mode,str(WORKSPACE),code,'5000000'],capture_output=True,text=True,check=True,timeout=15)
    return json.loads(result.stdout)


def main():
    features = []
    for case in json.loads((HERE/'feature-cases.json').read_text()):
        observation = probe('load',case['command'])
        result = observation['result']
        classification = 'unsupported' if result['diagnostic'] else 'supported' if result['value']==case['expected'] else 'value-mismatch'
        features.append({**case,'classification':classification,'observation':observation})
    (HERE/'feature-rust-results.json').write_text(json.dumps(features,indent=2)+'\n')
    fragments = []
    for case in json.loads((HERE/'fragment-cases.json').read_text()):
        fragments.append({**case,'observation':probe('prepare','',case['code'])})
    (HERE/'fragment-results.json').write_text(json.dumps(fragments,indent=2)+'\n')
    print(json.dumps({row['name']:row['classification'] for row in features},indent=2))


if __name__ == '__main__':
    main()
