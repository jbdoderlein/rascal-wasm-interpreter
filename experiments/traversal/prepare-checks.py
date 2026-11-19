"""Select recorded JVM observations for native and production Wasm checks."""
from pathlib import Path
import json
import shutil

root = Path(__file__).resolve().parents[2]
reference = root / 'experiments/reference'
fixtures = root / 'tests/wasm/fixtures'
excluded_names = {
    'ta-visit-order-default', 'ta-visit-order-top', 'ta-visit-order-bottom',
    'ta-visit-location-atomic', 'ta-append-empty-type', 'ta-append-type',
    'ta-visit-top-break-action-match', 'ta-visit-bottom-break-action-match',
    'ta-visit-top-replacement-children', 'ta-visit-bottom-replacement-children',
    'ta-visit-node-explicit-keyword', 'ta-visit-fixedpoint-order-innermost',
    'ta-visit-fixedpoint-order-outermost', 'ta-visit-reified-rewrite-details',
    'ta-edge-top-list-to-node', 'ta-edge-top-node-to-list',
    'ta-edge-top-break-list-to-node', 'ta-edge-generic-positional',
    'ta-edge-generic-keyword-type', 'ta-edge-generic-default-value',
}
groups = []
excluded = []
upstream = []
for family, module in [('traversal-accumulation', 'Fixtures'), ('traversal-accumulation-edge', 'Edges')]:
    cases = json.loads((reference / (family + '-cases.json')).read_text())
    results = json.loads((reference / (family + '-results.json')).read_text())
    selected = []
    for case, result in zip(cases, results):
        assert case['name'] == result['name'] and result['passed']
        name = case['name']
        if name.startswith('ta-upstream-'):
            if not name.endswith('-import'):
                upstream.append(result)
            continue
        if name in excluded_names:
            excluded.append({'name': name, 'reason': 'Existing runtime limit: general nodes, locations, or typeOf.'})
            continue
        entry = {'name': name, 'code': '' if name in ['ta-import', 'ta-edge-import'] else case['command']}
        error = result.get('error')
        if error in ['NullPointerException', 'UnsupportedOperationException', 'ClassCastException', 'BreakException', 'ContinueException']:
            entry['referenceLimit'] = error
            entry['errorKinds'] = ['UnexpectedControlFlow'] if error in ['BreakException', 'ContinueException'] else ['UnsupportedOperation', 'UnsupportedSyntax']
        elif error:
            entry['errorKinds'] = [error]
            if 'expectedDiagnostic' in case:
                entry['referenceLocation'] = case['expectedDiagnostic']['location']
        else:
            entry['value'] = None if result['actual'] == 'void' else result['actual']
        selected.append(entry)
    source = 'workspace:///traversal/' + module + '.rsc'
    groups.append({'name': family, 'active': source, 'modules': [{'source': source, 'code': (reference / 'modules/traversal' / (module + '.rsc')).read_text()}], 'cases': selected})
for module, prefix in [('UpstreamAccumulating', 'ta-upstream-test'), ('UpstreamVisits', 'ta-upstream-visit')]:
    source = 'workspace:///' + module + '.rsc'
    groups.append({'name': module, 'active': source, 'modules': [{'source': source, 'code': (root / 'experiments/traversal' / (module + '.rsc')).read_text()}], 'cases': [{'name': result['name'], 'code': result['command'], 'value': result['actual']} for result in upstream if result['name'].startswith(prefix)]})
fatal = json.loads((reference / 'traversal-accumulation-fatal-cases.json').read_text())[0]
groups.append({'name': 'fatal-reference-limit', 'cases': [{'name': fatal['name'], 'code': fatal['command'], 'referenceLimit': 'ImplementationError', 'errorKinds': ['UnexpectedType']}]})
text = json.dumps({'groups': groups, 'excluded': excluded}, indent=2) + '\n'
(root / 'experiments/traversal/checks.json').write_text(text)
(fixtures / 'traversal-checks.json').write_text(text)
print('Selected', sum(len(group['cases']) for group in groups), 'checks. Excluded', len(excluded), 'existing runtime limits.')
