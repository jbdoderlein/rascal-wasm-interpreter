#!/usr/bin/env python3
"""Prepare common native and Wasm checks from the pinned callable observations."""
import json
from pathlib import Path

root = Path(__file__).resolve().parents[2]
cases = json.loads((root / 'experiments/reference/callable-cases.json').read_text())
results = {r['name']: r for r in json.loads((root / 'experiments/reference/callable-results.json').read_text())}
groups = []
unsupported = []
for case in cases:
    if case.get('freshSession') or not groups:
        groups.append({'cases': []})
    name = case['name']
    reason = None
    if 'overload' in name or name.startswith('callable-map-update-reversed'):
        reason = 'Overloaded function composition and collection equality remain unsupported.'
    elif name.startswith('callable-constructors-'):
        reason = 'These cases import conflicting constructor declarations into one scope.'
    elif name.startswith('callable-salix-'):
        reason = 'The Salix adapter has separate checks.'
    if reason:
        unsupported.append({'name': name, 'reason': reason})
        continue
    result = results[name]
    check = {'name': name, 'code': case['command']}
    if 'error' in result:
        # These two pinned static errors reject membership with a declared function.
        assert name in ['callable-typed-membership-list', 'callable-typed-membership-set'], result
        check['error'] = 'UnsupportedOperation'
        check['referenceLocation'] = result['errorLocation']
    else:
        check['value'] = result['actual']
    groups[-1]['cases'].append(check)
cache_cases = json.loads((root / 'experiments/reference/callable-cache-cases.json').read_text())
cache_results = {r['name']: r for r in json.loads((root / 'experiments/reference/callable-cache-results.json').read_text())}
error_group = {'cases': []}
for name in ['callable-cache-native-setup-1', 'callable-cache-native-check-10', 'callable-cache-native-check-9']:
    case = next(c for c in cache_cases if c['name'] == name)
    result = cache_results[name]
    check = {'name': name, 'code': case['command']}
    if 'error' in result:
        check.update(error=result['error'], referenceLocation=result['errorLocation'])
    else:
        check['value'] = result['actual']
    error_group['cases'].append(check)
groups.append(error_group)
module_source = 'test:///SalixEncoding.rsc'
encoding_group = {'active': module_source, 'modules': [{'source': module_source, 'code': (root / 'experiments/salix-encoding/SalixEncoding.rsc').read_text()}], 'cases': []}
for case in cache_cases:
    if case['name'].startswith('callable-cache-salix-step-'):
        encoding_group['cases'].append({'name': case['name'], 'code': case['command'], 'value': cache_results[case['name']]['actual']})
groups.append(encoding_group)
suite = {'groups': [g for g in groups if g['cases']], 'unsupported': unsupported}
text = json.dumps(suite, indent=2) + '\n'
(root / 'experiments/callable-equality/checks.json').write_text(text)
(root / 'tests/wasm/fixtures/callable-checks.json').write_text(text)
print(f"{sum(len(g['cases']) for g in suite['groups'])} common checks; {len(unsupported)} excluded reference cases")
