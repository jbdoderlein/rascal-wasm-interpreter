#!/usr/bin/env python3
"""Summarize a native Samply recording of the checker with Map.tpl."""
import argparse
import collections
import gzip
import json
import re
import subprocess
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--cpu', default='0', help='Logical CPU allowed by taskset')
arguments = parser.parse_args()
here = Path(__file__).resolve().parent
root = here.parents[1]
work = here / 'build/phase-timings-map'
output = work / 'native-sampled.json.gz'
workspace = json.loads((work / 'native.json').read_text())
entry = next(module for module in workspace['modules'] if module['source'] == workspace['active'])
entry['code'] += '''
public bool sampleChecker() {
  int sampleFirst = getNanoTime();
  value expected = solverResults();
  int sampleWarm = getNanoTime();
  for (_ <- [0..16]) {
    assert solverResults() == expected;
  }
  int sampleEnd = getNanoTime();
  println("SAMPLE_PHASE <sampleFirst> <sampleWarm> <sampleEnd>");
  return true;
}
'''
probe = work / 'native-sampled-workspace.json'
probe.write_text(json.dumps(workspace))
cmd = [
    'taskset', '-c', arguments.cpu, 'samply', 'record', '--rate', '299', '--save-only',
    '--unstable-presymbolicate', '-o', str(output),
    'prlimit', '--as=3221225472', '--stack=2097152', '--core=0',
    'target/release/examples/checker_probe', 'load', str(probe),
    'sampleChecker();', '900000000', str(work),
]
process = subprocess.run(cmd, cwd=root, text=True, capture_output=True, timeout=150)
(work / 'native-sampled.stdout').write_text(process.stdout)
(work / 'native-sampled.stderr').write_text(process.stderr)
process.check_returncode()
result = json.loads(process.stdout)
assert result['result']['diagnostic'] is None and result['result']['value'] == 'true', result
times = [int(value) / 1e6 for value in re.search(r'SAMPLE_PHASE (\d+) (\d+) (\d+)', result['result']['output']).groups()]
shift = result['elapsedMs'] - times[-1]
boundaries = [time + shift for time in times]
profile = json.loads(gzip.decompress(output.read_bytes()))
symbols = json.loads(output.with_suffix('').with_suffix('.json.syms.json').read_text())
thread, = [t for t in profile['threads'] if t['processName'] == 'checker_probe' and t['samples']['length']]
libs = {
    lib['debug_name']: {addr: symbols['string_table'][lib['symbol_table'][idx]['symbol']]
                        for addr, idx in lib['known_addresses']}
    for lib in symbols['data']
}
frames, funcs, resources, stacks = (thread[k] for k in ('frameTable','funcTable','resourceTable','stackTable'))


def name(frame):
    func = frames['func'][frame]
    resource = funcs['resource'][func]
    if resource is not None and resource >= 0:
        libidx = resources['lib'][resource]
        if libidx is not None and libidx >= 0:
            library = profile['libs'][libidx]['debugName']
            address = frames['address'][frame]
            resolved = libs.get(library, {})
            if address in resolved or address - 1 in resolved:
                return resolved.get(address, resolved.get(address - 1))
    return thread['stringArray'][funcs['name'][func]]


def chain(stack):
    while stack is not None:
        yield name(stacks['frame'][stack])
        stack = stacks['prefix'][stack]


markers = {
    'parserAndGrammar': ('parser::', 'grammar::'),
    'scopeAndImportLookup': ('Scopes::find_kind', 'Scope::exported_binding', 'imported_function', 'check_import_collision'),
    'patternPreparationAndMatching': ('resolve_pattern_inner', 'concrete_pattern', 'session::patterns', 'matcher_next'),
    'concreteSyntax': ('session::concrete',),
    'binaryValueReader': ('binary_value::', 'ruzstd::'),
    'allocationAndRelease': ('malloc', '_libc_free', 'alloc::raw_vec'),
    'modelOrValueCloning': ('Type as core::clone', 'Expr as core::clone', 'ExprKind as core::clone', 'Value as core::clone'),
}
groups = {key: collections.Counter() for key in ['startup', 'firstPair', 'warmPairs']}
leaves = {key: collections.Counter() for key in groups}
for time, stack in zip(thread['samples']['time'], thread['samples']['stack']):
    if stack is None:
        continue
    time -= thread['processStartupTime']
    if any(abs(time - boundary) <= 100 for boundary in boundaries):
        continue
    segment = 'startup' if time < boundaries[0] else 'firstPair' if time < boundaries[1] else 'warmPairs' if time < boundaries[2] else None
    if segment is None:
        continue
    stack_names = list(chain(stack))
    groups[segment].update(['total'])
    leaves[segment].update(stack_names[:1])
    for group, patterns in markers.items():
        if any(pattern in frame for frame in stack_names for pattern in patterns):
            groups[segment].update([group])
data = {
    'rateHz': 299,
    'runtimeRevision': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip(),
    'scope': 'One first pair and sixteen warm pairs with Map.tpl. Classification uses stack inclusion.',
    'elapsedMilliseconds': result['elapsedMs'],
    'estimatedBoundariesMsFromStart': boundaries,
    'samplingGroups': {name: dict(counter) for name, counter in groups.items()},
    'mostFrequentLeaves': {name: counter.most_common(15) for name, counter in leaves.items()},
}
(work / 'stack-summary.json').write_text(json.dumps(data, indent=2) + '\n')
print(json.dumps(data, indent=2))
